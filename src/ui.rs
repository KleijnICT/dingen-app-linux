//! The window: signing in, the sidebar, the lists and the task panel.
//!
//! This first version reads: it shows everything and changes nothing. The
//! layout follows the web app (DESIGN.md): a sidebar of 220, a content column
//! of at most 640 and a task panel of 420, each under a head of 48.

use crate::i18n::{hour_unit, tr};
use crate::icons::{area_icon, icon};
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
    crumb: gtk::Box,
    content: gtk::Box,
    content_scroll: gtk::ScrolledWindow,
    panel: gtk::Revealer,
    panel_crumb: gtk::Label,
    panel_body: gtk::Box,
    account_label: gtk::Label,

    signin: SignIn,
}

struct SignIn {
    stack: gtk::Stack,
    server: gtk::Entry,
    email: gtk::Entry,
    password: gtk::PasswordEntry,
    code: gtk::Entry,
    error: gtk::Label,
    code_error: gtk::Label,
    submit: gtk::Button,
    verify: gtk::Button,
}

fn today() -> String {
    glib::DateTime::now_local()
        .and_then(|now| now.format("%Y-%m-%d"))
        .map(String::from)
        .unwrap_or_default()
}

fn local_date(date: &str) -> Option<glib::DateTime> {
    let (y, m, d) = dates::split(date)?;
    glib::DateTime::from_local(y as i32, m as i32, d as i32, 0, 0, 0.0).ok()
}

/// A date for people: "Tomorrow", "Friday 27 November", with the year when it is another.
fn date_words(date: &str, today: &str) -> String {
    match dates::days_between(today, date) {
        Some(0) => return tr("Today").to_string(),
        Some(1) => return tr("Tomorrow").to_string(),
        Some(-1) => return tr("Yesterday").to_string(),
        _ => {}
    }
    let format = if date.get(0..4) == today.get(0..4) {
        "%A %-d %B"
    } else {
        "%A %-d %B %Y"
    };
    local_date(date)
        .and_then(|d| d.format(format).ok())
        .map(String::from)
        .unwrap_or_else(|| date.to_string())
}

fn short_date(date: &str, today: &str) -> String {
    match dates::days_between(today, date) {
        Some(0) => return tr("Today").to_string(),
        Some(1) => return tr("Tomorrow").to_string(),
        Some(-1) => return tr("Yesterday").to_string(),
        _ => {}
    }
    let format = if date.get(0..4) == today.get(0..4) {
        "%-d %b"
    } else {
        "%-d %b %Y"
    };
    local_date(date)
        .and_then(|d| d.format(format).ok())
        .map(String::from)
        .unwrap_or_else(|| date.to_string())
}

/// The local day of an instant.
fn day_of_instant(instant: &str) -> String {
    glib::DateTime::from_iso8601(instant, None)
        .and_then(|t| t.to_local())
        .and_then(|t| t.format("%Y-%m-%d"))
        .map(String::from)
        .unwrap_or_else(|_| instant.chars().take(10).collect())
}

fn label(text: &str, classes: &[&str]) -> gtk::Label {
    let label = gtk::Label::new(Some(text));
    label.set_xalign(0.0);
    for class in classes {
        label.add_css_class(class);
    }
    label
}

/// Lets a label take the room it gets instead of asking for its whole text.
fn flexible(label: &gtk::Label) {
    label.set_hexpand(true);
    label.set_width_chars(1);
    label.set_max_width_chars(1);
}

/// The window buttons, where the desktop draws none. A tiling compositor like
/// Hyprland manages windows itself, so there they are left out.
fn window_controls() -> gtk::WindowControls {
    let controls = gtk::WindowControls::new(gtk::PackType::End);
    controls.set_visible(std::env::var_os("HYPRLAND_INSTANCE_SIGNATURE").is_none());
    controls
}

fn row_box(spacing: i32) -> gtk::Box {
    gtk::Box::new(gtk::Orientation::Horizontal, spacing)
}

fn column(spacing: i32) -> gtk::Box {
    gtk::Box::new(gtk::Orientation::Vertical, spacing)
}

fn clear(container: &gtk::Box) {
    while let Some(child) = container.first_child() {
        container.remove(&child);
    }
}

