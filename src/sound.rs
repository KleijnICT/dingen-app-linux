//! The soft sound when the user checks something off (spec/entities.md §11):
//! the file `complete.wav` of the Dingen repository, played as it is, once
//! per action, only for the user's own completing in this app on this device
//! (not from a reminder's notification). Ticking a checklist item plays the
//! same file higher: at a playback rate of 1.122, two semitones up and so
//! about 11% shorter, the rate every client uses.
//!
//! It is an event sound, not media: it goes through libcanberra with the
//! role `event`, so the sound server mixes it in and never pauses or lowers
//! other audio. libcanberra is loaded when the first sound is asked for, on
//! a thread of its own ([`Sounder`]); a system without it (or without a
//! sound server) stays silent, and nothing waits for the sound or fails
//! because of it, not even when the output hangs.
//!
//! It follows the desktop: silent while Omarchy's notifications are on Do
//! Not Disturb, or GNOME's are (notification banners off), or GNOME's event
//! sounds are off. A muted output is silent by itself.

use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{sync_channel, SyncSender};
use std::sync::{Arc, Condvar, Mutex, OnceLock};
use std::time::{Duration, Instant};

/// The sound, the same bytes as `assets/sounds/complete.wav` of dingen-app.
const SOUND: &[u8] = include_bytes!("../data/sounds/complete.wav");

/// A ticked checklist item: the sound two semitones higher, 2^(2/12) ≈ 1.122
/// (spec/entities.md §11 fixes the number, so every client sounds the same).
pub const CHECKLIST_RATE: f64 = 1.122;

/// A sound within this long after the last one is skipped, whichever of the
/// two it is (the web client's `SOUND_GAP_MS`): a burst sounds once.
pub const GAP: Duration = Duration::from_millis(150);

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
/// the sound, when the setting and the desktop allow it. Never waits: the
/// sound thread decides and plays (see [`Sounder`]).
pub fn completed() -> Option<Asked> {
    ask(Ask::Own(Pitch::AsRecorded))
}

/// The user ticked a checklist item, open to done: the sound higher, under
/// the same setting and desktop.
pub fn item_ticked() -> Option<Asked> {
    ask(Ask::Own(Pitch::Higher))
}

/// The settings' "Hear it": the sound once, whatever the setting says (the
/// desktop's quiet still counts).
pub fn hear_it() {
    ask(Ask::Hear);
}

/// How many times the sound was asked of the sound server, for tests and for
/// a `DINGEN_DO` script (`dev: sound` lines): the sound cannot be heard there.
static ASKED: Mutex<u32> = Mutex::new(0);

pub fn asked() -> u32 {
    *ASKED.lock().unwrap_or_else(|e| e.into_inner())
}

/// Which of the two sounds.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Pitch {
    AsRecorded,
    /// At [`CHECKLIST_RATE`].
    Higher,
}

/// What is asked of the sound thread.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Ask {
    /// The user's own completing or ticking: under the setting and the desktop.
    Own(Pitch),
    /// The settings' "Hear it": under the desktop only.
    Hear,
}

/// When the last sound was asked for, for [`GAP`].
static LAST: Mutex<Option<Instant>> = Mutex::new(None);

/// Is a sound at `now` far enough from the last one?
fn after_gap(last: Option<Instant>, now: Instant) -> bool {
    last.is_none_or(|last| now.saturating_duration_since(last) >= GAP)
}

/// A sound handed to the sound thread: for [`linger`].
#[derive(Debug, Clone, Copy)]
pub struct Asked {
    ticket: u64,
    at: Instant,
}

fn ask(ask: Ask) -> Option<Asked> {
    let now = Instant::now();
    {
        let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
        if !after_gap(*last, now) {
            return None;
        }
        *last = Some(now);
    }
    SOUNDER
        .get_or_init(|| Sounder::start(player()))
        .as_ref()?
        .ask(ask)
}

