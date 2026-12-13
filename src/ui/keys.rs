//! The keys of the window, as in the web app: `n` adds a task, arrows walk
//! through the list (Shift extends the selection), Enter opens, Escape
//! closes then deselects, Backspace or Delete removes. `/` searches and `[`
//! folds the sidebar.

use super::*;
use gtk::gdk;

/// What a key does in a task list (the web app's `listKeyAction`).
#[derive(Debug, Clone, PartialEq)]
pub(super) enum KeyAction {
    Move(String),
    Open(String),
    Close,
    Deselect,
    Delete { id: String, next: Option<String> },
    DeleteSelection,
    Extend { down: bool },
}

pub(super) struct KeyInput<'a> {
    pub key: &'a str,
    pub shift: bool,
    /// Focus is in a text field.
    pub typing: bool,
    /// Focus is in the task panel.
    pub in_panel: bool,
    /// The focused (last chosen) task of the selection.
    pub selected: Option<&'a str>,
    pub count: usize,
    pub open: Option<&'a str>,
    /// The task rows on screen, top to bottom.
    pub ids: &'a [String],
}

pub(super) fn list_key_action(k: &KeyInput) -> Option<KeyAction> {
    let many = k.count > 1;
    if k.typing || k.in_panel {
        return (k.key == "Escape" && k.in_panel && k.open.is_some()).then_some(KeyAction::Close);
    }
    match k.key {
        "Escape" => {
            if k.open.is_some() {
                Some(KeyAction::Close)
            } else {
                (k.selected.is_some() || many).then_some(KeyAction::Deselect)
            }
        }
        "Enter" => k
            .selected
            .filter(|_| !many && k.open.is_none())
            .map(|id| KeyAction::Open(id.to_string())),
        "BackSpace" | "Delete" => {
            if many {
                return Some(KeyAction::DeleteSelection);
            }
            let selected = k.selected?;
            let at = k.ids.iter().position(|id| id == selected)?;
            let next = k
                .ids
                .get(at + 1)
                .or_else(|| at.checked_sub(1).and_then(|i| k.ids.get(i)));
            Some(KeyAction::Delete {
                id: selected.to_string(),
                next: next.cloned(),
            })
        }
        "Down" | "Up" => {
            if k.ids.is_empty() {
                return None;
            }
            let down = k.key == "Down";
            if k.shift {
                return Some(KeyAction::Extend { down });
            }
            let at = k.selected.and_then(|s| k.ids.iter().position(|id| id == s));
            let next = match (at, down) {
                (None, _) => 0,
                (Some(i), true) => (i + 1).min(k.ids.len() - 1),
                (Some(i), false) => i.saturating_sub(1),
            };
            let id = &k.ids[next];
            (k.selected != Some(id.as_str())).then(|| KeyAction::Move(id.clone()))
        }
        _ => None,
    }
}

/// The selection after Shift-click or Shift+arrow: from the anchor to `to`.
pub(super) fn range(ids: &[String], anchor: Option<&str>, to: &str) -> Vec<String> {
    let end = ids.iter().position(|id| id == to);
    let start = anchor.and_then(|a| ids.iter().position(|id| id == a)).or(end);
    match (start, end) {
        (Some(a), Some(b)) => {
            let (low, high) = (a.min(b), a.max(b));
            let mut chosen: Vec<String> = ids[low..=high].to_vec();
            // The focus stays last: the row the range ends on.
            chosen.retain(|id| id != to);
            chosen.push(to.to_string());
            chosen
        }
        _ => vec![to.to_string()],
    }
}

fn typing(widget: Option<gtk::Widget>) -> bool {
    let mut widget = widget;
    while let Some(w) = widget {
        if w.is::<gtk::Text>() || w.is::<gtk::TextView>() || w.is::<gtk::Entry>() || w.is::<gtk::SpinButton>()
        {
            return true;
        }
        widget = w.parent();
    }
    false
}

fn inside(widget: Option<gtk::Widget>, class: &str) -> bool {
    let mut widget = widget;
    while let Some(w) = widget {
        if w.has_css_class(class) {
            return true;
        }
        widget = w.parent();
    }
    false
}