/// The progress of a project as a pie, like in the web app.
fn progress_pie(progress: f64, color: &str, someday: bool) -> gtk::DrawingArea {
    let area = gtk::DrawingArea::new();
    area.set_content_width(18);
    area.set_content_height(18);
    area.set_valign(gtk::Align::Center);
    let rgba = gtk::gdk::RGBA::parse(color).unwrap_or(gtk::gdk::RGBA::BLACK);
    area.set_draw_func(move |_, cr, width, height| {
        let (cx, cy) = (width as f64 / 2.0, height as f64 / 2.0);
        let radius = cx.min(cy) - 1.5;
        cr.set_source_rgba(rgba.red() as f64, rgba.green() as f64, rgba.blue() as f64, 1.0);
        cr.set_line_width(1.6);
        if someday {
            cr.set_dash(&[1.6, 2.6], 0.0);
        }
        cr.arc(cx, cy, radius, 0.0, std::f64::consts::TAU);
        let _ = cr.stroke();
        if progress > 0.0 {
            let start = -std::f64::consts::FRAC_PI_2;
            cr.move_to(cx, cy);
            cr.arc(
                cx,
                cy,
                radius - 2.2,
                start,
                start + progress.min(1.0) * std::f64::consts::TAU,
            );
            cr.close_path();
            let _ = cr.fill();
        }
    });
    area
}

