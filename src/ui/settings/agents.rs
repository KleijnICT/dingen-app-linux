//! The Agents tab (api.md §4.1): the agents that work in the user's data,
//! each with a name, icon, colour and access (grants), a token shown once
//! when made or renewed, and Revoke.

use super::super::members::avatar;
use super::super::sheets::{chip_row, title_or, MenuItem};
use super::super::*;
use super::{error_text, group, hint};
use crate::agents::{self, Grant, LEVELS};
use serde_json::{json, Value};

const ICONS: [&str; 12] = [
    "bot",
    "code",
    "laptop",
    "server",
    "cpu",
    "zap",
    "star",
    "lightbulb",
    "briefcase",
    "book-open",
    "globe",
    "shield",
];
const COLORS: [&str; 10] = [
    "gray", "red", "orange", "yellow", "green", "mint", "blue", "indigo", "purple", "pink",
];

fn level_name(level: &str) -> &'static str {
    tr(match level {
        "edit" => "Edit",
        "manage" => "Manage",
        _ => "Read",
    })
}

/// The name of a scope: Everything, Inbox, or the area's or project's title.
fn scope_name(ui: &Ui, grant: &Grant) -> String {
    let account = ui.account.borrow();
    match (grant.scope.as_str(), grant.id.as_deref()) {
        ("all", _) => tr("Everything").to_string(),
        ("inbox", _) => tr("Inbox").to_string(),
        ("area", Some(id)) => account
            .area(id)
            .filter(|a| !a.deleted)
            .map(|a| title_or(&a.title, "New area"))
            .unwrap_or_else(|| tr("Deleted list").to_string()),
        (_, Some(id)) => account
            .project(id)
            .filter(|p| !p.deleted)
            .map(|p| title_or(&p.title, "New project"))
            .unwrap_or_else(|| tr("Deleted list").to_string()),
        _ => String::new(),
    }
}

pub(super) fn tab(ui: &Rc<Ui>) -> gtk::Widget {
    let root = column(16);
    root.set_widget_name("agents-tab");
    fill(ui, &root, None);
    root.upcast()
}

/// The list, with a fresh token (name, token) on top when there is one.
fn fill(ui: &Rc<Ui>, root: &gtk::Box, fresh: Option<(String, String)>) {
    clear(root);
    root.append(&hint(tr(
        "Agents are assistants and apps, such as Claude, that work in your lists through the MCP server or the API. Each agent has its own token and reaches only what you give it.",
    )));
    let server = ui
        .session
        .borrow()
        .as_ref()
        .map(|s| s.server.clone())
        .unwrap_or_default();
    root.append(&hint(
        &tr("Connect an agent with its token as a Bearer token on {url}, or with the Claude Code plugin.")
            .replace("{url}", &format!("{server}/mcp")),
    ));
    let new = gtk::Button::with_label(tr("New agent"));
    new.add_css_class("button-primary");
    new.set_halign(gtk::Align::Start);
    new.set_widget_name("agents:new");
    let (ui2, root2) = (ui.clone(), root.clone());
    new.connect_clicked(move |_| editor(&ui2, &root2, None));
    root.append(&new);

    if let Some((name, token)) = fresh {
        let reveal = column(8);
        reveal.add_css_class("calendar-card");
        reveal.append(&hint(
            &tr("Token for {name}. Copy it now; it will not be shown again.").replace("{name}", &name),
        ));
        let code = label(&token, &["two-step-key"]);
        code.set_selectable(true);
        code.set_wrap(true);
        code.set_widget_name("agents:token");
        reveal.append(&code);
        let actions = row_box(12);
        let copy = gtk::Button::with_label(tr("Copy token"));
        copy.add_css_class("button-primary");
        let text = token.clone();
        copy.connect_clicked(move |button| {
            button.clipboard().set_text(&text);
            button.set_label(tr("Copied"));
        });
        let done = gtk::Button::with_label(tr("Done"));
        done.add_css_class("link");
        done.set_widget_name("agents:token-done");
        let (ui2, root2) = (ui.clone(), root.clone());
        done.connect_clicked(move |_| fill(&ui2, &root2, None));
        actions.append(&copy);
        actions.append(&done);
        reveal.append(&actions);
        reveal.append(&hint(tr("For Claude Code without the plugin:")));
        let command = label(
            &format!("claude mcp add --transport http dingen {server}/mcp --header \"Authorization: Bearer {token}\""),
            &["two-step-key"],
        );
        command.set_selectable(true);
        command.set_wrap(true);
        command.set_wrap_mode(pango::WrapMode::Char);
        reveal.append(&command);
        root.append(&reveal);
    }

    let list = column(8);
    let agents = ui.agents.borrow().clone();
    if agents.is_empty() {
        list.append(&hint(tr("No agents yet.")));
    }
    for agent in agents {
        list.append(&agent_row(ui, root, &agent));
    }
    root.append(&list);
}

