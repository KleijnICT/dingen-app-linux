//! Tests that need GTK itself. GTK is started only on a display meant for
//! it: run them with `dev/gtk-test.sh`, which starts a `gtk4-broadwayd` of
//! its own (GDK_BACKEND=broadway), never on the desktop's display. Without
//! it they pass without checking anything. GTK runs on one thread, so they
//! are one test.

use super::*;

#[test]
fn gtk_checks() {
    if std::env::var("GDK_BACKEND").as_deref() != Ok("broadway") {
        return;
    }
    gtk::init().expect("GTK on the Broadway display");
    a11y::tests::finds_controls_without_a_name();
    drag_marks_cleared();
    long_checklist_items_wrap();
    long_page_titles_wrap();
    selection_bar_folds_in_order();
    keyring_page_says_so_and_tries_again();
}

/// The page for a keyring that does not answer: the heading, and Try again
/// as a named button, nothing without a name.
fn keyring_page_says_so_and_tries_again() {
    let (page, again) = signin::build_keyring_page();
    assert_eq!(again.widget_name(), "keyring:again");
    assert_eq!(again.label().as_deref(), Some(crate::i18n::tr("Try again")));
    let mut texts = vec![];
    let mut child = page.first_child();
    while let Some(widget) = child {
        if let Some(label) = widget.downcast_ref::<gtk::Label>() {
            texts.push(label.text().to_string());
        }
        child = widget.next_sibling();
    }
    assert!(
        texts
            .iter()
            .any(|t| t == crate::i18n::tr("The keyring does not answer")),
        "{texts:?}"
    );
    assert!(a11y::unnamed(page.upcast_ref()).is_empty());
}

/// A long checklist item (or an address without spaces) asks for no more
/// width than a few characters and grows in height for the width it gets,
/// so it wraps within the panel instead of running past it.
fn long_checklist_items_wrap() {
    let long = "A very long checklist item that keeps going and going well past the width of the panel";
    let address = "https://example.com/a/very/long/address/without/any/spaces/at/all/to/break/on";
    let (short, _) = panel::item_field("edit:item:a", "Milk", "Checklist item", None);
    let height = |text: &str| {
        let (field, view) = panel::item_field("edit:item:b", text, "Checklist item", None);
        assert_eq!(panel::item_text(&view), text);
        let (min_width, _, _, _) = field.measure(gtk::Orientation::Horizontal, -1);
        assert!(min_width < 60, "asks for {min_width}px");
        field.measure(gtk::Orientation::Vertical, 300).0
    };
    let one_line = short.measure(gtk::Orientation::Vertical, 300).0;
    assert!(
        height(long) >= 2 * one_line,
        "wraps: {} vs {one_line}",
        height(long)
    );
    assert!(height(address) >= 2 * one_line, "breaks the address");
    // Typed text is mirrored; a pasted line break is one line.
    let (_, view) = panel::item_field("edit:item:c", "", "New item", None);
    view.buffer().set_text("two\nlines");
    assert_eq!(panel::item_text(&view), "two lines");
}

/// A project or area title of some 120 characters wraps onto more lines
/// rather than being cut off, next to the head's controls in a narrow
/// window too; a pasted line break is a space.
fn long_page_titles_wrap() {
    let long = "Renovate the upstairs bathroom with new tiles, a walk-in shower, a heated towel rail and better light";
    let (field, view) = pages::title_field("edit:project-title", long, "Title", |_| {});
    let (short, _) = pages::title_field("edit:project-title", "Garden", "Title", |_| {});
    let (min_width, _, _, _) = field.measure(gtk::Orientation::Horizontal, -1);
    assert!(min_width < 60, "asks for {min_width}px");
    let one_line = short.measure(gtk::Orientation::Vertical, 300).0;
    assert!(
        field.measure(gtk::Orientation::Vertical, 300).0 >= 3 * one_line,
        "wraps at 300px"
    );
    // In a head with its controls, the title keeps the room it needs.
    let head = row_box(10);
    head.append(&gtk::Button::with_label("o"));
    head.append(&field);
    head.append(&gtk::MenuButton::new());
    let (head_width, _, _, _) = head.measure(gtk::Orientation::Horizontal, -1);
    assert!(head_width < 200, "the head asks for {head_width}px");
    assert!(head.measure(gtk::Orientation::Vertical, 360).0 >= 2 * one_line);
    view.buffer().set_text("Two\nlines");
    assert_eq!(panel::item_text(&view), "Two lines");
}

