//! Small choices the app remembers between runs: the sign-in server, the
//! width and fold of the sidebar, folded areas. One JSON file next to the
//! session; the token is never in it.

use crate::session::home_dir;
use serde_json::{Map, Value};
use std::path::PathBuf;

fn file() -> PathBuf {
    home_dir("XDG_CONFIG_HOME", ".config").join("prefs.json")
}

fn read() -> Map<String, Value> {
    std::fs::read_to_string(file())
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

pub fn get(key: &str) -> Option<Value> {
    read().remove(key)
}

pub fn get_bool(key: &str) -> bool {
    get(key).and_then(|v| v.as_bool()).unwrap_or(false)
}

/// The day a local profile last said OK to "New in Today", kept on this
/// device (spec/standalone.md §2.2; an account keeps it on the server as
/// `todaySeenOn`). Linking sends it (§5.3, step 5).
pub const LOCAL_TODAY_SEEN: &str = "localTodaySeenOn";

pub fn get_str(key: &str) -> Option<String> {
    get(key).and_then(|v| v.as_str().map(str::to_string))
}

pub fn set(key: &str, value: Value) {
    let mut all = read();
    all.insert(key.to_string(), value);
    let file = file();
    if let Some(dir) = file.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let _ = std::fs::write(file, Value::Object(all).to_string());
}
