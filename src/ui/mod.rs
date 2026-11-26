//! The window: signing in, the sidebar, the lists and the task panel.
//!
//! This first version reads: it shows everything and changes nothing. The
//! layout follows the web app (DESIGN.md): a sidebar of 220, a content column
//! of at most 640 and a task panel of 420, each under a head of 48.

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
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::mpsc::Sender;

#[cfg(debug_assertions)]
mod dev;
mod pages;
mod panel;
mod sidebar;
mod signin;
mod widgets;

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
    crumb: gtk::Box,
    content: gtk::Box,
    content_scroll: gtk::ScrolledWindow,
    panel: gtk::Revealer,
    panel_crumb: gtk::Label,
    panel_body: gtk::Box,
    account_label: gtk::Label,

    signin: Rc<SignIn>,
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
                if let Some(notice) = notice {
                    self.status_label.set_text(tr(notice));
                }
            }
            Event::Account(account) => {
                *self.account.borrow_mut() = *account;
                #[cfg(debug_assertions)]
                self.open_for_development();
                self.render();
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
                .find(|t| t.title == title && !t.is_template())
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
        *self.open_task.borrow_mut() = None;
        self.render();
        self.content_scroll.vadjustment().set_value(0.0);
    }

    fn render(self: &Rc<Self>) {
        let today = today();
        *self.drawn_on.borrow_mut() = today.clone();
        let account = self.account.borrow();
        // A page whose project or area is gone falls back to Today.
        let gone = match &*self.page.borrow() {
            Page::Project(id) => account.project(id).is_none_or(|p| p.deleted),
            Page::Area(id) => account.area(id).is_none_or(|a| a.deleted),
            _ => false,
        };
        if gone {
            *self.page.borrow_mut() = Page::Today;
        }
        let containers = views::containers(&account);
        self.render_sidebar(&account, &containers, &today);
        self.render_content(&account, &containers, &today);
        self.render_panel(&account, &today);
    }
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
    let brand = label("Dingen", &["pane-title"]);
    brand.set_hexpand(true);
    sidebar_head.append(&brand);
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
    sheet_content.append(&sign_out);
    let sheet = gtk::Popover::new();
    sheet.add_css_class("sheet");
    sheet.set_has_arrow(false);
    sheet.set_child(Some(&sheet_content));
    let settings = gtk::MenuButton::new();
    settings.set_child(Some(&icon("settings", palette.get("muted"), 18)));
    settings.set_tooltip_text(Some(tr("Settings")));
    settings.set_popover(Some(&sheet));
    settings.set_has_frame(false);
    settings.add_css_class("icon-button");

    // The foot, like the web app's: its buttons, then the sync status with
    // the version of the app.
    let foot_row = row_box(8);
    foot_row.add_css_class("foot-row");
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
    let foot = column(8);
    foot.add_css_class("sidebar-foot");
    foot.append(&foot_row);
    foot.append(&status_row);
    let sidebar = column(0);
    sidebar.add_css_class("sidebar");
    sidebar.set_width_request(220);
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
    let panel_crumb = label("", &["crumb"]);
    flexible(&panel_crumb);
    panel_crumb.set_ellipsize(pango::EllipsizeMode::End);
    panel_head.append(&panel_crumb);
    let close = icon_button("x", tr("Close"), &palette);
    close.set_action_name(Some("win.close-panel"));
    panel_head.append(&close);
    let panel_body = column(2);
    panel_body.add_css_class("panel-body");
    let panel_scroll = gtk::ScrolledWindow::builder()
        .hscrollbar_policy(gtk::PolicyType::Never)
        .vexpand(true)
        .child(&panel_body)
        .build();
    let panel_box = column(0);
    panel_box.add_css_class("panel");
    panel_box.set_width_request(420);
    panel_box.append(&panel_head);
    panel_box.append(&panel_scroll);
    let panel = gtk::Revealer::builder()
        .transition_type(gtk::RevealerTransitionType::SlideLeft)
        .transition_duration(200)
        .child(&panel_box)
        .build();

    panel.set_hexpand(false);

    let main = row_box(0);
    main.append(&sidebar);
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
        crumb,
        content,
        content_scroll,
        panel,
        panel_crumb,
        panel_body,
        account_label,
        signin: Rc::new(signin),
    });

    // Signing in.
    let handle = ui.clone();
    ui.signin.connect(move |command| handle.send(command));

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
        if handle.open_task.borrow_mut().take().is_some() {
            handle.render();
        }
    });
    window.add_action(&close_panel);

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
    let (handle, sync_button, close, settings) =
        (ui.clone(), sync_button.clone(), close.clone(), settings.clone());
    theme.on_change(move || {
        let palette = handle.palette();
        sync_button.set_child(Some(&icon("refresh-cw", palette.get("muted"), 18)));
        close.set_child(Some(&icon("x", palette.get("muted"), 18)));
        settings.set_child(Some(&icon("settings", palette.get("muted"), 18)));
        handle.render();
    });

    ui.send(Command::Start);
    window.present();
    #[cfg(debug_assertions)]
    dev::run(&window);
}
