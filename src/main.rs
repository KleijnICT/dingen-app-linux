//! Dingen for Linux.

mod activity;
mod agents;
mod background;
mod child;
mod cli;
mod edit;
mod i18n;
mod icons;
mod layout;
mod linger;
mod linkify;
mod lists;
mod migrate;
mod prefs;
mod reminders;
mod session;
mod shortcut;
mod sound;
mod sync_timing;
mod theme;
mod ui;
mod undo;
mod update;
mod worker;
mod worker_link;

use gtk::prelude::*;
use gtk::{gio, glib};

pub const APP_ID: &str = "app.dingen.client";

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
    // Restarted after an update: the old Dingen first lets go (update.rs).
    update::wait_for_predecessor();
    let app = adw::Application::builder()
        .application_id(app_id())
        .flags(gio::ApplicationFlags::HANDLES_OPEN | gio::ApplicationFlags::HANDLES_COMMAND_LINE)
        .build();
    // Once, in the process that runs the app: the move from the old
    // application id (migrate.rs).
    app.connect_startup(|app| {
        let id = app.application_id().map(|id| id.to_string()).unwrap_or_default();
        for step in migrate::run(&id) {
            eprintln!("dingen: {step}");
        }
    });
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
    // Every start comes here, in the one process that runs the app (a second
    // start hands its arguments over D-Bus): a plain start or a link, or a
    // command for other programs (`cli`, docs/cli.md), whose answer is
    // printed by the process that was started.
    app.connect_command_line(|app, line| {
        let args: Vec<String> = line
            .arguments()
            .iter()
            .skip(1)
            .map(|a| a.to_string_lossy().into_owned())
            .collect();
        let code = match cli::parse(&args) {
            Some(Err(usage)) => {
                line.printerr_literal(&format!("{usage}\n"));
                cli::EXIT_USAGE
            }
            Some(Ok(cli::Command::AddStdin { notes, when })) => {
                // Answered when stdin has been read (`cli::add_stdin`).
                cli::add_stdin(app, line, notes, when);
                cli::EXIT_OK
            }
            Some(Ok(command)) => cli::run(app, command, &|text: &str| line.print_literal(text)),
            None => {
                let links: Vec<gio::File> = args
                    .iter()
                    .filter(|a| a.starts_with("dingen://"))
                    .map(|a| gio::File::for_uri(a))
                    .collect();
                if !links.is_empty() {
                    app.open(&links, "");
                } else if args.iter().any(|a| a == "--background") && app.windows().is_empty() {
                    // From the autostart entry: running, without the window.
                    ui::build(app, false);
                } else {
                    app.activate();
                }
                cli::EXIT_OK
            }
        };
        glib::ExitCode::from(code as u8)
    });
    app.connect_activate(|app| {
        // One window: a second launch brings it back, also from the background.
        match app.windows().first() {
            Some(window) => window.present(),
            None => ui::build(app, true),
        }
    });
    let quit = gio::SimpleAction::new("quit", None);
    let handle = app.clone();
    quit.connect_activate(move |_, _| ui::quit(&handle));
    app.add_action(&quit);
    app.set_accels_for_action("app.quit", &["<Control>q"]);
    app.set_accels_for_action("win.sync", &["<Control>r", "F5"]);
    app.set_accels_for_action("win.search", &["<Control>f"]);
    app.set_accels_for_action("win.settings", &["<Control>comma"]);
    let code = app.run();
    // A local `add --stdin` ends after its handler returned.
    match cli::late_exit() {
        Some(late) => glib::ExitCode::from(late as u8),
        None => code,
    }
}
