//! Dingen for Linux.

mod activity;
mod agents;
mod background;
mod edit;
mod i18n;
mod icons;
mod layout;
mod linger;
mod linkify;
mod lists;
mod prefs;
mod reminders;
mod session;
mod sound;
mod sync_timing;
mod theme;
mod ui;
mod worker;

use gtk::prelude::*;
use gtk::{gio, glib};

pub const APP_ID: &str = "io.github.kleijnict.Dingen";

/// The application id. Debug builds take `DINGEN_APP_ID` when it is set, so a
/// test run is a separate application: it never reaches an installed Dingen
/// that is running (over D-Bus), and window rules can tell the two apart.
fn app_id() -> String {
    #[cfg(debug_assertions)]
    if let Ok(id) = std::env::var("DINGEN_APP_ID") {
        if gio::Application::id_is_valid(&id) {
            return id;
        }
    }
    APP_ID.to_string()
}

fn main() -> glib::ExitCode {
    // `dingen --version` answers without starting the app.
    if std::env::args().nth(1).as_deref() == Some("--version") {
        println!("Dingen {}", env!("CARGO_PKG_VERSION"));
        return glib::ExitCode::SUCCESS;
    }
    let app = adw::Application::builder()
        .application_id(app_id())
        .flags(gio::ApplicationFlags::HANDLES_OPEN)
        .build();
    // `dingen dingen://task/<id>` (a link to a task) opens the task.
    app.connect_open(|app, files, _| {
        match app.windows().first() {
            Some(window) => window.present(),
            None => ui::build(app, true),
        }
        for file in files {
            if let Some(id) = ui::task_of_link(&file.uri()) {
                app.activate_action("open-task", Some(&id.to_variant()));
            }
        }
    });
    // `--background` (from the autostart entry) starts without the window.
    let mut args: Vec<String> = std::env::args().collect();
    let background = args.iter().any(|a| a == "--background");
    args.retain(|a| a != "--background");
    let first = std::cell::Cell::new(true);
    app.connect_activate(move |app| {
        // One window: a second launch brings it back, also from the background.
        if let Some(window) = app.windows().first() {
            window.present();
            return;
        }
        ui::build(app, !(background && first.replace(false)));
    });
    let quit = gio::SimpleAction::new("quit", None);
    let handle = app.clone();
    quit.connect_activate(move |_, _| handle.quit());
    app.add_action(&quit);
    app.set_accels_for_action("app.quit", &["<Control>q"]);
    app.set_accels_for_action("win.sync", &["<Control>r", "F5"]);
    app.set_accels_for_action("win.search", &["<Control>f"]);
    app.set_accels_for_action("win.settings", &["<Control>comma"]);
    app.run_with_args(&args)
}
