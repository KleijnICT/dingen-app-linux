//! The General tab (language, reminders on this device) and the Account tab.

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

pub(super) fn account(ui: &Rc<Ui>) -> gtk::Widget {
    let root = column(24);
    let who = group(tr("Account"));
    if let Some(session) = ui.session.borrow().as_ref() {
        who.append(&hint(
            &tr("Signed in as {email} at {app}.")
                .replace("{email}", &session.email)
                .replace("{app}", &session.server),
        ));
    }
    let sign_out = gtk::Button::with_label(tr("Sign out"));
    sign_out.add_css_class("button-quiet");
    sign_out.set_widget_name("settings:sign-out");
    sign_out.set_halign(gtk::Align::Start);
    let handle = ui.clone();
    sign_out.connect_clicked(move |button| {
        if let Some(dialog) = button
            .ancestor(adw::Dialog::static_type())
            .and_downcast::<adw::Dialog>()
        {
            dialog.close();
        }
        handle.send(Command::SignOut);
    });
    who.append(&sign_out);
    root.append(&who);
    root.upcast()
}
