//! Dingen for Linux.

mod edit;
mod i18n;
mod icons;
mod layout;
mod linkify;
mod lists;
mod prefs;
mod reminders;
mod session;
mod theme;
mod ui;
mod worker;

use gtk::prelude::*;
use gtk::{gio, glib};

pub const APP_ID: &str = "io.github.kleijnict.Dingen";

fn main() -> glib::ExitCode {
    let app = adw::Application::builder()
        .application_id(APP_ID)
        .flags(gio::ApplicationFlags::HANDLES_OPEN)
        .build();
    // `dingen dingen://task/<id>` (a link to a task) opens the task.
    app.connect_open(|app, files, _| {
        if app.active_window().is_none() {
            ui::build(app);
        }
        for file in files {
            if let Some(id) = ui::task_of_link(&file.uri()) {
                app.activate_action("open-task", Some(&id.to_variant()));
            }
        }
    });
    app.connect_activate(|app| {
        // One window: a second launch brings it forward.
        if let Some(window) = app.active_window() {
            window.present();
            return;
        }
        ui::build(app);
    });
    let quit = gio::SimpleAction::new("quit", None);
    let handle = app.clone();
    quit.connect_activate(move |_, _| handle.quit());
    app.add_action(&quit);
    app.set_accels_for_action("app.quit", &["<Control>q"]);
    app.set_accels_for_action("win.sync", &["<Control>r", "F5"]);
    app.set_accels_for_action("win.search", &["<Control>f"]);
    app.set_accels_for_action("win.settings", &["<Control>comma"]);
    app.run()
}
