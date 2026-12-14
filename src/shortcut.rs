//! The quick-entry shortcut (Settings > General): a key binding in Hyprland
//! that runs `dingen capture`.
//!
//! Dingen writes ONE file of its own next to the user's Hyprland config,
//! `hypr/dingen.lua` (or `hypr/dingen.conf` for a config in the classic
//! format), and adds ONE marked line to `hyprland.lua` (`hyprland.conf`) that
//! loads it. Changing the setting rewrites the file; turning it off removes
//! the file and the line. Nothing else of the user's config is touched, and
//! nothing of Omarchy's ($OMARCHY_PATH).
//!
//! Why not the GlobalShortcuts portal: xdg-desktop-portal-hyprland lets an
//! app register a shortcut, but the keys are still bound by the user in
//! Hyprland's config (a `global` bind), and it only fires while the app runs.
//! An exec bind also opens the drawer when Dingen does not run.

use crate::prefs;
use serde_json::Value;
use std::path::{Path, PathBuf};

/// The shortcut offered first: free on a stock Omarchy (Super+Alt+Space is
/// its app launcher), and near Things' Ctrl+Alt+Space.
pub const SUGGESTED: &str = "SUPER + CTRL + ALT + SPACE";

/// The words of the bind, also how Dingen finds its own bind among them.
pub const DESCRIPTION: &str = "Dingen quick entry";

/// The marker on the line Dingen adds to the user's config.
pub const MARK: &str = "Dingen: quick-entry shortcut (Settings > General); Dingen removes this line";

/// The shortcut set in Settings, as `SUPER + CTRL + ALT + SPACE`.
pub fn current() -> Option<String> {
    prefs::get_str("quickEntryShortcut").filter(|k| !k.is_empty())
}

/// The modifiers Hyprland knows, with their bits (`hyprctl binds -j`).
const MODIFIERS: [(&str, u64); 4] = [("SHIFT", 1), ("CTRL", 4), ("ALT", 8), ("SUPER", 64)];

/// `SUPER + ALT + N` → (72, "N"). `None` without a modifier or a key.
pub fn parse(keys: &str) -> Option<(u64, String)> {
    let mut mask = 0;
    let mut key = None;
    for part in keys.split('+').map(str::trim).filter(|p| !p.is_empty()) {
        let upper = part.to_uppercase();
        match MODIFIERS.iter().find(|(name, _)| *name == upper) {
            Some((_, bit)) => mask |= bit,
            None if key.is_none() => key = Some(upper),
            None => return None,
        }
    }
    let key = key?;
    (mask & (4 | 8 | 64) != 0).then_some((mask, key))
}

/// The keys from a key press in GTK: modifiers in Hyprland's order, then
/// the key. `None` without Ctrl, Alt or Super.
pub fn from_press(key_name: &str, shift: bool, ctrl: bool, alt: bool, superkey: bool) -> Option<String> {
    let mut parts = vec![];
    for (on, name) in [
        (superkey, "SUPER"),
        (shift, "SHIFT"),
        (ctrl, "CTRL"),
        (alt, "ALT"),
    ] {
        if on {
            parts.push(name.to_string());
        }
    }
    let modifier_key = ["Shift", "Control", "Alt", "Super", "Meta", "Hyper", "ISO_Level3"]
        .iter()
        .any(|m| key_name.starts_with(m));
    if modifier_key || key_name.is_empty() {
        return None;
    }
    parts.push(key_name.to_uppercase());
    let keys = parts.join(" + ");
    parse(&keys).map(|_| keys)
}

