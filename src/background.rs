//! Running in the background: closing the window keeps Dingen running (it
//! syncs and sends reminders), and it starts when the user signs in to the
//! desktop, through an XDG autostart entry with `--background`. Both can be
//! switched off in Settings; Ctrl+Q quits.

use crate::{prefs, APP_ID};
use std::path::PathBuf;

/// Keep running when the window is closed (on unless switched off).
pub fn keep_running() -> bool {
    prefs::get("runInBackground")
        .and_then(|v| v.as_bool())
        .unwrap_or(true)
}

pub fn set_keep_running(on: bool) {
    prefs::set("runInBackground", on.into());
}

/// Start when the user signs in (on unless switched off).
pub fn start_at_login() -> bool {
    prefs::get("startAtLogin")
        .and_then(|v| v.as_bool())
        .unwrap_or(true)
}

/// Where the autostart entry goes: `$XDG_CONFIG_HOME/autostart`.
fn entry_file() -> PathBuf {
    let config = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .unwrap_or_else(|| PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".config"));
    config.join("autostart").join(format!("{APP_ID}.desktop"))
}

/// The autostart entry for a program.
pub fn entry(program: &str) -> String {
    format!(
        "[Desktop Entry]\nType=Application\nName=Dingen\nComment=Keeps Dingen running for its reminders\n\
         Exec=\"{program}\" --background\nIcon={APP_ID}\nTerminal=false\nNoDisplay=true\n\
         X-GNOME-Autostart-enabled=true\n"
    )
}

/// Writes or removes the autostart entry to match the setting; the entry
/// names this program as it is installed now.
pub fn apply_start_at_login(on: bool) {
    prefs::set("startAtLogin", on.into());
    let file = entry_file();
    if !on {
        let _ = std::fs::remove_file(file);
        return;
    }
    let Ok(program) = std::env::current_exe() else {
        return;
    };
    if let Some(dir) = file.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let _ = std::fs::write(file, entry(&program.to_string_lossy()));
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_entry_starts_in_the_background() {
        let entry = super::entry("/home/me/.local/bin/dingen");
        assert!(entry.contains("Exec=\"/home/me/.local/bin/dingen\" --background\n"));
        assert!(entry.starts_with("[Desktop Entry]\n"));
    }
}
