//! Colours. The layout, type and shapes are Dingen's own (DESIGN.md in the
//! main repository) and never change. The colours do: on Omarchy every one of
//! them comes from the active theme and follows it live; elsewhere the app
//! uses Dingen's palette, light or dark with the system.

use gtk::prelude::*;
use gtk::{gio, glib};
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::process::Command;
use std::rc::Rc;

/// Every colour token of the app, as `#rrggbb`.
#[derive(Debug, Clone, PartialEq)]
pub struct Palette {
    pub dark: bool,
    /// True when the colours come from the Omarchy theme.
    pub from_omarchy: bool,
    colors: BTreeMap<&'static str, String>,
}

const DINGEN_LIGHT: &[(&str, &str)] = &[
    ("bg", "#f4f4f1"),
    ("surface", "#ffffff"),
    ("sidebar", "#ebebe6"),
    ("fg", "#1c1c1e"),
    ("muted", "#7b7b80"),
    ("line", "#e2e2dd"),
    ("check", "#c9c9c4"),
    ("accent", "#2f7de1"),
    ("accent_fill", "#2f7de1"),
    ("on_accent", "#ffffff"),
    ("red", "#cc3b30"),
    ("ok", "#2f9e5b"),
    ("inbox", "#3a86d6"),
    ("today", "#e5b100"),
    ("upcoming", "#cc3b30"),
    ("someday", "#b08a5a"),
    ("logbook", "#3f9f6e"),
    ("evening", "#5b5bd6"),
    ("area_red", "#e5484d"),
    ("area_orange", "#f0762b"),
    ("area_yellow", "#d9a400"),
    ("area_green", "#3fa34d"),
    ("area_mint", "#1fb5a0"),
    ("area_blue", "#2f7de1"),
    ("area_indigo", "#5b5bd6"),
    ("area_purple", "#9a52d0"),
    ("area_pink", "#dc4f93"),
    ("qr_dark", "#1c1c1e"),
    ("qr_light", "#ffffff"),
];

const DINGEN_DARK: &[(&str, &str)] = &[
    ("bg", "#1b1b1d"),
    ("surface", "#242428"),
    ("sidebar", "#141416"),
    ("fg", "#f2f2f7"),
    ("muted", "#93939a"),
    ("line", "#333338"),
    ("check", "#4a4a50"),
    ("accent", "#5b9bf5"),
    ("accent_fill", "#3474d4"),
    ("on_accent", "#ffffff"),
    ("red", "#ff6b5e"),
    ("ok", "#4cc27a"),
    ("inbox", "#6aa5ec"),
    ("today", "#f2c230"),
    ("upcoming", "#ff6b5e"),
    ("someday", "#c9a676"),
    ("logbook", "#5cc58c"),
    ("evening", "#8484f0"),
    ("area_red", "#ff6369"),
    ("area_orange", "#ff9047"),
    ("area_yellow", "#f2c230"),
    ("area_green", "#5cc56b"),
    ("area_mint", "#3ccfba"),
    ("area_blue", "#5b9bf5"),
    ("area_indigo", "#8484f0"),
    ("area_purple", "#b98af0"),
    ("area_pink", "#f272ae"),
    ("qr_dark", "#1c1c1e"),
    ("qr_light", "#ffffff"),
];

fn rgb(hex: &str) -> Option<[f64; 3]> {
    let hex = hex.trim().trim_start_matches('#');
    if hex.len() < 6 || !hex.is_ascii() {
        return None;
    }
    let part = |i: usize| u8::from_str_radix(&hex[i..i + 2], 16).ok().map(f64::from);
    Some([part(0)?, part(2)?, part(4)?])
}

/// `a` with `share` of `b` mixed in.
fn mix(a: &str, b: &str, share: f64) -> String {
    match (rgb(a), rgb(b)) {
        (Some(a), Some(b)) => {
            let c = |i: usize| (a[i] * (1.0 - share) + b[i] * share).round() as u8;
            format!("#{:02x}{:02x}{:02x}", c(0), c(1), c(2))
        }
        _ => a.to_string(),
    }
}

fn luminance(hex: &str) -> f64 {
    let Some(c) = rgb(hex) else { return 0.0 };
    let lin = |v: f64| {
        let v = v / 255.0;
        if v <= 0.03928 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * lin(c[0]) + 0.7152 * lin(c[1]) + 0.0722 * lin(c[2])
}

fn contrast(a: &str, b: &str) -> f64 {
    let (la, lb) = (luminance(a), luminance(b));
    (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
}

fn omarchy_colors_file() -> Option<PathBuf> {
    let state = std::env::var_os("XDG_STATE_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/state")))?;
    Some(state.join("omarchy/current/theme/colors.toml"))
}