/// As people read it: `Super+Ctrl+Alt+Space`.
pub fn readable(keys: &str) -> String {
    keys.split('+')
        .map(|p| {
            let p = p.trim();
            let mut chars = p.chars();
            match chars.next() {
                Some(first) => first.to_uppercase().collect::<String>() + &chars.as_str().to_lowercase(),
                None => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join("+")
}

/// What another bind already does with these keys (its description), from
/// `hyprctl binds -j`; Dingen's own bind does not count.
pub fn taken_by(binds: &Value, keys: &str) -> Option<String> {
    let (mask, key) = parse(keys)?;
    binds.as_array()?.iter().find_map(|b| {
        let same = b["modmask"].as_u64() == Some(mask)
            && b["key"].as_str().is_some_and(|k| k.eq_ignore_ascii_case(&key));
        let ours = b["description"].as_str() == Some(DESCRIPTION);
        (same && !ours).then(|| {
            b["description"]
                .as_str()
                .filter(|d| !d.is_empty())
                .or(b["dispatcher"].as_str())
                .unwrap_or("another shortcut")
                .to_string()
        })
    })
}

/// The command the bind runs: this program with `capture` (and a test
/// build's application id, so it reaches that app and not the real one).
pub fn command(program: &str, app_id: &str) -> String {
    let quoted = format!("'{}'", program.replace('\'', "'\\''"));
    if app_id == crate::APP_ID {
        format!("{quoted} capture")
    } else {
        format!("env DINGEN_APP_ID={app_id} {quoted} capture")
    }
}

/// Lua string literal.
fn lua(text: &str) -> String {
    let mut out = String::from("\"");
    for c in text.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

const HEAD: &str = "Written by Dingen for its quick-entry shortcut (Settings > General).\n\
                    Dingen rewrites this file when the setting changes and removes it when\n\
                    the shortcut is turned off: change it there, not here.";

/// `hypr/dingen.lua`.
pub fn lua_file(keys: &str, command: &str) -> String {
    let head: String = HEAD.lines().map(|l| format!("-- {l}\n")).collect();
    format!(
        "{head}hl.bind({}, hl.dsp.exec_cmd({}), {{ description = {} }})\n",
        lua(keys),
        lua(command),
        lua(DESCRIPTION)
    )
}

/// `hypr/dingen.conf`, for a config in the classic format.
pub fn conf_file(keys: &str, command: &str) -> Option<String> {
    let (_, key) = parse(keys)?;
    let mods: Vec<&str> = keys
        .split('+')
        .map(str::trim)
        .filter(|p| !p.eq_ignore_ascii_case(&key))
        .collect();
    let head: String = HEAD.lines().map(|l| format!("# {l}\n")).collect();
    Some(format!(
        "{head}bindd = {}, {key}, {DESCRIPTION}, exec, {command}\n",
        mods.join(" ")
    ))
}

/// The line that loads Dingen's file: guarded, so a file removed by hand is
/// no error.
pub fn loader_line(file: &Path, lua_config: bool) -> String {
    let path = file.to_string_lossy();
    if lua_config {
        format!(
            "do local f = io.open({p}) if f then f:close() dofile({p}) end end -- {MARK}",
            p = lua(&path)
        )
    } else {
        format!("source = {path} # {MARK}")
    }
}

/// The config with Dingen's line, once: in place of the one already there
/// (also an older form of it), else at the end.
pub fn with_line(config: &str, line: &str) -> String {
    if config.lines().any(|l| l.contains(MARK)) {
        let mut placed = false;
        let mut out = String::new();
        for l in config.lines() {
            if l.contains(MARK) {
                if !placed {
                    out.push_str(line);
                    out.push('\n');
                    placed = true;
                }
            } else {
                out.push_str(l);
                out.push('\n');
            }
        }
        if !config.ends_with('\n') {
            out.pop();
        }
        return out;
    }
    let mut out = config.to_string();
    if !out.is_empty() && !out.ends_with('\n') {
        out.push('\n');
    }
    out.push_str(line);
    out.push('\n');
    out
}

/// The config without Dingen's line.
pub fn without_line(config: &str) -> String {
    let mut out: String = config
        .lines()
        .filter(|l| !l.contains(MARK))
        .map(|l| format!("{l}\n"))
        .collect();
    if !config.ends_with('\n') && out.ends_with('\n') {
        out.pop();
    }
    out
}

/// Where Hyprland's config is: `$XDG_CONFIG_HOME/hypr`.
fn hypr_dir() -> PathBuf {
    crate::session::home_dir("XDG_CONFIG_HOME", ".config")
        .parent()
        .map(|p| p.join("hypr"))
        .unwrap_or_default()
}

/// What was done, for the words under the setting.
#[derive(Debug, Clone, PartialEq)]
pub enum Applied {
    /// The file and the line that loads it.
    Set { file: PathBuf, config: PathBuf },
    /// Both removed.
    Removed { config: Option<PathBuf> },
}

/// Why it could not be done.
#[derive(Debug, Clone, PartialEq)]
pub enum Refused {
    /// No Hyprland config here: bind `dingen capture` in the desktop's own
    /// keyboard settings.
    NoHyprland,
    /// The keys are another shortcut's.
    Taken(String),
    /// Not keys Hyprland can bind.
    Invalid,
    /// Hyprland reported an error in Dingen's file (it is taken back).
    Rejected(String),
    Io(String),
}

/// Sets the shortcut (`Some`) or removes it (`None`), in the config files
/// and in the setting, and has Hyprland load it.
pub fn apply(keys: Option<&str>, app_id: &str) -> Result<Applied, Refused> {
    let dir = hypr_dir();
    let lua_config = dir.join("hyprland.lua");
    let conf_config = dir.join("hyprland.conf");
    let (config, lua) = if lua_config.exists() {
        (Some(lua_config), true)
    } else if conf_config.exists() {
        (Some(conf_config), false)
    } else {
        (None, true)
    };
    let file = dir.join(if lua { "dingen.lua" } else { "dingen.conf" });
    let io = |e: std::io::Error| Refused::Io(e.to_string());
    let Some(keys) = keys else {
        let _ = std::fs::remove_file(dir.join("dingen.lua"));
        let _ = std::fs::remove_file(dir.join("dingen.conf"));
        if let Some(config) = &config {
            let text = std::fs::read_to_string(config).map_err(io)?;
            let kept = without_line(&text);
            if kept != text {
                std::fs::write(config, kept).map_err(io)?;
            }
        }
        prefs::set("quickEntryShortcut", Value::Null);
        reload();
        return Ok(Applied::Removed { config });
    };
    let config = config.ok_or(Refused::NoHyprland)?;
    parse(keys).ok_or(Refused::Invalid)?;
    if let Some(binds) = live_binds() {
        if let Some(other) = taken_by(&binds, keys) {
            return Err(Refused::Taken(other));
        }
    }
    let program = std::env::current_exe().map_err(io)?;
    let command = command(&program.to_string_lossy(), app_id);
    let content = if lua {
        lua_file(keys, &command)
    } else {
        conf_file(keys, &command).ok_or(Refused::Invalid)?
    };
    let before = std::fs::read_to_string(&file).ok();
    std::fs::write(&file, content).map_err(io)?;
    let text = std::fs::read_to_string(&config).map_err(io)?;
    let with = with_line(&text, &loader_line(&file, lua));
    if with != text {
        std::fs::write(&config, with).map_err(io)?;
    }
    if let Some(error) = reload().filter(|e| e.contains("dingen")) {
        // Take it back: the user's config stays as it was.
        let _ = match before {
            Some(before) => std::fs::write(&file, before),
            None => std::fs::remove_file(&file),
        };
        let _ = std::fs::write(&config, &text);
        reload();
        return Err(Refused::Rejected(error));
    }
    prefs::set("quickEntryShortcut", keys.into());
    Ok(Applied::Set { file, config })
}

/// Is this the Hyprland config of the running Hyprland? A test setup with
/// its own `XDG_CONFIG_HOME` writes its own files and leaves the running
/// compositor alone.
fn live() -> bool {
    std::env::var_os("HYPRLAND_INSTANCE_SIGNATURE").is_some()
        && std::env::var_os("XDG_CONFIG_HOME").is_none_or(|dir| {
            std::env::var_os("HOME").is_some_and(|home| PathBuf::from(home).join(".config") == dir)
        })
}

/// `hyprctl` with a short limit: past it, the answer is "nothing", as when
/// hyprctl is not there (no live check, no reload).
fn hyprctl(args: &[&str]) -> Option<String> {
    let mut command = std::process::Command::new("hyprctl");
    command.args(args);
    let ran = crate::child::run(&mut command, None, crate::child::HYPRCTL).ok()?;
    ran.success()
        .then(|| String::from_utf8_lossy(&ran.stdout).into_owned())
}

fn live_binds() -> Option<Value> {
    live()
        .then(|| hyprctl(&["binds", "-j"]))
        .flatten()
        .and_then(|text| serde_json::from_str(&text).ok())
}

/// Reloads Hyprland's config; returns its config errors, if any.
fn reload() -> Option<String> {
    if !live() {
        return None;
    }
    hyprctl(&["reload", "config-only"])?;
    hyprctl(&["configerrors"])
        .map(|e| e.trim().to_string())
        .filter(|e| !e.is_empty() && e != "no errors" && e != "[]")
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn keys_read_as_hyprland_reads_them() {
        assert_eq!(parse(SUGGESTED), Some((76, "SPACE".into())));
        assert_eq!(parse("SUPER + ALT + n"), Some((72, "N".into())));
        assert_eq!(parse("SHIFT + A"), None, "Shift alone types");
        assert_eq!(parse("SUPER + ALT"), None, "no key");
        assert_eq!(parse("SUPER + A + B"), None);
        assert_eq!(
            from_press("space", false, true, true, true).as_deref(),
            Some(SUGGESTED)
        );
        assert_eq!(from_press("Control_L", false, true, false, false), None);
        assert_eq!(from_press("q", false, false, false, false), None);
        assert_eq!(readable(SUGGESTED), "Super+Ctrl+Alt+Space");
    }

    #[test]
    fn a_shortcut_of_another_is_taken() {
        let binds = json!([
            { "modmask": 72, "key": "SPACE", "description": "Apps", "dispatcher": "exec" },
            { "modmask": 76, "key": "SPACE", "description": DESCRIPTION, "dispatcher": "exec" },
        ]);
        assert_eq!(taken_by(&binds, "SUPER + ALT + SPACE").as_deref(), Some("Apps"));
        assert_eq!(taken_by(&binds, SUGGESTED), None, "our own");
        assert_eq!(taken_by(&binds, "SUPER + CTRL + ALT + N"), None);
    }

    #[test]
    fn the_files_and_the_one_line() {
        let cmd = command("/home/u/.local/bin/dingen", crate::APP_ID);
        assert_eq!(cmd, "'/home/u/.local/bin/dingen' capture");
        assert!(command("/x/dingen", "app.dingen.client.test").starts_with("env DINGEN_APP_ID="));
        let lua = lua_file(SUGGESTED, &cmd);
        assert!(lua.contains(
            "hl.bind(\"SUPER + CTRL + ALT + SPACE\", hl.dsp.exec_cmd(\"'/home/u/.local/bin/dingen' capture\"), { description = \"Dingen quick entry\" })"
        ));
        assert!(lua.starts_with("-- Written by Dingen"));
        let conf = conf_file(SUGGESTED, &cmd).unwrap();
        assert!(conf.contains(
            "bindd = SUPER CTRL ALT, SPACE, Dingen quick entry, exec, '/home/u/.local/bin/dingen' capture"
        ));

        let config = "require(\"hypr.bindings\")\n";
        let line = loader_line(Path::new("/home/u/.config/hypr/dingen.lua"), true);
        let with = with_line(config, &line);
        assert_eq!(with.matches(MARK).count(), 1);
        assert_eq!(with_line(&with, &line), with, "once");
        assert_eq!(without_line(&with), config, "taken out, the rest as it was");
        // An older line is replaced where it stands, never added twice.
        let older = format!("a\nold line -- {MARK}\nb\n");
        assert_eq!(with_line(&older, &line), format!("a\n{line}\nb\n"));
        assert_eq!(without_line("a\nb"), "a\nb");
    }
}
