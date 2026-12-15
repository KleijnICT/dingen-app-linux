//! Members and agents (api.md §4, protocol.md §11.2–11.3): who can be an
//! author or assignee, the user's agents with their grants, and who reaches
//! an area or project. Loaded at sign-in and after changes; small avatars.

use super::*;
use serde_json::Value;

impl Ui {
    /// The members and the agents, fresh from the server.
    pub(super) fn load_members(self: &Rc<Self>) {
        let ui = self.clone();
        self.rest(
            |api| {
                let members = api.members()?;
                // Agent management takes only a session; a failure leaves the list empty.
                let agents = api.agents().unwrap_or(Value::Null);
                Ok(serde_json::json!({ "members": members["members"], "agents": agents["agents"] }))
            },
            move |result| {
                if let Ok(answer) = result {
                    *ui.members.borrow_mut() = answer["members"].as_array().cloned().unwrap_or_default();
                    *ui.agents.borrow_mut() = answer["agents"].as_array().cloned().unwrap_or_default();
                    ui.access.borrow_mut().clear();
                    ui.render();
                }
            },
        );
    }

    /// A member by id (`user:…`, `agent:…`).
    pub(super) fn member(&self, id: &str) -> Option<Value> {
        self.members.borrow().iter().find(|m| m["id"] == id).cloned()
    }

    /// Who reaches an area or project, with their level: from the cache, or
    /// asked for (the page is drawn again when it is known).
    pub(super) fn access(self: &Rc<Self>, kind: &str, id: &str) -> Option<Vec<(String, String)>> {
        let key = format!("{kind}:{id}");
        if let Some(known) = self.access.borrow().get(&key) {
            return Some(known.clone());
        }
        // Asked once; an empty answer stands in until the real one comes.
        self.access.borrow_mut().insert(key.clone(), vec![]);
        let (ui, kind2, id2) = (self.clone(), kind.to_string(), id.to_string());
        self.rest(
            move |api| api.access(&kind2, &id2),
            move |result| {
                let entries: Vec<(String, String)> = result
                    .ok()
                    .and_then(|a| a["members"].as_array().cloned())
                    .unwrap_or_default()
                    .iter()
                    .filter_map(|m| {
                        Some((
                            m["member"].as_str()?.to_string(),
                            m["level"].as_str()?.to_string(),
                        ))
                    })
                    .collect();
                ui.access.borrow_mut().insert(key, entries);
                ui.render();
            },
        );
        None
    }

    /// The agents a task can be assigned to: those that reach its project or
    /// area (any level), or for a task without either those with Everything
    /// or the Inbox.
    pub(super) fn assignable_agents(self: &Rc<Self>, task: &Task) -> Vec<Value> {
        let agents = self.agents.borrow().clone();
        let place = task
            .project_id
            .as_ref()
            .map(|p| ("project", p.clone()))
            .or_else(|| task.area_id.as_ref().map(|a| ("area", a.clone())));
        match place {
            Some((kind, id)) => {
                let reach = self.access(kind, &id).unwrap_or_default();
                agents
                    .into_iter()
                    .filter(|a| {
                        let member = format!("agent:{}", a["id"].as_str().unwrap_or_default());
                        reach.iter().any(|(m, _)| *m == member)
                    })
                    .collect()
            }
            None => agents
                .into_iter()
                .filter(|a| crate::agents::reaches_loose_tasks(&crate::agents::grants_of(a)))
                .collect(),
        }
    }
}

/// A small round avatar: an agent's icon on its colour, a person's initial.
pub(super) fn avatar(ui: &Ui, member: Option<&Value>, fallback: &str, size: i32) -> gtk::Widget {
    let palette = ui.palette();
    let circle = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    circle.add_css_class("avatar");
    circle.set_size_request(size, size);
    circle.set_valign(gtk::Align::Center);
    circle.set_halign(gtk::Align::Center);
    // Its content is centred inside; the circle itself never takes more room.
    circle.set_hexpand(false);
    circle.set_vexpand(false);
    let color = member.and_then(|m| m["color"].as_str()).unwrap_or("gray");
    circle.add_css_class(&format!("swatch-{color}"));
    let name = member
        .and_then(|m| m["name"].as_str())
        .unwrap_or(fallback)
        .to_string();
    circle.set_tooltip_text(Some(&name));
    match member.and_then(|m| m["icon"].as_str()) {
        Some(icon_id) => {
            let image = area_icon(Some(icon_id), palette.get("on_accent"), size * 2 / 3);
            image.set_hexpand(true);
            image.set_halign(gtk::Align::Center);
            circle.append(&image);
        }
        None => {
            let letter: String = name.chars().take(1).flat_map(char::to_uppercase).collect();
            let text = label(&letter, &["avatar-letter"]);
            text.set_hexpand(true);
            text.set_xalign(0.5);
            circle.append(&text);
        }
    }
    circle.upcast()
}

