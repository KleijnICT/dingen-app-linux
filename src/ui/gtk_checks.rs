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
