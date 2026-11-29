//! Names for screen readers. Every control a person can reach with the
//! keyboard carries one: the label shown with it (`labelled_by`), or a name of
//! its own when nothing is shown (`name`, for icon buttons and inline fields).
//! In debug builds `unnamed` walks a widget tree and lists the controls
//! without one; the `a11y` step of a `DINGEN_DO` script and the tests use it.

use gtk::accessible::{Property, Relation};
use gtk::prelude::*;

/// Names a control after the label shown with it.
pub(super) fn labelled_by(control: &impl IsA<gtk::Accessible>, label: &impl IsA<gtk::Accessible>) {
    control.update_relation(&[Relation::LabelledBy(&[label.upcast_ref()])]);
}

/// Gives a control a name of its own, for one that shows no words.
pub(super) fn name(control: &impl IsA<gtk::Accessible>, name: &str) {
    control.update_property(&[Property::Label(name)]);
}

/// Sets a field's placeholder, and names the field after it: a field shown
/// without a label of its own (a label shown with it, `labelled_by`, goes
/// before this name).
pub(super) fn placeholder(field: &impl IsA<gtk::Widget>, text: Option<&str>) {
    let widget = field.upcast_ref::<gtk::Widget>();
    if let Some(entry) = widget.downcast_ref::<gtk::Entry>() {
        entry.set_placeholder_text(text);
    } else if let Some(entry) = widget.downcast_ref::<gtk::PasswordEntry>() {
        entry.set_placeholder_text(text);
    }
    if let Some(text) = text.filter(|t| t.chars().any(char::is_alphanumeric)) {
        widget.update_property(&[Property::Label(text)]);
    }
}

/// Sets a control's tooltip, and names it after the tooltip when it shows
/// no words of its own; one with words gets the tooltip as its description.
pub(super) fn tip(control: &impl IsA<gtk::Widget>, text: Option<&str>) {
    control.set_tooltip_text(text);
    let Some(text) = text else {
        return;
    };
    let words =
        control.is::<gtk::Button>() || control.is::<gtk::MenuButton>() || control.is::<gtk::CheckButton>();
    if words && shown_words(control.upcast_ref()) {
        control
            .upcast_ref::<gtk::Widget>()
            .update_property(&[Property::Description(text)]);
    } else {
        control
            .upcast_ref::<gtk::Widget>()
            .update_property(&[Property::Label(text)]);
    }
}

/// The name of an area or agent icon, for screen readers.
pub(super) fn icon_word(icon: Option<&str>) -> &'static str {
    crate::i18n::tr(match icon {
        Some("home") => "Home",
        Some("briefcase") => "Briefcase",
        Some("building") => "Building",
        Some("heart") => "Heart",
        Some("heart-pulse") => "Health",
        Some("dumbbell") => "Dumbbell",
        Some("wrench") => "Wrench",
        Some("hammer") => "Hammer",
        Some("server") => "Server",
        Some("cpu") => "Chip",
        Some("bot") => "Robot",
        Some("code") => "Code",
        Some("laptop") => "Laptop",
        Some("wallet") => "Wallet",
        Some("piggy-bank") => "Piggy bank",
        Some("bitcoin") => "Bitcoin",
        Some("landmark") => "Bank",
        Some("receipt") => "Receipt",
        Some("book-open") => "Book",
        Some("graduation-cap") => "Graduation cap",
        Some("pen-line") => "Pen",
        Some("palette") => "Palette",
        Some("camera") => "Camera",
        Some("music") => "Music",
        Some("gamepad") => "Gaming",
        Some("plane") => "Plane",
        Some("car") => "Car",
        Some("bike") => "Bike",
        Some("trees") => "Trees",
        Some("sprout") => "Sprout",
        Some("sun") => "Sun",
        Some("dog") => "Dog",
        Some("baby") => "Baby",
        Some("users") => "People",
        Some("shopping-cart") => "Shopping cart",
        Some("utensils") => "Cutlery",
        Some("coffee") => "Coffee",
        Some("gift") => "Gift",
        Some("calendar") => "Calendar",
        Some("clipboard-list") => "Checklist",
        Some("folder") => "Folder",
        Some("archive") => "Archive",
        Some("globe") => "Globe",
        Some("zap") => "Lightning",
        Some("shield") => "Shield",
        Some("lightbulb") => "Light bulb",
        Some("star") => "Star",
        Some("flag") => "Flag",
        _ => "Default icon",
    })
}

/// The name of a colour, for screen readers.
pub(super) fn color_word(color: &str) -> &'static str {
    crate::i18n::tr(match color {
        "red" => "Red",
        "orange" => "Orange",
        "yellow" => "Yellow",
        "green" => "Green",
        "mint" => "Mint",
        "blue" => "Blue",
        "indigo" => "Indigo",
        "purple" => "Purple",
        "pink" => "Pink",
        _ => "Gray",
    })
}