/// The most avatars next to a title.
const AVATARS: usize = 3;

/// How many avatars show of so many members, and how many the "+N" counts
/// (as on the web: "+N" above three).
fn avatars_shown(members: usize) -> (usize, usize) {
    (members.min(AVATARS), members.saturating_sub(AVATARS))
}

impl Ui {
    /// Small avatars on their own line under a title, when an agent reaches
    /// the place: three, then "+N" for the rest (as on the web).
    pub(super) fn member_avatars(self: &Rc<Self>, kind: &str, id: &str) -> Option<gtk::Box> {
        let entries = self.access(kind, id)?;
        if !entries.iter().any(|(m, _)| m.starts_with("agent:")) {
            return None;
        }
        let stack = row_box(2);
        stack.set_widget_name("member-avatars");
        stack.add_css_class("page-members");
        stack.set_halign(gtk::Align::Start);
        a11y::tip(&stack, Some(tr("Members")));
        let (shown, more) = avatars_shown(entries.len());
        for (member, _) in entries.iter().take(shown) {
            stack.append(&avatar(self, self.member(member).as_ref(), member, 22));
        }
        if more > 0 {
            stack.append(&label(&format!("+{more}"), &["avatar-more"]));
        }
        Some(stack)
    }

    /// The Members panel of a project or area: the user and the agents that
    /// reach it, with their level. Changing a level or adding an agent edits
    /// that agent's grants for this place (api.md §4.2).
    pub(super) fn members_panel(self: &Rc<Self>, kind: &'static str, id: &str) -> gtk::Widget {
        let root = column(8);
        root.set_width_request(300);
        let entries = self.access(kind, id).unwrap_or_default();
        let levels = crate::agents::LEVELS;
        let level_names: Vec<&str> = ["Read", "Edit", "Manage"].iter().map(|l| tr(l)).collect();
        for (member, level) in &entries {
            let row = row_box(8);
            let value = self.member(member);
            row.append(&avatar(self, value.as_ref(), member, 22));
            let name = value
                .as_ref()
                .and_then(|m| m["name"].as_str().map(str::to_string))
                .unwrap_or_else(|| member.clone());
            let is_user = member.starts_with("user:");
            let text = if is_user {
                tr("{name} (you)").replace("{name}", &name)
            } else {
                name.clone()
            };
            let words = label(&text, &[]);
            words.set_hexpand(true);
            words.set_ellipsize(pango::EllipsizeMode::End);
            row.append(&words);
            if is_user {
                row.append(&label(tr("Manage"), &["settings-hint"]));
            } else {
                let agent_id = member.trim_start_matches("agent:").to_string();
                let dropdown = gtk::DropDown::from_strings(&level_names);
                dropdown.set_selected(levels.iter().position(|l| l == level).unwrap_or(0) as u32);
                a11y::tip(&dropdown, Some(&tr("Level of {name}").replace("{name}", &name)));
                dropdown.set_widget_name(&format!("members-level:{name}"));
                let (ui, aid, place) = (self.clone(), agent_id.clone(), id.to_string());
                dropdown.connect_selected_notify(move |d| {
                    ui.set_agent_level(&aid, kind, &place, Some(levels[d.selected() as usize % 3]));
                });
                row.append(&dropdown);
                // Only a grant made for this place itself can be taken away here.
                let direct = self
                    .agents
                    .borrow()
                    .iter()
                    .find(|a| a["id"] == agent_id.as_str())
                    .map(|a| {
                        crate::agents::grants_of(a)
                            .iter()
                            .any(|g| g.key() == crate::agents::scope_key(kind, Some(id)))
                    })
                    .unwrap_or(false);
                if direct {
                    let remove = gtk::Button::with_label(tr("Remove"));
                    remove.add_css_class("button-quiet");
                    let (ui, aid, place) = (self.clone(), agent_id.clone(), id.to_string());
                    remove.connect_clicked(move |_| ui.set_agent_level(&aid, kind, &place, None));
                    row.append(&remove);
                }
            }
            root.append(&row);
        }
        // Adding an agent that does not reach this place yet.
        let others: Vec<(String, String)> = self
            .agents
            .borrow()
            .iter()
            .filter(|a| {
                !entries
                    .iter()
                    .any(|(m, _)| *m == format!("agent:{}", a["id"].as_str().unwrap_or_default()))
            })
            .map(|a| {
                (
                    a["id"].as_str().unwrap_or_default().to_string(),
                    a["name"].as_str().unwrap_or_default().to_string(),
                )
            })
            .collect();
        if self.agents.borrow().is_empty() {
            let text = label(
                tr("No agents yet. Create one in Settings → Agents."),
                &["settings-hint"],
            );
            text.set_wrap(true);
            root.append(&text);
        } else if !others.is_empty() {
            let line = row_box(8);
            let mut names = vec![tr("Add an agent…").to_string()];
            names.extend(others.iter().map(|(_, n)| n.clone()));
            let refs: Vec<&str> = names.iter().map(String::as_str).collect();
            let pick = gtk::DropDown::from_strings(&refs);
            pick.set_widget_name("members-add");
            a11y::name(&pick, tr("Add an agent…"));
            pick.set_hexpand(true);
            let level = gtk::DropDown::from_strings(&level_names);
            a11y::name(&level, tr("Level"));
            level.set_selected(1);
            let add = gtk::Button::with_label(tr("Add"));
            add.add_css_class("button-quiet");
            add.set_widget_name("members-add-button");
            let (ui, place, pick2, level2) = (self.clone(), id.to_string(), pick.clone(), level.clone());
            add.connect_clicked(move |_| {
                let Some((aid, _)) = (pick2.selected() as usize)
                    .checked_sub(1)
                    .and_then(|i| others.get(i))
                else {
                    return;
                };
                ui.set_agent_level(aid, kind, &place, Some(levels[level2.selected() as usize % 3]));
            });
            line.append(&pick);
            line.append(&level);
            line.append(&add);
            root.append(&line);
        }
        root.upcast()
    }

