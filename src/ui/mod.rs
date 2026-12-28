//! The window: signing in, the sidebar, the lists and the task panel.
//!
//! The layout follows the web app (DESIGN.md): a sidebar of 220, a content
//! column of at most 640 and a task panel of 420, each under a head of 48.
//! Every change goes to the worker as operations (`edit.rs`); the window is
//! redrawn from the account the worker sends back.

use crate::edit::Place;
use crate::i18n::{hour_unit, tr};
use crate::icons::{app_mark, area_icon, icon};
use crate::prefs;
use crate::session::Session;
use crate::theme::{Palette, Theme};
use crate::undo::{Undoable, Undone};
use crate::worker::{self, Command, Event, LinkChoice, Status};
use adw::prelude::*;
use dingen_core::model::{Account, Project, Task, When};
use dingen_core::views::{self, Containers};
use dingen_core::{dates, misc};
use gtk::{gio, glib, pango};
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::sync::mpsc::Sender;

mod a11y;
mod activity;
pub(crate) mod calendar;
pub(crate) mod capture;
#[cfg(debug_assertions)]
mod dev;
mod find;
#[cfg(test)]
mod gtk_checks;
mod keys;
mod listpages;
mod members;
mod notify;
mod pages;
mod panel;
mod restart;
mod review;
mod rows;
mod scroll;
mod selection_bar;
mod settings;
mod sheets;
mod sidebar;
mod signin;
mod undo;
mod widgets;
mod wrap;

use signin::{build_signin, SignIn};
use widgets::*;

#[derive(Debug, Clone, PartialEq)]
enum Page {
    Inbox,
    Today,
    Upcoming,
    Anytime,
    Someday,
    Logbook,
    Project(String),
    Area(String),
    Review,
}

const LISTS: [(Page, &str, &str); 6] = [
    (Page::Inbox, "Inbox", "inbox"),
    (Page::Today, "Today", "today"),
    (Page::Upcoming, "Upcoming", "upcoming"),
    (Page::Anytime, "Anytime", "anytime"),
    (Page::Someday, "Someday", "someday"),
    (Page::Logbook, "Logbook", "logbook"),
];

struct Ui {
    commands: Sender<Command>,
    theme: Rc<Theme>,
    account: RefCell<Account>,
    session: RefCell<Option<Session>>,
    page: RefCell<Page>,
    open_task: RefCell<Option<String>>,
    status: RefCell<Status>,
    /// When the last sync that reached the server finished (an instant), for
    /// `dingen today --json`.
    last_synced: RefCell<Option<String>>,
    /// The day the lists were last drawn for, to notice midnight.
    drawn_on: RefCell<String>,

    stack: gtk::Stack,
    sidebar_list: gtk::Box,
    status_dot: gtk::Box,
    /// Sync now: hidden for a local profile, which has no server.
    sync_button: gtk::Button,
    status_label: gtk::Label,
    status_row: gtk::Box,
    notice_row: gtk::Box,
    notice_text: gtk::Label,
    sidebar_box: gtk::Box,
    sidebar_brand: gtk::Box,
    sidebar_search: gtk::Button,
    sidebar_fold: gtk::Button,
    sidebar_grip: gtk::Box,
    foot_row: gtk::Box,
    new_list_slot: gtk::Box,
    panel_box: gtk::Box,
    /// The sidebar folded to a rail, its width and the panel's (per device).
    rail: Cell<bool>,
    sidebar_width: Cell<i32>,
    panel_width: Cell<i32>,
    /// Areas whose projects are folded away in the sidebar (per device).
    collapsed_areas: RefCell<HashSet<String>>,
    crumb: gtk::Box,
    content: gtk::Box,
    content_scroll: gtk::ScrolledWindow,
    panel: gtk::Revealer,
    panel_crumb: gtk::Box,
    panel_actions: gtk::Box,
    panel_body: gtk::Box,

    signin: Rc<SignIn>,
    window: adw::ApplicationWindow,
    /// The buttons of the page in the content head: new, when, move, tags.
    toolbar: gtk::Box,
    /// The notice with Undo after an action on a selection.
    undo_notice: Rc<undo::UndoNotice>,

