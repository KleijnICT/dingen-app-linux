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