fn agent_row(ui: &Rc<Ui>, root: &gtk::Box, agent: &Value) -> gtk::Widget {
    let id = agent["id"].as_str().unwrap_or_default().to_string();
    let name = agent["name"].as_str().unwrap_or_default().to_string();
    let row = row_box(12);
    row.add_css_class("agent-item");
    row.set_widget_name(&format!("agent:{name}"));
    row.append(&avatar(ui, Some(agent), &name, 30));
    let text = column(2);
    text.set_hexpand(true);
    text.append(&label(&name, &["settings-group-title"]));
    let grants = agents::sorted(&agents::grants_of(agent));
    let summary = if grants.is_empty() {
        tr("No access yet").to_string()
    } else {
        grants
            .iter()
            .map(|g| format!("{} ({})", scope_name(ui, g), level_name(&g.level)))
            .collect::<Vec<_>>()
            .join(", ")
    };
    let scopes = label(&summary, &["settings-hint"]);
    scopes.set_wrap(true);
    text.append(&scopes);
    let mut used = match agent["lastUsedAt"].as_str() {
        Some(at) => tr("last used {date}").replace(
            "{date}",
            &glib::DateTime::from_iso8601(at, None)
                .and_then(|t| t.to_local())
                .and_then(|t| t.format("%-d %b %Y %H:%M"))
                .map(String::from)
                .unwrap_or_else(|_| at.to_string()),
        ),
        None => tr("not used yet").to_string(),
    };
    if let Some(prefix) = agent["tokenPrefix"].as_str() {
        used.push_str(&format!(" · {prefix}…"));
    }
    text.append(&label(&used, &["settings-hint"]));
    row.append(&text);

    let (ui2, root2, agent2) = (ui.clone(), root.clone(), agent.clone());
    let edit = MenuItem::action("Edit", "palette", move || {
        editor(&ui2, &root2, Some(agent2.clone()))
    });
    let (ui2, root2, id2, name2) = (ui.clone(), root.clone(), id.clone(), name.clone());
    let rotate = MenuItem::Action {
        label: "New token",
        icon: "refresh-cw",
        danger: false,
        shortcut: None,
        confirm: Some(
            tr("Make a new token for {name}? The current token stops working.").replace("{name}", &name),
        ),
        run: Rc::new(move || {
            let (ui3, root3, name3, id3) = (ui2.clone(), root2.clone(), name2.clone(), id2.clone());
            ui2.rest(
                move |api| api.new_agent_token(&id3),
                move |result| match result {
                    Ok(answer) => {
                        ui3.load_members();
                        let token = answer["token"].as_str().unwrap_or_default().to_string();
                        fill(&ui3, &root3, Some((name3.clone(), token)));
                    }
                    Err(e) => root3.append(&hint(&error_text(&e))),
                },
            );
        }),
    };
    let (ui2, root2, id2) = (ui.clone(), root.clone(), id.clone());
    let revoke = MenuItem::Action {
        label: "Revoke",
        icon: "trash",
        danger: true,
        shortcut: None,
        confirm: Some(
            tr("Revoke {name}? Its token stops working right away; what it did stays in the Logbook.")
                .replace("{name}", &name),
        ),
        run: Rc::new(move || {
            let (ui3, root3, id3) = (ui2.clone(), root2.clone(), id2.clone());
            ui2.rest(
                move |api| api.revoke_agent(&id3).map(|_| Value::Null),
                move |_| {
                    reload(&ui3, &root3, None);
                },
            );
        }),
    };
    row.append(&ui.more_menu(
        "Actions",
        &format!("agent-menu:{name}"),
        vec![edit, rotate, revoke],
    ));
    row.upcast()
}

/// Loads the agents again, then shows the list.
fn reload(ui: &Rc<Ui>, root: &gtk::Box, fresh: Option<(String, String)>) {
    let (ui2, root2) = (ui.clone(), root.clone());
    ui.rest(
        |api| api.agents(),
        move |result| {
            if let Ok(answer) = result {
                *ui2.agents.borrow_mut() = answer["agents"].as_array().cloned().unwrap_or_default();
            }
            ui2.load_members();
            fill(&ui2, &root2, fresh);
        },
    );
}

/// What the editor holds while it is open.
struct Draft {
    name: String,
    icon: String,
    color: String,
    grants: Vec<Grant>,
}