fn describe_repeat(task: &Task) -> Option<String> {
    let rule = task.repeat.as_ref()?;
    let text = match (rule.every, rule.unit.as_str()) {
        (1, "day") => tr("every day").to_string(),
        (1, "week") => tr("every week").to_string(),
        (1, "month") => tr("every month").to_string(),
        (1, "year") => tr("every year").to_string(),
        (n, "day") => tr("every {n} days").replace("{n}", &n.to_string()),
        (n, "week") => tr("every {n} weeks").replace("{n}", &n.to_string()),
        (n, "month") => tr("every {n} months").replace("{n}", &n.to_string()),
        (n, _) => tr("every {n} years").replace("{n}", &n.to_string()),
    };
    Some(if rule.basis == "completion" {
        format!("{text}, {}", tr("after completion"))
    } else {
        text
    })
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
                if !server.is_empty() {
                    self.signin.server.set_text(&server);
                }
                if !email.is_empty() {
                    self.signin.email.set_text(&email);
                }
                self.signin.password.set_text("");
                self.signin.code.set_text("");
                self.signin.error.set_text(message.map(tr).unwrap_or_default());
                self.signin.submit.set_sensitive(true);
                self.signin.stack.set_visible_child_name("password");
                self.stack.set_visible_child_name("signin");
                if self.signin.server.text().is_empty() {
                    self.signin.server.grab_focus();
                } else if self.signin.email.text().is_empty() {
                    self.signin.email.grab_focus();
                } else {
                    self.signin.password.grab_focus();
                }
            }
            Event::NeedCode { message } => {
                self.signin
                    .code_error
                    .set_text(message.map(tr).unwrap_or_default());
                self.signin.code.set_text("");
                self.signin.verify.set_sensitive(true);
                self.signin.stack.set_visible_child_name("code");
                self.stack.set_visible_child_name("signin");
                self.signin.code.grab_focus();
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
        self.status_label.set_tooltip_text(tooltip);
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

    fn nav_item(
        self: &Rc<Self>,
        page: Page,
        image: &impl IsA<gtk::Widget>,
        title: &str,
        count: usize,
        class: &str,
    ) -> gtk::Button {
        let content = row_box(10);
        content.append(image);
        let name = label(title, &[]);
        flexible(&name);
        name.set_ellipsize(pango::EllipsizeMode::End);
        content.append(&name);
        if count > 0 {
            content.append(&label(&count.to_string(), &["nav-count"]));
        }
        let button = gtk::Button::new();
        button.set_child(Some(&content));
        button.add_css_class("nav-item");
        button.add_css_class(class);
        if *self.page.borrow() == page {
            button.add_css_class("active");
        }
        let ui = self.clone();
        button.connect_clicked(move |_| ui.go(page.clone()));
        button
    }

    fn render_sidebar(self: &Rc<Self>, account: &Account, containers: &Containers, today: &str) {
        let palette = self.palette();
        let lists = views::task_lists(account, today);
        clear(&self.sidebar_list);
        for (page, title, name) in LISTS {
            let count = match page {
                Page::Inbox => lists.inbox.len(),
                Page::Today => lists.today.len(),
                _ => 0,
            };
            let image = icon(name, palette.get(if name == "anytime" { "fg" } else { name }), 18);
            self.sidebar_list
                .append(&self.nav_item(page, &image, tr(title), count, "list"));
        }
        let divider = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        divider.add_css_class("sidebar-divider");
        self.sidebar_list.append(&divider);

        let project_item = |project: &Project, color: &str, nested: bool| {
            let progress = containers
                .progress_by_project
                .get(&project.id)
                .copied()
                .unwrap_or(0.0);
            let pie = progress_pie(progress, color, project.when == When::Someday);
            self.nav_item(
                Page::Project(project.id.clone()),
                &pie,
                &project.title,
                0,
                if nested { "project" } else { "loose" },
            )
        };
        for id in &containers.loose_projects {
            if let Some(project) = account.project(id) {
                self.sidebar_list
                    .append(&project_item(project, palette.get("accent"), false));
            }
        }
        for id in &containers.areas {
            let Some(area) = account.area(id) else { continue };
            let color = palette.area(area.color.as_deref()).to_string();
            let image = area_icon(area.icon.as_deref(), &color, 18);
            self.sidebar_list
                .append(&self.nav_item(Page::Area(id.clone()), &image, &area.title, 0, "area"));
            for project_id in containers.projects_by_area.get(id).into_iter().flatten() {
                if let Some(project) = account.project(project_id) {
                    let pie_color = if area.color.is_some() {
                        color.as_str()
                    } else {
                        palette.get("accent")
                    };
                    self.sidebar_list.append(&project_item(project, pie_color, true));
                }
            }
        }
    }

    /// Where a task lives, for the second line of its row.
    fn place_of(account: &Account, task: &Task) -> Option<String> {
        if let Some(project) = task.project_id.as_deref().and_then(|id| account.project(id)) {
            return Some(project.title.clone());
        }
        task.area_id
            .as_deref()
            .and_then(|id| account.area(id))
            .map(|a| a.title.clone())
    }

    fn task_row(
        self: &Rc<Self>,
        account: &Account,
        containers: &Containers,
        task: &Task,
        today: &str,
        show_place: bool,
        show_date: bool,
    ) -> gtk::Button {
        let palette = self.palette();
        let content = row_box(10);
        let check = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        check.add_css_class("check");
        check.set_valign(gtk::Align::Center);
        if !task.is_open() {
            check.add_css_class("done");
            check.append(&icon("check", palette.get("on_accent"), 12));
        }
        content.append(&check);

        let text = column(0);
        text.set_hexpand(true);
        text.set_valign(gtk::Align::Center);
        let title = label(&task.title, &["task-title"]);
        title.set_ellipsize(pango::EllipsizeMode::End);
        text.append(&title);
        if let Some(place) = show_place.then(|| Self::place_of(account, task)).flatten() {
            let sub = label(&place, &["task-sub"]);
            sub.set_ellipsize(pango::EllipsizeMode::End);
            text.append(&sub);
        }
        content.append(&text);

        let meta = row_box(8);
        meta.set_valign(gtk::Align::Center);
        let muted = palette.get("muted").to_string();
        for tag in task
            .tag_ids
            .iter()
            .filter_map(|id| account.tag(id))
            .filter(|t| !t.deleted)
        {
            meta.append(&label(&tag.title, &["chip"]));
        }
        if let Some(list) = containers.checklist_by_task.get(&task.id).filter(|l| l.total > 0) {
            let part = row_box(3);
            part.append(&icon("checklist", &muted, 14));
            part.append(&label(&format!("{}/{}", list.done, list.total), &["meta"]));
            meta.append(&part);
        }
        if let Some((_, time)) = misc::reminder_moment(task) {
            let part = row_box(3);
            part.append(&icon("bell", &muted, 13));
            part.append(&label(&time, &["meta"]));
            meta.append(&part);
        }
        if task.template_id.is_some() {
            meta.append(&icon("repeat", &muted, 13));
        }
        if let Some(minutes) = task.duration {
            meta.append(&label(&misc::format_duration(minutes, hour_unit()), &["meta"]));
        }
        if let Some(date) = task.when.date().filter(|_| show_date && task.is_open()) {
            meta.append(&label(&short_date(date, today), &["meta"]));
        }
        if let Some(deadline) = task.deadline.as_deref().filter(|_| task.is_open()) {
            let overdue = deadline <= today;
            let part = row_box(3);
            part.append(&icon(
                "flag",
                if overdue { palette.get("red") } else { &muted },
                12,
            ));
            let text = label(&short_date(deadline, today), &["meta"]);
            if overdue {
                text.add_css_class("overdue");
            }
            part.append(&text);
            meta.append(&part);
        }
        content.append(&meta);

        let button = gtk::Button::new();
        button.set_child(Some(&content));
        button.add_css_class("task-row");
        if !task.is_open() {
            button.add_css_class("done");
        }
        if self.open_task.borrow().as_deref() == Some(task.id.as_str()) {
            button.add_css_class("selected");
        }
        let (ui, id) = (self.clone(), task.id.clone());
        button.connect_clicked(move |_| {
            let same = ui.open_task.borrow().as_deref() == Some(id.as_str());
            *ui.open_task.borrow_mut() = if same { None } else { Some(id.clone()) };
            ui.render();
        });
        button
    }

    fn project_row(
        self: &Rc<Self>,
        account: &Account,
        containers: &Containers,
        project: &Project,
        date: Option<&str>,
        today: &str,
    ) -> gtk::Button {
        let palette = self.palette();
        let color = project
            .area_id
            .as_deref()
            .and_then(|id| account.area(id))
            .and_then(|a| a.color.as_deref())
            .map(|c| palette.area(Some(c)).to_string())
            .unwrap_or_else(|| palette.get("accent").to_string());
        let progress = if project.is_open() {
            containers
                .progress_by_project
                .get(&project.id)
                .copied()
                .unwrap_or(0.0)
        } else {
            1.0
        };
        let content = row_box(10);
        content.append(&progress_pie(progress, &color, project.when == When::Someday));
        let title = label(&project.title, &["task-title"]);
        title.set_hexpand(true);
        title.set_ellipsize(pango::EllipsizeMode::End);
        content.append(&title);
        if let Some(date) = date {
            content.append(&label(&short_date(date, today), &["meta"]));
        }
        let button = gtk::Button::new();
        button.set_child(Some(&content));
        button.add_css_class("task-row");
        if !project.is_open() {
            button.add_css_class("done");
        }
        let (ui, id) = (self.clone(), project.id.clone());
        button.connect_clicked(move |_| ui.go(Page::Project(id.clone())));
        button
    }

    fn heading(&self, text: &str, rule: bool, total: Option<i64>) -> gtk::Box {
        let heading = row_box(8);
        heading.add_css_class("section-heading");
        if rule {
            heading.add_css_class("rule");
        }
        let title = label(text, &[]);
        title.set_hexpand(true);
        heading.append(&title);
        if let Some(minutes) = total.filter(|m| *m > 0) {
            heading.append(&label(
                &misc::format_duration(minutes, hour_unit()),
                &["section-total"],
            ));
        }
        heading
    }

    fn empty_state(&self, title: &'static str, text: &'static str) {
        let state = column(4);
        state.add_css_class("empty-state");
        state.append(&label(tr(title), &["empty-title"]));
        let sentence = label(tr(text), &["empty-text"]);
        sentence.set_wrap(true);
        flexible(&sentence);
        state.append(&sentence);
        self.content.append(&state);
    }

    fn render_content(self: &Rc<Self>, account: &Account, containers: &Containers, today: &str) {
        clear(&self.content);
        clear(&self.crumb);
        let page = self.page.borrow().clone();
        let tasks: HashMap<&str, &Task> = account.tasks.iter().map(|t| (t.id.as_str(), t)).collect();
        let row = |id: &String, place: bool, date: bool| {
            tasks
                .get(id.as_str())
                .map(|task| self.task_row(account, containers, task, today, place, date))
        };
        let title = |text: &str| {
            let title = label(text, &["page-title"]);
            title.set_wrap(true);
            self.content.append(&title);
        };
        let lists = views::task_lists(account, today);
        let projects = views::project_lists(account, today);

        match &page {
            Page::Inbox => {
                title(tr("Inbox"));
                lists
                    .inbox
                    .iter()
                    .filter_map(|id| row(id, false, true))
                    .for_each(|r| self.content.append(&r));
                if lists.inbox.is_empty() {
                    self.empty_state(
                        "Your Inbox is empty",
                        "What you capture without a place lands here first.",
                    );
                }
            }
            Page::Today => {
                title(tr("Today"));
                let total = misc::total_duration(
                    lists
                        .today
                        .iter()
                        .filter_map(|id| tasks.get(id.as_str()))
                        .map(|t| t.duration),
                );
                let mut sub = date_words_long(today);
                if total > 0 {
                    sub.push_str(&format!(" · {}", misc::format_duration(total, hour_unit())));
                }
                self.content.append(&label(&sub, &["page-sub"]));
                for id in &projects.today {
                    if let Some(project) = account.project(id) {
                        self.content
                            .append(&self.project_row(account, containers, project, None, today));
                    }
                }
                let of_part = |part: Option<&str>| -> Vec<&Task> {
                    lists
                        .today
                        .iter()
                        .filter_map(|id| tasks.get(id.as_str()).copied())
                        // Only a task planned for a day has a daypart that counts.
                        .filter(|t| t.daypart.as_deref().filter(|_| t.when.date().is_some()) == part)
                        .collect()
                };
                for task in of_part(None) {
                    self.content
                        .append(&self.task_row(account, containers, task, today, true, false));
                }
                for (part, name) in [
                    ("morning", "Morning"),
                    ("afternoon", "Afternoon"),
                    ("evening", "Evening"),
                ] {
                    let group = of_part(Some(part));
                    if group.is_empty() {
                        continue;
                    }
                    let total = misc::total_duration(group.iter().map(|t| t.duration));
                    self.content.append(&self.heading(tr(name), true, Some(total)));
                    for task in group {
                        self.content
                            .append(&self.task_row(account, containers, task, today, true, false));
                    }
                }
                if lists.today.is_empty() && projects.today.is_empty() {
                    self.empty_state(
                        "Nothing planned for today",
                        "Plan a task for today, or pick one from Anytime.",
                    );
                }
            }
            Page::Upcoming => {
                title(tr("Upcoming"));
                let mut days: Vec<&str> = lists
                    .upcoming
                    .iter()
                    .chain(&projects.upcoming)
                    .map(|d| d.date.as_str())
                    .collect();
                days.sort_unstable();
                days.dedup();
                for day in days {
                    self.content
                        .append(&self.heading(&date_words(day, today), true, None));
                    for dated in projects.upcoming.iter().filter(|d| d.date == day) {
                        if let Some(project) = account.project(&dated.id) {
                            self.content
                                .append(&self.project_row(account, containers, project, None, today));
                        }
                    }
                    for dated in lists.upcoming.iter().filter(|d| d.date == day) {
                        if let Some(r) = row(&dated.id, true, false) {
                            self.content.append(&r);
                        }
                    }
                }
                if lists.upcoming.is_empty() && projects.upcoming.is_empty() {
                    self.empty_state(
                        "Nothing planned",
                        "Tasks with a later date show up here, day by day.",
                    );
                }
            }
            Page::Anytime => {
                title(tr("Anytime"));
                lists
                    .anytime
                    .iter()
                    .filter_map(|id| row(id, true, false))
                    .for_each(|r| self.content.append(&r));
                if lists.anytime.is_empty() {
                    self.empty_state(
                        "Nothing available right now",
                        "Tasks you can start at any time show up here.",
                    );
                }
            }
            Page::Someday => {
                title(tr("Someday"));
                for id in &projects.someday {
                    if let Some(project) = account.project(id) {
                        self.content
                            .append(&self.project_row(account, containers, project, None, today));
                    }
                }
                lists
                    .someday
                    .iter()
                    .filter_map(|id| row(id, true, false))
                    .for_each(|r| self.content.append(&r));
                if lists.someday.is_empty() && projects.someday.is_empty() {
                    self.empty_state(
                        "Nothing for someday",
                        "Park ideas here that you do not want to commit to yet.",
                    );
                }
            }
            Page::Logbook => {
                title(tr("Logbook"));
                // Tasks and projects together, newest first, a heading per day.
                let mut entries: Vec<(String, gtk::Button)> = vec![];
                for id in &lists.logbook {
                    if let (Some(task), Some(r)) = (tasks.get(id.as_str()), row(id, true, false)) {
                        entries.push((task.completed_at.clone().unwrap_or_default(), r));
                    }
                }
                for id in &projects.logbook {
                    if let Some(project) = account.project(id) {
                        let r = self.project_row(account, containers, project, None, today);
                        entries.push((project.completed_at.clone().unwrap_or_default(), r));
                    }
                }
                entries.sort_by(|a, b| b.0.cmp(&a.0));
                let mut last_day = String::new();
                for (completed_at, r) in &entries {
                    let day = day_of_instant(completed_at);
                    if day != last_day {
                        self.content
                            .append(&self.heading(&date_words(&day, today), true, None));
                        last_day = day;
                    }
                    self.content.append(r);
                }
                if entries.is_empty() {
                    self.empty_state("Nothing completed yet", "What you complete is kept here.");
                }
            }
            Page::Project(id) => {
                let Some(project) = account.project(id) else {
                    return;
                };
                if let Some(area) = project
                    .area_id
                    .as_deref()
                    .and_then(|a| account.area(a))
                    .filter(|a| !a.deleted)
                {
                    let crumb = gtk::Button::with_label(&format!("{} ›", area.title));
                    crumb.add_css_class("button-quiet");
                    crumb.add_css_class("crumb");
                    let (ui, area_id) = (self.clone(), area.id.clone());
                    crumb.connect_clicked(move |_| ui.go(Page::Area(area_id.clone())));
                    self.crumb.append(&crumb);
                }
                title(&project.title);
                if !project.notes.is_empty() {
                    let notes = label(&project.notes, &["page-notes"]);
                    notes.set_wrap(true);
                    notes.set_selectable(true);
                    self.content.append(&notes);
                }
                let all: Vec<&Task> = containers
                    .tasks_by_project
                    .get(id)
                    .into_iter()
                    .flatten()
                    .filter_map(|t| tasks.get(t.as_str()).copied())
                    .collect();
                let headings = containers
                    .headings_by_project
                    .get(id)
                    .cloned()
                    .unwrap_or_default();
                let known = |t: &Task| t.heading_id.as_ref().filter(|h| headings.contains(h)).cloned();
                for task in all.iter().filter(|t| t.is_open() && known(t).is_none()) {
                    self.content
                        .append(&self.task_row(account, containers, task, today, false, true));
                }
                for heading_id in &headings {
                    let Some(heading) = account.headings.iter().find(|h| &h.id == heading_id) else {
                        continue;
                    };
                    self.content.append(&self.heading(&heading.title, true, None));
                    for task in all
                        .iter()
                        .filter(|t| t.is_open() && known(t).as_ref() == Some(heading_id))
                    {
                        self.content
                            .append(&self.task_row(account, containers, task, today, false, true));
                    }
                }
                self.completed_section(account, containers, &all, today);
                if all.is_empty() && headings.is_empty() {
                    self.empty_state("No tasks yet", "Tasks in this project show up here.");
                }
            }
            Page::Area(id) => {
                let Some(area) = account.area(id) else { return };
                title(&area.title);
                let area_projects = containers.projects_by_area.get(id).cloned().unwrap_or_default();
                for project_id in &area_projects {
                    if let Some(project) = account.project(project_id) {
                        let date = project.when.date();
                        self.content
                            .append(&self.project_row(account, containers, project, date, today));
                    }
                }
                let all: Vec<&Task> = containers
                    .tasks_by_area
                    .get(id)
                    .into_iter()
                    .flatten()
                    .filter_map(|t| tasks.get(t.as_str()).copied())
                    .collect();
                for task in all.iter().filter(|t| t.is_open()) {
                    self.content
                        .append(&self.task_row(account, containers, task, today, false, true));
                }
                self.completed_section(account, containers, &all, today);
                if all.is_empty() && area_projects.is_empty() {
                    self.empty_state(
                        "Nothing in this area yet",
                        "Projects and tasks in this area stay together here.",
                    );
                }
            }
        }
    }

    /// The completed and canceled tasks of a container, newest first.
    fn completed_section(
        self: &Rc<Self>,
        account: &Account,
        containers: &Containers,
        all: &[&Task],
        today: &str,
    ) {
        let mut done: Vec<&&Task> = all.iter().filter(|t| !t.is_open()).collect();
        if done.is_empty() {
            return;
        }
        done.sort_by(|a, b| b.completed_at.cmp(&a.completed_at));
        self.content.append(&self.heading(tr("Completed"), false, None));
        for task in done {
            self.content
                .append(&self.task_row(account, containers, task, today, false, false));
        }
    }

    fn render_panel(self: &Rc<Self>, account: &Account, today: &str) {
        let open = self.open_task.borrow().clone();
        let Some(task) = open
            .as_deref()
            .and_then(|id| account.task(id))
            .filter(|t| !t.deleted)
        else {
            *self.open_task.borrow_mut() = None;
            self.panel.set_reveal_child(false);
            return;
        };
        let palette = self.palette();
        clear(&self.panel_body);

        // The head says where the task lives: project › heading, or area.
        let mut place = Self::place_of(account, task).unwrap_or_default();
        if let Some(heading) = task
            .heading_id
            .as_deref()
            .and_then(|id| account.headings.iter().find(|h| h.id == id))
        {
            place.push_str(&format!(" › {}", heading.title));
        }
        self.panel_crumb.set_text(&place);

        let head = row_box(10);
        let check = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        check.add_css_class("check");
        check.set_valign(gtk::Align::Start);
        check.set_margin_top(3);
        if !task.is_open() {
            check.add_css_class("done");
        }
        head.append(&check);
        let title = label(&task.title, &["panel-title"]);
        title.set_wrap(true);
        title.set_selectable(true);
        flexible(&title);
        head.append(&title);
        self.panel_body.append(&head);

        if !task.notes.is_empty() {
            let notes = label(&task.notes, &["panel-notes"]);
            notes.set_wrap(true);
            flexible(&notes);
            notes.set_selectable(true);
            self.panel_body.append(&notes);
        }

        let field = |name: &str, value: &str| {
            let row = row_box(8);
            row.add_css_class("field-row");
            let name = label(tr_dynamic(name), &["field-label"]);
            name.set_valign(gtk::Align::Start);
            row.append(&name);
            let value = label(value, &[]);
            value.set_wrap(true);
            flexible(&value);
            row.append(&value);
            self.panel_body.append(&row);
        };
        let when = match &task.when {
            When::Inbox => tr("Inbox").to_string(),
            When::Anytime => tr("Anytime").to_string(),
            When::Someday => tr("Someday").to_string(),
            When::Date(date) => date_words(date, today),
        };
        match task.status.as_str() {
            "open" => field("When", &when),
            status => {
                let name = if status == "canceled" {
                    "Canceled"
                } else {
                    "Completed"
                };
                let day = task
                    .completed_at
                    .as_deref()
                    .map(day_of_instant)
                    .unwrap_or_default();
                field(name, &date_words(&day, today));
            }
        }
        if let Some(part) = task.daypart.as_deref().filter(|_| task.when.date().is_some()) {
            let name = match part {
                "morning" => "Morning",
                "afternoon" => "Afternoon",
                _ => "Evening",
            };
            field("Daypart", tr_dynamic(name));
        }
        if let Some(deadline) = task.deadline.as_deref() {
            field("Deadline", &date_words(deadline, today));
        }
        if let Some(minutes) = task.duration {
            field("Duration", &misc::format_duration(minutes, hour_unit()));
        }
        if let Some(reminder) = task.reminder.as_ref().filter(|_| task.when.date().is_some()) {
            let text = match reminder.days_before {
                0 => reminder.time.clone(),
                1 => tr("1 day before, {time}").replace("{time}", &reminder.time),
                n => tr("{n} days before, {time}")
                    .replace("{n}", &n.to_string())
                    .replace("{time}", &reminder.time),
            };
            field("Reminder", &text);
        }
        let template = task
            .template_id
            .as_deref()
            .and_then(|id| account.task(id))
            .filter(|t| !t.deleted);
        if let Some(text) = template.and_then(describe_repeat) {
            field("Repeat", &text);
        }
        let tags: Vec<&str> = task
            .tag_ids
            .iter()
            .filter_map(|id| account.tag(id))
            .filter(|t| !t.deleted)
            .map(|t| t.title.as_str())
            .collect();
        if !tags.is_empty() {
            let row = row_box(8);
            row.add_css_class("field-row");
            row.append(&label(tr("Tags"), &["field-label"]));
            let chips = row_box(6);
            for tag in tags {
                chips.append(&label(tag, &["chip"]));
            }
            row.append(&chips);
            self.panel_body.append(&row);
        }

        let items = account.checklist_of(&task.id);
        if !items.is_empty() {
            self.panel_body
                .append(&self.heading(tr("Checklist"), false, None));
            for item in items {
                let row = row_box(10);
                row.add_css_class("field-row");
                let box_ = gtk::Box::new(gtk::Orientation::Horizontal, 0);
                box_.add_css_class("check");
                box_.add_css_class("small");
                box_.set_valign(gtk::Align::Center);
                if item.done {
                    box_.add_css_class("done");
                    box_.append(&icon("check", palette.get("on_accent"), 10));
                }
                row.append(&box_);
                let text = label(&item.title, if item.done { &["item-done"] } else { &[] });
                text.set_wrap(true);
                flexible(&text);
                row.append(&text);
                self.panel_body.append(&row);
            }
        }
        self.panel.set_reveal_child(true);
    }
}

