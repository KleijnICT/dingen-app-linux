//! When a sync round runs (protocol.md §8.8): 300 ms after an edit (the
//! worker), every 15 seconds while the window is visible, when it gets the
//! focus or becomes visible again, when the network comes back, and at
//! start-up. Hidden (closed to the background, minimized, or on a workspace
//! nobody sees) the app still syncs every minute, for its reminders.

/// The ticker's period.
pub const TICK_SECONDS: u32 = 15;

/// Hidden, every this many ticks (one minute).
const HIDDEN_EVERY: u32 = 4;

/// Does this tick of the 15-second ticker sync?
pub fn on_tick(visible: bool, tick: u32) -> bool {
    visible || tick.is_multiple_of(HIDDEN_EVERY)
}

/// Does a change of the window's visibility sync? Only becoming visible.
pub fn became_visible(before: bool, now: bool) -> bool {
    !before && now
}

/// Does a change of the network sync? Only coming back online.
pub fn came_online(before: bool, now: bool) -> bool {
    !before && now
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_tick_while_visible_and_each_minute_hidden() {
        assert!((0..8).all(|tick| on_tick(true, tick)));
        let hidden: Vec<u32> = (1..=8).filter(|tick| on_tick(false, *tick)).collect();
        assert_eq!(hidden, [4, 8], "once a minute");
    }

    #[test]
    fn becoming_visible_and_coming_online_sync_once() {
        assert!(became_visible(false, true));
        assert!(!became_visible(true, true) && !became_visible(true, false));
        assert!(came_online(false, true));
        assert!(!came_online(true, true) && !came_online(true, false) && !came_online(false, false));
    }
}
