//! Small building blocks: labels, boxes, dates for people, icons in buttons.

use super::*;

/// "Dingen 1.0.0-beta.2", as the web app shows it in the sidebar's foot.
pub(super) fn version_label() -> String {
    format!("Dingen {}", env!("CARGO_PKG_VERSION"))
}

pub(super) fn today() -> String {
    glib::DateTime::now_local()
        .and_then(|now| now.format("%Y-%m-%d"))
        .map(String::from)
        .unwrap_or_default()
}

pub(super) fn local_date(date: &str) -> Option<glib::DateTime> {
    let (y, m, d) = dates::split(date)?;
    glib::DateTime::from_local(y as i32, m as i32, d as i32, 0, 0, 0.0).ok()
}

/// A date for people: "Tomorrow", "Friday 27 November", with the year when it is another.
pub(super) fn date_words(date: &str, today: &str) -> String {
    match dates::days_between(today, date) {
        Some(0) => return tr("Today").to_string(),
        Some(1) => return tr("Tomorrow").to_string(),
        Some(-1) => return tr("Yesterday").to_string(),
        _ => {}
    }
    let year = date.get(0..4) != today.get(0..4);
    local_date(date)
        .map(|d| written_date(&d, Some(false), false, year))
        .unwrap_or_else(|| date.to_string())
}

/// A date in the app's language (not the system's locale): the day's name
/// (`Some(short)`), its number, the month (short or not) and the year.
pub(super) fn written_date(d: &glib::DateTime, day: Option<bool>, short_month: bool, year: bool) -> String {
    let mut words = vec![];
    if let Some(short) = day {
        words.push(crate::i18n::day_name(d.day_of_week() as usize - 1, short).to_string());
    }
    words.push(d.day_of_month().to_string());
    words.push(crate::i18n::month_name(d.month() as usize - 1, short_month).to_string());
    if year {
        words.push(d.year().to_string());
    }
    words.join(" ")
}

pub(super) fn short_date(date: &str, today: &str) -> String {
    match dates::days_between(today, date) {
        Some(0) => return tr("Today").to_string(),
        Some(1) => return tr("Tomorrow").to_string(),
        Some(-1) => return tr("Yesterday").to_string(),
        _ => {}
    }
    let year = date.get(0..4) != today.get(0..4);
    local_date(date)
        .map(|d| written_date(&d, None, true, year))
        .unwrap_or_else(|| date.to_string())
}

/// The local day of an instant.
pub(super) fn day_of_instant(instant: &str) -> String {
    glib::DateTime::from_iso8601(instant, None)
        .and_then(|t| t.to_local())
        .and_then(|t| t.format("%Y-%m-%d"))
        .map(String::from)
        .unwrap_or_else(|_| instant.chars().take(10).collect())
}

pub(super) fn label(text: &str, classes: &[&str]) -> gtk::Label {
    let label = gtk::Label::new(Some(text));
    label.set_xalign(0.0);
    for class in classes {
        label.add_css_class(class);
    }
    label
}

/// Lets a label take the room it gets instead of asking for its whole text.
pub(super) fn flexible(label: &gtk::Label) {
    label.set_hexpand(true);
    label.set_width_chars(1);
    label.set_max_width_chars(1);
}

/// The window buttons, where the desktop draws none. A tiling compositor like
/// Hyprland manages windows itself, so there they are left out.
pub(super) fn window_controls() -> gtk::WindowControls {
    let controls = gtk::WindowControls::new(gtk::PackType::End);
    controls.set_visible(std::env::var_os("HYPRLAND_INSTANCE_SIGNATURE").is_none());
    controls
}

pub(super) fn row_box(spacing: i32) -> gtk::Box {
    gtk::Box::new(gtk::Orientation::Horizontal, spacing)
}

pub(super) fn column(spacing: i32) -> gtk::Box {
    gtk::Box::new(gtk::Orientation::Vertical, spacing)
}

pub(super) fn clear(container: &gtk::Box) {
    while let Some(child) = container.first_child() {
        container.remove(&child);
    }
}

/// The progress of a project as a pie, like in the web app.
pub(super) fn progress_pie(progress: f64, color: &str, someday: bool) -> gtk::DrawingArea {
    let area = gtk::DrawingArea::new();
    area.set_content_width(18);
    area.set_content_height(18);
    area.set_valign(gtk::Align::Center);
    let rgba = gtk::gdk::RGBA::parse(color).unwrap_or(gtk::gdk::RGBA::BLACK);
    area.set_draw_func(move |_, cr, width, height| {
        let (cx, cy) = (width as f64 / 2.0, height as f64 / 2.0);
        let radius = cx.min(cy) - 1.5;
        cr.set_source_rgba(rgba.red() as f64, rgba.green() as f64, rgba.blue() as f64, 1.0);
        cr.set_line_width(1.6);
        if someday {
            cr.set_dash(&[1.6, 2.6], 0.0);
        }
        cr.arc(cx, cy, radius, 0.0, std::f64::consts::TAU);
        let _ = cr.stroke();
        if progress > 0.0 {
            let start = -std::f64::consts::FRAC_PI_2;
            cr.move_to(cx, cy);
            cr.arc(
                cx,
                cy,
                radius - 2.2,
                start,
                start + progress.min(1.0) * std::f64::consts::TAU,
            );
            cr.close_path();
            let _ = cr.fill();
        }
    });
    area
}

