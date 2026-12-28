//! A development aid, only in debug builds: `DINGEN_DO` holds a script, one
//! step per line, that drives the window without a pointer or keyboard, so a
//! screen can be reached and checked on a monitor nobody looks at.
//!
//! Steps name a widget by the text it shows, its tooltip, its placeholder or,
//! with `#`, its widget name:
//!
//! - `click:Sign in` presses a button, toggles a check, opens a menu button
//! - `check:Self-hosted` ticks a check (never unticks it)
//! - `fill:#email=someone@example.org` sets the text of a field
//! - `enter:#password` presses Enter in a field; `enter:` in the focused one
//! - `type:text` puts text in the focused field; `focus:#name` gives it,
//!   `blur` takes it away
//! - `key:#title=Return` sends a key to the key handlers of a widget, or of
//!   the window with `key:window=Down` (add `+shift`, `+ctrl`, `+alt` or
//!   `+super` for those)
//! - `action:win.sync` activates an action; `action:win.go=today` with a string
//! - `drag:row:<id>>sidebar:today` drops what a widget drags on another
//!   widget (add ` below` to drop on its lower half)
//! - `gap:row:<id>>row:<id>+20` drops it in the list that many pixels below
//!   the top of a widget (between rows, or under the last one)
//! - `answer:move` answers the question on screen, and prints it
//! - `row:@<title>` (any `<prefix>@<text>`) in `drag:`, `gap:` and `class:`
//!   names a widget by the text it shows
//! - `class:row:@<title>=drop-after` puts a style class on a widget (to see a
//!   mark of a drag that a pointer would show)
//! - `names:row:` prints the names of the shown widgets that start so, in order
//! - `calendar:2026-12-01` picks a day in the calendar on screen
//! - `rightclick:#row:<id>` opens the menu of a right click
//! - `select:#who=2` picks the item at that place in a drop-down
//! - `wait:500` waits that many milliseconds more
//! - `shot:name` saves a screenshot of the DINGENTEST monitor in `DINGEN_SHOTS`
//!   (only when every window on it is this app's)
//! - `sheetshot:name` saves the open sheet (popover) as GTK draws it;
//!   `windowshot:name` the whole window (also on a Broadway display);
//!   `resize:1280x800` sets the window's size first
//! - `print:#name` prints a label's text; `labels:class` the texts of every
//!   shown label with that style class
//! - `a11y:where` lists every control in the open windows without a name for
//!   screen readers, and fails when there is one
//! - `drawer` opens the quick-entry drawer and sends the next steps there;
//!   `main` sends them to the window again
//! - `close` closes the window (as the window manager would); `quit` quits

use super::*;
use glib::translate::IntoGlib;
use std::collections::HashMap;
use std::time::Duration;

type Drop = Rc<dyn Fn(&str, bool)>;
/// A drop in the list at a height.
type Gap = Rc<dyn Fn(&str, f64)>;
/// A drag over the list at a height, or ended.
type Edge = Rc<dyn Fn(Option<f64>)>;

thread_local! {
    /// What each draggable widget carries, and what each drop target does,
    /// by widget name; filled while drawing.
    static SOURCES: RefCell<HashMap<String, String>> = RefCell::new(HashMap::new());
    static TARGETS: RefCell<HashMap<String, Drop>> = RefCell::new(HashMap::new());
    /// A drop in the list at a height, and the list.
    static GAP: RefCell<Option<(gtk::Widget, Gap)>> = const { RefCell::new(None) };
    /// A drag held at a height over the list (`None`: let go).
    static EDGE: RefCell<Option<Edge>> = const { RefCell::new(None) };
    /// The question on screen.
    static DIALOG: RefCell<Option<adw::AlertDialog>> = const { RefCell::new(None) };
}

pub(super) fn register_gap(area: &gtk::Widget, drop: Gap) {
    GAP.with(|g| *g.borrow_mut() = Some((area.clone(), drop)));
}

