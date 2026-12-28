//! The settings window, like the web app's: a dialog over the app with a
//! tab per subject on the left. Each tab is a function in its own file, so
//! the parts of the app fill their own tab.

use super::*;

mod about;
mod account;
mod admin;
mod agents;
mod calendars;
mod data;
mod general;
mod tags;

/// The tabs, in the web app's order: id, label, icon, administrators only.
/// The tabs a local profile does not show: they need a server
/// (spec/standalone.md §3).
const SERVER_TABS: [&str; 3] = ["agents", "calendars", "admin"];

const TABS: [(&str, &str, &str, bool); 8] = [
    ("general", "General", "settings", false),
    ("account", "Account", "user-round", false),
    ("agents", "Agents", "bot", false),
    ("tags", "Tags", "tags", false),
    ("calendars", "Calendars", "calendar-days", false),
    ("data", "Data", "arrow-down-up", false),
    ("admin", "Administration", "shield-check", true),
    ("about", "About", "info", false),
];

/// A titled part of a tab.
pub(super) fn group(title: &str) -> gtk::Box {
    let group = column(8);
    group.add_css_class("settings-group");
    group.append(&label(title, &["settings-group-title"]));
    group
}

/// A line of muted text in a tab.
/// A line under a form: an error in red, else muted; nothing hides it.
pub(super) fn say(label: &gtk::Label, text: Option<&str>, error: bool) {
    label.set_text(text.unwrap_or_default());
    label.set_visible(text.is_some());
    if error {
        label.add_css_class("signin-error");
        label.remove_css_class("settings-hint");
    } else {
        label.add_css_class("settings-hint");
        label.remove_css_class("signin-error");
    }
}

pub(super) fn hint(text: &str) -> gtk::Label {
    let hint = label(text, &["settings-hint"]);
    hint.set_wrap(true);
    hint.set_max_width_chars(60);
    hint
}

/// An error answer of the server, in words.
pub(super) fn error_text(error: &dingen_core::api::ApiError) -> String {
    use dingen_core::api::ApiError;
    match error {
        ApiError::Unreachable(_) => tr("The server could not be reached.").to_string(),
        ApiError::Unauthorized => tr("Your session has ended. Sign in again.").to_string(),
        ApiError::Refused { error, .. } => {
            let text = match error.as_str() {
                "invalid_credentials" => "The current password is not correct.",
                "invalid_code" => "That code is not correct. Try the newest one from the app.",
                "too_many_attempts" => "Too many attempts. Try again in fifteen minutes.",
                "invalid_body" => "Check what you filled in.",
                _ => "",
            };
            if text.is_empty() {
                tr("Something went wrong ({code}).").replace("{code}", error)
            } else {
                tr(text).to_string()
            }
        }
        ApiError::Outdated { message } => message.clone(),
    }
}

impl Ui {
    /// Opens the settings window on a tab (General by default).
    pub(super) fn open_settings(self: &Rc<Self>, tab: Option<&str>) {
        if self.session.borrow().is_none() {
            return;
        }
        let dialog = adw::Dialog::new();
        dialog.add_css_class("settings-dialog");
        dialog.set_content_width(780);
        dialog.set_content_height(580);
        dialog.set_title(tr("Settings"));
        let root = row_box(0);
        let tabs = column(2);
        tabs.add_css_class("settings-tabs");
        let side = column(0);
        let head = pane_head();
        head.append(&label(tr("Settings"), &["pane-title"]));
        side.append(&head);
        side.append(&tabs);
        side.add_css_class("settings-side");
        root.append(&side);
        let main = column(0);
        main.set_hexpand(true);
        let main_head = pane_head();
        let title = label("", &["pane-title"]);
        title.set_hexpand(true);
        main_head.append(&title);
        let close = icon_button("x", tr("Close"), &self.palette());
        close.set_widget_name("settings:close");
        let d = dialog.clone();
        close.connect_clicked(move |_| {
            d.close();
        });
        main_head.append(&close);
        main.append(&main_head);
        let body = column(0);
        body.add_css_class("settings-body");
        let scroll = gtk::ScrolledWindow::builder()
            .hscrollbar_policy(gtk::PolicyType::Never)
            .vexpand(true)
            .child(&body)
            .build();
        main.append(&scroll);
        root.append(&main);
        dialog.set_child(Some(&root));

        let current = Rc::new(RefCell::new(tab.unwrap_or("general").to_string()));
        let show = {
            let (ui, tabs, body, title, current) = (
                self.clone(),
                tabs.clone(),
                body.clone(),
                title.clone(),
                current.clone(),
            );
            Rc::new(move |id: &str| {
                *current.borrow_mut() = id.to_string();
                clear(&body);
                let name = TABS.iter().find(|t| t.0 == id).map(|t| t.1).unwrap_or("General");
                let name = if id == "account" && ui.is_local() {
                    "No server"
                } else {
                    name
                };
                title.set_text(tr(name));
                let mut child = tabs.first_child();
                while let Some(button) = child {
                    if button.widget_name() == format!("settings:{id}") {
                        button.add_css_class("active");
                    } else {
                        button.remove_css_class("active");
                    }
                    child = button.next_sibling();
                }
                let content = match id {
                    "account" => account::tab(&ui),
                    "tags" => tags::tab(&ui),
                    "about" => about::tab(&ui),
                    "calendars" => calendars::tab(&ui),
                    "agents" => agents::tab(&ui),
                    "data" => data::tab(&ui),
                    "admin" => admin::tab(&ui),
                    _ => general::tab(&ui),
                };
                body.append(&content);
            })
        };
        let palette = self.palette();
        let local = self.is_local();
        let fill_tabs = {
            let (tabs, show, palette) = (tabs.clone(), show.clone(), palette.clone());
            move |admin: bool| {
                clear(&tabs);
                for (id, name, image, admin_only) in TABS {
                    if admin_only && !admin {
                        continue;
                    }
                    if local && SERVER_TABS.contains(&id) {
                        continue;
                    }
                    let content = row_box(10);
                    content.append(&icon(image, palette.get("muted"), 16));
                    // A local profile shows No server in place of the account.
                    let name = if local && id == "account" {
                        "No server"
                    } else {
                        name
                    };
                    content.append(&label(tr(name), &[]));
                    let button = gtk::Button::new();
                    button.set_child(Some(&content));
                    button.add_css_class("nav-item");
                    button.set_widget_name(&format!("settings:{id}"));
                    let show = show.clone();
                    button.connect_clicked(move |_| show(id));
                    tabs.append(&button);
                }
            }
        };
        let admin = self
            .me
            .borrow()
            .as_ref()
            .is_some_and(|me| me["user"]["isAdmin"] == serde_json::json!(true));
        fill_tabs(admin);
        show(tab.unwrap_or("general"));
        // Who is signed in, fresh: Administration shows for an administrator.
        let ui = self.clone();
        self.rest(
            |api| api.me_full(),
            move |result| {
                if let Ok(me) = result {
                    let admin = me["user"]["isAdmin"] == serde_json::json!(true);
                    *ui.me.borrow_mut() = Some(me);
                    fill_tabs(admin);
                    let tab = current.borrow().clone();
                    show(&tab);
                }
            },
        );
        dialog.present(Some(&self.window));
    }
}
