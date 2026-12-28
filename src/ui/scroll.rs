//! The list's scroll position: kept when the list is drawn again, and moved
//! along while something is dragged near its top or bottom edge.

use super::*;
use std::time::{Duration, Instant};

/// How long after drawing the position is held: a new text view (the
/// project's title and notes) knows its height only a moment later, and
/// until then the list is shorter or taller than it will be.
const HOLD: Duration = Duration::from_millis(1000);

/// The band along the top and bottom edge where a drag scrolls the list.
pub(super) const EDGE: f64 = 48.0;
/// Pixels per second at the very edge.
const FASTEST: f64 = 1000.0;

/// How fast a drag at `y` scrolls a list `height` pixels high: negative
/// upwards, positive downwards (pixels per second), zero away from the
/// edges; faster closer to the edge.
pub(super) fn edge_speed(y: f64, height: f64) -> f64 {
    let edge = EDGE.min(height / 3.0);
    if edge <= 0.0 {
        return 0.0;
    }
    if y < edge {
        -FASTEST * (edge - y.max(0.0)) / edge
    } else if y > height - edge {
        FASTEST * (y.min(height) - (height - edge)) / edge
    } else {
        0.0
    }
}

/// Where the list was scrolled to, held for a moment after drawing.
#[derive(Default)]
pub(super) struct Scroll {
    hold: Cell<Option<(f64, Instant)>>,
    /// While dragging near an edge: pixels per second.
    speed: Cell<f64>,
    /// The frame the list last scrolled in (microseconds).
    last_frame: Cell<Option<i64>>,
    ticking: Cell<bool>,
}

impl Ui {
    /// Connects the list's scrolling: the held position comes back when
    /// the list's height changes, and a drag near an edge scrolls.
    pub(super) fn connect_scroll(self: &Rc<Self>) {
        let adjustment = self.content_scroll.vadjustment();
        let ui = self.clone();
        adjustment.connect_changed(move |adjustment| {
            let Some((value, until)) = ui.scroll.hold.get() else {
                return;
            };
            if Instant::now() > until {
                ui.scroll.hold.set(None);
                return;
            }
            let max = (adjustment.upper() - adjustment.page_size()).max(0.0);
            adjustment.set_value(value.min(max));
        });

        let motion = gtk::DropControllerMotion::new();
        let ui = self.clone();
        motion.connect_enter(move |m, _, y| ui.drag_at_edge(edge_speed(y, height_of(m))));
        let ui = self.clone();
        motion.connect_motion(move |m, _, y| ui.drag_at_edge(edge_speed(y, height_of(m))));
        let ui = self.clone();
        motion.connect_leave(move |_| ui.drag_at_edge(0.0));
        self.content_scroll.add_controller(motion);
        #[cfg(debug_assertions)]
        {
            let ui = self.clone();
            dev::register_edge(Rc::new(move |y: Option<f64>| {
                let height = f64::from(ui.content_scroll.height());
                ui.drag_at_edge(y.map_or(0.0, |y| edge_speed(y, height)));
            }));
        }
    }

    /// Before drawing the list again: where it is scrolled to now.
    pub(super) fn scroll_position(&self) -> f64 {
        self.content_scroll.vadjustment().value()
    }

    /// After drawing: back to `value`, and held there while the new rows
    /// find their height.
    pub(super) fn keep_scroll(&self, value: f64) {
        if value <= 0.0 {
            self.scroll.hold.set(None);
            return;
        }
        self.scroll.hold.set(Some((value, Instant::now() + HOLD)));
        let adjustment = self.content_scroll.vadjustment();
        let max = (adjustment.upper() - adjustment.page_size()).max(0.0);
        adjustment.set_value(value.min(max));
    }

    /// The drag ended: no more scrolling along.
    pub(super) fn stop_edge(&self) {
        self.scroll.speed.set(0.0);
    }

    /// To the top (another page): nothing held.
    pub(super) fn scroll_to_top(&self) {
        self.scroll.hold.set(None);
        self.content_scroll.vadjustment().set_value(0.0);
    }

    /// A drag over the list at this speed (zero: not near an edge, or the
    /// drag left or ended). Scrolls every frame while it is not zero.
    pub(super) fn drag_at_edge(self: &Rc<Self>, speed: f64) {
        self.scroll.speed.set(speed);
        if speed == 0.0 || self.scroll.ticking.replace(true) {
            return;
        }
        // Scrolling by hand: what was held after drawing is let go.
        self.scroll.hold.set(None);
        self.scroll.last_frame.set(None);
        let ui = self.clone();
        self.content_scroll.add_tick_callback(move |scroll, clock| {
            let speed = ui.scroll.speed.get();
            if speed == 0.0 {
                ui.scroll.ticking.set(false);
                return glib::ControlFlow::Break;
            }
            // As far as the time since the last frame takes it, however
            // often frames come.
            let now = clock.frame_time();
            let last = ui.scroll.last_frame.replace(Some(now));
            let seconds = last.map_or(1.0 / 60.0, |last| ((now - last) as f64 / 1e6).min(0.1));
            let adjustment = scroll.vadjustment();
            let max = (adjustment.upper() - adjustment.page_size()).max(0.0);
            adjustment.set_value((adjustment.value() + speed * seconds).clamp(0.0, max));
            glib::ControlFlow::Continue
        });
    }
}

fn height_of(motion: &gtk::DropControllerMotion) -> f64 {
    motion.widget().map_or(0.0, |w| f64::from(w.height()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_drag_scrolls_only_near_the_edges() {
        assert_eq!(edge_speed(300.0, 600.0), 0.0);
        assert_eq!(edge_speed(EDGE, 600.0), 0.0);
        assert_eq!(edge_speed(600.0 - EDGE, 600.0), 0.0);
        // Up near the top, down near the bottom; fastest at the edge.
        assert!(edge_speed(10.0, 600.0) < 0.0);
        assert!(edge_speed(590.0, 600.0) > 0.0);
        assert_eq!(edge_speed(0.0, 600.0), -FASTEST);
        assert_eq!(edge_speed(600.0, 600.0), FASTEST);
        assert!(edge_speed(5.0, 600.0) < edge_speed(30.0, 600.0));
        // Past the edge (the pointer outside the list): no faster.
        assert_eq!(edge_speed(-20.0, 600.0), -FASTEST);
        // A low list keeps room in the middle.
        assert_eq!(edge_speed(50.0, 100.0), 0.0);
        assert_eq!(edge_speed(10.0, 0.0), 0.0);
    }
}
