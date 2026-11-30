//! A checked-off task stays in its place for a while, so a second click can
//! take it back, and a task reopened from the Logbook stays there as long
//! (spec/entities.md §11; the same time on every platform). Each click has its
//! own time: a task checked off, reopened and checked off again is not cut
//! short by the first one's timer.

use dingen_core::model::Account;
use std::collections::HashMap;
use std::time::Duration;

/// How long a checked-off task stays in its list.
pub const LINGER: Duration = Duration::from_millis(4000);

/// The tasks that linger, each with what is kept of it while it does (for
/// the Logbook: the status and completion time it stood there with).
pub struct Linger<T = ()> {
    tasks: HashMap<String, (u64, T)>,
    next: u64,
}

impl<T> Default for Linger<T> {
    fn default() -> Self {
        Linger {
            tasks: HashMap::new(),
            next: 0,
        }
    }
}

impl<T> Linger<T> {
    /// A task starts to linger (again); the token ends it later.
    pub fn start(&mut self, id: &str, kept: T) -> u64 {
        self.next += 1;
        self.tasks.insert(id.to_string(), (self.next, kept));
        self.next
    }

    /// A task is reopened: it no longer lingers.
    pub fn stop(&mut self, id: &str) {
        self.tasks.remove(id);
    }

    /// The time of the check-off with this token is up. Whether the task
    /// stopped lingering now (a later check-off keeps it).
    pub fn expire(&mut self, id: &str, token: u64) -> bool {
        if self.tasks.get(id).map(|(t, _)| *t) == Some(token) {
            self.tasks.remove(id);
            true
        } else {
            false
        }
    }

    pub fn contains(&self, id: &str) -> bool {
        self.tasks.contains_key(id)
    }

    pub fn ids(&self) -> impl Iterator<Item = &String> {
        self.tasks.keys()
    }

    pub fn iter(&self) -> impl Iterator<Item = (&String, &T)> {
        self.tasks.iter().map(|(id, (_, kept))| (id, kept))
    }
}

/// What the lists are drawn from while tasks linger: a task just checked
/// off still open, in its place; on the Logbook, a task just reopened still
/// completed as it stood, on its day and in its place.
pub fn hold_in_place(
    account: &mut Account,
    checked_off: &Linger,
    reopened: Option<&Linger<(String, Option<String>)>>,
) {
    for id in checked_off.ids() {
        if let Some(task) = account.tasks.iter_mut().find(|t| &t.id == id) {
            task.status = "open".into();
        }
    }
    for (id, (status, completed_at)) in reopened.into_iter().flat_map(Linger::iter) {
        if let Some(task) = account.tasks.iter_mut().find(|t| &t.id == id) {
            task.status = status.clone();
            task.completed_at = completed_at.clone();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lingers_four_seconds_like_every_client() {
        assert_eq!(LINGER, Duration::from_millis(4000));
    }

    #[test]
    fn each_check_off_has_its_own_time() {
        let mut linger: Linger = Linger::default();
        let a = linger.start("a", ());
        let b = linger.start("b", ());
        assert!(linger.contains("a") && linger.contains("b"));
        assert!(linger.expire("a", a));
        assert!(!linger.contains("a") && linger.contains("b"));
        assert!(linger.expire("b", b));
        assert_eq!(linger.ids().count(), 0);
    }

    #[test]
    fn reopened_then_checked_off_again_gets_a_new_time() {
        let mut linger: Linger = Linger::default();
        let first = linger.start("a", ());
        linger.stop("a");
        assert!(!linger.contains("a"));
        let second = linger.start("a", ());
        // The first timer ends without effect; the task keeps lingering.
        assert!(!linger.expire("a", first));
        assert!(linger.contains("a"));
        assert!(linger.expire("a", second));
        assert!(!linger.contains("a"));
    }

    fn task(id: &str, status: &str, completed_at: Option<&str>) -> dingen_core::model::Task {
        let raw = serde_json::json!({
            "id": id, "title": id, "status": status, "completedAt": completed_at,
            "when": { "kind": "anytime" }, "order": "a1", "createdAt": "2026-11-01T08:00:00.000Z",
        });
        dingen_core::model::Task::read(raw.as_object().unwrap())
    }

    #[test]
    fn checked_off_and_reopened_tasks_hold_their_place() {
        let at = "2026-11-30T09:00:00.000Z";
        let mut account = Account {
            // "a" was just checked off; "b" was just reopened in the Logbook.
            tasks: vec![task("a", "completed", Some(at)), task("b", "open", None)],
            ..Default::default()
        };
        let mut checked_off: Linger = Linger::default();
        checked_off.start("a", ());
        let mut reopened: Linger<(String, Option<String>)> = Linger::default();
        reopened.start("b", ("completed".into(), Some(at.into())));

        let mut elsewhere = account.clone();
        hold_in_place(&mut elsewhere, &checked_off, None);
        assert!(elsewhere.task("a").unwrap().is_open());
        assert!(elsewhere.task("b").unwrap().is_open());

        hold_in_place(&mut account, &checked_off, Some(&reopened));
        let b = account.task("b").unwrap();
        assert!(!b.is_open());
        assert_eq!(b.completed_at.as_deref(), Some(at));
    }

    #[test]
    fn a_reopened_task_is_not_ended_by_its_timer() {
        let mut linger: Linger = Linger::default();
        let token = linger.start("a", ());
        linger.stop("a");
        assert!(!linger.expire("a", token));
    }
}
