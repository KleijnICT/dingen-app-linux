//! The General tab: language and appearance, reminders on this device.

use super::super::*;
use super::{group, hint};

pub(super) fn tab(ui: &Rc<Ui>) -> gtk::Widget {
    let root = column(24);
    let language = group(tr("Language"));
    language.append(&hint(tr(if crate::i18n::language() == "nl" {
        "Nederlands, as the system is set."
    } else {
        "English, as the system is set."
    })));
    root.append(&language);
    let appearance = group(tr("Appearance"));
    appearance.append(&hint(tr(if ui.palette().from_omarchy {
        "The colours of the Omarchy theme, following it when it changes."
    } else {
        "Light or dark, as the system is set."
    })));
    root.append(&appearance);

    let reminders = group(tr("Reminders"));
    let check = gtk::CheckButton::with_label(tr("Reminders on this device"));
    check.add_css_class("quiet-check");
    check.set_widget_name("settings:reminders");
    check.set_active(notify::reminders_on());
    check.connect_toggled(|check| prefs::set("remindersOff", (!check.is_active()).into()));
    reminders.append(&check);
    reminders.append(&hint(tr(
        "A notification at the reminder time of a task. Dingen has to be running for it.",
    )));
    let test = gtk::Button::with_label(tr("Send a test notification"));
    test.add_css_class("button-secondary");
    test.set_widget_name("settings:test-notification");
    test.set_halign(gtk::Align::Start);
    let handle = ui.clone();
    test.connect_clicked(move |_| {
        handle.notify("test", "Dingen", tr("Reminders work on this device."), None)
    });
    reminders.append(&test);
    root.append(&reminders);

    // The soft sound when something is checked off (spec/entities.md §11).
    let sound = group(tr("Sound"));
    let on = gtk::CheckButton::with_label(tr("Sound when you check something off"));
    on.add_css_class("quiet-check");
    on.set_widget_name("settings:sound");
    on.set_active(crate::sound::enabled());
    on.connect_toggled(|check| crate::sound::set_enabled(check.is_active()));
    sound.append(&on);
    sound.append(&hint(tr(
        "A soft tone when you complete a task or a project. For this device only.",
    )));
    let hear = gtk::Button::with_label(tr("Hear it"));
    hear.add_css_class("button-secondary");
    hear.set_widget_name("settings:hear-sound");
    hear.set_halign(gtk::Align::Start);
    hear.connect_clicked(|_| crate::sound::hear_it());
    sound.append(&hear);
    root.append(&sound);

    root.append(&quick_entry());

    let background = group(tr("In the background"));
    let keep = gtk::CheckButton::with_label(tr("Keep running when the window is closed"));
    keep.add_css_class("quiet-check");
    keep.set_widget_name("settings:keep-running");
    keep.set_active(crate::background::keep_running());
    keep.connect_toggled(|check| crate::background::set_keep_running(check.is_active()));
    background.append(&keep);
    let login = gtk::CheckButton::with_label(tr("Start when you sign in to the desktop"));
    login.add_css_class("quiet-check");
    login.set_widget_name("settings:start-at-login");
    login.set_active(crate::background::start_at_login());
    login.connect_toggled(|check| crate::background::apply_start_at_login(check.is_active()));
    background.append(&login);
    background.append(&hint(tr(
        "Dingen then keeps syncing and sends reminders without its window; opening it again brings the window back, Ctrl+Q quits.",
    )));
    root.append(&background);
    root.upcast()
}

