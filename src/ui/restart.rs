//! A newer Dingen installed while this one runs (crate::update): a banner
//! with Restart while the window is open; running only in the background,
//! a quiet restart once nothing is being edited. Restart and Quit save first.

use super::*;
use crate::update::{self, FileId, Watch};
use std::time::{Duration, Instant};

/// How often the program on disk is looked at, besides when the window
/// shows. Debug builds take `DINGEN_UPDATE_SECS` (tests).
fn every() -> u32 {
    #[cfg(debug_assertions)]
    if let Some(secs) = std::env::var("DINGEN_UPDATE_SECS")
        .ok()
        .and_then(|s| s.parse().ok())
    {
        return secs;
    }
    60
}

/// How long saving may take before Quit or Restart goes on regardless (the
/// worker may be in the middle of a sync).
const SAVE_WAIT: Duration = Duration::from_secs(8);

/// What is known about the program on disk.
#[derive(Default)]
pub(super) struct Update {
    watch: Option<Watch>,
    /// A new program that answered `--version`: it starts.
    ready: Option<FileId>,
    /// Asking the new program, now.
    asking: bool,
    restarting: bool,
}

impl Ui {
    /// Looks at the program on disk now, every minute, and when the window
    /// shows.
    pub(super) fn watch_for_update(self: &Rc<Self>) {
        self.update.borrow_mut().watch = Watch::this_process();
        let handle = self.clone();
        self.update_banner
            .connect_button_clicked(move |_| handle.restart(false));
        let handle = self.clone();
        glib::timeout_add_seconds_local(every(), move || {
            handle.check_update();
            glib::ControlFlow::Continue
        });
        let handle = self.clone();
        self.window.connect_visible_notify(move |window| {
            if window.is_visible() {
                handle.check_update();
            }
        });
    }

    fn check_update(self: &Rc<Self>) {
        let mut update = self.update.borrow_mut();
        if update.restarting || update.asking {
            return;
        }
        let Some(watch) = update.watch.clone() else {
            return;
        };
        let Some(id) = watch.replaced() else {
            return;
        };
        if update.ready == Some(id) {
            drop(update);
            self.update_found();
            return;
        }
        // Whether it starts, off the main thread: it may still be being
        // written, and then it is asked again next time.
        update.asking = true;
        drop(update);
        let (tx, rx) = async_channel::bounded(1);
        let path = watch.path.clone();
        std::thread::spawn(move || {
            let _ = tx.send_blocking(update::starts(&path));
        });
        let handle = self.clone();
        glib::spawn_future_local(async move {
            let starts = rx.recv().await.unwrap_or(false);
            let mut update = handle.update.borrow_mut();
            update.asking = false;
            if starts {
                update.ready = Some(id);
                drop(update);
                handle.update_found();
            }
        });
    }

    /// A new version that starts: the banner while a window is open; in the
    /// background only, the restart itself, unless something typed in the
    /// panel is not saved yet (then later, or when the window is back).
    fn update_found(self: &Rc<Self>) {
        let shown = self
            .window
            .application()
            .is_some_and(|app| app.windows().iter().any(|w| w.is_visible()));
        if !shown && !self.panel_unsaved() {
            self.restart(true);
            return;
        }
        self.update_banner.set_revealed(true);
    }

    /// Saves what is open, starts the new program and ends this one.
    /// `background`: the new one starts without its window, as this one ran.
    fn restart(self: &Rc<Self>, background: bool) {
        let Some(path) = self.update.borrow().watch.as_ref().map(|w| w.path.clone()) else {
            return;
        };
        if std::mem::replace(&mut self.update.borrow_mut().restarting, true) {
            return;
        }
        self.update_banner.set_revealed(false);
        let handle = self.clone();
        self.save_then(move || {
            let app = handle.window.application();
            match update::spawn_successor(&path, background) {
                Ok(()) => {
                    if let Some(app) = app {
                        app.quit();
                    }
                }
                Err(_) => {
                    // A fixed message; the window stays as it was.
                    eprintln!("dingen: starting the new version failed");
                    handle.update.borrow_mut().restarting = false;
                    handle.update_banner.set_revealed(true);
                }
            }
        });
    }

    /// Saves what is typed in the panel, then `then` once the worker has
    /// written everything to the replica (what is not sent yet stays there).
    pub(super) fn save_then(self: &Rc<Self>, then: impl FnOnce() + 'static) {
        self.commit_panel();
        let (tx, rx) = std::sync::mpsc::channel();
        self.send(Command::Flush(tx));
        let until = Instant::now() + SAVE_WAIT;
        let mut then = Some(then);
        glib::timeout_add_local(Duration::from_millis(20), move || {
            let done = !matches!(rx.try_recv(), Err(std::sync::mpsc::TryRecvError::Empty));
            if done || Instant::now() >= until {
                if let Some(then) = then.take() {
                    then();
                }
                return glib::ControlFlow::Break;
            }
            glib::ControlFlow::Continue
        });
    }
}

/// Quit (Ctrl+Q, the menu): what is open is saved first.
pub fn quit(app: &adw::Application) {
    match current() {
        Some(ui) => {
            let app = app.clone();
            ui.save_then(move || app.quit());
        }
        None => app.quit(),
    }
}