/// A process about to end (`dingen complete` without the app) stays until
/// its sound has played, at most `most` after it was asked for: no longer
/// when the sound was not played (quiet, setting off, dropped), and never
/// longer than `most` when the sound thread hangs.
pub fn linger(asked: Asked, most: Duration) {
    let Some(Some(sounder)) = SOUNDER.get() else {
        return;
    };
    let until = asked.at + most;
    if sounder.played(asked.ticket, until) {
        std::thread::sleep(until.saturating_duration_since(Instant::now()));
    }
}

/// A sound still waiting this long when the sound thread gets to it is
/// dropped: that late it no longer belongs to the click.
const STALE: Duration = Duration::from_millis(500);

static SOUNDER: OnceLock<Option<Sounder>> = OnceLock::new();

/// The one long-lived thread that plays the sound, so nothing else ever
/// waits for it. libcanberra opens and prepares the output in the thread
/// that calls it, and that can block for good: an ALSA device that never
/// becomes ready (seen when Bluetooth headphones went away and the default
/// output fell back to a broken HDMI sink) kept `snd_pcm_prepare` waiting
/// forever. A blocked C call cannot be interrupted, so there is no timeout:
/// the thread is fed through a channel that holds one sound, and while the
/// thread is busy (or hangs) and one already waits, a new sound is dropped
/// without a word. A broken output costs one stuck thread, never the window
/// or a write, and it is never joined: the process ends without it.
struct Sounder {
    asks: SyncSender<Request>,
    next: AtomicU64,
    done: Arc<(Mutex<Done>, Condvar)>,
}

struct Request {
    ask: Ask,
    at: Instant,
    ticket: u64,
}

/// The last request the thread finished, and the last one it played.
#[derive(Default)]
struct Done {
    ticket: u64,
    played: u64,
}

impl Sounder {
    /// Starts the thread; `play` decides and plays one sound, `true` when it
    /// was played. `None` when no thread can be started (then: no sound).
    fn start(mut play: impl FnMut(Ask) -> bool + Send + 'static) -> Option<Sounder> {
        let (asks, requests) = sync_channel::<Request>(1);
        let done = Arc::new((Mutex::new(Done::default()), Condvar::new()));
        let finished = Arc::clone(&done);
        std::thread::Builder::new()
            .name("dingen-sound".into())
            .spawn(move || {
                for request in requests {
                    let played = request.at.elapsed() < STALE && play(request.ask);
                    let (lock, changed) = &*finished;
                    let mut done = lock.lock().unwrap_or_else(|e| e.into_inner());
                    done.ticket = request.ticket;
                    if played {
                        done.played = request.ticket;
                    }
                    drop(done);
                    changed.notify_all();
                }
            })
            .ok()?;
        Some(Sounder {
            asks,
            next: AtomicU64::new(1),
            done,
        })
    }

    /// Hands a sound to the thread without waiting; `None` when it was
    /// dropped (a sound already waits).
    fn ask(&self, ask: Ask) -> Option<Asked> {
        let ticket = self.next.fetch_add(1, Ordering::Relaxed);
        let at = Instant::now();
        self.asks.try_send(Request { ask, at, ticket }).ok()?;
        Some(Asked { ticket, at })
    }

    /// Waits until the thread has finished `ticket`, at most until `until`:
    /// whether it, or a sound after it, played (a sound is then playing).
    /// The thread takes the requests in order.
    fn played(&self, ticket: u64, until: Instant) -> bool {
        let (lock, changed) = &*self.done;
        let mut done = lock.lock().unwrap_or_else(|e| e.into_inner());
        while done.ticket < ticket {
            let left = until.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return false;
            }
            done = changed
                .wait_timeout(done, left)
                .unwrap_or_else(|e| e.into_inner())
                .0;
        }
        done.played >= ticket
    }
}

