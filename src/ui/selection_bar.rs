//! The selection bar (spec/entities.md §11, "The selection bar"): with two or
//! more tasks selected, the buttons in one order on every platform and at
//! every width: When, Move, Tags, Assign, Delete, ⋮, then after a gap of
//! 16 px Complete. Short of room, Assign goes into ⋮ first, then Tags, Move
//! and Delete, until the rest fits; When and Complete always stay.
//!
//! A widget of its own, because only its allocation knows the room: it lays
//! the buttons out and hides the ones that do not fit, and ⋮ offers those.

use gtk::glib;
use gtk::prelude::*;
use gtk::subclass::prelude::*;

/// A button of the bar that can go into ⋮ (When can not, Complete neither).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Slot {
    When,
    Move,
    Tags,
    Assign,
    Delete,
}

/// The order buttons go into ⋮ when short of room.
const FOLD_ORDER: [Slot; 4] = [Slot::Assign, Slot::Tags, Slot::Move, Slot::Delete];
/// Between two buttons.
const SPACING: i32 = 2;
/// Before Complete: at least 16 px.
pub(super) const GAP: i32 = 16;

/// Which buttons go into ⋮ with `room` pixels: none when everything fits,
/// else one by one in [`FOLD_ORDER`] until the rest, ⋮ and Complete fit (or
/// none of them is left to fold). `buttons` are the bar's buttons with their
/// natural widths, in the bar's order.
pub(super) fn folded(buttons: &[(Slot, i32)], more: i32, complete: i32, room: i32) -> Vec<Slot> {
    let row = |shown: &[&(Slot, i32)], more: Option<i32>| -> i32 {
        let widths: Vec<i32> = shown.iter().map(|(_, w)| *w).chain(more).collect();
        widths.iter().sum::<i32>() + SPACING * (widths.len() as i32 - 1).max(0) + GAP + complete
    };
    let all: Vec<&(Slot, i32)> = buttons.iter().collect();
    if row(&all, None) <= room {
        return vec![];
    }
    let mut hidden = vec![];
    for slot in FOLD_ORDER {
        if !buttons.iter().any(|(s, _)| *s == slot) {
            continue;
        }
        hidden.push(slot);
        let shown: Vec<&(Slot, i32)> = buttons.iter().filter(|(s, _)| !hidden.contains(s)).collect();
        if row(&shown, Some(more)) <= room {
            break;
        }
    }
    hidden
}

mod imp {
    use super::*;
    use std::cell::RefCell;

    #[derive(Default)]
    pub struct SelectionBar {
        pub buttons: RefCell<Vec<(Slot, gtk::Widget)>>,
        pub more: RefCell<Option<gtk::Widget>>,
        pub complete: RefCell<Option<gtk::Widget>>,
        /// What is in ⋮ now.
        pub hidden: RefCell<Vec<Slot>>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for SelectionBar {
        const NAME: &'static str = "DingenSelectionBar";
        type Type = super::SelectionBar;
        type ParentType = gtk::Widget;
    }

    impl ObjectImpl for SelectionBar {
        fn dispose(&self) {
            while let Some(child) = self.obj().first_child() {
                child.unparent();
            }
        }
    }

    fn natural(widget: &gtk::Widget) -> (i32, i32) {
        let (min, nat, _, _) = widget.measure(gtk::Orientation::Horizontal, -1);
        (min, nat)
    }

    impl WidgetImpl for SelectionBar {
        fn measure(&self, orientation: gtk::Orientation, for_size: i32) -> (i32, i32, i32, i32) {
            let buttons = self.buttons.borrow();
            let more = self.more.borrow().clone();
            let complete = self.complete.borrow().clone();
            if orientation == gtk::Orientation::Vertical {
                let (mut min, mut nat) = (0, 0);
                let all = buttons.iter().map(|(_, w)| w.clone()).chain(more).chain(complete);
                for widget in all {
                    let (m, n, _, _) = widget.measure(orientation, -1);
                    min = min.max(m);
                    nat = nat.max(n);
                }
                let _ = for_size;
                return (min, nat, -1, -1);
            }
            let complete = complete.as_ref().map(|w| natural(w).1).unwrap_or(0);
            let more = more.as_ref().map(|w| natural(w).1).unwrap_or(0);
            let widths: Vec<i32> = buttons.iter().map(|(_, w)| natural(w).1).collect();
            let nat =
                widths.iter().sum::<i32>() + SPACING * (widths.len() as i32 - 1).max(0) + GAP + complete;
            // At the least: When, ⋮ and Complete.
            let when = buttons
                .iter()
                .find(|(s, _)| *s == Slot::When)
                .map(|(_, w)| natural(w).1)
                .unwrap_or(0);
            let min = (when + SPACING + more + GAP + complete).min(nat);
            (min, nat, -1, -1)
        }