pub(super) fn register_edge(edge: Edge) {
    EDGE.with(|e| *e.borrow_mut() = Some(edge));
}

pub(super) fn register_dialog(dialog: &adw::AlertDialog) {
    DIALOG.with(|d| *d.borrow_mut() = Some(dialog.clone()));
}

pub(super) fn register_source(name: &str, payload: &str) {
    if !name.is_empty() {
        SOURCES.with(|s| s.borrow_mut().insert(name.to_string(), payload.to_string()));
    }
}

pub(super) fn register_target(name: &str, drop: Drop) {
    if !name.is_empty() {
        TARGETS.with(|t| t.borrow_mut().insert(name.to_string(), drop));
    }
}

/// A widget name, where `<prefix>@<title>` names the widget whose name
/// starts with the prefix and that shows that text, as `row:@Call Mum` or
/// `nav:@Garden makeover` (ids differ on every start of a demo server).
fn resolve(window: &gtk::Window, name: &str) -> Result<String, String> {
    let Some((prefix, title)) = name.split_once('@') else {
        return Ok(name.to_string());
    };
    let mut all = vec![];
    descendants(window.upcast_ref(), &mut all);
    all.iter()
        .filter(|w| w.widget_name().starts_with(prefix) && w.is_mapped())
        .find(|widget| {
            let mut inside = vec![];
            descendants(widget, &mut inside);
            inside
                .iter()
                .any(|w| w.downcast_ref::<gtk::Label>().is_some_and(|l| l.text() == title))
        })
        .map(|widget| widget.widget_name().to_string())
        .ok_or_else(|| format!("nothing {prefix}… shows {title:?}"))
}

/// The scrolled list of the content pane.
fn content_scroll(window: &gtk::Window) -> Result<gtk::ScrolledWindow, String> {
    let mut all = vec![];
    descendants(window.upcast_ref(), &mut all);
    let body = all
        .into_iter()
        .find(|w| w.has_css_class("content-body"))
        .ok_or("no list")?;
    body.ancestor(gtk::ScrolledWindow::static_type())
        .and_downcast()
        .ok_or_else(|| "a list that does not scroll".to_string())
}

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
    // `Home@sheet` looks only in an open sheet.
    if let Some(name) = name.strip_suffix("@sheet") {
        return all
            .into_iter()
            .filter(|w| w.is::<gtk::Popover>() && w.is_mapped())
            .find_map(|popover| {
                let mut inside = vec![];
                descendants(&popover, &mut inside);
                inside.into_iter().find(|w| w.is_mapped() && matches(w, name))
            });
    }
    all.into_iter().find(|w| w.is_mapped() && matches(w, name))
}