/// The sound thread's player: reads the setting and the desktop (a file and
/// GSettings, so not on the window's thread either), then asks libcanberra.
/// A `DINGEN_DO` run with `DINGEN_DO_SOUND=hang` gets a player that hangs at
/// the first sound, as a broken output does, to show that nothing waits.
fn player() -> impl FnMut(Ask) -> bool + Send + 'static {
    let dev = std::env::var_os("DINGEN_DO").is_some();
    let hang = dev && std::env::var("DINGEN_DO_SOUND").as_deref() == Ok("hang");
    #[cfg(not(test))]
    let mut canberra = canberra::Player::default();
    move |ask| {
        let pitch = match ask {
            Ask::Own(pitch) if sounds(enabled(), Desktop::now()) => pitch,
            Ask::Hear if !Desktop::now().quiet() => Pitch::AsRecorded,
            _ => return false,
        };
        *ASKED.lock().unwrap_or_else(|e| e.into_inner()) += 1;
        if dev {
            match pitch {
                Pitch::AsRecorded => eprintln!("dev: sound asked ({})", asked()),
                Pitch::Higher => eprintln!("dev: sound asked ({}, rate {CHECKLIST_RATE})", asked()),
            }
        }
        if hang || cfg!(test) {
            // A broken output: this thread waits for good (tests have no
            // output, so for them every sound is one that hangs).
            if dev {
                eprintln!("dev: sound hangs");
            }
            loop {
                std::thread::park();
            }
        }
        #[cfg(not(test))]
        canberra.play(pitch);
        true
    }
}

/// The sound at `rate` times its speed: the same samples, marked with a
/// sample rate that much higher, so the sound server plays them faster and
/// higher (what a playback rate is: pitch and length change together). `None`
/// when the file is not the plain 44-byte-header PCM WAV it should be.
fn at_rate(wav: &[u8], rate: f64) -> Option<Vec<u8>> {
    let u16_at = |i: usize| u16::from_le_bytes([wav[i], wav[i + 1]]);
    let u32_at = |i: usize| u32::from_le_bytes([wav[i], wav[i + 1], wav[i + 2], wav[i + 3]]);
    let plain = wav.len() >= 44
        && &wav[0..4] == b"RIFF"
        && &wav[8..16] == b"WAVEfmt "
        && u32_at(16) == 16
        && u16_at(20) == 1
        && &wav[36..40] == b"data";
    if !plain {
        return None;
    }
    let block = u32::from(u16_at(32));
    let sample_rate = (f64::from(u32_at(24)) * rate).round() as u32;
    let mut out = wav.to_vec();
    out[24..28].copy_from_slice(&sample_rate.to_le_bytes());
    out[28..32].copy_from_slice(&(sample_rate * block).to_le_bytes());
    Some(out)
}

/// libcanberra, opened at run time on the sound thread: `ca_context_play`
/// with the file and the role `event`.
///
/// The driver is pinned to `pulse` when a PulseAudio server is there (also
/// PipeWire's `pipewire-pulse`): by default libcanberra tries pulse and, when
/// that fails, falls back to ALSA, where it hung for good. Pinned, a failing
/// pulse is simply no sound. Without a pulse server (plain ALSA) or without
/// libcanberra's pulse module, libcanberra keeps its own choice, as before,
/// so no system that has the sound now loses it.
#[cfg(not(test))]
mod canberra {
    use super::*;
    use std::ffi::{c_char, c_int, c_void, CString};

    type Create = unsafe extern "C" fn(*mut *mut c_void) -> c_int;
    type SetDriver = unsafe extern "C" fn(*mut c_void, *const c_char) -> c_int;
    type Open = unsafe extern "C" fn(*mut c_void) -> c_int;
    type Destroy = unsafe extern "C" fn(*mut c_void) -> c_int;
    type Play = unsafe extern "C" fn(*mut c_void, u32, ...) -> c_int;

    /// `CA_ERROR_NODRIVER`: the driver's module is not installed.
    const NO_DRIVER: c_int = -5;

    struct Canberra {
        // Kept so the library stays loaded while the context lives.
        _library: libloading::Library,
        context: *mut c_void,
        play: Play,
        file: CString,
        /// The same sound at [`CHECKLIST_RATE`].
        higher: Option<CString>,
    }

    /// libcanberra, opened at the first sound; only the sound thread has it.
    #[derive(Default)]
    pub(super) struct Player(Option<Option<Canberra>>);

    // Made before the sound thread starts (empty) and used only on it.
    unsafe impl Send for Player {}

