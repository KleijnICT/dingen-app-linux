//! Reminders on this device: every half minute, and after every change, the
//! reminders that came due since the last look become desktop notifications,
//! with Open and Mark as done. After a start, missed ones of the last ten
//! minutes still come; older ones are let go. They can be turned off for
//! this device, and tried with a test notification.

use super::*;
use crate::reminders;
use dingen_core::actions::Action;

/// Local time as `YYYY-MM-DD HH:MM`, `minutes` from now.
fn moment(minutes: i64) -> String {
    glib::DateTime::now_local()
        .and_then(|now| now.add_minutes(minutes as i32))
        .and_then(|t| t.format("%Y-%m-%d %H:%M"))
        .map(String::from)
        .unwrap_or_default()
}

pub(super) fn reminders_on() -> bool {
    !prefs::get_bool("remindersOff")
}

impl Ui {
    /// Starts looking for reminders, and the actions their notifications use.
    pub(super) fn start_reminders(self: &Rc<Self>, app: &adw::Application) {
        // From where the last run stopped looking, but at most ten minutes back.
        let floor = moment(-10);
        let since = prefs::get_str("remindersChecked")
            .filter(|s| *s > floor)
            .unwrap_or(floor);
        *self.reminded_until.borrow_mut() = since;

        let open = gio::SimpleAction::new("open-task", Some(glib::VariantTy::STRING));
        let ui = self.clone();
        open.connect_activate(move |_, id| {
            if let Some(id) = id.and_then(|v| v.get::<String>()) {
                ui.window.present();
                ui.show_task(&id);
            }
        });
        app.add_action(&open);
        let complete = gio::SimpleAction::new("complete-task", Some(glib::VariantTy::STRING));
        let ui = self.clone();
        complete.connect_activate(move |_, id| {
            if let Some(id) = id.and_then(|v| v.get::<String>()) {
                if ui.account.borrow().task(&id).is_some_and(|t| t.is_open()) {
                    // No completion sound from a notification (spec/entities.md §11).
                    ui.write_without_sound(vec![crate::edit::Op::Act(Action::ToggleTask { task_id: id })]);
                }
            }
        });
        app.add_action(&complete);

        let ui = self.clone();
        glib::timeout_add_seconds_local(30, move || {
            ui.check_reminders();
            glib::ControlFlow::Continue
        });
    }

    /// Sends the reminders that came due since the last look.
    pub(super) fn check_reminders(&self) {
        if self.session.borrow().is_none() {
            return;
        }
        let now = moment(0);
        let since = self.reminded_until.replace(now.clone());
        prefs::set("remindersChecked", now.clone().into());
        if !reminders_on() {
            return;
        }
        for due in reminders::due(&self.account.borrow(), &since, &now) {
            let time = due.moment.split(' ').nth(1).unwrap_or_default().to_string();
            let title = if due.title.trim().is_empty() {
                tr("Untitled").to_string()
            } else {
                due.title.clone()
            };
            self.notify(
                &format!("reminder-{}", due.task),
                &title,
                &format!("{} · {time}", tr("Reminder")),
                Some(&due.task),
            );
        }
    }

    /// A desktop notification; with a task, it opens it and can complete it.
    pub(super) fn notify(&self, id: &str, title: &str, body: &str, task: Option<&str>) {
        #[cfg(debug_assertions)]
        if std::env::var_os("DINGEN_NOTIFY_LOG").is_some() {
            // Tests on a desktop someone uses do not show notifications.
            eprintln!("notify: {id} | {title} | {body} | {task:?}");
            return;
        }
        let Some(app) = self.window.application() else {
            return;
        };
        let notification = gio::Notification::new(title);
        notification.set_body(Some(body));
        if let Some(task) = task {
            notification.set_default_action_and_target_value("app.open-task", Some(&task.to_variant()));
            notification.add_button_with_target_value(
                tr("Mark as done"),
                "app.complete-task",
                Some(&task.to_variant()),
            );
        }
        app.send_notification(Some(id), &notification);
    }
}
