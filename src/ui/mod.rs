//! The window: signing in, the sidebar, the lists and the task panel.
//!
//! The layout follows the web app (DESIGN.md): a sidebar of 220, a content
//! column of at most 640 and a task panel of 420, each under a head of 48.
//! Every change goes to the worker as operations (`edit.rs`); the window is
//! redrawn from the account the worker sends back.

use crate::edit::Place;
use crate::i18n::{hour_unit, tr};
use crate::icons::{area_icon, icon};
use crate::prefs;
use crate::session::Session;
use crate::theme::{Palette, Theme};
use crate::worker::{self, Command, Event, Status};
use adw::prelude::*;
use dingen_core::model::{Account, Project, Task, When};
use dingen_core::views::{self, Containers};
use dingen_core::{dates, misc};
use gtk::{gio, glib, pango};
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::sync::mpsc::Sender;

#[cfg(debug_assertions)]
mod dev;
mod find;
mod keys;
mod listpages;
mod notify;
mod pages;
mod panel;
mod rows;
mod sheets;
mod sidebar;
mod signin;
mod tags;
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
    /// The day the lists were last drawn for, to notice midnight.
    drawn_on: RefCell<String>,

    stack: gtk::Stack,
    sidebar_list: gtk::Box,
    status_dot: gtk::Box,
    status_label: gtk::Label,
    status_row: gtk::Box,
    notice_row: gtk::Box,
    notice_text: gtk::Label,
    sidebar_box: gtk::Box,
    sidebar_brand: gtk::Label,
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
    account_label: gtk::Label,

    signin: Rc<SignIn>,
    window: adw::ApplicationWindow,
    /// The buttons of the page in the content head: new, when, move, tags.
    toolbar: gtk::Box,

    /// The selected tasks, in the order they were chosen, and where a range starts.
    selection: RefCell<Vec<String>>,
    anchor: RefCell<Option<String>>,
    /// The task rows on screen, top to bottom.
    rows: RefCell<Vec<String>>,
    /// Just completed tasks that stay in their place for a moment.
    lingering: RefCell<HashSet<String>>,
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
    /// Reminders are sent up to this moment (`YYYY-MM-DD HH:MM`, local).
    reminded_until: RefCell<String>,
    /// Open sheets; while there are any, drawing waits (`dirty`).
    sheets_open: Cell<u32>,
    dirty: Cell<bool>,
    /// A task to open once the replica has it (from a link at start-up).
    link_task: RefCell<Option<String>>,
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
                self.signin.show(&server, &email, message);
                self.stack.set_visible_child_name("signin");
            }
            Event::NeedCode { message } => {
                self.signin.show_code(message);
                self.stack.set_visible_child_name("signin");
            }
            Event::ServerStatus { server, status } => self.signin.show_status(&server, status),
            Event::Forgot { message } => self.signin.show_forgot(message),
            Event::SignedIn { session, notice } => {
                self.signin.password.set_text("");
                self.account_label
                    .set_text(&format!("{}\n{}", session.email, session.server));
                *self.session.borrow_mut() = Some(session);
                *self.account.borrow_mut() = Account::default();
                *self.page.borrow_mut() = Page::Today;
                *self.open_task.borrow_mut() = None;
                self.stack.set_visible_child_name("main");
                self.render();
                // A notice from signing in stays until it is dismissed.
                self.notice_text.set_text(notice.as_deref().unwrap_or_default());
                self.notice_row.set_visible(notice.is_some());
            }
            Event::Account(account) => {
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
            }
            Event::Status(status) => {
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
            Status::Outdated(_) => ("outdated", tr("Update needed").to_string()),
        };
        for old in ["syncing", "synced", "offline", "outdated"] {
            self.status_dot.remove_css_class(old);
        }
        self.status_dot.add_css_class(class);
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
        *self.page.borrow_mut() = page;
        self.close_panel();
        self.selection.borrow_mut().clear();
        *self.tag_filter.borrow_mut() = None;
        self.render();
        self.content_scroll.vadjustment().set_value(0.0);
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
        // Just completed tasks keep their place for a moment.
        for id in self.lingering.borrow().iter() {
            if let Some(task) = account.tasks.iter_mut().find(|t| &t.id == id) {
                task.status = "open".into();
            }
        }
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
        self.render_content(&account, &containers, &today);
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
        let place = match &*self.page.borrow() {
            Page::Project(id) => Place::Project(id.clone()),
            Page::Area(id) => Place::Area(id.clone()),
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

/// Builds the window and starts the worker.
pub fn build(app: &adw::Application) {
    let display = gtk::gdk::Display::default().expect("a display to show the window on");
    let theme = Theme::start(&display);
    let palette = theme.palette();

    let (command_tx, command_rx) = std::sync::mpsc::channel();
    let (event_tx, event_rx) = async_channel::unbounded();
    worker::spawn(command_rx, event_tx);

    // The sidebar.
    let sidebar_head = pane_head();
    sidebar_head.add_css_class("sidebar-head");
    let brand = label("Dingen", &["pane-title"]);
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
    status_label.set_ellipsize(pango::EllipsizeMode::End);

    let account_label = label("", &["sheet-text"]);
    let sign_out = gtk::Button::with_label(tr("Sign out"));
    sign_out.add_css_class("button-quiet");
    if let Some(child) = sign_out.child().and_downcast::<gtk::Label>() {
        child.set_xalign(0.0);
    }
    let sheet_content = column(4);
    sheet_content.set_width_request(240);
    sheet_content.append(&account_label);
    let tags_button = gtk::Button::with_label(tr("Tags"));
    tags_button.add_css_class("button-quiet");
    tags_button.set_widget_name("settings:tags");
    if let Some(child) = tags_button.child().and_downcast::<gtk::Label>() {
        child.set_xalign(0.0);
    }
    sheet_content.append(&tags_button);
    let reminders_check = gtk::CheckButton::with_label(tr("Reminders on this device"));
    reminders_check.add_css_class("quiet-check");
    reminders_check.set_widget_name("settings:reminders");
    reminders_check.set_active(notify::reminders_on());
    reminders_check.connect_toggled(|check| prefs::set("remindersOff", (!check.is_active()).into()));
    sheet_content.append(&reminders_check);
    let test_button = gtk::Button::with_label(tr("Send a test notification"));
    test_button.add_css_class("button-quiet");
    test_button.set_widget_name("settings:test-notification");
    if let Some(child) = test_button.child().and_downcast::<gtk::Label>() {
        child.set_xalign(0.0);
    }
    sheet_content.append(&test_button);
    sheet_content.append(&sign_out);
    let sheet = gtk::Popover::new();
    sheet.add_css_class("sheet");
    sheet.set_has_arrow(false);
    sheet.set_child(Some(&sheet_content));
    let settings = gtk::MenuButton::new();
    settings.set_child(Some(&icon("settings", palette.get("muted"), 16)));
    settings.set_tooltip_text(Some(tr("Settings")));
    settings.set_popover(Some(&sheet));
    settings.set_has_frame(false);
    settings.add_css_class("icon-button");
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
    let content_pane = column(0);
    content_pane.set_hexpand(true);
    content_pane.append(&content_handle);
    content_pane.append(&content_scroll);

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
    main.append(&sidebar);
    main.append(&sidebar_grip);
    main.append(&content_pane);
    main.append(&panel);

    let (signin_page, signin) = build_signin();
    let stack = gtk::Stack::new();
    stack.add_named(&gtk::Box::new(gtk::Orientation::Vertical, 0), Some("starting"));
    stack.add_named(&signin_page, Some("signin"));
    stack.add_named(&main, Some("main"));

    let window = adw::ApplicationWindow::builder()
        .application(app)
        .title("Dingen")
        .default_width(1180)
        .default_height(780)
        .content(&stack)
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
        drawn_on: RefCell::new(String::new()),
        stack,
        sidebar_list,
        status_dot,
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
        account_label,
        signin: Rc::new(signin),
        window: window.clone(),
        toolbar,
        selection: RefCell::new(vec![]),
        anchor: RefCell::new(None),
        rows: RefCell::new(vec![]),
        lingering: RefCell::new(HashSet::new()),
        capture: RefCell::new(None),
        pending: RefCell::new(None),
        focus_next: RefCell::new(None),
        added: RefCell::new(vec![]),
        repeat_draft: RefCell::new(None),
        made: RefCell::new(vec![]),
        reminded_until: RefCell::new(String::new()),
        sheets_open: Cell::new(0),
        dirty: Cell::new(false),
        asking_delete: Cell::new(false),
        link_task: RefCell::new(None),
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

    let handle = ui.clone();
    test_button.connect_clicked(move |_| {
        handle.notify("test", "Dingen", tr("Reminders work on this device."), None)
    });
    ui.start_reminders(app);

    // Signing in.
    let handle = ui.clone();
    ui.signin.connect(move |command| handle.send(command));

    let (handle, popover, home) = (ui.clone(), sheet.clone(), sheet_content.clone());
    tags_button.connect_clicked(move |_| {
        let (popover2, home2) = (popover.clone(), home.clone());
        let page = handle.tags_page(move || popover2.set_child(Some(&home2)));
        popover.set_child(Some(&page));
    });
    // The sheet opens on its first page again.
    let home = sheet_content.clone();
    sheet.connect_closed(move |popover| popover.set_child(Some(&home)));
    let handle = ui.clone();
    sign_out.connect_clicked(move |_| {
        sheet.popdown();
        handle.send(Command::SignOut);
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
    let search = gio::SimpleAction::new("search", None);
    let handle = ui.clone();
    search.connect_activate(move |_, _| handle.open_search());
    window.add_action(&search);
    keys::connect(&ui);

    // Events from the worker.
    let handle = ui.clone();
    glib::spawn_future_local(async move {
        while let Ok(event) = event_rx.recv().await {
            handle.handle(event);
        }
    });

    // Sync like the web app: every 15 seconds while the window is in use, and
    // when it gets the focus back. A new day redraws the lists.
    let (handle, watched) = (ui.clone(), window.clone());
    glib::timeout_add_seconds_local(15, move || {
        if handle.session.borrow().is_some() && watched.is_active() {
            handle.send(Command::Sync);
        }
        if *handle.drawn_on.borrow() != today() && handle.session.borrow().is_some() {
            handle.render();
        }
        glib::ControlFlow::Continue
    });
    let handle = ui.clone();
    window.connect_is_active_notify(move |window| {
        if window.is_active() && handle.session.borrow().is_some() {
            handle.send(Command::Sync);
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

    ui.send(Command::Start);
    window.present();
    #[cfg(debug_assertions)]
    dev::run(&window);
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