    /// Is a pulse server there to talk to? Its socket, or one named.
    fn pulse_server() -> bool {
        std::env::var_os("PULSE_SERVER").is_some_and(|s| !s.is_empty())
            || std::env::var_os("XDG_RUNTIME_DIR")
                .is_some_and(|dir| PathBuf::from(dir).join("pulse/native").exists())
    }

    fn open() -> Option<Canberra> {
        // libcanberra plays a file by name: the sounds are written once to the cache.
        let dir = gtk::glib::user_cache_dir().join("dingen");
        std::fs::create_dir_all(&dir).ok()?;
        let cached = |name: &str, bytes: &[u8]| {
            let path = dir.join(name);
            if std::fs::read(&path).ok().as_deref() != Some(bytes) {
                std::fs::write(&path, bytes).ok()?;
            }
            CString::new(path.to_str()?).ok()
        };
        let file = cached("complete.wav", SOUND)?;
        let higher =
            at_rate(SOUND, CHECKLIST_RATE).and_then(|bytes| cached("complete-checklist.wav", &bytes));
        unsafe {
            let library = libloading::Library::new("libcanberra.so.0").ok()?;
            let create: Create = *library.get(b"ca_context_create\0").ok()?;
            let set_driver: SetDriver = *library.get(b"ca_context_set_driver\0").ok()?;
            let open: Open = *library.get(b"ca_context_open\0").ok()?;
            let destroy: Destroy = *library.get(b"ca_context_destroy\0").ok()?;
            let play: Play = *library.get(b"ca_context_play\0").ok()?;
            let mut context = std::ptr::null_mut();
            if create(&mut context) != 0 || context.is_null() {
                return None;
            }
            if pulse_server() && set_driver(context, c"pulse".as_ptr()) == 0 && open(context) == NO_DRIVER {
                // No pulse module: libcanberra's own choice, as before.
                destroy(context);
                if create(&mut context) != 0 || context.is_null() {
                    return None;
                }
            }
            // Any other failure to open stays pinned: `ca_context_play`
            // tries pulse again next time, never ALSA.
            Some(Canberra {
                _library: library,
                context,
                play,
                file,
                higher,
            })
        }
    }

    impl Player {
        pub(super) fn play(&mut self, pitch: Pitch) {
            let Some(c) = self.0.get_or_insert_with(open) else {
                return;
            };
            let (path, id_text, desc_text) = match pitch {
                Pitch::AsRecorded => (&c.file, "dingen-complete", "A task or project was checked off"),
                Pitch::Higher => match &c.higher {
                    Some(higher) => (higher, "dingen-checklist-item", "A checklist item was ticked"),
                    None => return,
                },
            };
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
            let (name_v, id_v, desc_v, app_v) =
                (key("Task completed"), key(id_text), key(desc_text), key("Dingen"));
            // libcanberra opens and prepares the output here, on the sound
            // thread, and may block doing so; the playing itself goes on in
            // the sound server. An error (no server, no output) is no sound.
            unsafe {
                (c.play)(
                    c.context,
                    0,
                    file.as_ptr(),
                    path.as_ptr(),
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

    #[test]
    fn a_ticked_item_plays_the_same_samples_faster() {
        assert_eq!(CHECKLIST_RATE, 1.122, "spec/entities.md §11");
        let higher = at_rate(SOUND, CHECKLIST_RATE).expect("a plain PCM WAV");
        let u32_at = |b: &[u8], i: usize| u32::from_le_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]]);
        // 44 100 × 1.122 = 49 480.2: played 1.122 times as fast, two
        // semitones up and about 11% shorter.
        assert_eq!(u32_at(&higher, 24), 49_480);
        assert_eq!(u32_at(&higher, 28), 49_480 * 2, "byte rate, mono 16 bit");
        let length = |b: &[u8]| f64::from(u32_at(b, 40)) / f64::from(u32_at(b, 28));
        let shorter = 1.0 - length(&higher) / length(SOUND);
        assert!((shorter - 0.109).abs() < 0.001, "{shorter}");
        // Nothing else changes: no gain, the same samples.
        assert_eq!(higher.len(), SOUND.len());
        assert_eq!(&higher[..24], &SOUND[..24]);
        assert_eq!(&higher[32..], &SOUND[32..]);
        assert_eq!(at_rate(&SOUND[..40], CHECKLIST_RATE), None, "not a WAV");
    }

