//! The notice with Undo after an action on a selection (spec/entities.md
//! §11): "9 tasks completed · Undo" at the bottom of the list, for the
//! latest action only. It stays 8000 ms, counted while the window is in the
//! foreground and the pointer and the focus are not on it; Escape (with the
//! focus in it) or its close button dismisses it; Ctrl+Z is Undo while it
//! shows, outside a text field (`keys.rs`). What Undo writes comes from the
//! worker (`crate::undo::undo_writes`).

use super::*;
use crate::undo::{Clock, Undoable};
use dingen_core::actions::Write;
use std::time::Duration;

/// How often the notice's time is counted.
const TICK_MS: u32 = 200;

pub(super) struct UndoNotice {
    /// The notice itself, laid over the bottom of the list.
    pub(super) bar: gtk::Box,
    text: gtk::Label,
    undo: gtk::Button,
    close: gtk::Button,
    hover: gtk::EventControllerMotion,
    focus: gtk::EventControllerFocus,
    /// What puts the latest action back, while the notice shows.
    writes: RefCell<Vec<Write>>,
    clock: Cell<Clock>,
    timer: RefCell<Option<glib::SourceId>>,
}

pub(super) fn build(palette: &Palette) -> Rc<UndoNotice> {
    // A status: a screen reader hears it without the focus moving there.
    let bar = gtk::Box::builder()
        .orientation(gtk::Orientation::Horizontal)
        .spacing(8)
        .accessible_role(gtk::AccessibleRole::Status)
        .halign(gtk::Align::Center)
        .valign(gtk::Align::End)
        .margin_bottom(16)
        .margin_start(16)
        .margin_end(16)
        .build();
    bar.add_css_class("undo-notice");
    bar.set_widget_name("undo:notice");
    let text = label("", &["undo-text"]);
    text.set_ellipsize(pango::EllipsizeMode::End);
    bar.append(&text);
    let dot = label("·", &["undo-dot"]);
    bar.append(&dot);
    let undo = gtk::Button::with_label(tr("Undo"));
    undo.add_css_class("undo-button");
    undo.set_widget_name("undo:undo");
    bar.append(&undo);
    let close = icon_button("x", tr("Close"), palette);
    close.add_css_class("small");
    close.set_widget_name("undo:close");
    bar.append(&close);
    let hover = gtk::EventControllerMotion::new();
    bar.add_controller(hover.clone());
    let focus = gtk::EventControllerFocus::new();
    bar.add_controller(focus.clone());
    bar.set_visible(false);
    Rc::new(UndoNotice {
        bar,
        text,
        undo,
        close,
        hover,
        focus,
        writes: RefCell::new(vec![]),
        clock: Cell::new(Clock::default()),
        timer: RefCell::new(None),
    })
}

/// The notice's buttons.
pub(super) fn connect(ui: &Rc<Ui>) {
    let handle = Rc::downgrade(ui);
    ui.undo_notice.undo.connect_clicked(move |_| {
        if let Some(ui) = handle.upgrade() {
            ui.undo_last();
        }
    });
    let handle = Rc::downgrade(ui);
    ui.undo_notice.close.connect_clicked(move |_| {
        if let Some(ui) = handle.upgrade() {
            ui.dismiss_undo();
        }
    });
}

impl Ui {
    /// The latest action on a selection was written: its notice, in place of
    /// the one before.
    pub(super) fn show_undo(self: &Rc<Self>, notice: Undoable, writes: Vec<Write>) {
        let n = &self.undo_notice;
        let text = tr(notice.kind.text()).replace("{n}", &notice.count.to_string());
        n.text.set_text(&text);
        *n.writes.borrow_mut() = writes;
        n.clock.set(Clock::default());
        n.bar.set_visible(true);
        announce(&n.bar, &format!("{text}. {}", tr("Undo")));
        if n.timer.borrow().is_some() {
            return;
        }
        let handle = Rc::downgrade(self);
        let timer = glib::timeout_add_local(Duration::from_millis(u64::from(TICK_MS)), move || {
            let Some(ui) = handle.upgrade() else {
                return glib::ControlFlow::Break;
            };
            let n = &ui.undo_notice;
            let counts = ui.window.is_active() && !n.hover.contains_pointer() && !n.focus.contains_focus();
            let mut clock = n.clock.get();
            let up = clock.pass(TICK_MS, counts);
            n.clock.set(clock);
            if up {
                // The source ends here: it is not removed again.
                n.timer.borrow_mut().take();
                n.writes.borrow_mut().clear();
                n.bar.set_visible(false);
                return glib::ControlFlow::Break;
            }
            glib::ControlFlow::Continue
        });
        *n.timer.borrow_mut() = Some(timer);
    }

    /// Is a notice with Undo showing?
    pub(super) fn undo_showing(&self) -> bool {
        self.undo_notice.bar.is_visible() && !self.undo_notice.writes.borrow().is_empty()
    }

    /// Undo: everything back as it was before the latest action on a
    /// selection, as ordinary changes; no sound, no notice of its own.
    /// False when there is nothing to undo.
    pub(super) fn undo_last(self: &Rc<Self>) -> bool {
        let writes = std::mem::take(&mut *self.undo_notice.writes.borrow_mut());
        self.dismiss_undo();
        if writes.is_empty() {
            return false;
        }
        self.write_without_sound(writes.into_iter().map(Op::Write).collect());
        self.render();
        true
    }

    /// The notice goes, and its Undo with it.
    pub(super) fn dismiss_undo(&self) {
        let n = &self.undo_notice;
        if let Some(timer) = n.timer.borrow_mut().take() {
            timer.remove();
        }
        n.writes.borrow_mut().clear();
        n.bar.set_visible(false);
    }
}

/// Says the notice to a screen reader, politely, where GTK can (4.14 and
/// newer have `gtk_accessible_announce`; this app runs on 4.12 too, where the
/// notice's status role has to do).
fn announce(widget: &impl IsA<gtk::Accessible>, text: &str) {
    use std::ffi::{c_char, c_int, c_void, CString};
    use std::sync::OnceLock;
    type Announce = unsafe extern "C" fn(*mut c_void, *const c_char, c_int);
    static ANNOUNCE: OnceLock<Option<(libloading::Library, Announce)>> = OnceLock::new();
    let found = ANNOUNCE.get_or_init(|| unsafe {
        let library = libloading::Library::new("libgtk-4.so.1").ok()?;
        let announce: Announce = *library.get(b"gtk_accessible_announce\0").ok()?;
        Some((library, announce))
    });
    let (Some((_, announce)), Ok(text)) = (found, CString::new(text)) else {
        return;
    };
    // GTK_ACCESSIBLE_ANNOUNCEMENT_PRIORITY_MEDIUM: polite.
    const MEDIUM: c_int = 1;
    let accessible: &gtk::Accessible = widget.upcast_ref();
    unsafe { announce(accessible.as_ptr() as *mut c_void, text.as_ptr(), MEDIUM) };
}