/// `tr` for a name that is one of a few known words.
fn tr_dynamic(name: &str) -> &'static str {
    const WORDS: [&str; 14] = [
        "When",
        "Deadline",
        "Daypart",
        "Duration",
        "Reminder",
        "Repeat",
        "Tags",
        "Checklist",
        "Notes",
        "Canceled",
        "Completed",
        "Morning",
        "Afternoon",
        "Evening",
    ];
    WORDS.iter().find(|w| **w == name).map(|w| tr(w)).unwrap_or("")
}

/// Today's date in full, for under the title of Today.
fn date_words_long(today: &str) -> String {
    local_date(today)
        .and_then(|d| d.format("%A %-d %B").ok())
        .map(String::from)
        .unwrap_or_else(|| today.to_string())
}

fn icon_button(name: &str, tooltip: &str, palette: &Palette) -> gtk::Button {
    let button = gtk::Button::new();
    button.set_child(Some(&icon(name, palette.get("muted"), 18)));
    button.add_css_class("icon-button");
    button.set_tooltip_text(Some(tooltip));
    button.set_valign(gtk::Align::Center);
    button
}

fn pane_head() -> gtk::Box {
    let head = row_box(8);
    head.add_css_class("pane-head");
    head
}

fn entry(placeholder: &str, purpose: gtk::InputPurpose) -> gtk::Entry {
    let entry = gtk::Entry::new();
    entry.set_placeholder_text(Some(placeholder));
    entry.set_input_purpose(purpose);
    entry.add_css_class("field");
    entry
}