    /// Sets (or with `None` takes away) an agent's own grant for one place,
    /// sending all of its grants.
    fn set_agent_level(self: &Rc<Self>, agent: &str, kind: &str, place: &str, level: Option<&str>) {
        let Some(current) = self.agents.borrow().iter().find(|a| a["id"] == agent).cloned() else {
            return;
        };
        let grants = crate::agents::with_grant(&crate::agents::grants_of(&current), kind, Some(place), level);
        let body = serde_json::json!({ "grants": grants.iter().map(crate::agents::Grant::to_json).collect::<Vec<_>>() });
        let (ui, agent) = (self.clone(), agent.to_string());
        self.rest(
            move |api| api.change_agent(&agent, &body),
            move |_| ui.load_members(),
        );
    }
}

impl Ui {
    /// The Assign sheet of the toolbar: nobody, the user, or an agent.
    pub(super) fn assign_list(self: &Rc<Self>, popover: &gtk::Popover, task: String) -> gtk::Widget {
        let list = column(0);
        list.add_css_class("move-list");
        list.set_width_request(240);
        let Some(current) = self.account.borrow().task(&task).cloned() else {
            return list.upcast();
        };
        let me = self
            .members
            .borrow()
            .iter()
            .find(|m| m["kind"] == "user")
            .cloned();
        let mut choices: Vec<(Option<String>, String, Option<Value>)> =
            vec![(None, tr("Unassigned").to_string(), None)];
        if let Some(me) = me {
            choices.push((
                me["id"].as_str().map(str::to_string),
                tr("Me").to_string(),
                Some(me.clone()),
            ));
        }
        let agents = self.assignable_agents(&current);
        for agent in &agents {
            let id = format!("agent:{}", agent["id"].as_str().unwrap_or_default());
            let member = self.member(&id);
            choices.push((
                Some(id),
                agent["name"].as_str().unwrap_or_default().to_string(),
                member,
            ));
        }
        for (id, name, member) in choices {
            let content = row_box(8);
            match &member {
                Some(m) => content.append(&avatar(self, Some(m), &name, 18)),
                None => {
                    let none = gtk::Box::new(gtk::Orientation::Horizontal, 0);
                    none.add_css_class("move-none");
                    content.append(&none);
                }
            }
            content.append(&label(&name, &[]));
            let button = gtk::Button::new();
            button.set_child(Some(&content));
            button.add_css_class("move-item");
            button.set_widget_name(&format!("assign:{name}"));
            if id == current.assignee_id {
                button.add_css_class("pressed");
            }
            let (ui, tid, popover) = (self.clone(), task.clone(), popover.clone());
            button.connect_clicked(move |_| {
                ui.write(vec![crate::edit::change_task(
                    &tid,
                    serde_json::json!({ "assigneeId": id }),
                )]);
                popover.popdown();
            });
            list.append(&button);
        }
        if agents.is_empty() {
            let hint = label(tr("No agent can reach this task yet."), &["settings-hint"]);
            hint.set_wrap(true);
            list.append(&hint);
        }
        list.upcast()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn three_avatars_then_the_rest_as_a_count() {
        assert_eq!(avatars_shown(1), (1, 0));
        assert_eq!(avatars_shown(3), (3, 0));
        assert_eq!(avatars_shown(4), (3, 1));
        assert_eq!(avatars_shown(9), (3, 6));
    }
}