/// The plain `key = "value"` lines of a colors.toml.
fn parse_colors(text: &str, separator: char) -> BTreeMap<String, String> {
    text.lines()
        .filter_map(|line| {
            let (key, value) = line.split_once(separator)?;
            let value = value.trim().trim_matches('"');
            (!key.trim().is_empty() && !key.trim_start().starts_with('#') && !value.is_empty())
                .then(|| (key.trim().to_string(), value.to_string()))
        })
        .collect()
}

/// The colours of the active Omarchy theme. Omarchy's own resolver is asked
/// first, so aliases and fallbacks are the same as everywhere else on the
/// desktop; the file is read directly when the command is not there.
fn omarchy_colors() -> Option<BTreeMap<String, String>> {
    let file = omarchy_colors_file().filter(|f| f.exists())?;
    for command in [
        "omarchy-theme-color",
        "/usr/share/omarchy/bin/omarchy-theme-color",
    ] {
        // Past its limit the file is read directly, as without the command.
        let mut asked = Command::new(command);
        asked.arg("--file").arg(&file).arg("--all");
        if let Ok(output) = crate::child::run(&mut asked, None, crate::child::HELPER) {
            let colors = parse_colors(&String::from_utf8_lossy(&output.stdout), '\t');
            if output.success() && colors.contains_key("background") {
                return Some(colors);
            }
        }
    }
    let colors = parse_colors(&std::fs::read_to_string(file).ok()?, '=');
    colors.contains_key("background").then_some(colors)
}

/// Muted text: the theme's own muted colour when it reads as text (3.5:1 on
/// the background; some themes mean it for borders, such as Nord's), else a
/// mix of foreground and background that does.
fn muted_text(theme: &BTreeMap<String, String>, bg: &str, fg: &str) -> String {
    ["muted", "dark_foreground"]
        .iter()
        .filter_map(|k| theme.get(*k).filter(|v| rgb(v).is_some()))
        .find(|c| contrast(c, bg) >= 3.5)
        .cloned()
        .unwrap_or_else(|| mix(fg, bg, 0.45))
}

impl Palette {
    /// Dingen's own palette.
    pub fn dingen(dark: bool) -> Palette {
        let table = if dark { DINGEN_DARK } else { DINGEN_LIGHT };
        Palette {
            dark,
            from_omarchy: false,
            colors: table.iter().map(|(k, v)| (*k, v.to_string())).collect(),
        }
    }

    /// Every token taken from an Omarchy theme.
    fn from_omarchy(theme: &BTreeMap<String, String>) -> Option<Palette> {
        let get = |keys: &[&str]| {
            keys.iter()
                .find_map(|k| theme.get(*k).filter(|v| rgb(v).is_some()).cloned())
        };
        let bg = get(&["background"])?;
        let fg = get(&["foreground"])?;
        let dark = match theme.get("mode").map(String::as_str) {
            Some("light") => false,
            Some("dark") => true,
            _ => luminance(&bg) < luminance(&fg),
        };
        let accent = get(&["accent", "blue"]).unwrap_or_else(|| fg.clone());
        let or = |keys: &[&str], fallback: &str| get(keys).unwrap_or_else(|| fallback.to_string());
        let red = or(&["red"], &accent);
        let blue = or(&["blue"], &accent);
        let magenta = or(&["magenta", "purple"], &accent);
        let on_accent = if contrast(&accent, &bg) >= contrast(&accent, &fg) {
            bg.clone()
        } else {
            fg.clone()
        };
        let colors: Vec<(&'static str, String)> = vec![
            ("sidebar", or(&["dark_background"], &mix(&bg, "#000000", 0.25))),
            ("surface", or(&["lighter_background"], &mix(&bg, &fg, 0.06))),
            ("muted", muted_text(theme, &bg, &fg)),
            ("line", mix(&bg, &fg, 0.13)),
            ("check", mix(&bg, &fg, 0.32)),
            ("accent_fill", accent.clone()),
            ("on_accent", on_accent),
            ("ok", or(&["green"], &accent)),
            ("inbox", blue.clone()),
            ("today", or(&["yellow"], &accent)),
            ("upcoming", red.clone()),
            ("someday", or(&["orange", "yellow"], &accent)),
            ("logbook", or(&["green"], &accent)),
            ("evening", magenta.clone()),
            ("area_red", red.clone()),
            ("area_orange", or(&["orange"], &red)),
            ("area_yellow", or(&["yellow"], &accent)),
            ("area_green", or(&["green"], &accent)),
            ("area_mint", or(&["cyan"], &blue)),
            ("area_blue", blue.clone()),
            ("area_indigo", or(&["bright_blue"], &blue)),
            ("area_purple", magenta.clone()),
            ("area_pink", or(&["bright_magenta", "bright_red"], &magenta)),
            // A QR code stays dark on light, whatever the theme, so it scans.
            ("qr_dark", "#1c1c1e".to_string()),
            ("qr_light", "#ffffff".to_string()),
            ("red", red),
            ("accent", accent),
            ("bg", bg),
            ("fg", fg),
        ];
        Some(Palette {
            dark,
            from_omarchy: true,
            colors: colors.into_iter().collect(),
        })
    }

