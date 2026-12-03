//! The move to the application id `app.dingen.client` (decided 3 Dec 2026,
//! before 1.0.0-rc.1; it was `io.github.kleijnict.Dingen`, and the test build
//! `io.github.kleijnict.Dingen.Test` is now `app.dingen.client.test`).
//!
//! What Dingen keeps does not depend on the id, so it stays where it is:
//! the session (`$XDG_CONFIG_HOME/dingen`), the replica (`$XDG_DATA_HOME/dingen`)
//! and the token in the keyring (attributes `application dingen`, `server`,
//! `user`). What carries the id is renewed once, on the first start of a
//! build with the new id, in the instance that runs the app:
//!
//! - the autostart entry: the old one goes, the new one is written when
//!   "Start when you sign in" is on;
//! - the launcher entry, icon and metainfo of the old id in
//!   `$XDG_DATA_HOME` (put there by an older `scripts/install.sh`) go;
//! - the quick-entry shortcut is written again with the same keys
//!   (`shortcut::apply`: the same file, its line in place, never twice).
//!
//! Each step can run again without harm; when all is done the id is noted
//! in the prefs (`appId`) and nothing runs on later starts.

use crate::{background, prefs, shortcut, APP_ID};
use std::path::{Path, PathBuf};

/// The id before the move.
pub const OLD_ID: &str = "io.github.kleijnict.Dingen";

/// The launcher entry, icon and metainfo of the old id under a data dir.
pub fn old_files(data: &Path) -> [PathBuf; 3] {
    [
        data.join("applications").join(format!("{OLD_ID}.desktop")),
        data.join("icons/hicolor/512x512/apps")
            .join(format!("{OLD_ID}.png")),
        data.join("metainfo").join(format!("{OLD_ID}.metainfo.xml")),
    ]
}

fn xdg(variable: &str, fallback: &str) -> PathBuf {
    std::env::var_os(variable)
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .unwrap_or_else(|| PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(fallback))
}

/// Runs the move once for this application id; returns what it did.
pub fn run(app_id: &str) -> Vec<String> {
    let mut done = vec![];
    if prefs::get_str("appId").as_deref() == Some(app_id) {
        return done;
    }
    // A debug build without a test id is a developer's run beside an
    // installed Dingen: it leaves that install's files alone.
    let own = !cfg!(debug_assertions) || app_id != APP_ID;
    if own {
        let old_autostart = xdg("XDG_CONFIG_HOME", ".config")
            .join("autostart")
            .join(format!("{OLD_ID}.desktop"));
        if std::fs::remove_file(&old_autostart).is_ok() {
            done.push(format!("removed {}", old_autostart.display()));
        }
        if background::start_at_login() {
            background::apply_start_at_login(true);
        }
        let data = xdg("XDG_DATA_HOME", ".local/share");
        let mut launcher = false;
        for file in old_files(&data) {
            if std::fs::remove_file(&file).is_ok() {
                done.push(format!("removed {}", file.display()));
                launcher = true;
            }
        }
        if launcher {
            let _ = std::process::Command::new("update-desktop-database")
                .arg(data.join("applications"))
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .status();
        }
    }
    if let Some(keys) = shortcut::current() {
        match shortcut::apply(Some(&keys), app_id) {
            Ok(_) => done.push(format!("shortcut {keys} written again")),
            // A file that could not be written: again on the next start.
            Err(shortcut::Refused::Io(why)) => {
                eprintln!("dingen: the quick-entry shortcut was not written again: {why}");
                return done;
            }
            // Nothing to write here (no Hyprland), or keys now taken by
            // another bind: the setting says so when it is opened.
            Err(why) => eprintln!("dingen: the quick-entry shortcut was not written again: {why:?}"),
        }
    }
    prefs::set("appId", app_id.into());
    done
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_old_files_are_named_by_the_old_id() {
        let files = old_files(Path::new("/d"));
        assert_eq!(
            files[0],
            Path::new("/d/applications/io.github.kleijnict.Dingen.desktop")
        );
        assert!(files.iter().all(|f| f.to_string_lossy().contains(OLD_ID)));
        assert_ne!(APP_ID, OLD_ID);
    }
}