        fn size_allocate(&self, width: i32, height: i32, _baseline: i32) {
            let buttons = self.buttons.borrow();
            let more = self.more.borrow().clone();
            let complete = self.complete.borrow().clone();
            let widths: Vec<(Slot, i32)> = buttons.iter().map(|(s, w)| (*s, natural(w).1)).collect();
            let more_width = more.as_ref().map(|w| natural(w).1).unwrap_or(0);
            let complete_width = complete.as_ref().map(|w| natural(w).1).unwrap_or(0);
            let hidden = folded(&widths, more_width, complete_width, width);
            let mut x = 0;
            let mut place = |widget: &gtk::Widget, w: i32, x: &mut i32| {
                widget.set_child_visible(true);
                widget.size_allocate(&gtk::Allocation::new(*x, 0, w, height), -1);
                *x += w + SPACING;
            };
            for ((slot, widget), (_, w)) in buttons.iter().zip(&widths) {
                if hidden.contains(slot) {
                    widget.set_child_visible(false);
                } else {
                    place(widget, *w, &mut x);
                }
            }
            if let Some(more) = &more {
                if hidden.is_empty() {
                    more.set_child_visible(false);
                } else {
                    place(more, more_width, &mut x);
                }
            }
            // Complete at the end, at least GAP after the rest.
            if let Some(complete) = &complete {
                let at = (width - complete_width).max(x - SPACING + GAP);
                complete.set_child_visible(true);
                complete.size_allocate(&gtk::Allocation::new(at, 0, complete_width, height), -1);
            }
            *self.hidden.borrow_mut() = hidden;
        }
    }
}

glib::wrapper! {
    pub(super) struct SelectionBar(ObjectSubclass<imp::SelectionBar>)
        @extends gtk::Widget,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

impl SelectionBar {
    /// The bar with its buttons in the spec's order: `buttons` (When, Move,
    /// Tags, Assign when there is one, Delete), ⋮ and Complete.
    pub(super) fn new(
        buttons: Vec<(Slot, gtk::Widget)>,
        more: &impl IsA<gtk::Widget>,
        complete: &impl IsA<gtk::Widget>,
    ) -> SelectionBar {
        let bar: SelectionBar = glib::Object::new();
        bar.add_css_class("selection-bar");
        for (_, widget) in &buttons {
            widget.set_parent(&bar);
        }
        more.set_parent(&bar);
        complete.set_parent(&bar);
        let imp = bar.imp();
        *imp.buttons.borrow_mut() = buttons;
        *imp.more.borrow_mut() = Some(more.clone().upcast());
        *imp.complete.borrow_mut() = Some(complete.clone().upcast());
        bar
    }

    /// The buttons in ⋮ now, in the bar's order.
    pub(super) fn hidden(&self) -> Vec<Slot> {
        let hidden = self.imp().hidden.borrow();
        self.imp()
            .buttons
            .borrow()
            .iter()
            .map(|(slot, _)| *slot)
            .filter(|slot| hidden.contains(slot))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BAR: [(Slot, i32); 5] = [
        (Slot::When, 32),
        (Slot::Move, 32),
        (Slot::Tags, 32),
        (Slot::Assign, 32),
        (Slot::Delete, 32),
    ];

    // Buttons of 32 px, ⋮ of 24, Complete of 32; 2 px between, 16 before Complete.

    #[test]
    fn everything_fits_with_room() {
        // 5 × 32 + 4 × 2 + 16 + 32 = 216.
        assert_eq!(folded(&BAR, 24, 32, 216), vec![]);
        assert_eq!(folded(&BAR, 24, 32, 500), vec![]);
    }

    #[test]
    fn short_of_room_assign_goes_first_then_tags_move_delete() {
        // When Move Tags Delete ⋮: 4 × 32 + 24 + 4 × 2 + 16 + 32 = 208.
        assert_eq!(folded(&BAR, 24, 32, 215), vec![Slot::Assign]);
        assert_eq!(folded(&BAR, 24, 32, 208), vec![Slot::Assign]);
        // When Move Delete ⋮: 174.
        assert_eq!(folded(&BAR, 24, 32, 207), vec![Slot::Assign, Slot::Tags]);
        // When Delete ⋮: 140.
        assert_eq!(
            folded(&BAR, 24, 32, 173),
            vec![Slot::Assign, Slot::Tags, Slot::Move]
        );
        // When ⋮: 106. When and Complete always stay, whatever the room.
        let all = vec![Slot::Assign, Slot::Tags, Slot::Move, Slot::Delete];
        assert_eq!(folded(&BAR, 24, 32, 139), all);
        assert_eq!(folded(&BAR, 24, 32, 10), all);
    }

    #[test]
    fn without_assign_the_others_keep_their_order() {
        let bar: Vec<(Slot, i32)> = BAR.iter().copied().filter(|(s, _)| *s != Slot::Assign).collect();
        // 4 × 32 + 3 × 2 + 16 + 32 = 182.
        assert_eq!(folded(&bar, 24, 32, 182), vec![]);
        assert_eq!(folded(&bar, 24, 32, 181), vec![Slot::Tags]);
    }
}
