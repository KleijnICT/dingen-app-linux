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
    test.add_css_class("button-quiet");
    test.set_widget_name("settings:test-notification");
    test.set_halign(gtk::Align::Start);
    let handle = ui.clone();
    test.connect_clicked(move |_| {
        handle.notify("test", "Dingen", tr("Reminders work on this device."), None)
    });
    reminders.append(&test);
    root.append(&reminders);
    root.upcast()
}