/// The text field with the focus (an entry, not its inner text).
fn focused(window: &gtk::Window) -> Result<gtk::Widget, String> {
    let mut widget = gtk::prelude::GtkWindowExt::focus(window).ok_or("nothing has the focus")?;
    while widget.is::<gtk::Text>() {
        widget = widget.parent().ok_or("a text without a field")?;
    }
    if let Some(entry) = widget
        .parent()
        .filter(|p| p.is::<gtk::Entry>() || p.is::<gtk::PasswordEntry>())
    {
        widget = entry;
    }
    Ok(widget)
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
                match menu.popover() {
                    // A click on the button of an open sheet closes it.
                    Some(popover) if popover.is_visible() => popover.popdown(),
                    Some(popover) => {
                        popover.set_autohide(false);
                        menu.popup();
                    }
                    None => menu.popup(),
                }
            } else if let Some(button) = widget.downcast_ref::<gtk::Button>() {
                button.emit_clicked();
            }
        }
        "check" => {
            // Ticks a check (never unticks it, unlike `click`).
            named(rest)?
                .downcast_ref::<gtk::CheckButton>()
                .ok_or("not a check")?
                .set_active(true);
        }
        "fill" => {
            let (name, text) = rest.split_once('=').unwrap_or((rest, ""));
            let widget = named(name)?;
            if let Some(view) = widget.downcast_ref::<gtk::TextView>() {
                view.buffer().set_text(text);
            } else if let Some(spin) = widget.downcast_ref::<gtk::SpinButton>() {
                spin.set_value(text.parse().map_err(|_| format!("{text:?} is no number"))?);
            } else if let Some(editable) = widget.dynamic_cast_ref::<gtk::Editable>() {
                editable.set_text(text);
            } else {
                return Err(format!("{name:?} takes no text"));
            }
        }
        "enter" => {
            let widget = if rest.is_empty() {
                focused(window)?
            } else {
                named(rest)?
            };
            widget.emit_by_name::<()>("activate", &[]);
        }
        "type" => {
            let widget = focused(window)?;
            if let Some(view) = widget.downcast_ref::<gtk::TextView>() {
                view.buffer().set_text(rest);
            } else if let Some(editable) = widget.dynamic_cast_ref::<gtk::Editable>() {
                editable.set_text(rest);
            }
        }
        "select" => {
            let (name, index) = rest.split_once('=').ok_or("select:<dropdown>=<index>")?;
            let index: u32 = index.parse().map_err(|_| format!("{index:?} is no number"))?;
            named(name)?
                .downcast_ref::<gtk::DropDown>()
                .ok_or("not a drop-down")?
                .set_selected(index);
        }
        "focus" => {
            named(rest)?.grab_focus();
        }
        "blur" => gtk::prelude::GtkWindowExt::set_focus(window, None::<&gtk::Widget>),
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
        "drag" => {
            let (from, to) = rest.split_once('>').ok_or("drag:<from>><to>")?;
            let (to, below) = match to.strip_suffix(" below") {
                Some(to) => (to, true),
                None => (to, false),
            };
            let (from, to) = (resolve(window, from)?, resolve(window, to)?);
            let (from, to) = (from.as_str(), to.as_str());
            let payload = SOURCES
                .with(|s| s.borrow().get(from).cloned())
                .ok_or_else(|| format!("nothing drags as {from:?}"))?;
            let drop = TARGETS
                .with(|t| t.borrow().get(to).cloned())
                .ok_or_else(|| format!("nothing takes drops as {to:?}"))?;
            drop(&payload, below);
        }
        "gap" => {
            let (from, to) = rest.split_once('>').ok_or("gap:<from>><widget>+<pixels>")?;
            let (to, offset) = to.rsplit_once('+').ok_or("gap:<from>><widget>+<pixels>")?;
            let offset: f32 = offset.parse().map_err(|_| "pixels as a number")?;
            let (from, to) = (resolve(window, from)?, resolve(window, to)?);
            let (from, to) = (from.as_str(), to.as_str());
            let payload = SOURCES
                .with(|s| s.borrow().get(from).cloned())
                .ok_or_else(|| format!("nothing drags as {from:?}"))?;
            let (area, drop) = GAP.with(|g| g.borrow().clone()).ok_or("no list takes drops")?;
            let widget = named(&format!("#{to}"))?;
            let bounds = widget.compute_bounds(&area).ok_or("not in the list")?;
            drop(&payload, f64::from(bounds.y() + offset));
        }
        "class" => {
            let (name, class) = rest.split_once('=').ok_or("class:<widget>=<class>")?;
            let widget = if name.contains('@') {
                named(&format!("#{}", resolve(window, name)?))?
            } else {
                named(name)?
            };
            widget.add_css_class(class);
        }
        "names" => {
            let mut all = vec![];
            descendants(window.upcast_ref(), &mut all);
            let names: Vec<String> = all
                .iter()
                .filter(|w| w.is_mapped())
                .map(|w| w.widget_name().to_string())
                .filter(|n| n.starts_with(rest))
                .collect();
            eprintln!("dev: names {rest} {}", names.join(" "));
        }
        "answer" => {
            let dialog = DIALOG
                .with(|d| d.borrow_mut().take())
                .ok_or("no question on screen")?;
            eprintln!("dev: asked {}", dialog.heading().unwrap_or_default());
            dialog.emit_by_name::<()>("response", &[&rest]);
            dialog.force_close();
        }
        "key" => {
            let (name, key) = rest.split_once('=').ok_or("key:<widget>=<key>")?;
            let mut state = gtk::gdk::ModifierType::empty();
            let mut parts = key.split('+');
            let key = parts.next().unwrap_or_default();
            for part in parts {
                state |= match part {
                    "shift" => gtk::gdk::ModifierType::SHIFT_MASK,
                    "ctrl" => gtk::gdk::ModifierType::CONTROL_MASK,
                    "alt" => gtk::gdk::ModifierType::ALT_MASK,
                    "super" => gtk::gdk::ModifierType::SUPER_MASK,
                    _ => gtk::gdk::ModifierType::empty(),
                };
            }
            let keyval = gtk::gdk::Key::from_name(key).ok_or_else(|| format!("no key {key:?}"))?;
            let widget = if name == "window" {
                window.clone().upcast()
            } else {
                named(name)?
            };
            let controllers = widget.observe_controllers();
            let mut handled = false;
            for i in 0..controllers.n_items() {
                let Some(keys) = controllers.item(i).and_downcast::<gtk::EventControllerKey>() else {
                    continue;
                };
                handled |= keys.emit_by_name::<bool>("key-pressed", &[&keyval.into_glib(), &0u32, &state]);
                if handled {
                    break;
                }
            }
            if !handled {
                return Err(format!("nobody took {key:?}"));
            }
        }
        "size" => {
            // The sizes of a widget and its ancestors, to find what takes room.
            let mut widget = Some(named(rest)?);
            while let Some(w) = widget {
                eprintln!(
                    "dev: size {} {:?} {}x{}",
                    w.type_().name(),
                    w.css_classes(),
                    w.width(),
                    w.height()
                );
                widget = w.parent();
            }
        }
        "calendar" => {
            let mut all = vec![];
            descendants(window.upcast_ref(), &mut all);
            let calendar = all
                .into_iter()
                .filter(|w| w.is_mapped())
                .find_map(|w| w.downcast::<gtk::Calendar>().ok())
                .ok_or("no calendar on screen")?;
            let (y, m, d) = dingen_core::dates::split(rest).ok_or("calendar:<yyyy-mm-dd>")?;
            let day = glib::DateTime::from_local(y as i32, m as i32, d as i32, 12, 0, 0.0)
                .map_err(|e| e.to_string())?;
            calendar.select_day(&day);
            calendar.emit_by_name::<()>("day-selected", &[]);
        }
        "rightclick" => {
            let widget = named(rest)?;
            let controllers = widget.observe_controllers();
            let gesture = (0..controllers.n_items())
                .filter_map(|i| controllers.item(i).and_downcast::<gtk::GestureClick>())
                .find(|g| g.button() == gtk::gdk::BUTTON_SECONDARY)
                .ok_or("no right click here")?;
            gesture.emit_by_name::<()>("pressed", &[&1i32, &20f64, &10f64]);
        }
        "scrollend" => {
            // Every scrolled pane to its end, to see what is below the fold.
            let mut all = vec![];
            descendants(window.upcast_ref(), &mut all);
            for scroll in all
                .into_iter()
                .filter_map(|w| w.downcast::<gtk::ScrolledWindow>().ok())
            {
                let adjustment = scroll.vadjustment();
                adjustment.set_value(adjustment.upper());
            }
        }
        "labels" => {
            // Every shown label with this style class, in order.
            let mut all = vec![];
            descendants(window.upcast_ref(), &mut all);
            let texts: Vec<String> = all
                .iter()
                .filter(|w| w.is_mapped() && w.has_css_class(rest))
                .filter_map(|w| w.downcast_ref::<gtk::Label>().map(|l| l.text().to_string()))
                .collect();
            eprintln!("dev: labels {rest} {texts:?}");
        }
        "tips" => {
            // The tooltips of every shown widget with this style class.
            let mut all = vec![];
            descendants(window.upcast_ref(), &mut all);
            let tips: Vec<String> = all
                .iter()
                .filter(|w| w.is_mapped() && w.has_css_class(rest))
                .filter_map(|w| w.tooltip_text().map(|t| t.to_string()))
                .collect();
            eprintln!("dev: tips {rest} {tips:?}");
        }
        "print" => {
            let widget = named(rest)?;
            let text = widget
                .downcast_ref::<gtk::Label>()
                .map(|l| l.text().to_string())
                .unwrap_or_default();
            eprintln!("dev: print {rest} {text}");
        }
        "fillcmd" => {
            // A field filled with what a command prints (a code worked out outside).
            let (name, command) = rest.split_once('=').ok_or("fillcmd:<widget>=<command>")?;
            let output = std::process::Command::new("sh")
                .args(["-c", command])
                .output()
                .map_err(|e| e.to_string())?;
            let text = String::from_utf8_lossy(&output.stdout).trim().to_string();
            named(name)?
                .dynamic_cast_ref::<gtk::Editable>()
                .ok_or("not a text field")?
                .set_text(&text);
        }
        "a11y" => {
            // Every control on screen, in every open window and sheet, has a name.
            let mut found = Vec::new();
            for top in gtk::Window::list_toplevels() {
                found.extend(a11y::unnamed(&top));
            }
            for line in &found {
                eprintln!("dev: a11y {rest}: no name: {line}");
            }
            if !found.is_empty() {
                return Err(format!("{} control(s) without a name", found.len()));
            }
        }
        "scroll" => {
            // `scroll:<pixels>` or `scroll:end`: the list scrolled there.
            let adjustment = content_scroll(window)?.vadjustment();
            let value = match rest {
                "end" => adjustment.upper() - adjustment.page_size(),
                n => n.parse().map_err(|_| "scroll:<pixels>|end")?,
            };
            adjustment.set_value(value);
        }
        "dragedge" => {
            // `dragedge:<y>`: a drag held at that height over the list (as
            // the pointer would be); `dragedge:end` lets go.
            let at = match rest {
                "end" => None,
                y => Some(y.parse().map_err(|_| "dragedge:<y>|end")?),
            };
            let edge = EDGE.with(|e| e.borrow().clone()).ok_or("no list")?;
            edge(at);
        }
        "scrollpos" => {
            // Where the list is scrolled to, of how much.
            let adjustment = content_scroll(window)?.vadjustment();
            eprintln!(
                "dev: scrollpos {rest} {:.0} of {:.0} (page {:.0})",
                adjustment.value(),
                adjustment.upper(),
                adjustment.page_size()
            );
        }
        "wait" => return Ok(rest.parse().ok()),
        "shot" => {
            only_window_on_test_monitor()?;
            let dir = std::env::var("DINGEN_SHOTS").unwrap_or_else(|_| ".".into());
            let file = format!("{dir}/{rest}.png");
            std::process::Command::new("grim")
                .args(["-o", "DINGENTEST", &file])
                .status()
                .map_err(|e| e.to_string())?;
        }
        "resize" => {
            // `resize:1280x800`: the window's size, for screenshots of one size.
            let (w, h) = rest.split_once('x').ok_or("resize:<width>x<height>")?;
            let (w, h): (i32, i32) = (
                w.parse().map_err(|_| "a width")?,
                h.parse().map_err(|_| "a height")?,
            );
            window.unmaximize();
            window.set_default_size(w, h);
            window.set_size_request(w, h);
        }
        "windowshot" => {
            // The whole window drawn by GTK itself into a PNG, without the
            // compositor: also on a display nobody sees (Broadway).
            let (w, h) = (window.width() as f64, window.height() as f64);
            let paintable = gtk::WidgetPaintable::new(Some(window));
            let snapshot = gtk::Snapshot::new();
            paintable.snapshot(&snapshot, w, h);
            let node = snapshot.to_node().ok_or("an empty window")?;
            let renderer = window.renderer().ok_or("no renderer")?;
            let texture = renderer.render_texture(node, None);
            let dir = std::env::var("DINGEN_SHOTS").unwrap_or_else(|_| ".".into());
            texture
                .save_to_png(format!("{dir}/{rest}.png"))
                .map_err(|e| e.to_string())?;
        }
        "sheetshot" => {
            // The open sheet (popover) drawn by GTK itself into a PNG: a
            // popup of a window without the focus is not shown by the
            // compositor, so `shot` cannot see it.
            let popover = {
                let mut all = vec![];
                descendants(window.upcast_ref(), &mut all);
                all.into_iter()
                    .find(|w| w.is::<gtk::Popover>() && w.is_mapped())
                    .ok_or("no open sheet")?
            };
            let (w, h) = (popover.width() as f64, popover.height() as f64);
            let paintable = gtk::WidgetPaintable::new(Some(&popover));
            let snapshot = gtk::Snapshot::new();
            paintable.snapshot(&snapshot, w, h);
            let node = snapshot.to_node().ok_or("an empty sheet")?;
            let native = popover.native().ok_or("a sheet without a surface")?;
            let renderer = native.renderer().ok_or("no renderer")?;
            let texture = renderer.render_texture(node, None);
            let dir = std::env::var("DINGEN_SHOTS").unwrap_or_else(|_| ".".into());
            texture
                .save_to_png(format!("{dir}/{rest}.png"))
                .map_err(|e| e.to_string())?;
        }
        "close" => window.close(),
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
    let main: gtk::Window = window.clone().upcast();
    glib::spawn_future_local(async move {
        glib::timeout_future(Duration::from_millis(1500)).await;
        let mut window = main.clone();
        for line in steps {
            if line == "drawer" || line == "main" {
                if line == "drawer" {
                    if let Some(app) = main.application().and_downcast::<adw::Application>() {
                        capture::show(&app);
                    }
                }
                window = match line.as_str() {
                    "drawer" => capture::open().unwrap_or_else(|| main.clone()),
                    _ => main.clone(),
                };
                eprintln!("dev: {line}");
                glib::timeout_future(Duration::from_millis(600)).await;
                continue;
            }
            // A window caught between two frames draws nothing: try again a
            // few times before giving up on a screenshot.
            let mut result = step(&window, &line);
            for _ in 0..8 {
                if !matches!(&result, Err(e) if e.as_str() == "an empty window") {
                    break;
                }
                window.queue_draw();
                glib::timeout_future(Duration::from_millis(300)).await;
                result = step(&window, &line);
            }
            let pause = match result {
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

/// A screenshot is taken only when the test monitor exists and every window
/// on it is this process's own: nothing of anyone else is ever captured.
fn only_window_on_test_monitor() -> Result<(), String> {
    let json = |what: &str| -> Result<serde_json::Value, String> {
        let output = std::process::Command::new("hyprctl")
            .args([what, "-j"])
            .output()
            .map_err(|e| e.to_string())?;
        serde_json::from_slice(&output.stdout).map_err(|e| e.to_string())
    };
    let monitors = json("monitors")?;
    let monitor = monitors
        .as_array()
        .and_then(|m| m.iter().find(|m| m["name"] == "DINGENTEST"))
        .ok_or("no test monitor: no screenshot")?;
    let (id, workspace) = (monitor["id"].clone(), monitor["activeWorkspace"]["id"].clone());
    let me = std::process::id();
    let clients = json("clients")?;
    let others = clients
        .as_array()
        .into_iter()
        .flatten()
        .filter(|c| c["monitor"] == id || c["workspace"]["id"] == workspace)
        .filter(|c| c["pid"].as_u64() != Some(me as u64))
        .count();
    if others > 0 {
        return Err(format!(
            "{others} other window(s) on the test monitor: no screenshot"
        ));
    }
    Ok(())
}
