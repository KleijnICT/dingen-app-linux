//! Undo after an action on a selection (spec/entities.md §11, "Undoing an
//! action on a selection"): what the notice says, what Undo writes, and how
//! long the notice stays. Free of GTK, so it can be tested; the window shows
//! the notice (`ui/undo.rs`), the worker works out the writes.

use dingen_core::actions::Write;
use dingen_core::model::{Account, Obj};
use serde_json::{json, Value};

/// What was done to the selection, for the notice's text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Undone {
    Completed,
    Deleted,
    Moved,
    Rescheduled,
}

impl Undone {
    /// The notice, in English; `crate::i18n::tr` gives the Dutch.
    pub fn text(self) -> &'static str {
        match self {
            Undone::Completed => "{n} tasks completed",
            Undone::Deleted => "{n} tasks deleted",
            Undone::Moved => "{n} tasks moved",
            Undone::Rescheduled => "{n} tasks rescheduled",
        }
    }
}

/// An action that shows the notice: on two or more tasks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Undoable {
    pub kind: Undone,
    /// The number of selected tasks the action changed.
    pub count: usize,
}

impl Undoable {
    /// `None` for one task (or none): that shows no notice.
    pub fn of(kind: Undone, count: usize) -> Option<Undoable> {
        (count >= 2).then_some(Undoable { kind, count })
    }
}

/// How long the notice stays, counted only while it may count.
pub const SHOWN_MS: u32 = 8000;

/// The notice's time: it runs down only while the window is in the
/// foreground and neither the pointer nor the focus is on the notice.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Clock {
    left_ms: u32,
}

impl Default for Clock {
    fn default() -> Clock {
        Clock { left_ms: SHOWN_MS }
    }
}

impl Clock {
    /// `ms` passed; `counts` when the window is active and the notice is
    /// neither hovered nor focused. True once the time is up.
    pub fn pass(&mut self, ms: u32, counts: bool) -> bool {
        if counts {
            self.left_ms = self.left_ms.saturating_sub(ms);
        }
        self.left_ms == 0
    }
}

/// The stored entity of a type, as it was.
fn raw_of<'a>(account: &'a Account, entity_type: &str, id: &str) -> Option<&'a Obj> {
    match entity_type {
        "task" => account.tasks.iter().find(|e| e.id == id).map(|e| &e.raw),
        "project" => account.projects.iter().find(|e| e.id == id).map(|e| &e.raw),
        "area" => account.areas.iter().find(|e| e.id == id).map(|e| &e.raw),
        "heading" => account.headings.iter().find(|e| e.id == id).map(|e| &e.raw),
        "checklistItem" => account.checklist.iter().find(|e| e.id == id).map(|e| &e.raw),
        "tag" => account.tags.iter().find(|e| e.id == id).map(|e| &e.raw),
        _ => None,
    }
}