    #[test]
    fn a_burst_sounds_once_whichever_sound() {
        let start = Instant::now();
        assert!(after_gap(None, start));
        assert!(!after_gap(Some(start), start));
        assert!(!after_gap(Some(start), start + Duration::from_millis(149)));
        assert!(after_gap(Some(start), start + GAP));
    }

    /// A player that plays the first sound into an output that never gets
    /// ready (libcanberra in `snd_pcm_prepare`, for good), and counts.
    fn hanging(played: Arc<Mutex<Vec<Ask>>>) -> impl FnMut(Ask) -> bool + Send + 'static {
        move |ask| {
            played.lock().unwrap().push(ask);
            loop {
                std::thread::park();
            }
        }
    }

    fn settle() {
        std::thread::sleep(Duration::from_millis(50));
    }

    #[test]
    fn a_hanging_output_drops_sounds_instead_of_stacking_them() {
        let played = Arc::new(Mutex::new(vec![]));
        let sounder = Sounder::start(hanging(played.clone())).unwrap();
        let start = Instant::now();
        // The first one goes to the thread, which hangs in it.
        assert!(sounder.ask(Ask::Own(Pitch::AsRecorded)).is_some());
        settle();
        assert_eq!(*played.lock().unwrap(), [Ask::Own(Pitch::AsRecorded)]);
        // One more may wait; every one after that is dropped, at once.
        assert!(sounder.ask(Ask::Own(Pitch::Higher)).is_some());
        for _ in 0..100 {
            assert!(sounder.ask(Ask::Hear).is_none());
        }
        assert!(start.elapsed() < Duration::from_millis(500), "nothing waited");
        settle();
        assert_eq!(played.lock().unwrap().len(), 1, "the hung thread took no more");
    }

    #[test]
    fn a_late_sound_is_dropped_not_played() {
        let played = Arc::new(Mutex::new(vec![]));
        let (open, gate) = std::sync::mpsc::channel::<()>();
        let seen = played.clone();
        let sounder = Sounder::start(move |ask| {
            seen.lock().unwrap().push(ask);
            // The first sound is slow (an output waking up), then it works.
            if seen.lock().unwrap().len() == 1 {
                gate.recv().unwrap();
            }
            true
        })
        .unwrap();
        let first = sounder.ask(Ask::Own(Pitch::AsRecorded)).unwrap();
        settle();
        let waiting = sounder.ask(Ask::Own(Pitch::Higher)).unwrap();
        std::thread::sleep(STALE);
        open.send(()).unwrap();
        let soon = Instant::now() + Duration::from_secs(2);
        assert!(sounder.played(first.ticket, soon));
        assert!(!sounder.played(waiting.ticket, soon), "too late: dropped");
        assert_eq!(played.lock().unwrap().len(), 1);
    }

    #[test]
    fn lingering_never_outlasts_its_most() {
        let sounder = Sounder::start(hanging(Arc::new(Mutex::new(vec![])))).unwrap();
        let asked = sounder.ask(Ask::Own(Pitch::AsRecorded)).unwrap();
        let start = Instant::now();
        assert!(!sounder.played(asked.ticket, asked.at + Duration::from_millis(300)));
        let waited = start.elapsed();
        assert!(waited < Duration::from_millis(600), "{waited:?}");
    }

    #[test]
    fn the_app_s_own_sound_never_waits_for_a_hanging_output() {
        // In tests every sound the player gets hangs: the global thread is
        // stuck after the first, and asking goes on returning at once.
        let start = Instant::now();
        for _ in 0..20 {
            *LAST.lock().unwrap() = None;
            let _ = completed();
            let _ = item_ticked();
            hear_it();
        }
        assert!(start.elapsed() < Duration::from_millis(500));
    }
}
