//! The soft sound when the user checks something off (spec/entities.md §11):
//! the file `complete.wav` of the Dingen repository, played as it is, once
//! per action, only for the user's own completing in this app on this device
//! (not from a reminder's notification).
//!
//! It is an event sound, not media: it goes through libcanberra with the
//! role `event`, so the sound server mixes it in and never pauses or lowers
//! other audio. libcanberra is loaded when the first sound is asked for; a
//! system without it (or without a sound server) stays silent, and nothing
//! waits for the sound or fails because of it.
//!
//! It follows the desktop: silent while Omarchy's notifications are on Do
//! Not Disturb, or GNOME's are (notification banners off), or GNOME's event
//! sounds are off. A muted output is silent by itself.

use std::path::PathBuf;
use std::sync::Mutex;

/// The sound, the same bytes as `assets/sounds/complete.wav` of dingen-app.
const SOUND: &[u8] = include_bytes!("../data/sounds/complete.wav");

/// The device's own setting (`prefs.json`); on unless turned off.
const PREF: &str = "completionSound";

/// What the desktop says about being quiet; `None` where it says nothing.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Desktop {
    /// Omarchy's notifications: Do Not Disturb (`quiet.json`).
    pub omarchy_dnd: Option<bool>,
    /// GNOME `org.gnome.desktop.notifications show-banners` (false: DND).
    pub gnome_banners: Option<bool>,
    /// GNOME `org.gnome.desktop.sound event-sounds`.
    pub gnome_event_sounds: Option<bool>,
}

impl Desktop {
    /// Is the desktop quiet now: no event sounds wanted?
    pub fn quiet(&self) -> bool {
        self.omarchy_dnd == Some(true)
            || self.gnome_banners == Some(false)
            || self.gnome_event_sounds == Some(false)
    }

    /// What this desktop says now.
    pub fn now() -> Desktop {
        Desktop {
            omarchy_dnd: omarchy_dnd(),
            gnome_banners: gnome_flag("org.gnome.desktop.notifications", "show-banners"),
            gnome_event_sounds: gnome_flag("org.gnome.desktop.sound", "event-sounds"),
        }
    }
}

/// Omarchy keeps Do Not Disturb in `~/.local/state/omarchy/notifications/quiet.json`
/// as `{"dnd": true}`; read only, nothing is started for it.
fn omarchy_dnd() -> Option<bool> {
    let state = std::env::var_os("XDG_STATE_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/state")))?;
    let text = std::fs::read_to_string(state.join("omarchy/notifications/quiet.json")).ok()?;
    serde_json::from_str::<serde_json::Value>(&text).ok()?["dnd"].as_bool()
}

/// A boolean GNOME setting, when its schema is installed.
fn gnome_flag(schema: &str, key: &str) -> Option<bool> {
    use gtk::gio;
    use gtk::prelude::SettingsExtManual;
    let source = gio::SettingsSchemaSource::default()?;
    let found = source.lookup(schema, true)?;
    found
        .has_key(key)
        .then(|| gio::Settings::new(schema).get::<bool>(key))
}

/// Is the sound on for this device? (The setting; on by default.)
pub fn enabled() -> bool {
    crate::prefs::get(PREF).and_then(|v| v.as_bool()).unwrap_or(true)
}

pub fn set_enabled(on: bool) {
    crate::prefs::set(PREF, on.into());
}

/// Whether a completion by the user sounds: the setting is on and the
/// desktop is not quiet.
pub fn sounds(enabled: bool, desktop: Desktop) -> bool {
    enabled && !desktop.quiet()
}

/// The user completed a task or a project (or a selection of them, once):
/// the sound, when the setting and the desktop allow it.
pub fn completed() {
    if sounds(enabled(), Desktop::now()) {
        play();
    }
}

/// The settings' "Hear it": the sound once, whatever the setting says (the
/// desktop's quiet still counts).
pub fn hear_it() {
    if !Desktop::now().quiet() {
        play();
    }
}

/// How many times the sound was asked of the sound server, for tests and for
/// a `DINGEN_DO` script (`dev: sound` lines): the sound cannot be heard there.
static ASKED: Mutex<u32> = Mutex::new(0);

pub fn asked() -> u32 {
    *ASKED.lock().unwrap_or_else(|e| e.into_inner())
}

fn play() {
    *ASKED.lock().unwrap_or_else(|e| e.into_inner()) += 1;
    if std::env::var_os("DINGEN_DO").is_some() {
        eprintln!("dev: sound asked ({})", asked());
    }
    #[cfg(not(test))]
    canberra::play();
}

