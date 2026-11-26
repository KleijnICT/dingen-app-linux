//! Reminders on this device: at a task's reminder moment (on the device's
//! clock, conformance "reminders") a desktop notification. They replace the
//! web app's push messages and need the app to be running.

use dingen_core::misc;
use dingen_core::model::Account;

/// A reminder that is due: the task, its title and the moment
/// (`YYYY-MM-DD HH:MM`, local time).
#[derive(Debug, Clone, PartialEq)]
pub struct Due {
    pub task: String,
    pub title: String,
    pub moment: String,
}

/// The reminders whose moment lies after `since` and at or before `now`
/// (both `YYYY-MM-DD HH:MM`, local), oldest first.
pub fn due(account: &Account, since: &str, now: &str) -> Vec<Due> {
    let mut out: Vec<Due> = account
        .tasks
        .iter()
        .filter_map(|task| {
            let (date, time) = misc::reminder_moment(task)?;
            let moment = format!("{date} {time}");
            (moment.as_str() > since && moment.as_str() <= now).then(|| Due {
                task: task.id.clone(),
                title: task.title.clone(),
                moment,
            })
        })
        .collect();
    out.sort_by(|a, b| a.moment.cmp(&b.moment));
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn due_between_two_moments() {
        let mut account = Account::default();
        let task = |id: &str, date: &str, before: i64, time: &str, status: &str| {
            json!({ "id": id, "title": id, "status": status, "order": "a0",
                    "when": { "kind": "date", "date": date },
                    "reminder": { "daysBefore": before, "time": time } })
        };
        for value in [
            task("early", "2026-11-26", 0, "09:00", "open"),
            task("now", "2026-11-26", 0, "15:45", "open"),
            task("day-before", "2026-11-27", 1, "15:30", "open"),
            task("later", "2026-11-26", 0, "16:00", "open"),
            task("done", "2026-11-26", 0, "15:40", "completed"),
        ] {
            account.add("task", value.as_object().unwrap());
        }
        let due = due(&account, "2026-11-26 15:00", "2026-11-26 15:45");
        let ids: Vec<&str> = due.iter().map(|d| d.task.as_str()).collect();
        assert_eq!(ids, ["day-before", "now"]);
        assert_eq!(due[1].moment, "2026-11-26 15:45");
    }
}
