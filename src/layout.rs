//! How wide the sidebar and the task panel are when the user drags or keys
//! their edge (the web app's `resize.ts`), free of GTK so it can be tested.

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Limits {
    pub min: i32,
    pub max: i32,
    pub default: i32,
}

pub const SIDEBAR: Limits = Limits {
    min: 180,
    max: 360,
    default: 220,
};

pub const PANEL: Limits = Limits {
    min: 320,
    max: 640,
    default: 420,
};

/// The width of the sidebar folded to a rail of icons.
pub const RAIL: i32 = 56;

/// The list between sidebar and panel never gets narrower than this.
pub const LIST_MIN: i32 = 360;

const KEY_STEP: i32 = 10;
const KEY_STEP_LARGE: i32 = 40;

/// Which edge the handle sits on: the sidebar's right edge (dragging right
/// widens it) or the panel's left edge (dragging left widens it).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Edge {
    Right,
    Left,
}

/// `width` kept within `min` and `max` (`min` wins when they cross).
pub fn clamp(width: i32, min: i32, max: i32) -> i32 {
    width.min(max).max(min)
}

/// The widest this part may be: its own maximum, or less when the list would
/// get narrower than `LIST_MIN`. `room` is the window less what else sits
/// beside the list.
pub fn max_width(limits: Limits, room: i32) -> i32 {
    limits.min.max(limits.max.min(room - LIST_MIN))
}

/// The width after dragging the pointer `dx` pixels from where it started.
pub fn drag_width(start: i32, dx: f64, edge: Edge, min: i32, max: i32) -> i32 {
    let dx = dx.round() as i32;
    clamp(
        if edge == Edge::Right {
            start + dx
        } else {
            start - dx
        },
        min,
        max,
    )
}

/// The width after a key on the handle: arrows move the edge the way they
/// point (Shift: further), Home and End go to the narrowest and widest.
pub fn key_width(key: &str, shift: bool, width: i32, edge: Edge, min: i32, max: i32) -> Option<i32> {
    let step = if shift { KEY_STEP_LARGE } else { KEY_STEP };
    let toward_right = if edge == Edge::Right { step } else { -step };
    Some(match key {
        "Right" => clamp(width + toward_right, min, max),
        "Left" => clamp(width - toward_right, min, max),
        "Home" => min,
        "End" => max,
        _ => return None,
    })
}

/// A stored width, or the default when there is none or it is out of range.
pub fn stored(limits: Limits, value: Option<i64>) -> i32 {
    value
        .and_then(|v| i32::try_from(v).ok())
        .filter(|v| (limits.min..=limits.max).contains(v))
        .unwrap_or(limits.default)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_list_keeps_its_room() {
        assert_eq!(max_width(SIDEBAR, 2000), 360);
        assert_eq!(max_width(SIDEBAR, 600), 240);
        assert_eq!(max_width(SIDEBAR, 300), 180, "never below the minimum");
    }

    #[test]
    fn dragging_follows_the_edge() {
        assert_eq!(drag_width(220, 30.0, Edge::Right, 180, 360), 250);
        assert_eq!(drag_width(420, 30.0, Edge::Left, 320, 640), 390);
        assert_eq!(drag_width(220, 500.0, Edge::Right, 180, 360), 360);
    }

    #[test]
    fn keys_step_and_jump() {
        assert_eq!(key_width("Right", false, 220, Edge::Right, 180, 360), Some(230));
        assert_eq!(key_width("Right", true, 420, Edge::Left, 320, 640), Some(380));
        assert_eq!(key_width("Home", false, 220, Edge::Right, 180, 360), Some(180));
        assert_eq!(key_width("End", false, 220, Edge::Right, 180, 300), Some(300));
        assert_eq!(key_width("a", false, 220, Edge::Right, 180, 360), None);
    }

    #[test]
    fn stored_widths_stay_in_range() {
        assert_eq!(stored(SIDEBAR, Some(250)), 250);
        assert_eq!(stored(SIDEBAR, Some(9999)), 220);
        assert_eq!(stored(PANEL, None), 420);
    }
}
