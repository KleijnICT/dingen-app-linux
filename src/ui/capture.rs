//! Quick entry: a small drawer at the top of the screen, as Things has it and
//! as Omarchy's Quake console drops down. `dingen capture` (and the shortcut
//! of Settings > General) opens it in the running app, also when its window
//! is closed; when Dingen does not run, it starts in the background for it.
//!
//! Enter saves the task (in the Inbox, or at the When chosen) and keeps the
//! drawer open for the next one; Escape, or Enter on an empty title, closes
//! it. It writes to the replica like everything else, so it works offline.
//!
//! The drawer is an ordinary window with a fixed title. On Hyprland the app
//! gives it a named window rule just before it opens (`hyprctl eval`):
//! floating, pinned to every workspace, centred at the top, sliding down. No
//! layer-shell library is linked (the released build is made on a system
//! that does not have one), and nothing is written to the user's
//! configuration for it. Elsewhere it is a small centred window.

use super::*;
use crate::cli::{AddWhen, NewTask};

/// The drawer's title: Hyprland's rule finds it by this, so it is not
/// translated (the accessible name is).
pub const TITLE: &str = "Dingen Quick Entry";

thread_local! {
    static DRAWER: RefCell<Option<gtk::Window>> = const { RefCell::new(None) };
}

/// Opens the drawer (or brings it back with its title selected).
pub fn show(app: &adw::Application) {
    if current().is_none() {
        // Not running yet: the app in the background, without its window.
        build(app, false);
    }
    if let Some(window) = DRAWER.with(|d| d.borrow().clone()) {
        window.present();
        return;
    }
    place_on_hyprland(&app.application_id().unwrap_or_default());
    let window = drawer(app);
    DRAWER.with(|d| *d.borrow_mut() = Some(window.clone()));
    window.present();
}

/// The drawer, while it is open.
#[cfg(debug_assertions)]
pub fn open() -> Option<gtk::Window> {
    DRAWER.with(|d| d.borrow().clone())
}

/// The Hyprland rule for the drawer, as Lua for `hyprctl eval`. Named, so
/// setting it again replaces it; a config reload drops it, and the next
/// opening sets it again.
pub fn hyprland_rule(app_id: &str) -> String {
    let class = app_id.replace('.', "\\\\.");
    format!(
        "hl.window_rule({{ name = \"dingen-quick-entry\", enabled = true, \
         match = {{ class = \"^{class}$\", title = \"^{TITLE}$\" }}, \
         float = true, pin = true, \
         move = {{ \"((monitor_w-window_w)/2)\", \"(monitor_h*0.05)\" }}, \
         animation = \"slide top\" }})"
    )
}

fn place_on_hyprland(app_id: &str) {
    if std::env::var_os("HYPRLAND_INSTANCE_SIGNATURE").is_none() {
        return;
    }
    // Quick (a local socket); without hyprctl, or past its limit, the
    // drawer still opens, where Hyprland puts it.
    let mut command = std::process::Command::new("hyprctl");
    command.arg("eval").arg(hyprland_rule(app_id));
    let _ = crate::child::run(&mut command, None, crate::child::HYPRCTL);
}

/// What the drawer has chosen for When.
#[derive(Clone, PartialEq)]
enum Chosen {
    Inbox,
    Today,
    Evening,
    Date(String),
}