/// What Undo writes, for the `writes` an action made on the account as it
/// was `before`: every field it wrote gets back its value from before (a
/// field that was not there, `null`), on every entity it changed, the
/// template and renumbered neighbours too; a deleted task gets back
/// `deleted: false` that way. Every entity it made is deleted. Nothing else.
pub fn undo_writes(before: &Account, writes: &[Write]) -> Vec<Write> {
    let mut made: Vec<(String, String)> = vec![];
    let mut restore: Vec<(String, String, Obj)> = vec![];
    for write in writes {
        match write {
            Write::Create { entity_type, entity } => {
                if let Some(id) = entity.get("id").and_then(Value::as_str) {
                    made.push((entity_type.clone(), id.to_string()));
                }
            }
            Write::Change {
                entity_type,
                entity_id,
                fields,
            } => {
                if made.iter().any(|(t, i)| t == entity_type && i == entity_id) {
                    continue;
                }
                let Some(raw) = raw_of(before, entity_type, entity_id) else {
                    continue;
                };
                let at = match restore
                    .iter()
                    .position(|(t, i, _)| t == entity_type && i == entity_id)
                {
                    Some(at) => at,
                    None => {
                        restore.push((entity_type.clone(), entity_id.clone(), Obj::new()));
                        restore.len() - 1
                    }
                };
                let old = &mut restore[at].2;
                for key in fields.keys().filter(|k| k.as_str() != "id") {
                    // The first write of a field is the one that saw its old value.
                    old.entry(key.clone())
                        .or_insert_with(|| raw.get(key).cloned().unwrap_or(Value::Null));
                }
            }
        }
    }
    let deleted = json!({ "deleted": true });
    restore
        .into_iter()
        .filter(|(_, _, fields)| !fields.is_empty())
        .map(|(entity_type, entity_id, fields)| Write::Change {
            entity_type,
            entity_id,
            fields,
        })
        .chain(made.into_iter().map(|(entity_type, entity_id)| Write::Change {
            entity_type,
            entity_id,
            fields: deleted.as_object().cloned().unwrap_or_default(),
        }))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::edit::{self, Op};
    use dingen_core::actions::{Action, MoveTarget};
    use dingen_core::replica::Replica;

    const TODAY: &str = "2026-12-13";
    const NOW: &str = "2026-12-13T10:00:00.000Z";

    fn id(n: u32) -> String {
        format!("01M9000000000000000000{n:04}")
    }

    /// An area with a project, three open tasks in it and one repeating task.
    fn seeded() -> Replica {
        let mut replica = Replica::in_memory().unwrap();
        let mut ops = vec![
            Op::Create {
                entity_type: "area",
                id: id(1),
                fields: edit::obj(json!({ "title": "A", "order": "a1" })),
            },
            Op::Create {
                entity_type: "project",
                id: id(2),
                fields: edit::obj(json!({ "title": "P", "areaId": id(1), "order": "a1" })),
            },
        ];
        for (n, order) in [(10, "a1"), (11, "a2"), (12, "a3")] {
            ops.push(Op::Create {
                entity_type: "task",
                id: id(n),
                fields: edit::obj(json!({
                    "title": format!("t{n}"),
                    "projectId": id(2),
                    "when": { "kind": "anytime" },
                    "order": order,
                })),
            });
        }
        edit::write_all(&mut replica, &ops, TODAY, NOW, &mut dingen_core::ids::ulid).unwrap();
        replica
    }

    /// Does the action, then Undo; the tasks, projects and areas must be as
    /// before, but for what only syncing changes.
    fn round_trip(replica: &mut Replica, ops: &[Op]) -> (Account, Account, Account) {
        let before = replica.account().unwrap();
        let writes = edit::write_all(replica, ops, TODAY, NOW, &mut dingen_core::ids::ulid).unwrap();
        let after = replica.account().unwrap();
        let undo = undo_writes(&before, &writes);
        replica.write(&undo).unwrap();
        (before, after, replica.account().unwrap())
    }

    /// The live tasks with the fields Undo must put back.
    /// Id, status, project, order and completion of a task.
    type Row = (String, String, Option<String>, String, Option<String>);

    fn tasks(account: &Account) -> Vec<Row> {
        let mut all: Vec<_> = account
            .tasks
            .iter()
            .filter(|t| !t.deleted)
            .map(|t| {
                (
                    t.id.clone(),
                    t.status.clone(),
                    t.project_id.clone(),
                    t.order.clone(),
                    t.completed_at.clone(),
                )
            })
            .collect();
        all.sort();
        all
    }

    #[test]
    fn undo_puts_completed_tasks_back() {
        let mut replica = seeded();
        let ops = [Op::Act(Action::ToggleTasks {
            task_ids: vec![id(10), id(11)],
        })];
        let (before, after, undone) = round_trip(&mut replica, &ops);
        assert_ne!(tasks(&before), tasks(&after));
        assert_eq!(tasks(&before), tasks(&undone));
    }

    #[test]
    fn undo_brings_deleted_tasks_back() {
        let mut replica = seeded();
        let ops = [Op::Act(Action::DeleteTasks {
            task_ids: vec![id(10), id(12)],
        })];
        let (before, after, undone) = round_trip(&mut replica, &ops);
        assert_eq!(tasks(&after).len(), 1);
        assert_eq!(tasks(&before), tasks(&undone));
    }

    #[test]
    fn undo_moves_tasks_back_with_their_orders() {
        let mut replica = seeded();
        let ops = edit::move_tasks(&[id(10), id(11)], &MoveTarget::Area { area_id: id(1) });
        let (before, after, undone) = round_trip(&mut replica, &ops);
        assert_ne!(tasks(&before), tasks(&after));
        assert_eq!(tasks(&before), tasks(&undone));
        let when = |a: &Account| a.task(&id(10)).map(|t| (t.area_id.clone(), t.when.clone()));
        assert_eq!(when(&before), when(&undone));
    }

    #[test]
    fn undo_deletes_the_next_instance_a_completion_made() {
        let mut replica = seeded();
        let rule = json!({ "unit": "week", "every": 1, "start": TODAY });
        let set = [Op::Act(Action::SetRepeat {
            task_id: id(10),
            rule,
        })];
        edit::write_all(&mut replica, &set, TODAY, NOW, &mut dingen_core::ids::ulid).unwrap();
        let instance = |a: &Account| {
            a.tasks
                .iter()
                .filter(|t| !t.deleted && t.template_id.is_some() && t.is_open())
                .map(|t| t.id.clone())
                .collect::<Vec<_>>()
        };
        let before = replica.account().unwrap();
        let open = instance(&before);
        assert_eq!(open.len(), 1, "one open instance");
        let ops = [Op::Act(Action::ToggleTasks {
            task_ids: vec![open[0].clone(), id(11)],
        })];
        let (before, after, undone) = round_trip(&mut replica, &ops);
        assert_ne!(
            instance(&after),
            instance(&before),
            "the completion made the next one"
        );
        assert_eq!(instance(&undone), instance(&before), "and Undo took it away");
        assert_eq!(tasks(&before), tasks(&undone));
        // The template is as it was too.
        let template = |a: &Account| {
            a.tasks
                .iter()
                .find(|t| t.repeat.is_some() && t.template_id.is_none())
                .map(|t| t.raw.clone())
        };
        let strip = |raw: Option<Obj>| {
            raw.map(|mut r| {
                r.remove("updatedAt");
                r.retain(|_, v| !v.is_null());
                r
            })
        };
        assert_eq!(strip(template(&before)), strip(template(&undone)));
    }

    #[test]
    fn undo_writes_only_what_the_action_wrote() {
        let before = seeded().account().unwrap();
        let writes = vec![
            Write::Change {
                entity_type: "task".into(),
                entity_id: id(10),
                fields: edit::obj(json!({ "status": "completed", "completedAt": NOW })),
            },
            Write::Change {
                entity_type: "task".into(),
                entity_id: id(10),
                fields: edit::obj(json!({ "status": "canceled" })),
            },
            Write::Create {
                entity_type: "task".into(),
                entity: edit::obj(json!({ "id": id(20), "title": "next" })),
            },
            Write::Change {
                entity_type: "task".into(),
                entity_id: id(20),
                fields: edit::obj(json!({ "order": "a9" })),
            },
        ];
        let undo = undo_writes(&before, &writes);
        assert_eq!(
            undo,
            vec![
                Write::Change {
                    entity_type: "task".into(),
                    entity_id: id(10),
                    // The value from before the first write; a field that was
                    // not there goes back to null.
                    fields: edit::obj(json!({ "status": "open", "completedAt": null })),
                },
                Write::Change {
                    entity_type: "task".into(),
                    entity_id: id(20),
                    fields: edit::obj(json!({ "deleted": true })),
                },
            ]
        );
    }

    #[test]
    fn only_two_or_more_tasks_show_the_notice() {
        assert_eq!(Undoable::of(Undone::Completed, 1), None);
        assert_eq!(Undoable::of(Undone::Moved, 0), None);
        assert_eq!(
            Undoable::of(Undone::Deleted, 9),
            Some(Undoable {
                kind: Undone::Deleted,
                count: 9
            })
        );
    }

    #[test]
    fn the_notice_counts_eight_seconds_only_while_it_may() {
        let mut clock = Clock::default();
        assert!(!clock.pass(7000, true));
        // Hovered, focused or in the background: the time stands still.
        assert!(!clock.pass(60_000, false));
        assert!(!clock.pass(999, true));
        assert!(clock.pass(1, true), "8000 ms counted");
    }

    #[test]
    fn the_texts_are_the_spec_s() {
        // spec/entities.md §11, the table of "Undoing an action on a selection".
        let nl = |en| crate::i18n::dutch_of(en);
        let cases = [
            (Undone::Completed, "{n} tasks completed", "{n} taken afgevinkt"),
            (Undone::Deleted, "{n} tasks deleted", "{n} taken verwijderd"),
            (Undone::Moved, "{n} tasks moved", "{n} taken verplaatst"),
            (Undone::Rescheduled, "{n} tasks rescheduled", "{n} taken verzet"),
        ];
        for (kind, en, dutch) in cases {
            assert_eq!(kind.text(), en);
            assert_eq!(nl(en), Some(dutch));
        }
        assert_eq!(nl("Undo"), Some("Ongedaan maken"));
        // The selection bar's buttons.
        for (en, dutch) in [
            ("When", "Wanneer"),
            ("Move", "Verplaatsen"),
            ("Tags", "Tags"),
            ("Assign", "Toewijzen"),
            ("Delete", "Verwijderen"),
            ("More", "Meer"),
            ("Complete", "Afvinken"),
        ] {
            assert_eq!(nl(en), Some(dutch), "{en}");
        }
    }
}