/// The quick-entry shortcut: a key binding in Hyprland that opens the
/// drawer (`crate::shortcut`). Press the button, then the keys.
fn quick_entry() -> gtk::Widget {
    use crate::shortcut::{self, Applied, Refused};
    let section = group(tr("Quick entry"));
    section.append(&hint(tr(
        "A small window at the top of the screen to add a task to the Inbox, from anywhere. Enter saves and keeps it open; Escape closes it. The command dingen capture opens it too.",
    )));
    let row = row_box(8);
    let keys = gtk::Button::new();
    keys.add_css_class("button-secondary");
    keys.set_widget_name("settings:quick-entry-keys");
    let off = gtk::Button::with_label(tr("Turn off"));
    off.add_css_class("button-quiet");
    off.set_widget_name("settings:quick-entry-off");
    row.append(&keys);
    row.append(&off);
    section.append(&row);
    let said = hint("");
    said.set_widget_name("settings:quick-entry-said");
    section.append(&said);

    let show = {
        let (keys, off) = (keys.clone(), off.clone());
        move || {
            let current = shortcut::current();
            keys.set_label(&match &current {
                Some(k) => shortcut::readable(k),
                None => tr("Set a shortcut").to_string(),
            });
            a11y::name(&keys, tr("Quick entry shortcut"));
            off.set_visible(current.is_some());
        }
    };
    show();
    let show = Rc::new(show);
    let app_id = gio::Application::default()
        .and_then(|a| a.application_id())
        .map(|id| id.to_string())
        .unwrap_or_else(|| crate::APP_ID.to_string());
    let tell = {
        let said = said.clone();
        move |result: Result<Applied, Refused>| {
            let text = match result {
                Ok(Applied::Set { file, config }) => tr("Set. Dingen wrote {file} and added one line to {config} that loads it.")
                    .replace("{file}", &file.to_string_lossy())
                    .replace("{config}", &config.to_string_lossy()),
                Ok(Applied::Removed { .. }) => tr("Off. Dingen removed its file and its line from the Hyprland config.").to_string(),
                Err(Refused::Taken(other)) => tr("Those keys are taken by: {other}. Pick other keys.").replace("{other}", &other),
                Err(Refused::NoHyprland) => tr("No Hyprland config here: bind the command dingen capture to keys in your desktop's keyboard settings.").to_string(),
                Err(Refused::Invalid) => tr("Use Super, Ctrl or Alt with a key.").to_string(),
                Err(Refused::Rejected(e)) | Err(Refused::Io(e)) => format!("{} {e}", tr("Not set:")),
            };
            said.set_text(&text);
        }
    };
    let tell = Rc::new(tell);

    // Press the button, then the keys: Escape cancels.
    let listening = Rc::new(Cell::new(false));
    {
        let (listening, said) = (listening.clone(), said.clone());
        keys.connect_clicked(move |button| {
            listening.set(true);
            button.set_label(tr("Press the keys…"));
            said.set_text(
                &tr("For example {keys}. Escape cancels.")
                    .replace("{keys}", &shortcut::readable(shortcut::SUGGESTED)),
            );
        });
    }
    let press = gtk::EventControllerKey::new();
    press.set_propagation_phase(gtk::PropagationPhase::Capture);
    {
        let (listening, show, tell, app_id) = (listening.clone(), show.clone(), tell.clone(), app_id.clone());
        press.connect_key_pressed(move |_, key, _, state| {
            if !listening.get() {
                return glib::Propagation::Proceed;
            }
            if key == gtk::gdk::Key::Escape {
                listening.set(false);
                show();
                return glib::Propagation::Stop;
            }
            let name = key.to_lower().name().map(|n| n.to_string()).unwrap_or_default();
            let pressed = shortcut::from_press(
                &name,
                state.contains(gtk::gdk::ModifierType::SHIFT_MASK),
                state.contains(gtk::gdk::ModifierType::CONTROL_MASK),
                state.contains(gtk::gdk::ModifierType::ALT_MASK),
                state.contains(gtk::gdk::ModifierType::SUPER_MASK),
            );
            // A modifier alone: wait for the key.
            let Some(pressed) = pressed else {
                return glib::Propagation::Stop;
            };
            listening.set(false);
            tell(shortcut::apply(Some(&pressed), &app_id));
            show();
            glib::Propagation::Stop
        });
    }
    keys.add_controller(press);
    {
        let (show, tell) = (show.clone(), tell.clone());
        off.connect_clicked(move |_| {
            tell(shortcut::apply(None, &app_id));
            show();
        });
    }
    section.upcast()
}