/// After a drag, however it ended, no row is dimmed and no place is marked.
fn drag_marks_cleared() {
    let window = gtk::Window::new();
    let list = column(0);
    let dragged = row_box(0);
    dragged.add_css_class("task-row");
    dragged.add_css_class("dragging");
    let over = row_box(0);
    over.add_css_class("drop-over");
    let nested = column(0);
    let deep = gtk::Button::with_label("Garden");
    deep.add_css_class("nav-item");
    deep.add_css_class("drop-over");
    nested.append(&deep);
    list.append(&dragged);
    list.append(&over);
    list.append(&nested);
    window.set_child(Some(&list));
    rows::clear_drag_marks(window.upcast_ref());
    for widget in [
        dragged.upcast_ref::<gtk::Widget>(),
        over.upcast_ref(),
        deep.upcast_ref(),
    ] {
        assert!(!widget.has_css_class("dragging") && !widget.has_css_class("drop-over"));
    }
    // Their own classes stay.
    assert!(dragged.has_css_class("task-row") && deep.has_css_class("nav-item"));
    window.destroy();
}

/// The selection bar (spec/entities.md §11): with room, every button in its
/// order and Complete at least 16 px after the rest; short of room, Assign
/// goes into ⋮ first, and When and Complete always stay.
fn selection_bar_folds_in_order() {
    use selection_bar::{SelectionBar, Slot, GAP};
    let button = |name: &str| {
        let b = gtk::Button::new();
        b.set_size_request(32, 32);
        b.set_widget_name(name);
        b.upcast::<gtk::Widget>()
    };
    let slots = [Slot::When, Slot::Move, Slot::Tags, Slot::Assign, Slot::Delete];
    let buttons: Vec<(Slot, gtk::Widget)> = slots.iter().map(|s| (*s, button(&format!("{s:?}")))).collect();
    let widgets: Vec<gtk::Widget> = buttons.iter().map(|(_, w)| w.clone()).collect();
    let (more, complete) = (button("more"), button("complete"));
    let bar = SelectionBar::new(buttons, &more, &complete);
    let (_, natural, _, _) = bar.measure(gtk::Orientation::Horizontal, -1);
    bar.size_allocate(&gtk::Allocation::new(0, 0, natural, 32), -1);
    assert_eq!(bar.hidden(), vec![], "everything fits at its natural width");
    let x = |w: &gtk::Widget| {
        w.compute_point(&bar, &gtk::graphene::Point::new(0.0, 0.0))
            .unwrap()
            .x() as i32
    };
    let xs: Vec<i32> = widgets.iter().map(x).collect();
    assert!(xs.windows(2).all(|p| p[0] < p[1]), "in order: {xs:?}");
    assert!(x(&complete) - (xs[4] + 32) >= GAP, "the gap before Complete");
    assert!(!more.is_child_visible(), "no ⋮ while everything fits");
    bar.size_allocate(&gtk::Allocation::new(0, 0, natural - 1, 32), -1);
    assert_eq!(
        bar.hidden(),
        vec![Slot::Tags, Slot::Assign],
        "Assign, then Tags, in the bar's order"
    );
    assert!(more.is_child_visible() && complete.is_child_visible() && widgets[0].is_child_visible());
    bar.size_allocate(&gtk::Allocation::new(0, 0, 10, 32), -1);
    assert_eq!(
        bar.hidden(),
        vec![Slot::Move, Slot::Tags, Slot::Assign, Slot::Delete]
    );
    assert!(
        widgets[0].is_child_visible() && complete.is_child_visible(),
        "When and Complete stay"
    );
}