    /// The palette to use now.
    pub fn current() -> Palette {
        omarchy_colors()
            .and_then(|theme| Palette::from_omarchy(&theme))
            .unwrap_or_else(|| Palette::dingen(adw::StyleManager::default().is_dark()))
    }

    pub fn get(&self, token: &str) -> &str {
        self.colors.get(token).map(String::as_str).unwrap_or("#808080")
    }

    /// The colour of an area colour id; the neutral colour for none or unknown.
    pub fn area(&self, color: Option<&str>) -> &str {
        match color {
            Some(id) if id != "gray" => self
                .colors
                .get(format!("area_{id}").as_str())
                .map(String::as_str)
                .unwrap_or(self.get("muted")),
            _ => self.get("muted"),
        }
    }

    /// The tokens as GTK named colours, `@dg_bg` and so on. The colours of
    /// libadwaita's own widgets follow, so fields and popovers fit in.
    fn css(&self) -> String {
        let mut css: String = self
            .colors
            .iter()
            .map(|(name, value)| format!("@define-color dg_{name} {value};\n"))
            .collect();
        for (theirs, ours) in [
            ("window_bg_color", "bg"),
            ("window_fg_color", "fg"),
            ("view_bg_color", "surface"),
            ("view_fg_color", "fg"),
            ("popover_bg_color", "surface"),
            ("popover_fg_color", "fg"),
            ("dialog_bg_color", "surface"),
            ("dialog_fg_color", "fg"),
            ("card_bg_color", "surface"),
            ("card_fg_color", "fg"),
            ("headerbar_bg_color", "bg"),
            ("headerbar_fg_color", "fg"),
            ("sidebar_bg_color", "sidebar"),
            ("sidebar_fg_color", "fg"),
            ("accent_bg_color", "accent_fill"),
            ("accent_fg_color", "on_accent"),
            ("accent_color", "accent"),
            ("destructive_color", "red"),
            ("error_color", "red"),
            ("success_color", "ok"),
        ] {
            css.push_str(&format!("@define-color {theirs} {};\n", self.get(ours)));
        }
        css
    }
}

/// Applies the palette to the whole app and keeps it current.
pub struct Theme {
    provider: gtk::CssProvider,
    palette: RefCell<Palette>,
    monitors: RefCell<Vec<gio::FileMonitor>>,
    changed: RefCell<Option<Box<dyn Fn()>>>,
    pending: RefCell<bool>,
}

