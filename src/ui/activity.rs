//! The Logbook as activity (api.md §4.3): what the user and their agents
//! did, newest first and per day, filtered by kind, who and period, in
//! pages. "Completed" shows the list of completed items instead.

use super::members::avatar;
use super::sheets::{chip, chip_row};
use super::*;
use crate::activity::{self, Names, KIND_FILTERS, PERIODS};
use serde_json::Value;

const PAGE: u32 = 50;
/// Pages asked for in a row when a narrow filter keeps coming back empty.
const MAX_EMPTY_PAGES: u32 = 5;

/// What is loaded for the current filter.
#[derive(Default)]
pub(super) struct ActivityState {
    /// The filter these lines are for.
    pub key: String,
    pub items: Vec<Value>,
    pub next_before: Option<u64>,
    pub loading: bool,
    pub error: bool,
    pub loaded: bool,
}

/// Names and dates for the words of a line.
struct Lookup<'a> {
    account: &'a Account,
    ui: &'a Ui,
    today: String,
}

impl Names for Lookup<'_> {
    fn project(&self, id: &str) -> Option<String> {
        self.account.project(id).map(|p| p.title.clone())
    }
    fn area(&self, id: &str) -> Option<String> {
        self.account.area(id).map(|a| a.title.clone())
    }
    fn heading(&self, id: &str) -> Option<String> {
        self.account
            .headings
            .iter()
            .find(|h| h.id == id)
            .map(|h| h.title.clone())
    }
    fn tag(&self, id: &str) -> Option<String> {
        self.account.tag(id).map(|t| t.title.clone())
    }
    fn member(&self, id: &str) -> Option<String> {
        self.ui
            .member(id)
            .and_then(|m| m["name"].as_str().map(str::to_string))
    }
    fn when(&self, value: &Value) -> String {
        match value["kind"].as_str() {
            Some("date") => date_words(value["date"].as_str().unwrap_or_default(), &self.today),
            Some("anytime") => tr("Anytime").to_string(),
            Some("someday") => tr("Someday").to_string(),
            _ => tr("Inbox").to_string(),
        }
    }
    fn date(&self, date: &str) -> String {
        date_words(date, &self.today)
    }
    fn duration(&self, minutes: i64) -> String {
        misc::format_duration(minutes, hour_unit())
    }
}

/// Local midnight `days` before today, as an instant.
fn since(days: i64) -> Option<String> {
    let day = dingen_core::dates::add_days(&today(), -days)?;
    let (y, m, d) = dingen_core::dates::split(&day)?;
    glib::DateTime::from_local(y as i32, m as i32, d as i32, 0, 0, 0.0)
        .ok()?
        .to_utc()
        .ok()?
        .format_iso8601()
        .ok()
        .map(String::from)
}

impl Ui {
    fn activity_key(&self) -> String {
        format!(
            "{}|{}|{}",
            self.activity_kind.borrow(),
            self.activity_who.borrow(),
            self.activity_period.borrow()
        )
    }

    /// Asks for a page: the first (`before` none) or the next.
    fn fetch_activity(self: &Rc<Self>, more: bool, empty_pages: u32) {
        let key = self.activity_key();
        let before = if more {
            self.activity.borrow().next_before
        } else {
            None
        };
        {
            let mut state = self.activity.borrow_mut();
            if state.key != key {
                *state = ActivityState {
                    key: key.clone(),
                    ..Default::default()
                };
            }
            state.loading = true;
            state.error = false;
        }
        let query = dingen_core::rest::ActivityQuery {
            kinds: activity::kinds_for(&self.activity_kind.borrow()),
            actor: Some(self.activity_who.borrow().clone()).filter(|w| !w.is_empty()),
            since: activity::period_days(&self.activity_period.borrow()).and_then(since),
            until: None,
            before,
            limit: Some(PAGE),
        };
        let ui = self.clone();
        self.rest(
            move |api| api.activity(&query),
            move |result| {
                {
                    let mut state = ui.activity.borrow_mut();
                    if state.key != key {
                        return;
                    }
                    state.loading = false;
                    state.loaded = true;
                    match result {
                        Ok(page) => {
                            let items = page["items"].as_array().cloned().unwrap_or_default();
                            let next = page["nextBefore"].as_u64();
                            if more {
                                state.items.extend(items.clone());
                                state.next_before = next;
                            } else if next.is_none() {
                                state.items = items.clone();
                                state.next_before = None;
                            } else {
                                // A fresh first page on top of what is loaded: everything
                                // older than its cursor is still right and stays.
                                let boundary = next.unwrap_or(0);
                                let older: Vec<Value> = state
                                    .items
                                    .iter()
                                    .filter(|i| i["seq"].as_u64().is_some_and(|s| s < boundary))
                                    .cloned()
                                    .collect();
                                let keep_next = if older.is_empty() { next } else { state.next_before };
                                state.items = items.clone();
                                state.items.extend(older);
                                state.next_before = keep_next;
                            }
                            // A narrow filter can give empty pages: ask on a few times.
                            let thin = (items.len() as u32) < PAGE
                                && next.is_some()
                                && empty_pages < MAX_EMPTY_PAGES;
                            if thin && state.items.len() < PAGE as usize {
                                drop(state);
                                ui.fetch_activity(true, empty_pages + 1);
                                return;
                            }
                        }
                        Err(_) => state.error = true,
                    }
                }
                if *ui.page.borrow() == Page::Logbook {
                    ui.render();
                }
            },
        );
    }