fn drawer(app: &adw::Application) -> gtk::Window {
    let window = gtk::Window::builder()
        .application(app)
        .title(TITLE)
        .resizable(false)
        .decorated(false)
        .default_width(620)
        .build();
    window.add_css_class("dingen");
    window.add_css_class("quick-entry");
    a11y::name(&window, tr("Quick Entry"));

    let root = column(10);
    root.add_css_class("quick-entry-body");
    let title = gtk::Entry::new();
    title.set_widget_name("capture:title");
    title.add_css_class("quick-entry-title");
    title.set_placeholder_text(Some(tr("New To-Do")));
    a11y::name(&title, tr("Title"));
    root.append(&title);
    let notes = gtk::Entry::new();
    notes.set_widget_name("capture:notes");
    notes.add_css_class("quick-entry-notes");
    notes.set_placeholder_text(Some(tr("Notes")));
    a11y::name(&notes, tr("Notes"));
    root.append(&notes);

    // When: the Inbox unless chosen otherwise.
    let chosen = Rc::new(RefCell::new(Chosen::Inbox));
    let chips = row_box(6);
    let today_str = today();
    let make = |text: &str, name: &str| {
        let button = gtk::ToggleButton::with_label(text);
        button.add_css_class("chip");
        button.set_widget_name(name);
        button
    };
    let inbox = make(tr("Inbox"), "capture:inbox");
    let on_today = make(tr("Today"), "capture:today");
    let evening = make(tr("This Evening"), "capture:evening");
    let date = make(tr("Pick a date"), "capture:date");
    for b in [&on_today, &evening, &date] {
        b.set_group(Some(&inbox));
    }
    inbox.set_active(true);
    inbox.add_css_class("active");
    for b in [&inbox, &on_today, &evening, &date] {
        chips.append(b);
    }
    root.append(&chips);
    let calendar = gtk::Calendar::new();
    calendar.add_css_class("date-picker");
    a11y::name(&calendar, tr("Pick a date"));
    let revealer = gtk::Revealer::builder()
        .child(&calendar)
        .reveal_child(false)
        .transition_type(gtk::RevealerTransitionType::SlideDown)
        .build();
    root.append(&revealer);
    let saved = label("", &["quick-entry-saved"]);
    saved.set_xalign(0.0);
    saved.set_ellipsize(pango::EllipsizeMode::End);
    root.append(&saved);

    let set = |button: &gtk::ToggleButton, value: Chosen, reveal: bool| {
        let (chosen, revealer) = (chosen.clone(), revealer.clone());
        button.connect_toggled(move |b| {
            if b.is_active() {
                b.add_css_class("active");
            } else {
                b.remove_css_class("active");
            }
            if b.is_active() {
                if value != Chosen::Date(String::new()) {
                    *chosen.borrow_mut() = value.clone();
                }
                revealer.set_reveal_child(reveal);
            }
        });
    };
    set(&inbox, Chosen::Inbox, false);
    set(&on_today, Chosen::Today, false);
    set(&evening, Chosen::Evening, false);
    // "Pick a date" opens the calendar; a day picked there is the choice.
    set(&date, Chosen::Date(String::new()), true);
    {
        let (chosen, date, today_str) = (chosen.clone(), date.clone(), today_str.clone());
        calendar.connect_day_selected(move |calendar| {
            let Ok(text) = calendar.date().format("%Y-%m-%d") else {
                return;
            };
            let picked = text.to_string();
            date.set_label(&short_date(&picked, &today_str));
            *chosen.borrow_mut() = Chosen::Date(picked);
        });
    }

    // Enter saves and stays open; on an empty title it closes.
    let save = {
        let (window, title, notes, chosen, saved) = (
            window.clone(),
            title.clone(),
            notes.clone(),
            chosen.clone(),
            saved.clone(),
        );
        Rc::new(move || {
            let Some(text) = crate::cli::one_line(&title.text()) else {
                window.close();
                return;
            };
            let when = match &*chosen.borrow() {
                Chosen::Inbox => AddWhen::Inbox,
                Chosen::Today => AddWhen::Today,
                Chosen::Evening => AddWhen::Evening,
                Chosen::Date(d) if d.is_empty() => AddWhen::Inbox,
                Chosen::Date(d) => AddWhen::Date(d.clone()),
            };
            let place = match &when {
                AddWhen::Inbox => tr("Inbox").to_string(),
                AddWhen::Today => tr("Today").to_string(),
                AddWhen::Evening => tr("This Evening").to_string(),
                AddWhen::Date(d) => short_date(d, &today()),
                _ => String::new(),
            };
            let task = NewTask {
                title: text.clone(),
                notes: Some(notes.text().to_string()).filter(|n| !n.trim().is_empty()),
                when,
            };
            match cli_add(&task) {
                Some(answer) if answer["ok"] == true => {
                    saved.set_text(
                        &tr("Saved in {place}: {title}")
                            .replace("{place}", &place)
                            .replace("{title}", &text),
                    );
                    title.set_text("");
                    notes.set_text("");
                    title.grab_focus();
                }
                _ => saved.set_text(tr("Not saved: sign in to Dingen first.")),
            }
        })
    };
    for entry in [&title, &notes] {
        let save = save.clone();
        entry.connect_activate(move |_| save());
    }
    let keys = gtk::EventControllerKey::new();
    let handle = window.clone();
    keys.connect_key_pressed(move |_, key, _, _| {
        if key == gtk::gdk::Key::Escape {
            handle.close();
            return glib::Propagation::Stop;
        }
        glib::Propagation::Proceed
    });
    window.add_controller(keys);
    let app = app.clone();
    window.connect_close_request(move |_| {
        DRAWER.with(|d| d.borrow_mut().take());
        // Started for the drawer alone, with "keep running" switched off:
        // nothing to stay for.
        let main_shown = app
            .windows()
            .iter()
            .any(|w| w.title().as_deref() != Some(TITLE) && w.is_visible());
        if !main_shown && !crate::background::keep_running() {
            app.quit();
        }
        glib::Propagation::Proceed
    });
    window.set_child(Some(&root));
    title.grab_focus();
    window
}
