//! A checked-off task stays in its place for a while, so a second click can
//! take it back (the same time on every platform). Each check-off has its own
//! time: a task checked off, reopened and checked off again is not cut short
//! by the first one's timer.

use std::collections::HashMap;
use std::time::Duration;

/// How long a checked-off task stays in its list.
pub const LINGER: Duration = Duration::from_millis(4000);

#[derive(Default)]
pub struct Linger {
    tasks: HashMap<String, u64>,
    next: u64,
}

impl Linger {
    /// A task is checked off: it lingers; the token ends it later.
    pub fn start(&mut self, id: &str) -> u64 {
        self.next += 1;
        self.tasks.insert(id.to_string(), self.next);
        self.next
    }

    /// A task is reopened: it no longer lingers.
    pub fn stop(&mut self, id: &str) {
        self.tasks.remove(id);
    }

    /// The time of the check-off with this token is up. Whether the task
    /// stopped lingering now (a later check-off keeps it).
    pub fn expire(&mut self, id: &str, token: u64) -> bool {
        if self.tasks.get(id) == Some(&token) {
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
        let mut linger = Linger::default();
        let a = linger.start("a");
        let b = linger.start("b");
        assert!(linger.contains("a") && linger.contains("b"));
        assert!(linger.expire("a", a));
        assert!(!linger.contains("a") && linger.contains("b"));
        assert!(linger.expire("b", b));
        assert_eq!(linger.ids().count(), 0);
    }

    #[test]
    fn reopened_then_checked_off_again_gets_a_new_time() {
        let mut linger = Linger::default();
        let first = linger.start("a");
        linger.stop("a");
        assert!(!linger.contains("a"));
        let second = linger.start("a");
        // The first timer ends without effect; the task keeps lingering.
        assert!(!linger.expire("a", first));
        assert!(linger.contains("a"));
        assert!(linger.expire("a", second));
        assert!(!linger.contains("a"));
    }

    #[test]
    fn a_reopened_task_is_not_ended_by_its_timer() {
        let mut linger = Linger::default();
        let token = linger.start("a");
        linger.stop("a");
        assert!(!linger.expire("a", token));
    }
}