/// Create or edit an agent: name, look and access.
fn editor(ui: &Rc<Ui>, root: &gtk::Box, agent: Option<Value>) {
    let draft = Rc::new(RefCell::new(Draft {
        name: agent
            .as_ref()
            .and_then(|a| a["name"].as_str())
            .unwrap_or_default()
            .to_string(),
        icon: agent
            .as_ref()
            .and_then(|a| a["icon"].as_str())
            .unwrap_or("bot")
            .to_string(),
        color: agent
            .as_ref()
            .and_then(|a| a["color"].as_str())
            .unwrap_or("gray")
            .to_string(),
        grants: agent
            .as_ref()
            .map(|a| agents::sorted(&agents::grants_of(a)))
            .unwrap_or_default(),
    }));
    draw_editor(
        ui,
        root,
        agent.map(|a| a["id"].as_str().unwrap_or_default().to_string()),
        &draft,
    );
}

fn draw_editor(ui: &Rc<Ui>, root: &gtk::Box, id: Option<String>, draft: &Rc<RefCell<Draft>>) {
    clear(root);
    let redraw = {
        let (ui, root, id, draft) = (ui.clone(), root.clone(), id.clone(), draft.clone());
        Rc::new(move || draw_editor(&ui, &root, id.clone(), &draft))
    };
    root.append(&label(
        tr(if id.is_some() { "Edit agent" } else { "New agent" }),
        &["settings-group-title"],
    ));
    let name = gtk::Entry::new();
    a11y::placeholder(&name, Some(tr("e.g. Claude on the Mac")));
    name.add_css_class("field");
    name.set_widget_name("agent:name");
    a11y::name(&name, tr("Name"));
    name.set_text(&draft.borrow().name);
    let d = draft.clone();
    name.connect_changed(move |e| d.borrow_mut().name = e.text().to_string());
    let field = group(tr("Name"));
    field.append(&name);
    root.append(&field);

    let look = group(tr("Icon and colour"));
    let palette = ui.palette();
    let icons = chip_row();
    for icon_id in ICONS {
        let button = gtk::Button::new();
        let color = palette.area(Some(draft.borrow().color.as_str())).to_string();
        button.set_child(Some(&area_icon(Some(icon_id), &color, 18)));
        a11y::name(&button, a11y::icon_word(Some(icon_id)));
        button.add_css_class("picker-item");
        button.set_widget_name(&format!("agent-icon:{icon_id}"));
        if draft.borrow().icon == icon_id {
            button.add_css_class("pressed");
        }
        let (d, r) = (draft.clone(), redraw.clone());
        button.connect_clicked(move |_| {
            d.borrow_mut().icon = icon_id.to_string();
            r();
        });
        icons.append(&button);
    }
    look.append(&icons);
    let colors = chip_row();
    for c in COLORS {
        let swatch = gtk::Button::new();
        swatch.add_css_class("swatch");
        swatch.add_css_class(&format!("swatch-{c}"));
        swatch.set_widget_name(&format!("agent-color:{c}"));
        a11y::name(&swatch, a11y::color_word(c));
        if draft.borrow().color == c {
            swatch.add_css_class("pressed");
        }
        let (d, r) = (draft.clone(), redraw.clone());
        swatch.connect_clicked(move |_| {
            d.borrow_mut().color = c.to_string();
            r();
        });
        colors.append(&swatch);
    }
    look.append(&colors);
    root.append(&look);

    let access = group(tr("Access"));
    access.append(&hint(tr(
        "Choose what this agent can reach. Everything means all your lists, never more than you can.",
    )));
    let grants = draft.borrow().grants.clone();
    for grant in &grants {
        let line = row_box(8);
        line.set_widget_name(&format!("grant:{}", grant.key()));
        let name = label(&scope_name(ui, grant), &[]);
        name.set_hexpand(true);
        line.append(&name);
        let names: Vec<&str> = LEVELS.iter().map(|l| level_name(l)).collect();
        let level = gtk::DropDown::from_strings(&names);
        level.set_selected(LEVELS.iter().position(|l| *l == grant.level).unwrap_or(0) as u32);
        a11y::tip(
            &level,
            Some(&tr("Level for {scope}").replace("{scope}", &scope_name(ui, grant))),
        );
        level.set_widget_name(&format!("grant-level:{}", grant.key()));
        let (d, g) = (draft.clone(), grant.clone());
        level.connect_selected_notify(move |l| {
            let next = agents::with_grant(
                &d.borrow().grants,
                &g.scope,
                g.id.as_deref(),
                Some(LEVELS[l.selected() as usize % 3]),
            );
            d.borrow_mut().grants = next;
        });
        line.append(&level);
        let remove = gtk::Button::new();
        remove.set_child(Some(&icon("x", palette.get("muted"), 14)));
        remove.add_css_class("icon-button");
        a11y::tip(
            &remove,
            Some(&tr("Remove access to {scope}").replace("{scope}", &scope_name(ui, grant))),
        );
        let (d, g, r) = (draft.clone(), grant.clone(), redraw.clone());
        remove.connect_clicked(move |_| {
            let next = agents::with_grant(&d.borrow().grants, &g.scope, g.id.as_deref(), None);
            d.borrow_mut().grants = next;
            r();
        });
        line.append(&remove);
        access.append(&line);
    }
    // Giving access to a scope: Everything, the Inbox, a project or an area.
    let account = ui.account.borrow().clone();
    let containers = views::containers(&account);
    let mut scopes: Vec<(String, Option<String>, String)> = vec![
        ("all".into(), None, tr("Everything").to_string()),
        ("inbox".into(), None, tr("Inbox").to_string()),
    ];
    for p in &containers.loose_projects {
        if let Some(project) = account.project(p) {
            scopes.push((
                "project".into(),
                Some(p.clone()),
                title_or(&project.title, "New project"),
            ));
        }
    }
    for a in &containers.areas {
        let Some(area) = account.area(a) else { continue };
        scopes.push(("area".into(), Some(a.clone()), title_or(&area.title, "New area")));
        for p in containers.projects_by_area.get(a).into_iter().flatten() {
            if let Some(project) = account.project(p) {
                scopes.push((
                    "project".into(),
                    Some(p.clone()),
                    format!("   {}", title_or(&project.title, "New project")),
                ));
            }
        }
    }
    let taken: Vec<String> = grants.iter().map(Grant::key).collect();
    scopes.retain(|(s, id, _)| !taken.contains(&agents::scope_key(s, id.as_deref())));
    let mut names: Vec<String> = vec![tr("Give access to…").to_string()];
    names.extend(scopes.iter().map(|(_, _, n)| n.clone()));
    let refs: Vec<&str> = names.iter().map(String::as_str).collect();
    let add = gtk::DropDown::from_strings(&refs);
    add.set_widget_name("agent:add-scope");
    a11y::name(&add, tr("Give access to…"));
    add.set_halign(gtk::Align::Start);
    let (d, r) = (draft.clone(), redraw.clone());
    add.connect_selected_notify(move |dd| {
        let Some((scope, id, _)) = (dd.selected() as usize)
            .checked_sub(1)
            .and_then(|i| scopes.get(i))
        else {
            return;
        };
        let next = agents::with_grant(&d.borrow().grants, scope, id.as_deref(), Some("read"));
        d.borrow_mut().grants = next;
        let r = r.clone();
        glib::idle_add_local_once(move || r());
    });
    access.append(&add);
    for level in LEVELS {
        let help = match level {
            "read" => "can see tasks and lists.",
            "edit" => "can also add, change, complete and move tasks.",
            _ => "can also create, change and delete projects, headings and areas.",
        };
        access.append(&hint(&format!("{} {}", level_name(level), tr(help))));
    }
    root.append(&access);

    let error = label("", &["signin-error"]);
    error.set_wrap(true);
    error.set_visible(false);
    root.append(&error);
    let foot = row_box(12);
    let cancel = gtk::Button::with_label(tr("Cancel"));
    cancel.add_css_class("link");
    let (ui2, root2) = (ui.clone(), root.clone());
    cancel.connect_clicked(move |_| fill(&ui2, &root2, None));
    let save = gtk::Button::with_label(tr(if id.is_some() { "Save" } else { "Create agent" }));
    save.add_css_class("button-primary");
    save.set_widget_name("agent:save");
    let (ui2, root2, d, error2) = (ui.clone(), root.clone(), draft.clone(), error.clone());
    save.connect_clicked(move |_| {
        let draft = d.borrow();
        let name = draft.name.trim().to_string();
        if name.is_empty() {
            return;
        }
        let body = json!({
            "name": name,
            "icon": draft.icon,
            "color": draft.color,
            "grants": draft.grants.iter().map(Grant::to_json).collect::<Vec<_>>(),
        });
        let (ui3, root3, error3, id3, name3) = (
            ui2.clone(),
            root2.clone(),
            error2.clone(),
            id.clone(),
            name.clone(),
        );
        ui2.rest(
            move |api| match &id3 {
                Some(id) => api.change_agent(id, &body),
                None => api.create_agent(&body),
            },
            move |result| match result {
                Ok(answer) => {
                    let token = answer["token"].as_str().map(|t| (name3.clone(), t.to_string()));
                    reload(&ui3, &root3, token);
                }
                Err(e) => {
                    error3.set_text(&error_text(&e));
                    error3.set_visible(true);
                }
            },
        );
    });
    foot.append(&cancel);
    foot.append(&save);
    root.append(&foot);
}
