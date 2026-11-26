//! A development aid, only in debug builds: `DINGEN_DO` holds a script, one
//! step per line, that drives the window without a pointer or keyboard, so a
//! screen can be reached and checked on a monitor nobody looks at.
//!
//! Steps name a widget by the text it shows, its tooltip, its placeholder or,
//! with `#`, its widget name:
//!
//! - `click:Sign in` presses a button, toggles a check, opens a menu button
//! - `fill:#email=someone@example.org` sets the text of a field
//! - `enter:#password` presses Enter in a field
//! - `action:win.sync` activates an action; `action:win.go=today` with a string
//! - `wait:500` waits that many milliseconds more
//! - `shot:name` saves a screenshot of the DINGENTEST monitor in `DINGEN_SHOTS`
//! - `quit` closes the app

use super::*;
use std::time::Duration;

/// Every descendant of a widget, depth first, visible ones only.
fn descendants(root: &gtk::Widget, out: &mut Vec<gtk::Widget>) {
    let mut child = root.first_child();
    while let Some(widget) = child {
        if widget.is_visible() {
            out.push(widget.clone());
            descendants(&widget, out);
        }
        child = widget.next_sibling();
    }
}

/// The texts a widget shows: its own label and those of its descendants,
/// leaving out the popovers it owns.
fn texts(widget: &gtk::Widget) -> Vec<String> {
    let mut out = vec![];
    if let Some(label) = widget.downcast_ref::<gtk::Label>() {
        out.push(label.text().to_string());
    }
    let mut child = widget.first_child();
    while let Some(next) = child {
        if next.is_visible() && !next.is::<gtk::Popover>() {
            out.extend(texts(&next));
        }
        child = next.next_sibling();
    }
    out
}

fn matches(widget: &gtk::Widget, name: &str) -> bool {
    if let Some(id) = name.strip_prefix('#') {
        return widget.widget_name() == id;
    }
    if widget.tooltip_text().as_deref() == Some(name) {
        return true;
    }
    if let Some(entry) = widget.downcast_ref::<gtk::Entry>() {
        return entry.placeholder_text().as_deref() == Some(name);
    }
    if let Some(check) = widget.downcast_ref::<gtk::CheckButton>() {
        return check.label().as_deref() == Some(name);
    }
    let clickable = widget.is::<gtk::Button>() || widget.is::<gtk::MenuButton>();
    clickable && texts(widget).iter().any(|t| t == name)
}

/// The widget a step names, in the window or in an open popover.
fn find(window: &gtk::Window, name: &str) -> Option<gtk::Widget> {
    let mut all = vec![];
    descendants(window.upcast_ref(), &mut all);
    all.into_iter().find(|w| w.is_mapped() && matches(w, name))
}

fn step(window: &gtk::Window, line: &str) -> Result<Option<u64>, String> {
    let (verb, rest) = line.split_once(':').unwrap_or((line, ""));
    let named = |name: &str| find(window, name).ok_or_else(|| format!("nothing named {name:?}"));
    match verb {
        "click" => {
            let widget = named(rest)?;
            if let Some(check) = widget.downcast_ref::<gtk::CheckButton>() {
                check.set_active(!check.is_active());
            } else if let Some(menu) = widget.downcast_ref::<gtk::MenuButton>() {
                // A popover that hides itself is closed at once by the
                // compositor on a window without the focus.
                if let Some(popover) = menu.popover() {
                    popover.set_autohide(false);
                }
                menu.popup();
            } else if let Some(button) = widget.downcast_ref::<gtk::Button>() {
                button.emit_clicked();
            }
        }
        "fill" => {
            let (name, text) = rest.split_once('=').unwrap_or((rest, ""));
            let widget = named(name)?;
            if let Some(view) = widget.downcast_ref::<gtk::TextView>() {
                view.buffer().set_text(text);
            } else if let Some(editable) = widget.dynamic_cast_ref::<gtk::Editable>() {
                editable.set_text(text);
            } else {
                return Err(format!("{name:?} takes no text"));
            }
        }
        "enter" => {
            named(rest)?.emit_by_name::<()>("activate", &[]);
        }
        "action" => {
            let (name, parameter) = match rest.split_once('=') {
                Some((name, value)) => (name, Some(value.to_variant())),
                None => (rest, None),
            };
            let full = if name.contains('.') {
                name.to_string()
            } else {
                format!("win.{name}")
            };
            let done = WidgetExt::activate_action(window, &full, parameter.as_ref()).ok();
            done.ok_or_else(|| format!("no action {name:?}"))?;
        }
        "wait" => return Ok(rest.parse().ok()),
        "shot" => {
            let dir = std::env::var("DINGEN_SHOTS").unwrap_or_else(|_| ".".into());
            let file = format!("{dir}/{rest}.png");
            std::process::Command::new("grim")
                .args(["-o", "DINGENTEST", &file])
                .status()
                .map_err(|e| e.to_string())?;
        }
        "quit" => {
            if let Some(app) = window.application() {
                app.quit();
            }
        }
        _ => return Err(format!("unknown step {line:?}")),
    }
    Ok(None)
}

/// Runs the script in `DINGEN_DO`, one step every 600 ms.
pub(super) fn run(window: &adw::ApplicationWindow) {
    let Ok(script) = std::env::var("DINGEN_DO") else {
        return;
    };
    let steps: Vec<String> = script
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with("//"))
        .map(str::to_string)
        .collect();
    let window: gtk::Window = window.clone().upcast();
    glib::spawn_future_local(async move {
        glib::timeout_future(Duration::from_millis(1500)).await;
        for line in steps {
            let pause = match step(&window, &line) {
                Ok(extra) => {
                    eprintln!("dev: {line}");
                    extra.unwrap_or(0)
                }
                Err(error) => {
                    eprintln!("dev: {line}: {error}");
                    0
                }
            };
            glib::timeout_future(Duration::from_millis(600 + pause)).await;
        }
    });
}