pub(super) fn connect(ui: &Rc<Ui>) {
    let keys = gtk::EventControllerKey::new();
    keys.set_propagation_phase(gtk::PropagationPhase::Capture);
    let handle = ui.clone();
    keys.connect_key_pressed(move |_, key, _, state| {
        let ui = &handle;
        if ui.stack.visible_child_name().as_deref() != Some("main") || ui.sheets_open.get() > 0 {
            return glib::Propagation::Proceed;
        }
        let focus = gtk::prelude::GtkWindowExt::focus(&ui.window);
        // Ctrl+Z is Undo while its notice shows, outside a text field
        // (spec/entities.md §11); Escape in the notice dismisses it.
        let ctrl_only = state.contains(gdk::ModifierType::CONTROL_MASK)
            && !state.intersects(
                gdk::ModifierType::SHIFT_MASK | gdk::ModifierType::ALT_MASK | gdk::ModifierType::SUPER_MASK,
            );
        if ctrl_only && key.to_lower() == gdk::Key::z && !typing(focus.clone()) && ui.undo_last() {
            return glib::Propagation::Stop;
        }
        if key == gdk::Key::Escape && inside(focus.clone(), "undo-notice") {
            ui.dismiss_undo();
            return glib::Propagation::Stop;
        }
        let modified = state.intersects(
            gdk::ModifierType::CONTROL_MASK | gdk::ModifierType::ALT_MASK | gdk::ModifierType::SUPER_MASK,
        );
        if modified {
            return glib::Propagation::Proceed;
        }
        let is_typing = typing(focus.clone());
        let name = key.name().map(|n| n.to_string()).unwrap_or_default();
        if !is_typing {
            match key.to_unicode() {
                Some('n') => {
                    ui.new_task();
                    return glib::Propagation::Stop;
                }
                Some('/') => {
                    ui.open_search();
                    return glib::Propagation::Stop;
                }
                Some('[') => {
                    ui.toggle_rail();
                    return glib::Propagation::Stop;
                }
                Some('f') | Some('F')
                    if *ui.page.borrow() == Page::Today && !inside(focus.clone(), "panel") =>
                {
                    ui.toggle_focus();
                    return glib::Propagation::Stop;
                }
                _ => {}
            }
        }
        let name = match name.as_str() {
            "Return" | "KP_Enter" => "Enter",
            "KP_Up" => "Up",
            "KP_Down" => "Down",
            "KP_Delete" => "Delete",
            other => other,
        };
        let selection = ui.selection.borrow().clone();
        let open = ui.open_task.borrow().clone();
        let ids = ui.rows.borrow().clone();
        let action = list_key_action(&KeyInput {
            key: name,
            shift: state.contains(gdk::ModifierType::SHIFT_MASK),
            typing: is_typing,
            in_panel: inside(focus, "panel"),
            selected: selection.last().map(String::as_str),
            count: selection.len(),
            open: open.as_deref(),
            ids: &ids,
        });
        let Some(action) = action else {
            // Escape leaves focus mode when nothing else wants it.
            if name == "Escape" && !is_typing && ui.focus.get() && *ui.page.borrow() == Page::Today {
                ui.toggle_focus();
                return glib::Propagation::Stop;
            }
            return glib::Propagation::Proceed;
        };
        ui.key_action(action);
        glib::Propagation::Stop
    });
    ui.window.add_controller(keys);
}

impl Ui {
    fn key_action(self: &Rc<Self>, action: KeyAction) {
        match action {
            KeyAction::Move(id) => {
                let open = self.open_task.borrow().is_some();
                *self.anchor.borrow_mut() = Some(id.clone());
                if open {
                    self.open(&id);
                } else {
                    *self.selection.borrow_mut() = vec![id.clone()];
                    self.render();
                }
                self.focus_row(&id);
            }
            KeyAction::Open(id) => self.open(&id),
            KeyAction::Close => {
                self.close_panel();
                self.render();
            }
            KeyAction::Deselect => {
                self.selection.borrow_mut().clear();
                self.asking_delete.set(false);
                self.render();
            }
            KeyAction::Delete { id, next } => {
                if self.open_task.borrow().as_deref() == Some(id.as_str()) {
                    self.close_panel();
                }
                *self.selection.borrow_mut() = next.iter().cloned().collect();
                *self.anchor.borrow_mut() = next.clone();
                self.write(vec![crate::edit::Op::Act(
                    dingen_core::actions::Action::DeleteTask { task_id: id },
                )]);
                if let Some(next) = next {
                    self.focus_row(&next);
                }
            }
            KeyAction::DeleteSelection => {
                self.asking_delete.set(true);
                self.render();
            }
            KeyAction::Extend { down } => {
                let ids = self.rows.borrow().clone();
                let last = self.selection.borrow().last().cloned();
                let at = last.as_deref().and_then(|l| ids.iter().position(|id| id == l));
                let next = match (at, down) {
                    (None, _) => 0,
                    (Some(i), true) => (i + 1).min(ids.len().saturating_sub(1)),
                    (Some(i), false) => i.saturating_sub(1),
                };
                let Some(to) = ids.get(next).cloned() else { return };
                // An anchor that is no longer on screen gives way to the last chosen row.
                let anchor = self.anchor.borrow().clone().filter(|a| ids.contains(a)).or(last);
                *self.selection.borrow_mut() = range(&ids, anchor.as_deref(), &to);
                if self.selection.borrow().len() > 1 {
                    self.close_panel();
                }
                self.render();
                self.focus_row(&to);
            }
        }
    }