    /// The selected tasks, in the order they were chosen, and where a range starts.
    selection: RefCell<Vec<String>>,
    anchor: RefCell<Option<String>>,
    /// The task rows on screen, top to bottom.
    rows: RefCell<Vec<String>>,
    /// Just completed tasks that stay in their place for a moment.
    lingering: RefCell<crate::linger::Linger>,
    /// Tasks reopened in the Logbook, with the status and completion time
    /// they stand there with while they linger.
    reopened: RefCell<crate::linger::Linger<(String, Option<String>)>>,
    /// The open task was just made here: Enter in its title makes the next one.
    capture: RefCell<Option<Place>>,
    /// Something just made that the worker has not sent back yet.
    pending: RefCell<Option<String>>,
    /// The widget (by name) to give the focus after the next drawing.
    focus_next: RefCell<Option<String>>,
    /// Fields added to the open task's panel that have no value yet.
    added: RefCell<Vec<&'static str>>,
    /// The repeat rule being edited in the panel, for that task.
    repeat_draft: RefCell<Option<(String, serde_json::Value)>>,
    /// Entities made here that the worker has not sent back yet.
    made: RefCell<Vec<(&'static str, dingen_core::model::Obj)>>,
    /// `Write`s sent to the worker.
    writes_sent: Cell<u64>,
    /// Fields changed here, by the number of their `Write`, until an account
    /// from the worker has that write: shown at once, and again over an
    /// account the worker sent before it got to them (a sync that waited).
    unconfirmed: RefCell<Vec<(u64, String, String, dingen_core::model::Obj)>>,
    /// The rows and headings of the list that take a drop, for a drop
    /// between or below them.
    drop_spots: RefCell<Vec<(glib::WeakRef<gtk::Widget>, rows::Spot)>>,
    /// Where a drop would land now, and how that is shown.
    drop_mark: RefCell<Option<(gtk::Widget, &'static str)>>,
    /// Reminders are sent up to this moment (`YYYY-MM-DD HH:MM`, local).
    reminded_until: RefCell<String>,
    /// The list's scroll position held after drawing; scrolling along a drag.
    scroll: scroll::Scroll,
    /// A newer Dingen on disk (restart.rs), and the banner that says so.
    update: RefCell<restart::Update>,
    update_banner: adw::Banner,
    /// Open sheets; while there are any, drawing waits (`dirty`).
    sheets_open: Cell<u32>,
    dirty: Cell<bool>,
    /// The signed-in account as `GET /api/auth/me` answers it.
    me: RefCell<Option<serde_json::Value>>,
    /// Calls to the server waiting for their answer, by id.
    rest_waiting: RefCell<HashMap<u64, RestAnswer>>,
    rest_next: Cell<u64>,
    /// A task to open once the replica has it (from a link at start-up).
    link_task: RefCell<Option<String>>,
    /// Review: the item picked in its list, the list beside the sidebar, and
    /// whether the user unfolded the sidebar there.
    review_pick: RefCell<Option<String>>,
    review_slot: gtk::Box,
    review_list: gtk::Box,
    review_count: gtk::Label,
    review_open: Cell<bool>,
    /// The last appointments from the calendars, and when to ask again.
    calendar: RefCell<calendar::CalendarData>,
    calendar_due: Cell<Option<std::time::Instant>>,
    /// When each task's `when` was set, and the tasks new in Today now.
    when_set: RefCell<HashMap<String, u64>>,
    fresh: RefCell<HashSet<String>>,
    /// The members (`GET /api/members`), the agents with their grants, and
    /// who reaches each area or project (`area:<id>`, `project:<id>`).
    members: RefCell<Vec<serde_json::Value>>,
    agents: RefCell<Vec<serde_json::Value>>,
    access: RefCell<HashMap<String, Vec<(String, String)>>>,
    /// The Logbook's filters (kind, who, period) and what is loaded for them.
    activity_kind: RefCell<String>,
    activity_who: RefCell<String>,
    activity_period: RefCell<String>,
    activity: RefCell<activity::ActivityState>,
    /// The tag filter of the page on screen.
    tag_filter: RefCell<Option<String>>,
    /// What the page's filter button offers.
    page_filters: RefCell<listpages::PageFilters>,
    /// Focus mode on Today (per device).
    focus: Cell<bool>,
    /// The toolbar asks before deleting several tasks.
    asking_delete: Cell<bool>,
    /// A task was converted: its project (the one not in this set) opens.
    convert_from: RefCell<Option<HashSet<String>>>,
    /// A task was duplicated: its copy (the task not in this set) opens.
    duplicate_from: RefCell<Option<HashSet<String>>>,
    #[cfg(debug_assertions)]
    developed: Cell<bool>,
}

impl Ui {
    fn palette(&self) -> Palette {
        self.theme.palette()
    }

    fn send(&self, command: Command) {
        let _ = self.commands.send(command);
    }

    // --- Events from the worker ---

    fn handle(self: &Rc<Self>, event: Event) {
        match event {
            Event::NeedSignIn {
                server,
                email,
                message,
            } => {
                // Signed out: there is nothing left to undo.
                self.dismiss_undo();
                self.signin.show(&server, &email, message);
                self.stack.set_visible_child_name("signin");
            }
            Event::KeyringSilent => self.stack.set_visible_child_name("keyring"),
            Event::Linking => {
                self.signin.set_linking(false);
                self.stack.set_visible_child_name("main");
                self.notice_text.set_text(tr("Linking…"));
                self.notice_row.set_visible(true);
            }
            Event::LinkHasData { account } => self.ask_link(&account),
            Event::LinkFailed { message } => {
                self.signin.set_linking(false);
                self.stack.set_visible_child_name("main");
                self.notice_text.set_text(&message);
                self.notice_row.set_visible(true);
            }
            Event::NeedCode { message } => {
                self.signin.show_code(message);
                self.stack.set_visible_child_name("signin");
            }
            Event::WhenSet(set) => *self.when_set.borrow_mut() = set,
            Event::Undo(notice, writes) => self.show_undo(notice, writes),
            Event::Rest { id, result } => {
                let answer = self.rest_waiting.borrow_mut().remove(&id);
                if let Some(answer) = answer {
                    answer(result);
                }
            }
            Event::ServerStatus { server, status, demo } => self.signin.show_status(&server, status, demo),
            Event::Forgot { message } => self.signin.show_forgot(message),
            Event::InvitationRequest { message } => self.signin.show_request(message),
            Event::SignedIn { session, notice } => {
                self.signin.password.set_text("");
                self.signin.set_linking(false);
                let local = session.local;
                // A new local profile (or copy) has not shown its notice yet.
                let fresh = local && !no_backup_told(&session.user_id);
                let user_id = session.user_id.clone();
                *self.session.borrow_mut() = Some(session);
                // A local profile has no server to ask (spec/standalone.md §3).
                if !local {
                    self.start_calendar();
                    self.load_me();
                    self.load_members();
                }
                *self.activity.borrow_mut() = Default::default();
                *self.account.borrow_mut() = Account::default();
                // A new local profile opens on its empty Inbox (§2.1).
                *self.page.borrow_mut() = if fresh { Page::Inbox } else { Page::Today };
                *self.open_task.borrow_mut() = None;
                self.stack.set_visible_child_name("main");
                if fresh {
                    self.tell_no_backup(&user_id);
                }
                self.render();
                // A notice from signing in stays until it is dismissed.
                self.notice_text.set_text(notice.as_deref().unwrap_or_default());
                self.notice_row.set_visible(notice.is_some());
            }
            Event::Account(account, written) => {
                // Something made here is there once the worker has it.
                let pending = self.pending.borrow().clone();
                if pending.as_deref().is_some_and(|id| {
                    account.task(id).is_some() || account.project(id).is_some() || account.area(id).is_some()
                }) {
                    *self.pending.borrow_mut() = None;
                }
                *self.account.borrow_mut() = *account;
                // What was made here and is not in it yet stays shown.
                self.made.borrow_mut().retain(|(entity_type, entity)| {
                    let id = entity.get("id").and_then(|v| v.as_str()).unwrap_or_default();
                    let mut account = self.account.borrow_mut();
                    let there = account.task(id).is_some()
                        || account.project(id).is_some()
                        || account.area(id).is_some()
                        || account.headings.iter().any(|h| h.id == id)
                        || account.tags.iter().any(|t| t.id == id)
                        || account.checklist.iter().any(|c| c.id == id);
                    if !there {
                        account.add(entity_type, entity);
                    }
                    !there
                });
                // Changes made here that this account does not have yet.
                self.unconfirmed
                    .borrow_mut()
                    .retain(|(seq, _, _, _)| *seq > written);
                for (_, entity_type, id, fields) in self.unconfirmed.borrow().iter() {
                    self.account.borrow_mut().change(entity_type, id, fields);
                }
                #[cfg(debug_assertions)]
                if !self.developed.replace(true) {
                    self.open_for_development();
                }
                let linked = self.link_task.borrow().clone();
                if let Some(id) = linked.filter(|id| self.account.borrow().task(id).is_some()) {
                    *self.link_task.borrow_mut() = None;
                    return self.show_task(&id);
                }
                let duplicated = self.duplicate_from.borrow_mut().take();
                if let Some(before) = duplicated {
                    let copy = self
                        .account
                        .borrow()
                        .tasks
                        .iter()
                        .find(|t| !before.contains(&t.id) && !t.is_template())
                        .map(|t| t.id.clone());
                    if let Some(id) = copy {
                        return self.open(&id);
                    }
                }
                let converted = self.convert_from.borrow_mut().take();
                if let Some(before) = converted {
                    let new = self
                        .account
                        .borrow()
                        .projects
                        .iter()
                        .find(|p| !before.contains(&p.id))
                        .map(|p| p.id.clone());
                    if let Some(id) = new {
                        return self.go(Page::Project(id));
                    }
                }
                self.render();
                self.check_reminders();
                self.fetch_calendar(false);
                self.refresh_activity();
            }
            Event::Status(status) => {
                if matches!(status, Status::Synced) {
                    *self.last_synced.borrow_mut() =
                        Some(dingen_core::dates::instant_from_ms(dingen_core::hlc::wall_now()));
                }
                *self.status.borrow_mut() = status;
                self.render_status();
            }
        }
    }

    /// A development aid, only in debug builds: DINGEN_PAGE names a list or
    /// the title of a project or area to open, DINGEN_TASK the title of a task.
    /// It makes a screen reachable for a screenshot without a pointer.
    #[cfg(debug_assertions)]
    fn open_for_development(&self) {
        let account = self.account.borrow();
        if let Ok(name) = std::env::var("DINGEN_PAGE") {
            let list = LISTS
                .iter()
                .find(|(_, title, _)| title.eq_ignore_ascii_case(&name))
                .map(|(page, _, _)| page.clone());
            let project = account
                .projects
                .iter()
                .find(|p| p.title == name)
                .map(|p| Page::Project(p.id.clone()));
            let area = account
                .areas
                .iter()
                .find(|a| a.title == name)
                .map(|a| Page::Area(a.id.clone()));
            if let Some(page) = list.or(project).or(area) {
                *self.page.borrow_mut() = page;
            }
        }
        if let Ok(title) = std::env::var("DINGEN_TASK") {
            *self.open_task.borrow_mut() = account
                .tasks
                .iter()
                .find(|t| t.title == title && !t.is_template() && !t.deleted)
                .map(|t| t.id.clone());
        }
    }

    fn render_status(&self) {
        let status = self.status.borrow();
        let (class, text) = match &*status {
            Status::Syncing => ("syncing", tr("Syncing…").to_string()),
            Status::Synced => ("synced", tr("Synced").to_string()),
            Status::Offline => ("offline", tr("Offline").to_string()),
            Status::Local => ("local", tr("No server").to_string()),
            Status::Outdated(_) => ("outdated", tr("Update needed").to_string()),
        };
        for old in ["syncing", "synced", "offline", "outdated", "local"] {
            self.status_dot.remove_css_class(old);
        }
        self.status_dot.add_css_class(class);
        self.sync_button.set_visible(!matches!(*status, Status::Local));
        self.status_label.set_text(&text);
        let tooltip = match &*status {
            Status::Outdated(message) => Some(message.as_str()),
            _ => None,
        };
        let tooltip = match tooltip {
            Some(message) => format!("{text} · {} — {message}", version_label()),
            None => format!("{text} · {}", version_label()),
        };
        self.status_row.set_tooltip_text(Some(&tooltip));
    }

    // --- Drawing ---

    fn go(self: &Rc<Self>, page: Page) {
        // Leaving the review brings back the user's own fold of the sidebar.
        if page != Page::Review {
            self.review_open.set(false);
            *self.review_pick.borrow_mut() = None;
        }
        *self.page.borrow_mut() = page;
        self.close_panel();
        self.selection.borrow_mut().clear();
        *self.tag_filter.borrow_mut() = None;
        self.render();
        self.scroll_to_top();
    }

    fn render(self: &Rc<Self>) {
        // An open sheet would close; drawing waits until it does.
        if self.sheets_open.get() > 0 {
            self.dirty.set(true);
            return;
        }
        self.dirty.set(false);
        let focus = self.saved_focus();
        let today = today();
        *self.drawn_on.borrow_mut() = today.clone();
        let mut account = self.account.borrow().clone();
        // Just completed tasks, and tasks just reopened in the Logbook, keep
        // their place for a moment.
        let logbook = *self.page.borrow() == Page::Logbook;
        let reopened = self.reopened.borrow();
        crate::linger::hold_in_place(
            &mut account,
            &self.lingering.borrow(),
            logbook.then_some(&*reopened),
        );
        drop(reopened);
        // A page whose project or area is gone falls back to Today.
        let gone = match &*self.page.borrow() {
            Page::Project(id) => account.project(id).is_none_or(|p| p.deleted),
            Page::Area(id) => account.area(id).is_none_or(|a| a.deleted),
            _ => false,
        };
        if gone && self.pending.borrow().is_none() {
            *self.page.borrow_mut() = Page::Today;
        }
        // Selected tasks that are gone are no longer selected.
        self.selection
            .borrow_mut()
            .retain(|id| account.task(id).is_some_and(|t| !t.deleted));
        let containers = views::containers(&account);
        *self.page_filters.borrow_mut() = Default::default();
        self.render_sidebar(&account, &containers, &today);
        // Drawn again, the list stays where it was scrolled to.
        let scrolled = self.scroll_position();
        self.render_content(&account, &containers, &today);
        self.keep_scroll(scrolled);
        self.render_panel(&account, &today);
        self.render_toolbar(&account);
        self.restore_focus(focus);
    }

    /// The text field with the focus, by its name, with what is typed in it.
    fn saved_focus(&self) -> Option<(String, String, i32)> {
        let mut widget = gtk::prelude::GtkWindowExt::focus(&self.window)?;
        loop {
            let name = widget.widget_name();
            if name.starts_with("edit:") {
                return Some(match widget.downcast_ref::<gtk::TextView>() {
                    Some(view) => {
                        let buffer = view.buffer();
                        let (start, end) = buffer.bounds();
                        let cursor = buffer.iter_at_mark(&buffer.get_insert()).offset();
                        (
                            name.to_string(),
                            buffer.text(&start, &end, false).to_string(),
                            cursor,
                        )
                    }
                    None => {
                        let editable = widget.dynamic_cast_ref::<gtk::Editable>()?;
                        (name.to_string(), editable.text().to_string(), editable.position())
                    }
                });
            }
            widget = widget.parent()?;
        }
    }

    /// Gives the focus back after drawing, with the text as it was typed; or
    /// to the widget asked for.
    fn restore_focus(&self, saved: Option<(String, String, i32)>) {
        let asked = self.focus_next.borrow_mut().take();
        let name = asked.clone().or_else(|| saved.as_ref().map(|s| s.0.clone()));
        let Some(name) = name else { return };
        let Some(widget) = find_named(self.window.upcast_ref(), &name) else {
            if asked.is_some() {
                // Not drawn yet: try again after the next drawing.
                *self.focus_next.borrow_mut() = asked;
            }
            return;
        };
        widget.grab_focus();
        let Some((_, text, cursor)) = saved.filter(|s| s.0 == name && asked.is_none()) else {
            return;
        };
        if let Some(view) = widget.downcast_ref::<gtk::TextView>() {
            let buffer = view.buffer();
            let (start, end) = buffer.bounds();
            if buffer.text(&start, &end, false) != text {
                buffer.set_text(&text);
            }
            buffer.place_cursor(&buffer.iter_at_offset(cursor));
        } else if let Some(editable) = widget.dynamic_cast_ref::<gtk::Editable>() {
            if editable.text() != text {
                editable.set_text(&text);
            }
            editable.set_position(cursor);
        }
    }

    /// Closes the task panel; what is typed in it is saved first.
    fn close_panel(self: &Rc<Self>) {
        let title = self.commit_panel();
        // A task just made and left empty goes again.
        let open = self.open_task.borrow().clone();
        if let (Some(id), Some(_)) = (open, self.capture.borrow().as_ref()) {
            let notes_empty = self.account.borrow().task(&id).is_none_or(|t| t.notes.is_empty());
            if title.is_some_and(|t| t.trim().is_empty()) && notes_empty {
                self.write(vec![crate::edit::Op::Act(
                    dingen_core::actions::Action::DeleteTask { task_id: id },
                )]);
            }
        }
        *self.open_task.borrow_mut() = None;
        *self.capture.borrow_mut() = None;
        self.added.borrow_mut().clear();
        *self.repeat_draft.borrow_mut() = None;
    }

    /// Opens a task in the panel.
    fn open(self: &Rc<Self>, id: &str) {
        if self.open_task.borrow().as_deref() != Some(id) {
            self.close_panel();
        }
        *self.open_task.borrow_mut() = Some(id.to_string());
        *self.selection.borrow_mut() = vec![id.to_string()];
        *self.anchor.borrow_mut() = Some(id.to_string());
        self.render();
    }

    /// A new, empty task where the user is, opened with its title to type.
    fn new_task(self: &Rc<Self>) {
        let reviewed = self.review_selected(&self.account.borrow());
        let place = match &*self.page.borrow() {
            Page::Project(id) => Place::Project(id.clone()),
            Page::Area(id) => Place::Area(id.clone()),
            Page::Review => match reviewed {
                Some(("project", id)) => Place::Project(id),
                Some((_, id)) => Place::Area(id),
                None => Place::Inbox,
            },
            _ => Place::Inbox,
        };
        self.new_task_in(place);
    }

    fn new_task_in(self: &Rc<Self>, place: Place) {
        self.close_panel();
        let id = dingen_core::ids::ulid();
        // A new task carries the tag the page is filtered on.
        let tag = self.active_tag(&self.account.borrow());
        let op = crate::edit::new_task(&self.account.borrow(), &today(), &id, &place, tag.as_deref());
        *self.pending.borrow_mut() = Some(id.clone());
        *self.open_task.borrow_mut() = Some(id.clone());
        *self.selection.borrow_mut() = vec![id.clone()];
        *self.capture.borrow_mut() = Some(place);
        *self.focus_next.borrow_mut() = Some("edit:title".into());
        self.write(vec![op]);
        self.render();
    }
}

impl Ui {
    /// Who is signed in, fresh from the server: `todaySeenOn`, administrator.
    pub(super) fn load_me(self: &Rc<Self>) {
        let ui = self.clone();
        self.rest(
            |api| api.me_full(),
            move |result| {
                if let Ok(me) = result {
                    let changed = ui.me.borrow().as_ref() != Some(&me);
                    *ui.me.borrow_mut() = Some(me);
                    if changed {
                        ui.render();
                    }
                }
            },
        );
    }
}

/// What to do with the answer of a call to the server.
type RestAnswer = Box<dyn FnOnce(Result<serde_json::Value, dingen_core::api::ApiError>)>;

impl Ui {
    /// Calls an endpoint besides sync on the worker; `answer` gets the result
    /// on this thread.
    pub(super) fn rest(
        &self,
        call: impl FnOnce(&dingen_core::api::Api) -> Result<serde_json::Value, dingen_core::api::ApiError>
            + Send
            + 'static,
        answer: impl FnOnce(Result<serde_json::Value, dingen_core::api::ApiError>) + 'static,
    ) {
        let id = self.rest_next.get();
        self.rest_next.set(id + 1);
        self.rest_waiting.borrow_mut().insert(id, Box::new(answer));
        self.send(Command::Rest {
            id,
            call: Box::new(call),
        });
    }

    /// As [`Ui::rest`], on the replica itself rather than the server.
    pub(super) fn local(
        &self,
        call: impl FnOnce(
                &mut dingen_core::replica::Replica,
            ) -> Result<serde_json::Value, dingen_core::api::ApiError>
            + Send
            + 'static,
        answer: impl FnOnce(Result<serde_json::Value, dingen_core::api::ApiError>) + 'static,
    ) {
        let id = self.rest_next.get();
        self.rest_next.set(id + 1);
        self.rest_waiting.borrow_mut().insert(id, Box::new(answer));
        self.send(Command::Local {
            id,
            call: Box::new(call),
        });
    }

    /// Sign out (spec/standalone.md §7, 12.4): Remove the data from this
    /// device, Continue without a server with a copy, or Cancel; nothing is
    /// preselected.
    pub(super) fn ask_sign_out(self: &Rc<Self>) {
        let dialog = adw::AlertDialog::new(Some(tr("Sign out")), None);
        dialog.add_responses(&[
            ("remove", tr("Remove the data from this device")),
            ("copy", tr("Continue without a server, with a copy")),
            ("cancel", tr("Cancel")),
        ]);
        dialog.set_response_appearance("remove", adw::ResponseAppearance::Destructive);
        dialog.set_close_response("cancel");
        dialog.set_widget_name("dialog:sign-out");
        let ui = self.clone();
        dialog.connect_response(None, move |_, response| match response {
            "remove" => ui.send(Command::SignOut),
            "copy" => ui.send(Command::SignOutWithCopy),
            _ => {}
        });
        dialog.present(Some(&self.window));
        #[cfg(debug_assertions)]
        dev::register_dialog(&dialog);
    }

    /// Link to a server… (spec/standalone.md §5.1): the first screen's form
    /// with the link's title and intro; signing in there links.
    pub(super) fn start_link(self: &Rc<Self>) {
        self.send(Command::LinkBegin);
        self.signin.set_linking(true);
        self.signin.show("", "", None);
        self.stack.set_visible_child_name("signin");
    }

    /// The account of the link has data (§6): Merge (preselected), Use the
    /// account only, Cancel.
    fn ask_link(self: &Rc<Self>, account: &str) {
        let dialog = adw::AlertDialog::new(
            Some(tr("This account already has data")),
            Some(
                &tr("Your data on this device can be merged with the data in {account}. Nothing is thrown away.")
                    .replace("{account}", account),
            ),
        );
        dialog.add_responses(&[
            ("merge", tr("Merge")),
            ("account-only", tr("Use the account only")),
            ("cancel", tr("Cancel")),
        ]);
        dialog.set_response_appearance("merge", adw::ResponseAppearance::Suggested);
        dialog.set_default_response(Some("merge"));
        dialog.set_close_response("cancel");
        dialog.set_widget_name("dialog:link");
        let ui = self.clone();
        dialog.connect_response(None, move |_, response| {
            let choice = match response {
                "merge" => LinkChoice::Merge,
                "account-only" => LinkChoice::AccountOnly,
                _ => LinkChoice::Cancel,
            };
            if choice == LinkChoice::Cancel {
                ui.notice_row.set_visible(false);
            }
            ui.send(Command::LinkChoice(choice));
        });
        dialog.present(Some(&self.window));
        #[cfg(debug_assertions)]
        dev::register_dialog(&dialog);
    }

    /// Once per local profile (and copy), when it is made: Dingen makes no
    /// back-up outside this device (spec/standalone.md §4.3), with OK.
    fn tell_no_backup(self: &Rc<Self>, user_id: &str) {
        let dialog = adw::AlertDialog::new(
            Some(tr("Dingen makes no back-up outside this device")),
            Some(tr(
                "Dingen does not back up your data outside this device by itself. To keep a copy, export it by hand in Settings > Data.",
            )),
        );
        dialog.add_responses(&[("ok", tr("OK"))]);
        dialog.set_default_response(Some("ok"));
        dialog.set_close_response("ok");
        dialog.set_widget_name("dialog:no-backup");
        let user_id = user_id.to_string();
        dialog.connect_response(None, move |_, _| {
            prefs::set(&no_backup_key(&user_id), serde_json::json!(true));
        });
        dialog.present(Some(&self.window));
        #[cfg(debug_assertions)]
        dev::register_dialog(&dialog);
    }

    /// A local profile: no server (spec/standalone.md §3); account, agents,
    /// members, activity, calendars and administration are not shown.
    pub(super) fn is_local(&self) -> bool {
        self.session.borrow().as_ref().is_some_and(|s| s.local)
    }
}

/// Where a local profile remembers that it showed the no-back-up notice.
fn no_backup_key(user_id: &str) -> String {
    format!("noBackupTold:{user_id}")
}

fn no_backup_told(user_id: &str) -> bool {
    prefs::get(&no_backup_key(user_id)).and_then(|v| v.as_bool()) == Some(true)
}

/// The first descendant with this widget name.
fn find_named(root: &gtk::Widget, name: &str) -> Option<gtk::Widget> {
    let mut child = root.first_child();
    while let Some(widget) = child {
        if widget.widget_name() == name && widget.is_visible() {
            return Some(widget);
        }
        if let Some(found) = find_named(&widget, name) {
            return Some(found);
        }
        child = widget.next_sibling();
    }
    None
}

/// The link to a task: `dingen://task/<id>`.
pub fn task_link(id: &str) -> String {
    format!("dingen://task/{id}")
}

/// The task a link names.
pub fn task_of_link(uri: &str) -> Option<String> {
    let id = uri.strip_prefix("dingen://task/")?.trim_end_matches('/');
    dingen_core::ids::is_ulid(id).then(|| id.to_string())
}

/// Can the window be seen: open, not minimized, and not on a workspace
/// nobody looks at (the compositor marks it suspended)?
fn window_seen(window: &impl IsA<gtk::Window>) -> bool {
    let window = window.as_ref();
    if !window.is_visible() {
        return false;
    }
    let state = window
        .surface()
        .and_downcast::<gtk::gdk::Toplevel>()
        .map(|t| t.state())
        .unwrap_or(gtk::gdk::ToplevelState::empty());
    !state.intersects(gtk::gdk::ToplevelState::MINIMIZED | gtk::gdk::ToplevelState::SUSPENDED)
}

/// Builds the window and starts the worker.
/// `show`: present the window now; without it (started at login with
/// `--background`) Dingen runs hidden until it is opened.
pub fn build(app: &adw::Application, show: bool) {
    let display = gtk::gdk::Display::default().expect("a display to show the window on");
    let theme = Theme::start(&display);
    let palette = theme.palette();

    let (command_tx, command_rx) = std::sync::mpsc::channel();
    let (event_tx, event_rx) = async_channel::unbounded();
    worker::spawn(command_rx, event_tx);

    // The sidebar.
    let sidebar_head = pane_head();
    sidebar_head.add_css_class("sidebar-head");
    // The app icon next to the name, as on the web (20 px).
    let brand = row_box(8);
    brand.add_css_class("brand");
    brand.append(&app_mark(20));
    brand.append(&label("Dingen", &["pane-title"]));
    brand.set_hexpand(true);
    sidebar_head.append(&brand);
    let sidebar_search = icon_button("search", tr("Search"), &palette);
    sidebar_search.set_widget_name("sidebar:search");
    sidebar_head.append(&sidebar_search);
    let sidebar_fold = icon_button("panel-left-close", tr("Collapse sidebar"), &palette);
    sidebar_fold.set_widget_name("sidebar:fold");
    sidebar_head.append(&sidebar_fold);
    let sidebar_handle = gtk::WindowHandle::new();
    sidebar_handle.set_child(Some(&sidebar_head));
    let sidebar_list = column(2);
    sidebar_list.add_css_class("sidebar-list");
    let sidebar_scroll = gtk::ScrolledWindow::builder()
        .hscrollbar_policy(gtk::PolicyType::Never)
        .vexpand(true)
        .child(&sidebar_list)
        .build();
    let status_dot = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    status_dot.add_css_class("status-dot");
    status_dot.set_valign(gtk::Align::Center);
    let status_label = label("", &["sync-text"]);
    status_label.set_widget_name("sync:status");
    status_label.set_ellipsize(pango::EllipsizeMode::End);

    let settings = gtk::Button::new();
    settings.set_child(Some(&icon("settings", palette.get("muted"), 16)));
    a11y::tip(&settings, Some(tr("Settings")));
    settings.add_css_class("icon-button");
    settings.set_action_name(Some("win.settings"));
    settings.set_widget_name("sidebar:settings");

    // The foot, like the web app's: its buttons, then the sync status with
    // the version of the app.
    let foot_row = row_box(8);
    foot_row.add_css_class("foot-row");
    let new_list_slot = row_box(0);
    foot_row.append(&new_list_slot);
    let foot_spacer = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    foot_spacer.set_hexpand(true);
    foot_row.append(&foot_spacer);
    foot_row.append(&settings);
    let status_row = row_box(8);
    status_row.add_css_class("sync-status");
    status_row.append(&status_dot);
    status_row.append(&status_label);
    let version = label(&version_label(), &["app-version"]);
    version.set_ellipsize(pango::EllipsizeMode::End);
    version.set_xalign(1.0);
    version.set_hexpand(true);
    status_row.append(&version);
    let notice_row = row_box(6);
    notice_row.add_css_class("foot-notice");
    let notice_text = label("", &[]);
    notice_text.set_widget_name("notice:text");
    notice_text.set_wrap(true);
    notice_text.set_hexpand(true);
    notice_text.set_max_width_chars(24);
    notice_row.append(&notice_text);
    let dismiss = icon_button("x", tr("Close"), &palette);
    dismiss.add_css_class("small");
    dismiss.set_valign(gtk::Align::Start);
    let shown = notice_row.clone();
    dismiss.connect_clicked(move |_| shown.set_visible(false));
    notice_row.append(&dismiss);
    notice_row.set_visible(false);
    let foot = column(8);
    foot.add_css_class("sidebar-foot");
    foot.append(&notice_row);
    foot.append(&foot_row);
    foot.append(&status_row);
    let sidebar = column(0);
    sidebar.add_css_class("sidebar");
    let sidebar_width = crate::layout::stored(
        crate::layout::SIDEBAR,
        prefs::get("sidebarWidth").and_then(|v| v.as_i64()),
    );
    let panel_width = crate::layout::stored(
        crate::layout::PANEL,
        prefs::get("panelWidth").and_then(|v| v.as_i64()),
    );
    sidebar.set_width_request(sidebar_width);
    // Its labels take the room they get; the sidebar itself keeps its width.
    sidebar.set_hexpand(false);
    sidebar.append(&sidebar_handle);
    sidebar.append(&sidebar_scroll);
    sidebar.append(&foot);

    // The content.
    let content_head = pane_head();
    let crumb = row_box(4);
    crumb.set_hexpand(true);
    content_head.append(&crumb);
    let toolbar = row_box(2);
    toolbar.add_css_class("toolbar");
    content_head.append(&toolbar);
    let sync_button = icon_button("refresh-cw", tr("Sync now"), &palette);
    sync_button.set_action_name(Some("win.sync"));
    content_head.append(&sync_button);
    content_head.append(&window_controls());
    let content_handle = gtk::WindowHandle::new();
    content_handle.set_child(Some(&content_head));
    let content = column(2);
    content.add_css_class("content-body");
    let clamp = adw::Clamp::builder()
        .maximum_size(672)
        .tightening_threshold(672)
        .child(&content)
        .build();
    let content_scroll = gtk::ScrolledWindow::builder()
        .hscrollbar_policy(gtk::PolicyType::Never)
        .vexpand(true)
        .hexpand(true)
        .child(&clamp)
        .build();
    // The notice with Undo lies over the bottom of the list (spec/entities.md §11).
    let undo_notice = undo::build(&palette);
    let content_overlay = gtk::Overlay::new();
    content_overlay.set_vexpand(true);
    content_overlay.set_child(Some(&content_scroll));
    content_overlay.add_overlay(&undo_notice.bar);
    let content_pane = column(0);
    content_pane.set_hexpand(true);
    content_pane.append(&content_handle);
    content_pane.append(&content_overlay);

    // The task panel.
    let panel_head = pane_head();
    let panel_crumb = row_box(4);
    panel_crumb.set_hexpand(true);
    panel_head.append(&panel_crumb);
    let panel_actions = row_box(2);
    panel_head.append(&panel_actions);
    let panel_body = column(2);
    panel_body.add_css_class("panel-body");
    let panel_scroll = gtk::ScrolledWindow::builder()
        .hscrollbar_policy(gtk::PolicyType::Never)
        .vexpand(true)
        .child(&panel_body)
        .build();
    let panel_box = column(0);
    panel_box.add_css_class("panel");
    panel_box.set_width_request(panel_width);
    panel_box.append(&panel_head);
    panel_box.append(&panel_scroll);
    // Grips on the sidebar's right edge and the panel's left edge resize them.
    let sidebar_grip = row_box(0);
    let panel_grip = row_box(0);
    let panel_row = row_box(0);
    panel_row.append(&panel_grip);
    panel_row.append(&panel_box);
    let panel = gtk::Revealer::builder()
        .transition_type(gtk::RevealerTransitionType::SlideLeft)
        .transition_duration(200)
        .child(&panel_row)
        .build();

    panel.set_hexpand(false);

    let main = row_box(0);
    // Review: the list of what is due, beside the sidebar.
    let review_head = pane_head();
    let review_title = label(tr("Review"), &["pane-title"]);
    review_title.set_hexpand(true);
    review_head.append(&review_title);
    let review_count = label("", &["nav-count"]);
    review_head.append(&review_count);
    let review_list = column(2);
    review_list.add_css_class("sidebar-list");
    let review_scroll = gtk::ScrolledWindow::builder()
        .hscrollbar_policy(gtk::PolicyType::Never)
        .vexpand(true)
        .child(&review_list)
        .build();
    let review_slot = column(0);
    review_slot.add_css_class("sidebar");
    review_slot.add_css_class("review-queue");
    review_slot.set_width_request(sidebar_width);
    // As wide as the sidebar (web .side-slot > .review-queue), never wider.
    review_slot.set_hexpand(false);
    review_slot.append(&review_head);
    review_slot.append(&review_scroll);
    review_slot.set_visible(false);
    main.append(&sidebar);
    main.append(&sidebar_grip);
    main.append(&review_slot);
    main.append(&content_pane);
    main.append(&panel);

    let (signin_page, signin) = build_signin();
    let stack = gtk::Stack::new();
    stack.add_named(&gtk::Box::new(gtk::Orientation::Vertical, 0), Some("starting"));
    stack.add_named(&signin_page, Some("signin"));
    let (keyring_page, keyring_again) = signin::build_keyring_page();
    stack.add_named(&keyring_page, Some("keyring"));
    stack.add_named(&main, Some("main"));

    // Above everything: a newer version is installed (restart.rs).
    let update_banner = adw::Banner::new(tr("A new version of Dingen is installed."));
    update_banner.set_button_label(Some(tr("Restart")));
    update_banner.set_widget_name("update-banner");
    let window_body = column(0);
    window_body.append(&update_banner);
    window_body.append(&stack);
    stack.set_vexpand(true);

    let window = adw::ApplicationWindow::builder()
        .application(app)
        .title("Dingen")
        .default_width(1180)
        .default_height(780)
        .content(&window_body)
        .build();
    window.add_css_class("dingen");
    window.set_size_request(720, 480);

    let ui = Rc::new(Ui {
        commands: command_tx,
        theme: theme.clone(),
        account: RefCell::new(Account::default()),
        session: RefCell::new(None),
        page: RefCell::new(Page::Today),
        open_task: RefCell::new(None),
        status: RefCell::new(Status::Syncing),
        last_synced: RefCell::new(None),
        drawn_on: RefCell::new(String::new()),
        stack,
        sidebar_list,
        status_dot,
        sync_button: sync_button.clone(),
        status_label,
        status_row,
        notice_row,
        notice_text,
        sidebar_box: sidebar.clone(),
        sidebar_brand: brand,
        sidebar_search,
        sidebar_fold,
        sidebar_grip: sidebar_grip.clone(),
        foot_row,
        new_list_slot,
        panel_box,
        rail: Cell::new(prefs::get_bool("sidebarCollapsed")),
        sidebar_width: Cell::new(sidebar_width),
        panel_width: Cell::new(panel_width),
        collapsed_areas: RefCell::new(
            prefs::get("collapsedAreas")
                .and_then(|v| v.as_array().cloned())
                .unwrap_or_default()
                .iter()
                .filter_map(|v| v.as_str().map(str::to_string))
                .collect(),
        ),
        crumb,
        content,
        content_scroll,
        panel,
        panel_crumb,
        panel_actions,
        panel_body,
        signin: Rc::new(signin),
        window: window.clone(),
        toolbar,
        undo_notice,
        selection: RefCell::new(vec![]),
        anchor: RefCell::new(None),
        rows: RefCell::new(vec![]),
        lingering: RefCell::new(crate::linger::Linger::default()),
        reopened: RefCell::new(crate::linger::Linger::default()),
        capture: RefCell::new(None),
        pending: RefCell::new(None),
        focus_next: RefCell::new(None),
        added: RefCell::new(vec![]),
        repeat_draft: RefCell::new(None),
        made: RefCell::new(vec![]),
        writes_sent: Cell::new(0),
        unconfirmed: RefCell::new(vec![]),
        drop_spots: RefCell::new(vec![]),
        drop_mark: RefCell::new(None),
        reminded_until: RefCell::new(String::new()),
        scroll: Default::default(),
        update: RefCell::new(Default::default()),
        update_banner: update_banner.clone(),
        sheets_open: Cell::new(0),
        dirty: Cell::new(false),
        asking_delete: Cell::new(false),
        me: RefCell::new(None),
        rest_waiting: RefCell::new(HashMap::new()),
        rest_next: Cell::new(1),
        link_task: RefCell::new(None),
        review_pick: RefCell::new(None),
        review_slot,
        review_list,
        review_count,
        review_open: Cell::new(false),
        calendar: RefCell::new(Default::default()),
        calendar_due: Cell::new(None),
        when_set: RefCell::new(HashMap::new()),
        fresh: RefCell::new(HashSet::new()),
        members: RefCell::new(vec![]),
        agents: RefCell::new(vec![]),
        access: RefCell::new(HashMap::new()),
        activity_kind: RefCell::new("all".into()),
        activity_who: RefCell::new(String::new()),
        activity_period: RefCell::new("all".into()),
        activity: RefCell::new(Default::default()),
        tag_filter: RefCell::new(None),
        page_filters: RefCell::new(Default::default()),
        focus: Cell::new(prefs::get_bool("focusMode")),
        convert_from: RefCell::new(None),
        duplicate_from: RefCell::new(None),
        #[cfg(debug_assertions)]
        developed: Cell::new(false),
    });

    // The sidebar's own buttons.
    let handle = ui.clone();
    ui.sidebar_search.connect_clicked(move |_| handle.open_search());
    let handle = ui.clone();
    ui.sidebar_fold.connect_clicked(move |_| handle.toggle_rail());
    let new_list_content = row_box(8);
    new_list_content.append(&icon("list-plus", palette.get("muted"), 16));
    new_list_content.append(&label(tr("New List"), &[]));
    let handle = ui.clone();
    let new_list = ui.sheet_button(
        &new_list_content,
        None,
        &["foot-button"],
        "sidebar:new-list",
        move |popover| handle.new_list_sheet(popover),
    );
    ui.new_list_slot.append(&new_list);
    ui.connect_grip(&sidebar_grip, crate::layout::Edge::Right);
    ui.connect_grip(&panel_grip, crate::layout::Edge::Left);
    // A drop between the rows of the list, or below the last one.
    ui.gap_target(clamp.upcast_ref());
    ui.connect_scroll();

    ui.start_reminders(app);
    ui.watch_for_update();

    // Signing in.
    let handle = ui.clone();
    ui.signin.connect(move |command| handle.send(command));
    // Cancel on the link's form: back to the app, stand-alone as before.
    let handle = ui.clone();
    ui.signin.link_cancel.connect_clicked(move |_| {
        handle.send(Command::LinkCancel);
        handle.signin.set_linking(false);
        handle.stack.set_visible_child_name("main");
    });

    // Actions, with their keys set in main.rs.
    let sync = gio::SimpleAction::new("sync", None);
    let handle = ui.clone();
    sync.connect_activate(move |_, _| handle.send(Command::Sync));
    window.add_action(&sync);
    let close_panel = gio::SimpleAction::new("close-panel", None);
    let handle = ui.clone();
    close_panel.connect_activate(move |_, _| {
        if handle.open_task.borrow().is_some() {
            handle.close_panel();
            handle.render();
        }
    });
    window.add_action(&close_panel);
    let new_task = gio::SimpleAction::new("new-task", None);
    let handle = ui.clone();
    new_task.connect_activate(move |_, _| {
        if handle.session.borrow().is_some() {
            handle.new_task();
        }
    });
    window.add_action(&new_task);
    let open_settings = gio::SimpleAction::new("settings", None);
    let handle = ui.clone();
    open_settings.connect_activate(move |_, _| handle.open_settings(None));
    window.add_action(&open_settings);
    let search = gio::SimpleAction::new("search", None);
    let handle = ui.clone();
    search.connect_activate(move |_, _| handle.open_search());
    window.add_action(&search);
    keys::connect(&ui);
    undo::connect(&ui);

    // Events from the worker.
    let handle = ui.clone();
    glib::spawn_future_local(async move {
        while let Ok(event) = event_rx.recv().await {
            handle.handle(event);
        }
    });

    // When to sync (protocol.md §8.8, `sync_timing`): every 15 seconds while
    // the window is visible, each minute while it is hidden (for reminders),
    // when it gets the focus or becomes visible again, and when the network
    // comes back. A new day redraws the lists.
    let (handle, watched) = (ui.clone(), window.clone());
    let ticks = Cell::new(0u32);
    let was_visible = Rc::new(Cell::new(window_seen(&window)));
    let seen = was_visible.clone();
    glib::timeout_add_seconds_local(crate::sync_timing::TICK_SECONDS, move || {
        ticks.set(ticks.get().wrapping_add(1));
        let visible = window_seen(&watched);
        let signed_in = handle.session.borrow().is_some();
        // Hidden to visible without a focus change (a workspace switched to):
        // at once rather than at the next tick.
        let back = crate::sync_timing::became_visible(seen.replace(visible), visible);
        if signed_in && (back || crate::sync_timing::on_tick(visible, ticks.get())) {
            handle.send(Command::Sync);
        }
        if *handle.drawn_on.borrow() != today() && signed_in {
            handle.render();
            handle.fetch_calendar(true);
        }
        handle.fetch_calendar(false);
        glib::ControlFlow::Continue
    });
    let handle = ui.clone();
    window.connect_is_active_notify(move |window| {
        if window.is_active() && handle.session.borrow().is_some() && !handle.is_local() {
            handle.send(Command::Sync);
            handle.fetch_calendar(true);
            handle.load_me();
        }
    });
    // Shown again from the background.
    let (handle, seen) = (ui.clone(), was_visible.clone());
    window.connect_visible_notify(move |window| {
        let visible = window_seen(window);
        if crate::sync_timing::became_visible(seen.replace(visible), visible)
            && handle.session.borrow().is_some()
        {
            handle.send(Command::Sync);
        }
    });
    // The network: without one the worker tries nothing (Offline at once);
    // back online, a sync round.
    let monitor = gio::NetworkMonitor::default();
    let online = Cell::new(monitor.is_network_available());
    ui.send(Command::Network(online.get()));
    let handle = ui.clone();
    monitor.connect_network_changed(move |_, available| {
        handle.send(Command::Network(available));
        if crate::sync_timing::came_online(online.replace(available), available)
            && handle.session.borrow().is_some()
        {
            handle.send(Command::Sync);
            handle.fetch_calendar(true);
        }
    });

    // New colours: the icons are drawn in a colour, so everything is redrawn.
    let (handle, sync_button, settings) = (ui.clone(), sync_button.clone(), settings.clone());
    theme.on_change(move || {
        let palette = handle.palette();
        sync_button.set_child(Some(&icon("refresh-cw", palette.get("muted"), 18)));
        handle
            .sidebar_search
            .set_child(Some(&icon("search", palette.get("muted"), 18)));
        settings.set_child(Some(&icon("settings", palette.get("muted"), 16)));
        handle.render();
    });

    let handle = ui.clone();
    keyring_again.connect_clicked(move |_| {
        handle.stack.set_visible_child_name("starting");
        handle.send(Command::Start);
    });
    ui.send(Command::Start);
    // Closing the window keeps Dingen running in the background, unless
    // that is switched off; Ctrl+Q quits.
    window.connect_close_request(|window| {
        if crate::background::keep_running() {
            window.set_visible(false);
            return glib::Propagation::Stop;
        }
        glib::Propagation::Proceed
    });
    if crate::background::start_at_login() {
        // The entry names this program as it is installed now.
        crate::background::apply_start_at_login(true);
    }
    if show {
        window.present();
    }
    #[cfg(debug_assertions)]
    dev::run(&window);
    CURRENT.with(|c| *c.borrow_mut() = Rc::downgrade(&ui));
}

pub use restart::quit;

thread_local! {
    /// The window's Ui, for the command line (`crate::cli`).
    static CURRENT: RefCell<std::rc::Weak<Ui>> = const { RefCell::new(std::rc::Weak::new()) };
}

fn current() -> Option<Rc<Ui>> {
    CURRENT.with(|c| c.borrow().upgrade())
}

/// Today's date on this device's clock.
pub fn local_today() -> String {
    today()
}

/// `dingen today --json` answered by the running app: `None` when no window
/// was built in this process (the command then answers on its own), and
/// `Some(Err(code))` when it is not signed in.
pub fn cli_today() -> Option<Result<serde_json::Value, &'static str>> {
    let ui = current()?;
    let Some(session) = ui.session.borrow().clone() else {
        return Some(Err("signed-out"));
    };
    let account = ui.account.borrow().clone();
    let today = today();
    let area = prefs::get_str("todayArea").filter(|id| account.area(id).is_some_and(|a| !a.deleted));
    let calendar = ui.calendar.borrow();
    let sync = crate::cli::SyncState {
        running: true,
        offline: matches!(*ui.status.borrow(), Status::Offline | Status::Outdated(_)),
        last_synced: ui.last_synced.borrow().clone(),
        local: session.local,
    };
    Some(Ok(crate::cli::today_json(
        &account,
        &today,
        &calendar.events,
        &calendar.calendars,
        area.as_deref(),
        &session.email,
        &sync,
    )))
}

/// `dingen complete|reopen <id>` in the running app: the checkbox itself
/// (linger, sound, the core's rules); the worker writes and pushes.
pub fn cli_toggle(id: &str, complete: bool) -> Option<serde_json::Value> {
    let ui = current()?;
    if ui.session.borrow().is_none() {
        return Some(crate::cli::error("signed-out"));
    }
    let account = ui.account.borrow().clone();
    Some(match crate::cli::toggle_for(&account, id, complete) {
        Err(code) => crate::cli::error(code),
        Ok(None) => crate::cli::toggle_answer(id, &account, false, None),
        Ok(Some(_)) => {
            ui.toggle(id);
            let mut answer = crate::cli::toggle_answer(id, &account, true, None);
            answer["status"] = serde_json::json!(if complete { "completed" } else { "open" });
            answer
        }
    })
}

/// `dingen add` answered by the running app: the task is written as from
/// quick capture (the worker pushes it); `None` when no window was built in
/// this process.
pub fn cli_add(task: &crate::cli::NewTask) -> Option<serde_json::Value> {
    let ui = current()?;
    if ui.session.borrow().is_none() {
        return Some(crate::cli::error("signed-out"));
    }
    let id = dingen_core::ids::ulid();
    let op = crate::cli::add_op(&ui.account.borrow(), &today(), &id, task);
    ui.write(vec![op]);
    ui.render();
    Some(crate::cli::add_answer(&id, &task.title, None))
}

/// `dingen open`: the window, on Today or on a task.
pub fn cli_open(app: &adw::Application, task: Option<&str>) {
    match app.windows().first() {
        Some(window) => window.present(),
        None => build(app, true),
    }
    if let Some(ui) = current() {
        match task {
            Some(id) => app.activate_action("open-task", Some(&id.to_variant())),
            None => ui.go(Page::Today),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn links_name_a_task() {
        let id = "01M8BQ9FJX4DDRPHRFBNBM9B33";
        assert_eq!(task_of_link(&task_link(id)).as_deref(), Some(id));
        assert_eq!(task_of_link("dingen://task/not-an-id"), None);
        assert_eq!(task_of_link("https://example.com"), None);
    }
}