/// Whether a widget is a control that needs a name, and so is checked.
#[cfg(any(test, debug_assertions))]
fn is_control(widget: &gtk::Widget) -> bool {
    widget.is::<gtk::Button>()
        || widget.is::<gtk::MenuButton>()
        || widget.is::<gtk::CheckButton>()
        || widget.is::<gtk::Switch>()
        || widget.is::<gtk::Entry>()
        || widget.is::<gtk::PasswordEntry>()
        || widget.is::<gtk::SearchEntry>()
        || widget.is::<gtk::SpinButton>()
        || widget.is::<gtk::TextView>()
        || widget.is::<gtk::DropDown>()
        || widget.is::<gtk::Calendar>()
        || widget.is::<gtk::Scale>()
        // A row or grip made focusable by hand.
        || (widget.is::<gtk::Box>() && widget.is_focusable())
}

/// Controls whose parts GTK builds and names itself: not walked into.
#[cfg(any(test, debug_assertions))]
fn is_whole(widget: &gtk::Widget) -> bool {
    widget.is::<gtk::Entry>()
        || widget.is::<gtk::PasswordEntry>()
        || widget.is::<gtk::SearchEntry>()
        || widget.is::<gtk::SpinButton>()
        || widget.is::<gtk::DropDown>()
        || widget.is::<gtk::Calendar>()
        || widget.is::<gtk::Scale>()
}

/// The words a button shows, which GTK names it after.
fn shown_words(widget: &gtk::Widget) -> bool {
    if let Some(label) = widget.downcast_ref::<gtk::Label>() {
        return label.is_visible() && !label.text().trim().is_empty();
    }
    let mut child = widget.first_child();
    while let Some(c) = child {
        if shown_words(&c) {
            return true;
        }
        child = c.next_sibling();
    }
    false
}

#[cfg(any(test, debug_assertions))]
fn is_named(widget: &gtk::Widget) -> bool {
    if gtk::test_accessible_has_property(widget, gtk::AccessibleProperty::Label)
        || gtk::test_accessible_has_relation(widget, gtk::AccessibleRelation::LabelledBy)
    {
        return true;
    }
    let named_by_content =
        widget.is::<gtk::Button>() || widget.is::<gtk::MenuButton>() || widget.is::<gtk::CheckButton>();
    named_by_content && shown_words(widget)
}

/// The controls under `root` (itself included) that have no name, each as
/// its type, widget name and CSS classes, to find it by.
#[cfg(any(test, debug_assertions))]
pub(super) fn unnamed(root: &gtk::Widget) -> Vec<String> {
    let mut found = Vec::new();
    walk(root, &mut found);
    found
}

#[cfg(any(test, debug_assertions))]
fn walk(widget: &gtk::Widget, found: &mut Vec<String>) {
    if is_control(widget) && !is_named(widget) {
        let classes = widget.css_classes().join(".");
        found.push(format!(
            "{} #{} .{}",
            widget.type_().name(),
            widget.widget_name(),
            classes
        ));
    }
    if is_whole(widget) {
        return;
    }
    let mut child = widget.first_child();
    while let Some(c) = child {
        walk(&c, found);
        child = c.next_sibling();
    }
}

/// GTK is started for these tests only on a display meant for it: run them
/// with `GDK_BACKEND=broadway` and a `gtk4-broadwayd` of your own
/// (`dev/a11y-test.sh`), never on the desktop's own display.
#[cfg(test)]
pub(super) fn test_display() -> bool {
    if std::env::var("GDK_BACKEND").as_deref() != Ok("broadway") {
        return false;
    }
    gtk::init().expect("GTK on the Broadway display");
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_controls_without_a_name() {
        if !test_display() {
            return;
        }
        let root = gtk::Box::new(gtk::Orientation::Vertical, 0);
        let bare = gtk::Entry::new();
        bare.set_widget_name("bare");
        let shown = gtk::Label::new(Some("Email address"));
        let labelled = gtk::Entry::new();
        labelled_by(&labelled, &shown);
        let icon_only = gtk::Button::new();
        icon_only.set_child(Some(&gtk::Image::new()));
        icon_only.set_widget_name("icon-only");
        let icon_named = gtk::Button::new();
        icon_named.set_child(Some(&gtk::Image::new()));
        name(&icon_named, "Close");
        let worded = gtk::Button::with_label("Save");
        let check = gtk::CheckButton::with_label("Self-hosted");
        let switch = gtk::Switch::new();
        switch.set_widget_name("switch");
        let row = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        row.set_focusable(true);
        row.set_widget_name("row");
        for w in [
            bare.upcast_ref::<gtk::Widget>(),
            shown.upcast_ref(),
            labelled.upcast_ref(),
            icon_only.upcast_ref(),
            icon_named.upcast_ref(),
            worded.upcast_ref(),
            check.upcast_ref(),
            switch.upcast_ref(),
            row.upcast_ref(),
        ] {
            root.append(w);
        }
        let found = unnamed(root.upcast_ref());
        let names: Vec<&str> = found
            .iter()
            .map(|f| f.split(" #").nth(1).unwrap().split(' ').next().unwrap())
            .collect();
        assert_eq!(names, ["bare", "icon-only", "switch", "row"], "{found:?}");

        // The screens that can be built without a signed-in window. GTK runs
        // on one thread, so they are all checked in this one test.
        let (signin, _) = super::super::signin::build_signin();
        assert_eq!(unnamed(signin.upcast_ref()), Vec::<String>::new());
        let palette = crate::theme::Palette::dingen(false);
        let close = super::super::icon_button("x", "Close", &palette);
        assert_eq!(unnamed(close.upcast_ref()), Vec::<String>::new());
    }
}