    /// Asks for the newest lines again (after a sync), when the Logbook shows.
    pub(super) fn refresh_activity(self: &Rc<Self>) {
        let shows = *self.page.borrow() == Page::Logbook && *self.activity_kind.borrow() != "completed";
        if shows && !self.activity.borrow().loading {
            self.fetch_activity(false, 0);
        }
    }

    /// The Logbook page: filters, then the activity or the completed list.
    pub(super) fn render_activity(
        self: &Rc<Self>,
        account: &Account,
        containers: &Containers,
        today: &str,
        lists: &views::TaskLists,
        projects: &views::ProjectLists,
    ) {
        self.page_title(&Page::Logbook, tr("Logbook"));
        // Without a server there is no activity to ask for: only what was done.
        if self.is_local() {
            return self.render_logbook(account, containers, today, lists, projects);
        }
        let kind = self.activity_kind.borrow().clone();
        let chips = chip_row();
        chips.add_css_class("activity-filters");
        for (id, name) in KIND_FILTERS {
            let button = chip(tr(name), kind == id, true);
            button.set_widget_name(&format!("activity:{id}"));
            let ui = self.clone();
            button.connect_clicked(move |_| {
                *ui.activity_kind.borrow_mut() = id.to_string();
                ui.render();
            });
            chips.append(&button);
        }
        self.content.append(&chips);
        if kind == "completed" {
            return self.render_logbook(account, containers, today, lists, projects);
        }

        // Who and when.
        let line = row_box(8);
        line.add_css_class("activity-selects");
        let me = self
            .members
            .borrow()
            .iter()
            .find(|m| m["kind"] == "user")
            .and_then(|m| m["id"].as_str().map(str::to_string));
        let mut people: Vec<(String, String)> = vec![(String::new(), tr("Everyone").to_string())];
        if let Some(me) = &me {
            people.push((me.clone(), tr("You").to_string()));
        }
        for m in self.members.borrow().iter().filter(|m| m["kind"] != "user") {
            people.push((
                m["id"].as_str().unwrap_or_default().to_string(),
                m["name"].as_str().unwrap_or_default().to_string(),
            ));
        }
        let names: Vec<&str> = people.iter().map(|(_, n)| n.as_str()).collect();
        let who = gtk::DropDown::from_strings(&names);
        who.set_widget_name("activity:who");
        a11y::tip(&who, Some(tr("Who")));
        let current = self.activity_who.borrow().clone();
        who.set_selected(people.iter().position(|(id, _)| *id == current).unwrap_or(0) as u32);
        let ui = self.clone();
        who.connect_selected_notify(move |d| {
            if let Some((id, _)) = people.get(d.selected() as usize) {
                *ui.activity_who.borrow_mut() = id.clone();
                let ui = ui.clone();
                glib::idle_add_local_once(move || ui.render());
            }
        });
        line.append(&who);
        let period_names: Vec<&str> = PERIODS.iter().map(|(_, n)| tr(n)).collect();
        let period = gtk::DropDown::from_strings(&period_names);
        period.set_widget_name("activity:period");
        a11y::tip(&period, Some(tr("Period")));
        let current = self.activity_period.borrow().clone();
        period.set_selected(PERIODS.iter().position(|(id, _)| *id == current).unwrap_or(0) as u32);
        let ui = self.clone();
        period.connect_selected_notify(move |d| {
            if let Some((id, _)) = PERIODS.get(d.selected() as usize) {
                *ui.activity_period.borrow_mut() = id.to_string();
                let ui = ui.clone();
                glib::idle_add_local_once(move || ui.render());
            }
        });
        line.append(&period);
        self.content.append(&line);

        // The lines of this filter, asked for once.
        let key = self.activity_key();
        let (stale, loading) = {
            let state = self.activity.borrow();
            (state.key != key || !state.loaded, state.loading)
        };
        if stale && !loading {
            self.fetch_activity(false, 0);
        }
        let state = self.activity.borrow();
        if state.error && state.items.is_empty() {
            drop(state);
            let box_ = column(8);
            box_.add_css_class("empty-state");
            box_.append(&label(tr("Could not load the activity."), &["empty-title"]));
            let retry = gtk::Button::with_label(tr("Try again"));
            retry.add_css_class("button-secondary");
            retry.set_halign(gtk::Align::Start);
            retry.set_widget_name("activity:retry");
            let ui = self.clone();
            retry.connect_clicked(move |_| ui.fetch_activity(false, 0));
            box_.append(&retry);
            self.content.append(&box_);
            return;
        }
        if state.items.is_empty() {
            if state.loaded && !state.loading {
                let filtered = kind != "all"
                    || !self.activity_who.borrow().is_empty()
                    || *self.activity_period.borrow() != "all";
                if filtered {
                    self.empty_state("No matching activity", "Loosen a filter to see more.");
                } else {
                    self.empty_state(
                        "Nothing has happened yet",
                        "What you and your agents do shows up here.",
                    );
                }
            } else {
                self.content.append(&label(tr("Loading…"), &["settings-hint"]));
            }
            return;
        }
        let lookup = Lookup {
            account,
            ui: self,
            today: today.to_string(),
        };
        let me = me.unwrap_or_default();
        let mut last_day = String::new();
        for item in &state.items {
            let at = item["at"].as_str().unwrap_or_default();
            let day = day_of_instant(at);
            if day != last_day {
                self.content
                    .append(&self.heading(&date_words(&day, today), true, None));
                last_day = day;
            }
            self.content.append(&self.activity_line(item, &me, &lookup));
        }
        if state.next_before.is_some() {
            let more = gtk::Button::with_label(tr(if state.loading { "Loading…" } else { "Load more" }));
            more.add_css_class("button-quiet");
            more.set_widget_name("activity:more");
            more.set_halign(gtk::Align::Center);
            let ui = self.clone();
            more.connect_clicked(move |_| ui.fetch_activity(true, 0));
            self.content.append(&more);
        } else {
            self.content
                .append(&label(tr("That is everything."), &["activity-end"]));
        }
    }