impl Theme {
    /// Loads the colours and the style sheet for the display, and starts
    /// following the Omarchy theme and the system's light and dark.
    pub fn start(display: &gtk::gdk::Display) -> Rc<Theme> {
        let style = gtk::CssProvider::new();
        style.load_from_string(include_str!("style.css"));
        let theme = Rc::new(Theme {
            provider: gtk::CssProvider::new(),
            palette: RefCell::new(Palette::dingen(true)),
            monitors: RefCell::new(vec![]),
            changed: RefCell::new(None),
            pending: RefCell::new(false),
        });
        // The colours come first, so the style sheet can refer to them.
        gtk::style_context_add_provider_for_display(
            display,
            &theme.provider,
            gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
        gtk::style_context_add_provider_for_display(
            display,
            &style,
            gtk::STYLE_PROVIDER_PRIORITY_APPLICATION + 1,
        );
        theme.reload();
        let weak = Rc::downgrade(&theme);
        adw::StyleManager::default().connect_dark_notify(move |_| {
            if let Some(theme) = weak.upgrade() {
                theme.schedule();
            }
        });
        theme
    }

    pub fn palette(&self) -> Palette {
        self.palette.borrow().clone()
    }

    /// Calls `callback` after every change of colours.
    pub fn on_change(&self, callback: impl Fn() + 'static) {
        *self.changed.borrow_mut() = Some(Box::new(callback));
    }

    fn reload(self: &Rc<Self>) {
        let palette = Palette::current();
        let manager = adw::StyleManager::default();
        manager.set_color_scheme(match (palette.from_omarchy, palette.dark) {
            (false, _) => adw::ColorScheme::Default,
            (true, true) => adw::ColorScheme::ForceDark,
            (true, false) => adw::ColorScheme::ForceLight,
        });
        self.provider.load_from_string(&palette.css());
        let changed = *self.palette.borrow() != palette;
        *self.palette.borrow_mut() = palette;
        self.watch();
        if changed {
            if let Some(callback) = self.changed.borrow().as_ref() {
                callback();
            }
        }
    }

    /// A theme switch replaces files and symlinks, so the watchers are set up
    /// again after every change: on the folder that holds the theme, on the
    /// theme itself and on its colours.
    fn watch(self: &Rc<Self>) {
        let Some(file) = omarchy_colors_file() else { return };
        let mut monitors = vec![];
        let paths = [
            file.parent().and_then(|p| p.parent()),
            file.parent(),
            Some(file.as_path()),
        ];
        for (path, is_file) in paths.into_iter().zip([false, false, true]) {
            let Some(path) = path.filter(|p| p.exists()) else {
                continue;
            };
            let target = gio::File::for_path(path);
            let monitor = if is_file {
                target.monitor_file(gio::FileMonitorFlags::NONE, gio::Cancellable::NONE)
            } else {
                target.monitor_directory(gio::FileMonitorFlags::NONE, gio::Cancellable::NONE)
            };
            if let Ok(monitor) = monitor {
                let weak = Rc::downgrade(self);
                monitor.connect_changed(move |_, _, _, _| {
                    if let Some(theme) = weak.upgrade() {
                        theme.schedule();
                    }
                });
                monitors.push(monitor);
            }
        }
        *self.monitors.borrow_mut() = monitors;
    }

    /// One reload shortly after a burst of changes.
    fn schedule(self: &Rc<Self>) {
        if self.pending.replace(true) {
            return;
        }
        let theme = self.clone();
        glib::timeout_add_local_once(std::time::Duration::from_millis(200), move || {
            theme.pending.replace(false);
            theme.reload();
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_omarchy_theme_gives_every_token() {
        let theme = parse_colors(
            "mode = \"dark\"\naccent = \"#7d82d9\"\nbackground = \"#060B1E\"\nforeground = \"#ffcead\"\nred = \"#ED5B5A\"\n",
            '=',
        );
        let palette = Palette::from_omarchy(&theme).unwrap();
        assert!(palette.dark && palette.from_omarchy);
        assert_eq!(palette.get("bg"), "#060B1E");
        assert_eq!(palette.get("accent"), "#7d82d9");
        assert_eq!(palette.get("upcoming"), "#ED5B5A");
        for (token, _) in DINGEN_DARK {
            assert!(rgb(palette.get(token)).is_some(), "{token}");
            assert!(palette.colors.contains_key(token), "{token}");
        }
        assert_eq!(palette.area(Some("red")), "#ED5B5A");
        assert_eq!(palette.area(None), palette.get("muted"));
    }

    #[test]
    fn a_light_theme_without_a_mode_is_recognised() {
        let theme = parse_colors("background = \"#fafafa\"\nforeground = \"#222222\"\n", '=');
        assert!(!Palette::from_omarchy(&theme).unwrap().dark);
    }

    #[test]
    fn dingen_has_the_same_tokens_in_light_and_dark() {
        let names = |t: &[(&str, &str)]| t.iter().map(|(k, _)| k.to_string()).collect::<Vec<_>>();
        assert_eq!(names(DINGEN_LIGHT), names(DINGEN_DARK));
    }

    #[test]
    fn muted_text_stays_readable() {
        // Nord: its `muted` and `dark_foreground` are meant for borders.
        let theme: BTreeMap<String, String> = [
            ("background", "#2e3440"),
            ("foreground", "#d8dee9"),
            ("muted", "#4c566a"),
            ("dark_foreground", "#667080"),
        ]
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect();
        let palette = Palette::from_omarchy(&theme).unwrap();
        assert!(contrast(palette.get("muted"), "#2e3440") >= 3.5);
        // A theme whose muted colour reads keeps it.
        let mut readable = theme.clone();
        readable.insert("muted".into(), "#9aa3b2".into());
        assert_eq!(Palette::from_omarchy(&readable).unwrap().get("muted"), "#9aa3b2");
    }
}