pub(super) fn describe_repeat(task: &Task) -> Option<String> {
    let rule = task.repeat.as_ref()?;
    let text = match (rule.every, rule.unit.as_str()) {
        (1, "day") => tr("every day").to_string(),
        (1, "week") => tr("every week").to_string(),
        (1, "month") => tr("every month").to_string(),
        (1, "year") => tr("every year").to_string(),
        (n, "day") => tr("every {n} days").replace("{n}", &n.to_string()),
        (n, "week") => tr("every {n} weeks").replace("{n}", &n.to_string()),
        (n, "month") => tr("every {n} months").replace("{n}", &n.to_string()),
        (n, _) => tr("every {n} years").replace("{n}", &n.to_string()),
    };
    Some(if rule.basis == "completion" {
        format!("{text}, {}", tr("after completion"))
    } else {
        text
    })
}

/// Today's date in full, for under the title of Today.
pub(super) fn date_words_long(today: &str) -> String {
    local_date(today)
        .map(|d| written_date(&d, Some(false), false, false))
        .unwrap_or_else(|| today.to_string())
}

pub(super) fn icon_button(name: &str, tooltip: &str, palette: &Palette) -> gtk::Button {
    let button = gtk::Button::new();
    button.set_child(Some(&icon(name, palette.get("muted"), 18)));
    button.add_css_class("icon-button");
    super::a11y::tip(&button, Some(tooltip));
    button.set_valign(gtk::Align::Center);
    button
}

pub(super) fn pane_head() -> gtk::Box {
    let head = row_box(8);
    head.add_css_class("pane-head");
    head
}

pub(super) fn entry(placeholder: &str, purpose: gtk::InputPurpose) -> gtk::Entry {
    let entry = gtk::Entry::new();
    super::a11y::placeholder(&entry, Some(placeholder));
    entry.set_input_purpose(purpose);
    entry.add_css_class("field");
    entry
}

/// A wrapping text view measures its height before it knows its width, and
/// comes out far too tall; measured again once it is shown, it fits.
pub(super) fn settle_height(view: &gtk::TextView) {
    view.connect_map(|view| {
        let view = view.clone();
        glib::idle_add_local_once(move || view.queue_resize());
    });
}

/// Opens an address in the browser (or another app for it).
pub(super) fn open_uri(widget: &impl IsA<gtk::Widget>, uri: &str) {
    #[cfg(debug_assertions)]
    if std::env::var_os("DINGEN_DO").is_some() {
        // A scripted run opens nothing on the desktop.
        eprintln!("open: {uri}");
        return;
    }
    let window = widget.as_ref().root().and_downcast::<gtk::Window>();
    gtk::UriLauncher::new(uri).launch(window.as_ref(), gtk::gio::Cancellable::NONE, |_| {});
}

/// Marks the links in a text view, and opens one on a click while the text
/// is not being edited, or on Ctrl+click.
pub(super) fn linkify(view: &gtk::TextView) {
    let buffer = view.buffer();
    let tag = gtk::TextTag::builder()
        .name("link")
        .underline(pango::Underline::Single)
        .build();
    view.add_css_class("linked");
    buffer.tag_table().add(&tag);
    let mark = move |buffer: &gtk::TextBuffer| {
        let (start, end) = buffer.bounds();
        buffer.remove_tag_by_name("link", &start, &end);
        let text = buffer.text(&start, &end, false);
        for link in crate::linkify::links(&text) {
            let from = buffer.iter_at_offset(link.start as i32);
            let to = buffer.iter_at_offset(link.end as i32);
            buffer.apply_tag_by_name("link", &from, &to);
        }
    };
    mark(&buffer);
    buffer.connect_changed(mark);
    let click = gtk::GestureClick::new();
    click.set_propagation_phase(gtk::PropagationPhase::Capture);
    click.connect_pressed(|gesture, _, x, y| {
        let Some(view) = gesture.widget().and_downcast::<gtk::TextView>() else {
            return;
        };
        let ctrl = gesture
            .current_event_state()
            .contains(gtk::gdk::ModifierType::CONTROL_MASK);
        if view.has_focus() && !ctrl {
            return;
        }
        let (bx, by) = view.window_to_buffer_coords(gtk::TextWindowType::Widget, x as i32, y as i32);
        let Some(iter) = view.iter_at_location(bx, by) else {
            return;
        };
        let buffer = view.buffer();
        let (start, end) = buffer.bounds();
        let text = buffer.text(&start, &end, false);
        let at = iter.offset() as usize;
        if let Some(link) = crate::linkify::links(&text)
            .into_iter()
            .find(|l| l.start <= at && at < l.end)
        {
            gesture.set_state(gtk::EventSequenceState::Claimed);
            open_uri(&view, &link.href);
        }
    });
    view.add_controller(click);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates_are_written_in_the_app_language() {
        // English here: Dutch only with the Omarchy language or LANG set to nl.
        if crate::i18n::language() != "en" {
            return;
        }
        assert_eq!(date_words("2026-11-27", "2026-11-25"), "Friday 27 November");
        assert_eq!(date_words("2027-01-04", "2026-11-25"), "Monday 4 January 2027");
        assert_eq!(short_date("2026-12-05", "2026-11-25"), "5 Dec");
        assert_eq!(date_words_long("2026-12-02"), "Wednesday 2 December");
        assert_eq!(crate::i18n::day_name(6, true), "Sun");
    }
}