    fn activity_line(self: &Rc<Self>, item: &Value, me: &str, lookup: &Lookup) -> gtk::Widget {
        let actor = item["actor"].as_str().unwrap_or_default();
        let member = self.member(actor);
        let name = activity::actor_name(
            actor,
            me,
            member
                .as_ref()
                .and_then(|m| m["name"].as_str().map(str::to_string)),
        );
        let row = row_box(10);
        row.add_css_class("activity-line");
        row.append(&avatar(self, member.as_ref(), &name, 22));
        let text = column(2);
        text.set_hexpand(true);
        // As on the web: the title, then what happened and where.
        let title = item["title"]
            .as_str()
            .filter(|t| !t.is_empty())
            .map(str::to_string)
            .unwrap_or_else(|| tr("Untitled").to_string());
        let link = gtk::Button::with_label(&title);
        link.add_css_class("group-link");
        link.set_halign(gtk::Align::Start);
        let (ui, kind, id) = (
            self.clone(),
            item["entityType"].as_str().unwrap_or_default().to_string(),
            item["entityId"].as_str().unwrap_or_default().to_string(),
        );
        link.connect_clicked(move |_| ui.open_entity(&kind, &id));
        text.append(&link);
        let meta = row_box(4);
        let words = label(&activity::describe_line(item, &name, lookup), &["task-sub"]);
        words.set_wrap(true);
        meta.append(&words);
        let container = &item["container"];
        if let (Some(kind), Some(id)) = (container["type"].as_str(), container["id"].as_str()) {
            meta.append(&label("·", &["task-sub"]));
            let title = container["title"]
                .as_str()
                .filter(|t| !t.is_empty())
                .unwrap_or(tr("Untitled"));
            let go = gtk::Button::with_label(title);
            go.add_css_class("activity-container");
            let (ui, kind, id) = (self.clone(), kind.to_string(), id.to_string());
            go.connect_clicked(move |_| ui.open_entity(&kind, &id));
            meta.append(&go);
        }
        text.append(&meta);
        row.append(&text);
        let time = glib::DateTime::from_iso8601(item["at"].as_str().unwrap_or_default(), None)
            .and_then(|t| t.to_local())
            .and_then(|t| t.format("%H:%M"))
            .map(String::from)
            .unwrap_or_default();
        let clock = label(&time, &["meta"]);
        clock.set_valign(gtk::Align::Start);
        row.append(&clock);
        row.upcast()
    }

    /// Opens what a line is about: a task in its place, a project, an area,
    /// a heading's project.
    fn open_entity(self: &Rc<Self>, kind: &str, id: &str) {
        let account = self.account.borrow().clone();
        match kind {
            "task" if account.task(id).is_some_and(|t| !t.deleted) => self.show_task(id),
            "project" if account.project(id).is_some_and(|p| !p.deleted) => {
                self.go(Page::Project(id.to_string()))
            }
            "area" if account.area(id).is_some_and(|a| !a.deleted) => self.go(Page::Area(id.to_string())),
            "heading" => {
                if let Some(h) = account.headings.iter().find(|h| h.id == id) {
                    self.go(Page::Project(h.project_id.clone()));
                }
            }
            _ => {}
        }
    }
}