fn build_signin() -> (gtk::Box, SignIn) {
    let form = |title: &str, text: &str| {
        let form = column(12);
        form.set_width_request(320);
        form.set_halign(gtk::Align::Center);
        form.set_valign(gtk::Align::Center);
        form.append(&label(title, &["signin-title"]));
        let text = label(text, &["signin-text"]);
        text.set_wrap(true);
        text.set_max_width_chars(36);
        form.append(&text);
        form
    };
    let primary = |text: &str| {
        let button = gtk::Button::with_label(text);
        button.add_css_class("button-primary");
        button
    };

    let password_form = form("Dingen", tr("Sign in to your Dingen server"));
    let server = entry(tr("Server"), gtk::InputPurpose::Url);
    let email = entry(tr("Email"), gtk::InputPurpose::Email);
    let password = gtk::PasswordEntry::new();
    password.set_placeholder_text(Some(tr("Password")));
    password.set_show_peek_icon(true);
    password.add_css_class("field");
    let error = label("", &["signin-error"]);
    error.set_wrap(true);
    let submit = primary(tr("Sign in"));
    password_form.append(&server);
    password_form.append(&email);
    password_form.append(&password);
    password_form.append(&error);
    password_form.append(&submit);

    let code_form = form(
        "Dingen",
        tr("Enter the code from your authenticator app, or a recovery code"),
    );
    let code = entry(tr("Code"), gtk::InputPurpose::FreeForm);
    let code_error = label("", &["signin-error"]);
    let verify = primary(tr("Verify"));
    let back = gtk::Button::with_label(tr("Back"));
    back.add_css_class("button-quiet");
    code_form.append(&code);
    code_form.append(&code_error);
    code_form.append(&verify);
    code_form.append(&back);

    let stack = gtk::Stack::new();
    stack.add_named(&password_form, Some("password"));
    stack.add_named(&code_form, Some("code"));
    stack.set_vexpand(true);
    let handle = gtk::WindowHandle::new();
    let controls = row_box(0);
    let spacer = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    spacer.set_hexpand(true);
    controls.append(&spacer);
    controls.append(&window_controls());
    controls.set_height_request(48);
    handle.set_child(Some(&controls));
    let page = column(0);
    page.append(&handle);
    page.append(&stack);

    let back_stack = stack.clone();
    back.connect_clicked(move |_| back_stack.set_visible_child_name("password"));
    (
        page,
        SignIn {
            stack,
            server,
            email,
            password,
            code,
            error,
            code_error,
            submit,
            verify,
        },
    )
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
    let status_label = label("", &[]);
    flexible(&status_label);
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
    sheet_content.append(&label(
        &format!("Dingen {}", env!("CARGO_PKG_VERSION")),
        &["sheet-text"],
    ));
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

    let foot = row_box(8);
    foot.add_css_class("sidebar-foot");
    foot.append(&status_dot);
    foot.append(&status_label);
    foot.append(&settings);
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
        crumb,
        content,
        content_scroll,
        panel,
        panel_crumb,
        panel_body,
        account_label,
        signin,
    });

    // Signing in.
    let submit = {
        let ui = ui.clone();
        move || {
            let s = &ui.signin;
            let (server, email, password) = (s.server.text(), s.email.text(), s.password.text());
            if server.trim().is_empty() || email.trim().is_empty() || password.is_empty() {
                return;
            }
            s.error.set_text("");
            s.submit.set_sensitive(false);
            ui.send(Command::SignIn {
                server: server.trim().into(),
                email: email.trim().into(),
                password: password.into(),
            });
        }
    };
    let on_submit = submit.clone();
    ui.signin.submit.connect_clicked(move |_| on_submit());
    let on_submit = submit.clone();
    ui.signin.password.connect_activate(move |_| on_submit());
    let next = ui.signin.email.clone();
    ui.signin.server.connect_activate(move |_| {
        next.grab_focus();
    });
    let next = ui.signin.password.clone();
    ui.signin.email.connect_activate(move |_| {
        next.grab_focus();
    });
    let verify = {
        let ui = ui.clone();
        move || {
            let code = ui.signin.code.text();
            if code.trim().is_empty() {
                return;
            }
            ui.signin.verify.set_sensitive(false);
            ui.send(Command::TwoStep { code: code.into() });
        }
    };
    let on_verify = verify.clone();
    ui.signin.verify.connect_clicked(move |_| on_verify());
    ui.signin.code.connect_activate(move |_| verify());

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
}