/// libcanberra, opened at run time: `ca_context_play` with the file and the
/// role `event`.
#[cfg(not(test))]
mod canberra {
    use super::*;
    use std::ffi::{c_char, c_int, c_void, CString};
    use std::sync::OnceLock;

    type Create = unsafe extern "C" fn(*mut *mut c_void) -> c_int;
    type Play = unsafe extern "C" fn(*mut c_void, u32, ...) -> c_int;

    struct Canberra {
        // Kept so the library stays loaded while the context lives.
        _library: libloading::Library,
        context: *mut c_void,
        play: Play,
        file: CString,
    }

    // The context is only used behind the mutex below; libcanberra contexts
    // may be used from any thread.
    unsafe impl Send for Canberra {}

    static CANBERRA: OnceLock<Option<Mutex<Canberra>>> = OnceLock::new();

    fn open() -> Option<Mutex<Canberra>> {
        // libcanberra plays a file by name: the sound is written once to the cache.
        let dir = gtk::glib::user_cache_dir().join("dingen");
        std::fs::create_dir_all(&dir).ok()?;
        let path = dir.join("complete.wav");
        if std::fs::read(&path).ok().as_deref() != Some(SOUND) {
            std::fs::write(&path, SOUND).ok()?;
        }
        let file = CString::new(path.to_str()?).ok()?;
        unsafe {
            let library = libloading::Library::new("libcanberra.so.0").ok()?;
            let create: Create = *library.get(b"ca_context_create\0").ok()?;
            let play: Play = *library.get(b"ca_context_play\0").ok()?;
            let mut context = std::ptr::null_mut();
            if create(&mut context) != 0 || context.is_null() {
                return None;
            }
            Some(Mutex::new(Canberra {
                _library: library,
                context,
                play,
                file,
            }))
        }
    }

    pub(super) fn play() {
        let Some(canberra) = CANBERRA.get_or_init(open) else {
            return;
        };
        let c = canberra.lock().unwrap_or_else(|e| e.into_inner());
        let key = |s: &str| CString::new(s).unwrap();
        let (name, file, role, event, id, desc, app) = (
            key("media.name"),
            key("media.filename"),
            key("media.role"),
            key("event"),
            key("event.id"),
            key("event.description"),
            key("application.name"),
        );
        let (name_v, id_v, desc_v, app_v) = (
            key("Task completed"),
            key("dingen-complete"),
            key("A task or project was checked off"),
            key("Dingen"),
        );
        // Asynchronous: libcanberra plays it in its own thread; an error
        // (no sound server, no output) is simply no sound.
        unsafe {
            (c.play)(
                c.context,
                0,
                file.as_ptr(),
                c.file.as_ptr(),
                role.as_ptr(),
                event.as_ptr(),
                name.as_ptr(),
                name_v.as_ptr(),
                id.as_ptr(),
                id_v.as_ptr(),
                desc.as_ptr(),
                desc_v.as_ptr(),
                app.as_ptr(),
                app_v.as_ptr(),
                std::ptr::null::<c_char>(),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sound_is_the_file_of_dingen_app() {
        // mono, 44.1 kHz, 16 bit (spec/entities.md §11).
        assert_eq!(&SOUND[0..4], b"RIFF");
        assert_eq!(&SOUND[8..12], b"WAVE");
        assert_eq!(u16::from_le_bytes([SOUND[22], SOUND[23]]), 1, "mono");
        assert_eq!(
            u32::from_le_bytes([SOUND[24], SOUND[25], SOUND[26], SOUND[27]]),
            44_100
        );
        assert_eq!(u16::from_le_bytes([SOUND[34], SOUND[35]]), 16);
    }

    #[test]
    fn it_follows_the_setting_and_the_desktop() {
        let calm = Desktop::default();
        assert!(sounds(true, calm));
        assert!(!sounds(false, calm), "the setting is off");
        let omarchy = Desktop {
            omarchy_dnd: Some(true),
            ..calm
        };
        assert!(!sounds(true, omarchy), "Do Not Disturb");
        let gnome_dnd = Desktop {
            gnome_banners: Some(false),
            ..calm
        };
        assert!(!sounds(true, gnome_dnd));
        let no_event_sounds = Desktop {
            gnome_event_sounds: Some(false),
            ..calm
        };
        assert!(!sounds(true, no_event_sounds));
        let all_fine = Desktop {
            omarchy_dnd: Some(false),
            gnome_banners: Some(true),
            gnome_event_sounds: Some(true),
        };
        assert!(sounds(true, all_fine));
    }
}