    /// Gives a task row the keyboard focus after the next drawing.
    pub(super) fn focus_row(&self, id: &str) {
        let name = format!("row:{id}");
        match find_named(self.window.upcast_ref(), &name) {
            Some(row) => {
                row.grab_focus();
            }
            None => *self.focus_next.borrow_mut() = Some(name),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ids() -> Vec<String> {
        ["a", "b", "c"].iter().map(|s| s.to_string()).collect()
    }

    fn input<'a>(
        key: &'a str,
        selected: Option<&'a str>,
        open: Option<&'a str>,
        ids: &'a [String],
    ) -> KeyInput<'a> {
        KeyInput {
            key,
            shift: false,
            typing: false,
            in_panel: false,
            selected,
            count: selected.map_or(0, |_| 1),
            open,
            ids,
        }
    }

    #[test]
    fn arrows_walk_and_stop_at_the_ends() {
        let ids = ids();
        assert_eq!(
            list_key_action(&input("Down", None, None, &ids)),
            Some(KeyAction::Move("a".into()))
        );
        assert_eq!(
            list_key_action(&input("Down", Some("a"), None, &ids)),
            Some(KeyAction::Move("b".into()))
        );
        assert_eq!(list_key_action(&input("Down", Some("c"), None, &ids)), None);
        assert_eq!(list_key_action(&input("Up", Some("a"), None, &ids)), None);
    }

    #[test]
    fn escape_closes_then_deselects() {
        let ids = ids();
        assert_eq!(
            list_key_action(&input("Escape", Some("a"), Some("a"), &ids)),
            Some(KeyAction::Close)
        );
        assert_eq!(
            list_key_action(&input("Escape", Some("a"), None, &ids)),
            Some(KeyAction::Deselect)
        );
        assert_eq!(list_key_action(&input("Escape", None, None, &ids)), None);
        let mut typing = input("Escape", Some("a"), Some("a"), &ids);
        typing.typing = true;
        assert_eq!(list_key_action(&typing), None, "typing outside the panel");
        typing.in_panel = true;
        assert_eq!(list_key_action(&typing), Some(KeyAction::Close));
    }

    #[test]
    fn delete_moves_on_to_the_next_row() {
        let ids = ids();
        assert_eq!(
            list_key_action(&input("BackSpace", Some("b"), None, &ids)),
            Some(KeyAction::Delete {
                id: "b".into(),
                next: Some("c".into())
            })
        );
        assert_eq!(
            list_key_action(&input("Delete", Some("c"), None, &ids)),
            Some(KeyAction::Delete {
                id: "c".into(),
                next: Some("b".into())
            })
        );
        let mut many = input("Delete", Some("c"), None, &ids);
        many.count = 2;
        assert_eq!(list_key_action(&many), Some(KeyAction::DeleteSelection));
    }

    #[test]
    fn enter_opens_one_task() {
        let ids = ids();
        assert_eq!(
            list_key_action(&input("Enter", Some("b"), None, &ids)),
            Some(KeyAction::Open("b".into()))
        );
        let mut many = input("Enter", Some("b"), None, &ids);
        many.count = 2;
        assert_eq!(list_key_action(&many), None);
    }

    #[test]
    fn a_range_runs_from_the_anchor() {
        let ids = ids();
        assert_eq!(range(&ids, Some("a"), "c"), ["a", "b", "c"]);
        assert_eq!(range(&ids, Some("c"), "a"), ["b", "c", "a"]);
        assert_eq!(range(&ids, None, "b"), ["b"]);
    }
}
