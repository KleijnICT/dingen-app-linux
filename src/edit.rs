//! What the user changes, as operations on the replica. Free of GTK, so the
//! rules can be tested; the window builds operations, the worker turns them
//! into writes (each against the account as the operations before it left
//! it) and puts them in the replica.
//!
//! The behaviour of every write comes from the core (`actions::perform`, the
//! conformance set); what this module adds is where new things go and in
//! which order, as the web app does it.

use dingen_core::actions::{self, Action, MoveTarget, Write};
use dingen_core::model::{Account, ChecklistItem, Obj, Task, When};
use dingen_core::order::{compare, key_between, place};
use dingen_core::{dates, entities, misc, views};
use serde_json::{json, Value};

/// One thing the user does to the data.
#[derive(Debug, Clone, PartialEq)]
pub enum Op {
    /// A core action: complete, move, delete, repeat, …
    Act(Action),
    /// A new entity with these fields over Dingen's defaults.
    Create {
        entity_type: &'static str,
        id: String,
        fields: Obj,
    },
    /// A write the core worked out already.
    Write(Write),
    /// Fields of an existing entity, as they are.
    Change {
        entity_type: &'static str,
        id: String,
        fields: Obj,
    },
}

/// The changed fields among these operations, `(type, id, fields)`: what the
/// window shows at once, before the worker has written them (offline-first:
/// a title typed, a task moved, completed or deleted never waits for the
/// network or a sync in progress). Each operation is worked out by the core
/// against the account as the ones before it leave it, as the worker does;
/// what it creates (a repeat's next task) comes from the worker.
pub fn field_changes(account: &Account, today: &str, now: &str, ops: &[Op]) -> Vec<(String, String, Obj)> {
    let mut current = account.clone();
    let mut changes = vec![];
    for op in ops {
        let writes = writes(&current, today, now, op, &mut dingen_core::ids::ulid);
        for write in &writes {
            if let Write::Change {
                entity_type,
                entity_id,
                fields,
            } = write
            {
                changes.push((entity_type.clone(), entity_id.clone(), fields.clone()));
            }
        }
        actions::apply(&mut current, &writes);
    }
    changes
}

pub fn obj(value: Value) -> Obj {
    value.as_object().cloned().unwrap_or_default()
}

pub fn change(entity_type: &'static str, id: &str, fields: Value) -> Op {
    Op::Change {
        entity_type,
        id: id.to_string(),
        fields: obj(fields),
    }
}

/// A change to a task that its repeat template follows (the core's
/// `changeTask`): title, notes, when, tags and the like.
pub fn change_task(id: &str, fields: Value) -> Op {
    Op::Act(Action::ChangeTask {
        task_id: id.to_string(),
        fields: obj(fields),
    })
}

/// The writes of one operation.
/// Writes operations to the replica one after the other, each on the account
/// as the ones before it left it: deleting every open instance of a repeating
/// task in one go sees the earlier ones closed, so the last one makes the
/// next instance (spec/entities.md §9). Gives every write it made, in order.
pub fn write_all(
    replica: &mut dingen_core::replica::Replica,
    ops: &[Op],
    today: &str,
    now: &str,
    new_id: &mut dyn FnMut() -> String,
) -> Result<Vec<Write>, String> {
    let mut all = vec![];
    for op in ops {
        let account = replica.account().map_err(|e| format!("{e:?}"))?;
        let writes = writes(&account, today, now, op, new_id);
        replica.write(&writes).map_err(|e| format!("{e:?}"))?;
        all.extend(writes);
    }
    Ok(all)
}

/// Does this edit complete a task or a project (one that is open now)? Then
/// it sounds, once for the whole edit (spec/entities.md §11). Reopening,
/// canceling, deleting and checklist items do not.
pub fn completes(account: &Account, ops: &[Op]) -> bool {
    let open_task = |id: &str| account.task(id).is_some_and(|t| !t.deleted && t.is_open());
    ops.iter().any(|op| match op {
        Op::Act(Action::ToggleTask { task_id }) => open_task(task_id),
        Op::Act(Action::ToggleTasks { task_ids }) => task_ids.iter().any(|id| open_task(id)),
        Op::Act(Action::ToggleProject { project_id }) => account
            .project(project_id)
            .is_some_and(|p| !p.deleted && p.is_open()),
        _ => false,
    })
}

/// Does this edit of the user tick a checklist item, open to done
/// (spec/entities.md §11: the higher sound)? Unticking does not.
pub fn ticks_item(account: &Account, ops: &[Op]) -> bool {
    let open_item = |id: &str| {
        account
            .checklist
            .iter()
            .any(|i| i.id == id && !i.deleted && !i.done)
    };
    ops.iter().any(|op| match op {
        Op::Change {
            entity_type: "checklistItem",
            id,
            fields,
        } => fields.get("done") == Some(&Value::Bool(true)) && open_item(id),
        _ => false,
    })
}

pub fn writes(
    account: &Account,
    today: &str,
    now: &str,
    op: &Op,
    new_id: &mut dyn FnMut() -> String,
) -> Vec<Write> {
    match op {
        Op::Act(action) => actions::perform(account, today, now, action, new_id),
        Op::Write(write) => vec![write.clone()],
        Op::Create {
            entity_type,
            id,
            fields,
        } => entities::new_entity(entity_type, id, now, fields)
            .map(|entity| Write::Create {
                entity_type: entity_type.to_string(),
                entity,
            })
            .into_iter()
            .collect(),
        Op::Change {
            entity_type,
            id,
            fields,
        } => {
            if fields.is_empty() {
                return vec![];
            }
            vec![Write::Change {
                entity_type: entity_type.to_string(),
                entity_id: id.clone(),
                fields: fields.clone(),
            }]
        }
    }
}

fn by_order<T>(items: &mut [&T], key: impl Fn(&T) -> (&str, &str)) {
    items.sort_by(|a, b| compare(key(a), key(b)));
}

/// The key after the last of these orders.
fn after_last<'a>(orders: impl Iterator<Item = &'a str>) -> String {
    key_between(orders.max(), None)
}

// --- Dates ---

/// A choice of the When picker (entities.md §6.2).
#[derive(Debug, Clone, PartialEq)]
pub struct WhenChoice {
    /// Its words: "Inbox", "Today", "This Evening", "Tomorrow", …
    pub key: &'static str,
    pub when: When,
    /// The daypart it writes; `None` keeps the task's own evening (a later date).
    pub daypart: Option<Option<&'static str>>,
    pub active: bool,
    /// The picker closes after it; a later date keeps it open for Evening.
    pub close: bool,
}

/// The When choices, in order. Today and This Evening are two choices for
/// the same day; a project has no Inbox and no evening.
pub fn when_choices(when: &When, daypart: Option<&str>, today: &str, for_project: bool) -> Vec<WhenChoice> {
    let date = when.date();
    let is_today = date.is_some_and(|d| d <= today);
    let evening = !for_project && dingen_core::misc::evening_only(daypart).is_some();
    let today_when = When::Date(today.to_string());
    let plain = |key, when: When, active| WhenChoice {
        key,
        when,
        daypart: Some(None),
        active,
        close: true,
    };
    let later = |key, day: String| WhenChoice {
        key,
        active: date == Some(day.as_str()),
        when: When::Date(day),
        daypart: None,
        close: for_project,
    };
    let mut choices = vec![];
    if !for_project {
        choices.push(plain("Inbox", When::Inbox, *when == When::Inbox));
    }
    choices.push(plain("Today", today_when.clone(), is_today && !evening));
    if !for_project {
        choices.push(WhenChoice {
            key: "This Evening",
            when: today_when,
            daypart: Some(Some("evening")),
            active: is_today && evening,
            close: true,
        });
    }
    choices.push(later(
        "Tomorrow",
        dates::add_days(today, 1).unwrap_or_else(|| today.to_string()),
    ));
    choices.push(later("Next week", dingen_core::today::next_week(today)));
    choices.push(plain("Anytime", When::Anytime, *when == When::Anytime));
    choices.push(plain("Someday", When::Someday, *when == When::Someday));
    choices
}

/// The daypart one of several tasks gets from the When picker: a choice that
/// keeps the evening (a later date) keeps each task's own; a chosen one
/// (Today, This Evening, the Evening switch on or off) is for all.
pub fn daypart_for_each<'a>(kept: bool, chosen: Option<&'a str>, own: Option<&'a str>) -> Option<&'a str> {
    if kept {
        own
    } else {
        chosen
    }
}

/// The fields for a When and a daypart: without a date there is no daypart,
/// and only the evening is written (entities.md §6.1).
pub fn when_fields(when: &When, daypart: Option<&str>) -> Value {
    let daypart = when.date().and(dingen_core::misc::evening_only(daypart));
    json!({ "when": when.to_json(), "daypart": daypart })
}

// --- Durations ---

pub const DURATION_CHOICES: [i64; 5] = [5, 15, 30, 60, 120];
// --- New things ---

/// Where a new task goes.
#[derive(Debug, Clone, PartialEq)]
pub enum Place {
    /// The Inbox, after its last task (from any list).
    Inbox,
    /// A project, after its last open task without a heading; Anytime.
    Project(String),
    /// An area, after its last open task; Anytime.
    Area(String),
}

/// A new, empty task: in the Inbox from a list, in the project or area on its
/// page, with the tag of the active filter.
pub fn new_task(account: &Account, today: &str, id: &str, place: &Place, tag: Option<&str>) -> Op {
    let tag_ids: Vec<&str> = tag.into_iter().collect();
    let live = || account.tasks.iter().filter(|t| !t.deleted && !t.is_template());
    let fields = match place {
        Place::Inbox => {
            let inbox = views::task_lists(account, today).inbox;
            let last = inbox
                .last()
                .and_then(|id| account.task(id))
                .map(|t| t.order.as_str());
            json!({ "title": "", "when": { "kind": "inbox" }, "tagIds": tag_ids,
                    "order": key_between(last, None) })
        }
        Place::Project(project) => {
            let order = after_last(
                live()
                    .filter(|t| {
                        t.project_id.as_deref() == Some(project) && t.is_open() && t.heading_id.is_none()
                    })
                    .map(|t| t.order.as_str()),
            );
            json!({ "title": "", "projectId": project, "when": { "kind": "anytime" },
                    "tagIds": tag_ids, "order": order })
        }
        Place::Area(area) => {
            let order = after_last(
                live()
                    .filter(|t| t.area_id.as_deref() == Some(area) && t.project_id.is_none() && t.is_open())
                    .map(|t| t.order.as_str()),
            );
            json!({ "title": "", "areaId": area, "when": { "kind": "anytime" },
                    "tagIds": tag_ids, "order": order })
        }
    };
    Op::Create {
        entity_type: "task",
        id: id.to_string(),
        fields: obj(fields),
    }
}

/// A new project, untitled, after the last one in its area (or without one).
pub fn new_project(account: &Account, id: &str, area: Option<&str>) -> Op {
    let order = after_last(
        account
            .projects
            .iter()
            .filter(|p| !p.deleted && p.area_id.as_deref() == area)
            .map(|p| p.order.as_str()),
    );
    Op::Create {
        entity_type: "project",
        id: id.into(),
        fields: obj(json!({ "title": "", "areaId": area, "order": order })),
    }
}

/// A new area, untitled, after the last one.
pub fn new_area(account: &Account, id: &str) -> Op {
    let order = after_last(
        account
            .areas
            .iter()
            .filter(|a| !a.deleted)
            .map(|a| a.order.as_str()),
    );
    Op::Create {
        entity_type: "area",
        id: id.into(),
        fields: obj(json!({ "title": "", "order": order })),
    }
}

/// A new heading, untitled, at the end of a project.
pub fn new_heading(account: &Account, id: &str, project: &str) -> Op {
    let order = after_last(
        account
            .headings
            .iter()
            .filter(|h| !h.deleted && h.project_id == project)
            .map(|h| h.order.as_str()),
    );
    Op::Create {
        entity_type: "heading",
        id: id.into(),
        fields: obj(json!({ "title": "", "projectId": project, "order": order })),
    }
}

/// Removes a heading; its tasks stay in the project without one.
pub fn delete_heading(account: &Account, heading: &str) -> Vec<Op> {
    let mut ops: Vec<Op> = account
        .tasks
        .iter()
        .filter(|t| !t.deleted && t.heading_id.as_deref() == Some(heading))
        .map(|t| change("task", &t.id, json!({ "headingId": null })))
        .collect();
    ops.push(change("heading", heading, json!({ "deleted": true })));
    ops
}

/// Moves a project into an area (or out of every area), at its end.
pub fn move_project(account: &Account, project: &str, area: Option<&str>) -> Option<Op> {
    let current = account.project(project)?;
    if current.area_id.as_deref() == area {
        return None;
    }
    let order = after_last(
        account
            .projects
            .iter()
            .filter(|p| !p.deleted && p.id != project && p.area_id.as_deref() == area)
            .map(|p| p.order.as_str()),
    );
    Some(change(
        "project",
        project,
        json!({ "areaId": area, "order": order }),
    ))
}

/// The tag a typed name stands for: a live tag with that name, or a new one
/// at the end of the list. None for a blank name. The operation creates the
/// new tag.
pub fn tag_for_name(account: &Account, typed: &str, new_id: &str) -> Option<(String, Option<Op>)> {
    let title = misc::normalize_tag(typed);
    if title.is_empty() {
        return None;
    }
    if let Some(tag) = account
        .tags
        .iter()
        .find(|t| !t.deleted && misc::same_tag(&t.title, &title))
    {
        return Some((tag.id.clone(), None));
    }
    let order = after_last(account.tags.iter().map(|t| t.order.as_str()));
    let create = Op::Create {
        entity_type: "tag",
        id: new_id.into(),
        fields: obj(json!({ "title": title, "order": order })),
    };
    Some((new_id.to_string(), Some(create)))
}

/// A new name for a tag, or why it cannot have it (`empty`, `taken`), by
/// the core's `tag_tree::name_issue`. A tag whose space is not known counts
/// as being in every space.
pub fn rename_tag(account: &Account, tag: &str, typed: &str) -> Result<Option<Op>, &'static str> {
    let spaces = dingen_core::tag_tree::Spaces::new();
    let target = (!tag.is_empty()).then_some(tag);
    if let Some(issue) = dingen_core::tag_tree::name_issue(&account.tags, target, typed, &spaces) {
        return Err(issue);
    }
    let title = misc::normalize_tag(typed);
    let current = account.tag(tag).map(|t| t.title.as_str());
    Ok((current != Some(title.as_str())).then(|| change("tag", tag, json!({ "title": title }))))
}

/// Deleting a tag (the core's `tag_tree::delete_tag`).
pub fn delete_tag(account: &Account, tag: &str) -> Vec<Op> {
    dingen_core::tag_tree::delete_tag(&account.tasks, &account.projects, &account.tags, tag)
        .into_iter()
        .map(Op::Write)
        .collect()
}

// --- The checklist ---

fn item_of(fields: Value) -> ChecklistItem {
    ChecklistItem::read(&obj(fields))
}

/// After a change to a checklist: its template follows (`changeChecklist`).
fn mirror(task: &str, items: Vec<ChecklistItem>) -> Op {
    Op::Act(Action::ChangeChecklist {
        task_id: task.into(),
        items,
    })
}

/// A new item after `after` (or at the end), with its title.
pub fn add_item(account: &Account, task: &str, id: &str, title: &str, after: Option<&str>) -> Vec<Op> {
    let items = account.checklist_of(task);
    let at = after
        .and_then(|a| items.iter().position(|i| i.id == a))
        .map(|i| i + 1)
        .unwrap_or(items.len());
    let before = at.checked_sub(1).map(|i| items[i].order.as_str());
    let next = items.get(at).map(|i| i.order.as_str());
    let order = key_between(before, next);
    let fields = json!({ "title": title, "taskId": task, "order": order });
    let mut all: Vec<ChecklistItem> = items.into_iter().cloned().collect();
    all.push(item_of(
        json!({ "id": id, "title": title, "taskId": task, "order": order, "done": false }),
    ));
    vec![
        Op::Create {
            entity_type: "checklistItem",
            id: id.into(),
            fields: obj(fields),
        },
        mirror(task, all),
    ]
}

pub fn rename_item(account: &Account, task: &str, item: &str, title: &str) -> Vec<Op> {
    let all = account
        .checklist_of(task)
        .into_iter()
        .map(|i| {
            let mut i = i.clone();
            if i.id == item {
                i.title = title.into();
            }
            i
        })
        .collect();
    vec![
        change("checklistItem", item, json!({ "title": title })),
        mirror(task, all),
    ]
}

pub fn remove_item(account: &Account, task: &str, item: &str) -> Vec<Op> {
    let all = account
        .checklist_of(task)
        .into_iter()
        .filter(|i| i.id != item)
        .cloned()
        .collect();
    vec![
        change("checklistItem", item, json!({ "deleted": true })),
        mirror(task, all),
    ]
}

/// Puts an item at `index` among the others.
pub fn move_item(account: &Account, task: &str, item: &str, index: usize) -> Vec<Op> {
    let items = account.checklist_of(task);
    let Some(moved) = items.iter().find(|i| i.id == item).map(|i| (*i).clone()) else {
        return vec![];
    };
    let others: Vec<(String, String)> = items
        .iter()
        .filter(|i| i.id != item)
        .map(|i| (i.id.clone(), i.order.clone()))
        .collect();
    let placement = place(&others, index, 1);
    let mut ops: Vec<Op> = placement
        .renumber
        .iter()
        .map(|(id, order)| change("checklistItem", id, json!({ "order": order })))
        .collect();
    let order = placement.orders[0].clone();
    ops.push(change("checklistItem", item, json!({ "order": order })));
    let mut all: Vec<ChecklistItem> = items
        .iter()
        .filter(|i| i.id != item)
        .map(|i| {
            let mut i = (*i).clone();
            if let Some(o) = placement.renumber.get(&i.id) {
                i.order = o.clone();
            }
            i
        })
        .collect();
    all.push(ChecklistItem { order, ..moved });
    ops.push(mirror(task, all));
    ops
}

// --- Moving and ordering ---

/// Which order a group of rows is sorted by.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum OrderField {
    Order,
    /// Today has its own order.
    TodayOrder,
}

impl OrderField {
    fn name(self) -> &'static str {
        match self {
            OrderField::Order => "order",
            OrderField::TodayOrder => "todayOrder",
        }
    }

    fn of(self, task: &Task) -> &str {
        match self {
            OrderField::Order => &task.order,
            OrderField::TodayOrder => task.today_key(),
        }
    }
}

/// A group of rows tasks can be dropped into.
#[derive(Debug, Clone, PartialEq)]
pub struct Group {
    /// What landing here means for a task from elsewhere; None: only an order.
    pub target: Option<MoveTarget>,
    pub order_field: OrderField,
    /// Landing here also plans the task for today in this daypart.
    pub daypart: Option<Option<String>>,
    /// The ids of the rows of the group, top to bottom.
    pub rows: Vec<String>,
}

/// Lands `moving` (top to bottom) at `index` among the rows of `group` that
/// are not moving. Tasks from elsewhere take on what the group means; tasks
/// already in it only change their order.
pub fn drop_tasks(account: &Account, today: &str, moving: &[String], group: &Group, index: usize) -> Vec<Op> {
    let field = group.order_field;
    let staying: Vec<(String, String)> = group
        .rows
        .iter()
        .filter(|id| !moving.contains(id))
        .filter_map(|id| account.task(id))
        .map(|t| (t.id.clone(), field.of(t).to_string()))
        .collect();
    let placement = place(&staying, index, moving.len());
    let mut ops: Vec<Op> = placement
        .renumber
        .iter()
        .map(|(id, order)| change("task", id, json!({ field.name(): order })))
        .collect();
    for (task, order) in moving.iter().zip(&placement.orders) {
        if !group.rows.contains(task) {
            if let Some(target) = &group.target {
                ops.push(Op::Act(Action::MoveTask {
                    task_id: task.clone(),
                    target: target.clone(),
                }));
            }
            if let Some(daypart) = &group.daypart {
                ops.push(Op::Act(Action::MoveTask {
                    task_id: task.clone(),
                    target: MoveTarget::When {
                        when: When::Date(today.to_string()),
                        daypart: Some(daypart.clone()),
                    },
                }));
            }
        }
        ops.push(change("task", task, json!({ field.name(): order })));
    }
    ops
}

/// Moves several tasks to one place, in the order given: each lands after
/// the one before it, as the core puts every moved task at the end.
pub fn move_tasks(tasks: &[String], target: &MoveTarget) -> Vec<Op> {
    tasks
        .iter()
        .map(|id| {
            Op::Act(Action::MoveTask {
                task_id: id.clone(),
                target: target.clone(),
            })
        })
        .collect()
}

/// A list in the sidebar as a place to drop tasks on; Upcoming and the
/// Logbook take none.
pub fn list_target(list: &str, today: &str) -> Option<MoveTarget> {
    let when = match list {
        "inbox" => When::Inbox,
        "today" => When::Date(today.to_string()),
        "anytime" => When::Anytime,
        "someday" => When::Someday,
        _ => return None,
    };
    Some(MoveTarget::When { when, daypart: None })
}

/// Puts a project before or after another one, taking on its area.
pub fn drop_project(account: &Account, project: &str, over: &str, below: bool) -> Vec<Op> {
    let Some(target) = account.project(over) else {
        return vec![];
    };
    let area = target.area_id.clone();
    let mut siblings: Vec<_> = account
        .projects
        .iter()
        .filter(|p| !p.deleted && p.is_open() && p.area_id == area && p.id != project)
        .collect();
    by_order(&mut siblings, |p| (&p.order, &p.id));
    let Some(at) = siblings.iter().position(|p| p.id == over) else {
        return vec![];
    };
    let rows: Vec<(String, String)> = siblings.iter().map(|p| (p.id.clone(), p.order.clone())).collect();
    let placement = place(&rows, if below { at + 1 } else { at }, 1);
    let mut ops: Vec<Op> = placement
        .renumber
        .iter()
        .map(|(id, order)| change("project", id, json!({ "order": order })))
        .collect();
    ops.push(change(
        "project",
        project,
        json!({ "areaId": area, "order": placement.orders[0] }),
    ));
    ops
}

/// Puts an area before or after another one.
pub fn drop_area(account: &Account, area: &str, over: &str, below: bool) -> Vec<Op> {
    let mut siblings: Vec<_> = account
        .areas
        .iter()
        .filter(|a| !a.deleted && a.id != area)
        .collect();
    by_order(&mut siblings, |a| (&a.order, &a.id));
    let Some(at) = siblings.iter().position(|a| a.id == over) else {
        return vec![];
    };
    let rows: Vec<(String, String)> = siblings.iter().map(|a| (a.id.clone(), a.order.clone())).collect();
    let placement = place(&rows, if below { at + 1 } else { at }, 1);
    let mut ops: Vec<Op> = placement
        .renumber
        .iter()
        .map(|(id, order)| change("area", id, json!({ "order": order })))
        .collect();
    ops.push(change("area", area, json!({ "order": placement.orders[0] })));
    ops
}

/// A project dropped on an area: into it, at its end.
pub fn project_into_area(account: &Account, project: &str, area: &str) -> Vec<Op> {
    move_project(account, project, Some(area)).into_iter().collect()
}

/// The default rule when a repeat is added: every week, from the task's date
/// when it lies ahead, else from today.
pub fn default_rule(task: &Task, today: &str) -> Value {
    let start = task.when.date().filter(|d| *d > today).unwrap_or(today);
    json!({ "unit": "week", "every": 1, "basis": "schedule", "weekdays": [], "start": start,
            "until": null, "deadlineDays": null })
}

/// The reminder fields for a task: on (at the start of its daypart), off, or
/// another day and time. Empty when nothing changes or the task has no date.
pub fn reminder(task: &Task, reminder: Option<(i64, &str)>) -> Obj {
    let value = reminder.map(|(days, time)| json!({ "daysBefore": days, "time": time }));
    misc::reminder_fields(task, value.as_ref())
}

#[cfg(test)]
mod tests {
    use super::*;
    use dingen_core::replica::Replica;

    const TODAY: &str = "2026-11-26";
    const NOW: &str = "2026-11-26T10:00:00.000Z";

    /// Applies operations one after the other to a replica in memory, as the
    /// worker does, and returns the account after them.
    fn apply(replica: &mut Replica, ops: &[Op]) -> Account {
        write_all(replica, ops, TODAY, NOW, &mut dingen_core::ids::ulid).unwrap();
        replica.account().unwrap()
    }

    fn id(n: u32) -> String {
        format!("01M8000000000000000000{n:04}")
    }

    fn seeded() -> Replica {
        let mut replica = Replica::in_memory().unwrap();
        let empty = Account::default();
        let ops = vec![
            new_area(&empty, &id(1)),
            Op::Create {
                entity_type: "project",
                id: id(2),
                fields: obj(json!({ "title": "P", "areaId": id(1), "order": "a1" })),
            },
            Op::Create {
                entity_type: "task",
                id: id(10),
                fields: obj(
                    json!({ "title": "one", "projectId": id(2), "when": { "kind": "anytime" }, "order": "a1" }),
                ),
            },
            Op::Create {
                entity_type: "task",
                id: id(11),
                fields: obj(
                    json!({ "title": "two", "projectId": id(2), "when": { "kind": "anytime" }, "order": "a2" }),
                ),
            },
            Op::Create {
                entity_type: "task",
                id: id(12),
                fields: obj(
                    json!({ "title": "three", "projectId": id(2), "when": { "kind": "anytime" }, "order": "a3" }),
                ),
            },
            Op::Create {
                entity_type: "task",
                id: id(20),
                fields: obj(json!({ "title": "loose", "order": "a1" })),
            },
        ];
        apply(&mut replica, &ops);
        replica
    }

    fn order_in_project(account: &Account, project: &str) -> Vec<String> {
        let mut tasks: Vec<_> = account
            .tasks
            .iter()
            .filter(|t| !t.deleted && t.project_id.as_deref() == Some(project))
            .collect();
        tasks.sort_by(|a, b| compare((&a.order, &a.id), (&b.order, &b.id)));
        tasks.iter().map(|t| t.title.clone()).collect()
    }

    #[test]
    fn today_and_this_evening_are_two_choices() {
        let keys = |c: &[WhenChoice]| c.iter().map(|c| c.key).collect::<Vec<_>>();
        let task = when_choices(&When::Inbox, None, TODAY, false);
        assert_eq!(
            keys(&task),
            [
                "Inbox",
                "Today",
                "This Evening",
                "Tomorrow",
                "Next week",
                "Anytime",
                "Someday"
            ]
        );
        // A project has no Inbox and no evening.
        let project = when_choices(&When::Anytime, None, TODAY, true);
        assert_eq!(
            keys(&project),
            ["Today", "Tomorrow", "Next week", "Anytime", "Someday"]
        );
        let active = |when: When, daypart: Option<&str>| {
            when_choices(&when, daypart, TODAY, false)
                .into_iter()
                .filter(|c| c.active)
                .map(|c| c.key)
                .collect::<Vec<_>>()
        };
        // An overdue date counts as today; a stored afternoon reads as none.
        assert_eq!(active(When::Date("2026-11-20".into()), None), ["Today"]);
        assert_eq!(active(When::Date(TODAY.into()), Some("afternoon")), ["Today"]);
        assert_eq!(
            active(When::Date(TODAY.into()), Some("evening")),
            ["This Evening"]
        );
        assert_eq!(
            active(When::Date("2026-11-27".into()), Some("evening")),
            ["Tomorrow"]
        );
        assert_eq!(active(When::Someday, None), ["Someday"]);
        // Today and This Evening write their daypart; a later date keeps the
        // task's own and keeps the picker open for the Evening switch.
        let evening = task.iter().find(|c| c.key == "This Evening").unwrap();
        assert_eq!((evening.daypart, evening.close), (Some(Some("evening")), true));
        let today = task.iter().find(|c| c.key == "Today").unwrap();
        assert_eq!(today.daypart, Some(None));
        let tomorrow = task.iter().find(|c| c.key == "Tomorrow").unwrap();
        assert_eq!((tomorrow.daypart, tomorrow.close), (None, false));
    }

    #[test]
    fn a_daypart_needs_a_date_and_only_the_evening_is_written() {
        assert_eq!(
            when_fields(&When::Anytime, Some("evening")),
            json!({ "when": { "kind": "anytime" }, "daypart": null })
        );
        assert_eq!(
            when_fields(&When::Date(TODAY.into()), Some("evening"))["daypart"],
            json!("evening")
        );
        for old in ["morning", "afternoon"] {
            assert_eq!(
                when_fields(&When::Date(TODAY.into()), Some(old))["daypart"],
                json!(null)
            );
        }
    }

    #[test]
    fn field_changes_show_at_once() {
        let replica = seeded();
        let account = replica.account().unwrap();
        let open: Vec<String> = account
            .tasks
            .iter()
            .filter(|t| !t.deleted && t.is_open())
            .map(|t| t.id.clone())
            .take(3)
            .collect();
        let ops = vec![
            change_task(&open[0], json!({ "title": "Buy milk" })),
            Op::Act(Action::MoveTask {
                task_id: open[1].clone(),
                target: MoveTarget::When {
                    when: When::Date(TODAY.into()),
                    daypart: Some(Some("evening".into())),
                },
            }),
            Op::Act(Action::DeleteTask {
                task_id: open[2].clone(),
            }),
        ];
        let mut shown = account.clone();
        for (entity_type, id, fields) in field_changes(&account, TODAY, "2026-11-26T10:00:00.000Z", &ops) {
            shown.change(&entity_type, &id, &fields);
        }
        assert_eq!(shown.task(&open[0]).unwrap().title, "Buy milk");
        let moved = shown.task(&open[1]).unwrap();
        assert_eq!(moved.when, When::Date(TODAY.into()));
        assert_eq!(
            moved.daypart.as_deref(),
            Some("evening"),
            "a drop into This Evening shows at once"
        );
        assert!(shown.task(&open[2]).unwrap().deleted, "a delete shows at once");
    }

    #[test]
    fn new_tasks_go_where_you_are_at_the_end() {
        let mut replica = seeded();
        let account = replica.account().unwrap();
        let inbox = new_task(&account, TODAY, &id(30), &Place::Inbox, Some(&id(99)));
        let in_project = new_task(&account, TODAY, &id(31), &Place::Project(id(2)), None);
        let account = apply(&mut replica, &[inbox, in_project]);
        let task = account.task(&id(30)).unwrap();
        assert_eq!(task.when, When::Inbox);
        assert!(task.order.as_str() > "a1", "after the loose task");
        assert_eq!(task.tag_ids, vec![id(99)]);
        let task = account.task(&id(31)).unwrap();
        assert_eq!(task.when, When::Anytime);
        assert_eq!(order_in_project(&account, &id(2)).last().unwrap(), "");
    }

    #[test]
    fn dropping_reorders_within_a_group() {
        let mut replica = seeded();
        let account = replica.account().unwrap();
        let group = Group {
            target: Some(MoveTarget::Project {
                project_id: id(2),
                heading_id: None,
            }),
            order_field: OrderField::Order,
            daypart: None,
            rows: vec![id(10), id(11), id(12)],
        };
        // "three" to the top.
        let ops = drop_tasks(&account, TODAY, &[id(12)], &group, 0);
        let account = apply(&mut replica, &ops);
        assert_eq!(order_in_project(&account, &id(2)), ["three", "one", "two"]);
        // A task from elsewhere below "three".
        let group = Group {
            rows: vec![id(12), id(10), id(11)],
            ..group
        };
        let ops = drop_tasks(&account, TODAY, &[id(20)], &group, 1);
        let account = apply(&mut replica, &ops);
        assert_eq!(
            order_in_project(&account, &id(2)),
            ["three", "loose", "one", "two"]
        );
        let loose = account.task(&id(20)).unwrap();
        assert_eq!(loose.when, When::Anytime, "it left the Inbox");
    }

    #[test]
    fn dropping_into_a_daypart_plans_for_today() {
        let mut replica = seeded();
        let account = replica.account().unwrap();
        let group = Group {
            target: None,
            order_field: OrderField::TodayOrder,
            daypart: Some(Some("evening".into())),
            rows: vec![],
        };
        let account = apply(&mut replica, &drop_tasks(&account, TODAY, &[id(10)], &group, 0));
        let task = account.task(&id(10)).unwrap();
        assert_eq!(task.when, When::Date(TODAY.into()));
        assert_eq!(task.daypart.as_deref(), Some("evening"));
        assert!(task.today_order.is_some());
    }

    #[test]
    fn dropping_back_into_the_day_takes_the_evening_off() {
        // From This Evening into the list of the day (entities.md §6.2).
        let mut replica = seeded();
        let account = replica.account().unwrap();
        let evening = Group {
            target: None,
            order_field: OrderField::TodayOrder,
            daypart: Some(Some("evening".into())),
            rows: vec![],
        };
        let account = apply(&mut replica, &drop_tasks(&account, TODAY, &[id(10)], &evening, 0));
        let day = Group {
            target: None,
            order_field: OrderField::TodayOrder,
            daypart: Some(None),
            rows: vec![id(11)],
        };
        let account = apply(&mut replica, &drop_tasks(&account, TODAY, &[id(10)], &day, 0));
        let task = account.task(&id(10)).unwrap();
        assert_eq!(task.when, When::Date(TODAY.into()));
        assert_eq!(task.daypart, None);
        assert_eq!(task.raw["daypart"], json!(null));
    }

    #[test]
    fn moving_several_keeps_their_order() {
        let mut replica = seeded();
        let ops = move_tasks(&[id(12), id(10)], &MoveTarget::Area { area_id: id(1) });
        let account = apply(&mut replica, &ops);
        let a = account.task(&id(12)).unwrap();
        let b = account.task(&id(10)).unwrap();
        assert_eq!(a.area_id.as_deref(), Some(id(1).as_str()));
        assert!(a.order < b.order);
    }

    #[test]
    fn an_inbox_task_dropped_on_a_project_moves_into_it() {
        // The sidebar's project is a drop place for this move (Spot::Project).
        let mut replica = seeded();
        let before = replica.account().unwrap();
        assert_eq!(before.task(&id(20)).unwrap().when, When::Inbox);
        let target = MoveTarget::Project {
            project_id: id(2),
            heading_id: None,
        };
        let account = apply(&mut replica, &move_tasks(&[id(20)], &target));
        let moved = account.task(&id(20)).unwrap();
        assert_eq!(moved.project_id.as_deref(), Some(id(2).as_str()));
        assert_eq!(moved.when, When::Anytime);
        assert_eq!(
            order_in_project(&account, &id(2)),
            ["one", "two", "three", "loose"]
        );
    }

    fn toggle(task: &str) -> Vec<Op> {
        vec![Op::Act(Action::ToggleTask { task_id: task.into() })]
    }

    #[test]
    fn a_task_reopened_from_the_logbook_goes_back_in_place() {
        let mut replica = seeded();
        let account = apply(&mut replica, &toggle(&id(10)));
        assert!(views::task_lists(&account, TODAY).logbook.contains(&id(10)));
        // Its checkbox in the Logbook reopens it.
        let account = apply(&mut replica, &toggle(&id(10)));
        let task = account.task(&id(10)).unwrap();
        assert!(task.is_open());
        assert_eq!(task.project_id.as_deref(), Some(id(2).as_str()));
        assert_eq!(task.when, When::Anytime);
        assert_eq!(order_in_project(&account, &id(2)), ["one", "two", "three"]);
        assert!(!views::task_lists(&account, TODAY).logbook.contains(&id(10)));
    }

    #[test]
    fn a_repeating_instance_reopened_from_the_logbook_goes_back_in_place() {
        let mut replica = seeded();
        let rule = json!({ "unit": "week", "every": 1, "start": TODAY });
        let account = apply(
            &mut replica,
            &[Op::Act(Action::SetRepeat {
                task_id: id(11),
                rule,
            })],
        );
        let before = account.task(&id(11)).unwrap().clone();
        assert!(before.template_id.is_some());
        let account = apply(&mut replica, &toggle(&id(11)));
        assert!(views::task_lists(&account, TODAY).logbook.contains(&id(11)));
        let next: Vec<_> = account
            .tasks
            .iter()
            .filter(|t| t.template_id == before.template_id && t.id != id(11) && t.is_open())
            .map(|t| t.id.clone())
            .collect();
        assert_eq!(next.len(), 1, "the next instance");
        let account = apply(&mut replica, &toggle(&id(11)));
        let task = account.task(&id(11)).unwrap();
        assert!(task.is_open());
        assert_eq!(task.project_id, before.project_id);
        assert_eq!(task.when, before.when);
        assert_eq!(task.order, before.order);
        assert!(!views::task_lists(&account, TODAY).logbook.contains(&id(11)));
        // The next instance its completion made was untouched: it is taken
        // back (spec/entities.md §9.2).
        assert!(account.task(&next[0]).is_some_and(|t| t.deleted));
        assert_eq!(open_instances(&account, &before.template_id), [id(11)]);
    }

    #[test]
    fn a_reopened_instance_keeps_a_next_one_that_was_changed() {
        let mut replica = seeded();
        let rule = json!({ "unit": "week", "every": 1, "start": TODAY });
        let account = apply(
            &mut replica,
            &[Op::Act(Action::SetRepeat {
                task_id: id(11),
                rule,
            })],
        );
        let template = account.task(&id(11)).unwrap().template_id.clone();
        let account = apply(&mut replica, &toggle(&id(11)));
        let next = open_instances(&account, &template)[0].clone();
        apply(
            &mut replica,
            &[Op::Act(Action::ChangeTask {
                task_id: next.clone(),
                fields: obj(json!({ "title": "Water the plants, all of them" })),
            })],
        );
        let account = apply(&mut replica, &toggle(&id(11)));
        let mut open = open_instances(&account, &template);
        open.sort();
        let mut both = vec![id(11), next];
        both.sort();
        assert_eq!(open, both);
    }

    /// Two open instances of one repeating task: checked off, the next one
    /// changed (so it is no longer untouched), then reopened.
    fn two_open_instances(replica: &mut Replica) -> (Option<String>, Vec<String>) {
        let rule = json!({ "unit": "week", "every": 1, "start": TODAY });
        let account = apply(
            replica,
            &[Op::Act(Action::SetRepeat {
                task_id: id(11),
                rule,
            })],
        );
        let template = account.task(&id(11)).unwrap().template_id.clone();
        let account = apply(replica, &toggle(&id(11)));
        let next = open_instances(&account, &template)[0].clone();
        apply(
            replica,
            &[Op::Act(Action::ChangeTask {
                task_id: next,
                fields: obj(json!({ "notes": "Also the cactus" })),
            })],
        );
        let account = apply(replica, &toggle(&id(11)));
        let open = open_instances(&account, &template);
        assert_eq!(open.len(), 2);
        (template, open)
    }

    fn open_instances(account: &Account, template: &Option<String>) -> Vec<String> {
        account
            .tasks
            .iter()
            .filter(|t| !t.deleted && t.is_open() && t.template_id == *template)
            .map(|t| t.id.clone())
            .collect()
    }

    #[test]
    fn deleting_every_open_instance_at_once_makes_the_next_one() {
        // The selection's Delete: one write with an op per task, in order.
        let mut replica = seeded();
        let (template, open) = two_open_instances(&mut replica);
        let ops: Vec<Op> = open
            .iter()
            .map(|t| Op::Act(Action::DeleteTask { task_id: t.clone() }))
            .collect();
        let account = apply(&mut replica, &ops);
        let now_open = open_instances(&account, &template);
        assert_eq!(now_open.len(), 1, "one next instance");
        assert!(!open.contains(&now_open[0]));
    }

    #[test]
    fn the_selection_delete_action_makes_the_next_one() {
        // What the interface sends now: one DeleteTasks (spec/entities.md §9.3).
        let mut replica = seeded();
        let (template, open) = two_open_instances(&mut replica);
        let ops = vec![Op::Act(Action::DeleteTasks {
            task_ids: open.clone(),
        })];
        let account = apply(&mut replica, &ops);
        let now_open = open_instances(&account, &template);
        assert_eq!(now_open.len(), 1, "one next instance");
        assert!(!open.contains(&now_open[0]));
    }

    #[test]
    fn completing_every_open_instance_at_once_makes_the_next_one() {
        let mut replica = seeded();
        let (template, open) = two_open_instances(&mut replica);
        let ops: Vec<Op> = open.iter().flat_map(|t| toggle(t)).collect();
        let account = apply(&mut replica, &ops);
        let now_open = open_instances(&account, &template);
        assert_eq!(now_open.len(), 1, "one next instance");
        assert!(!open.contains(&now_open[0]));
    }

    #[test]
    fn checking_an_instance_off_again_makes_no_second_next_one() {
        let mut replica = seeded();
        let rule = json!({ "unit": "week", "every": 1, "start": TODAY });
        let account = apply(
            &mut replica,
            &[Op::Act(Action::SetRepeat {
                task_id: id(11),
                rule,
            })],
        );
        let template = account.task(&id(11)).unwrap().template_id.clone();
        // Checked off, taken back while it lingers, checked off again.
        apply(&mut replica, &toggle(&id(11)));
        apply(&mut replica, &toggle(&id(11)));
        let account = apply(&mut replica, &toggle(&id(11)));
        let open = account
            .tasks
            .iter()
            .filter(|t| !t.deleted && t.is_open() && t.template_id == template)
            .count();
        assert_eq!(open, 1, "one next instance (spec/entities.md §9)");
    }

    #[test]
    fn several_tasks_keep_their_evening_unless_it_is_chosen() {
        // A later date keeps each task's own evening.
        assert_eq!(daypart_for_each(true, None, Some("evening")), Some("evening"));
        assert_eq!(daypart_for_each(true, None, None), None);
        // The Evening switch off, or Today, takes it off all of them.
        assert_eq!(daypart_for_each(false, None, Some("evening")), None);
        // The switch on, or This Evening, gives it to all of them.
        assert_eq!(daypart_for_each(false, Some("evening"), None), Some("evening"));
    }

    #[test]
    fn only_completing_sounds_and_once_for_a_selection() {
        // spec/entities.md §11: the user's completing of a task or project.
        let mut replica = seeded();
        let account = replica.account().unwrap();
        assert!(completes(&account, &toggle(&id(10))), "completing a task");
        assert!(
            completes(&account, &[Op::Act(Action::ToggleProject { project_id: id(2) })]),
            "completing a project"
        );
        // A selection is one edit: one sound, however many tasks.
        let selection = [Op::Act(Action::ToggleTasks {
            task_ids: vec![id(10), id(11), id(12)],
        })];
        assert!(completes(&account, &selection));
        // Not: deleting, moving, a checklist item.
        assert!(!completes(
            &account,
            &[Op::Act(Action::DeleteTask { task_id: id(10) })]
        ));
        assert!(!completes(
            &account,
            &move_tasks(&[id(10)], &MoveTarget::Area { area_id: id(1) })
        ));
        assert!(!completes(
            &account,
            &[Op::Act(Action::ChangeChecklist {
                task_id: id(10),
                items: vec![],
            })]
        ));
        // Not: reopening a completed task or project.
        let account = apply(&mut replica, &toggle(&id(10)));
        assert!(!completes(&account, &toggle(&id(10))), "reopening");
        let account = apply(
            &mut replica,
            &[Op::Act(Action::ToggleProject { project_id: id(2) })],
        );
        assert!(!completes(
            &account,
            &[Op::Act(Action::ToggleProject { project_id: id(2) })]
        ));
    }

    #[test]
    fn only_ticking_an_open_item_sounds_higher() {
        // spec/entities.md §11: open to done, by the user.
        let mut replica = seeded();
        let account = replica.account().unwrap();
        let account = apply(&mut replica, &add_item(&account, &id(10), &id(50), "milk", None));
        let tick = [change("checklistItem", &id(50), json!({ "done": true }))];
        let untick = [change("checklistItem", &id(50), json!({ "done": false }))];
        assert!(ticks_item(&account, &tick));
        assert!(!ticks_item(&account, &untick), "unticking an open item");
        assert!(!completes(&account, &tick), "not the completing sound");
        let rename = [change("checklistItem", &id(50), json!({ "title": "eggs" }))];
        assert!(!ticks_item(&account, &rename));
        assert!(!ticks_item(&account, &toggle(&id(10))), "completing a task");
        // Already done: ticking again (a stale button) is no tick.
        let account = apply(&mut replica, &tick);
        assert!(!ticks_item(&account, &tick));
        assert!(!ticks_item(&account, &untick), "unticking");
        // An unknown or deleted item.
        assert!(!ticks_item(
            &account,
            &[change("checklistItem", &id(51), json!({ "done": true }))]
        ));
    }

    #[test]
    fn tags_are_found_or_made() {
        let mut replica = seeded();
        let account = replica.account().unwrap();
        let (tag, create) = tag_for_name(&account, "  Calls ", &id(40)).unwrap();
        assert_eq!(tag, id(40));
        let account = apply(&mut replica, &[create.unwrap()]);
        assert_eq!(account.tag(&id(40)).unwrap().title, "calls");
        let (again, create) = tag_for_name(&account, "CALLS", &id(41)).unwrap();
        assert_eq!((again, create), (id(40), None));
        assert!(tag_for_name(&account, "  ", &id(42)).is_none());
    }

    #[test]
    fn tags_rename_and_delete() {
        let mut replica = seeded();
        let account = replica.account().unwrap();
        let (a, make_a) = tag_for_name(&account, "home", &id(70)).unwrap();
        let account = apply(&mut replica, &[make_a.unwrap()]);
        let (b, make_b) = tag_for_name(&account, "work", &id(71)).unwrap();
        let account = apply(
            &mut replica,
            &[
                make_b.unwrap(),
                change("tag", &b, json!({ "parentId": a })),
                change("task", &id(10), json!({ "tagIds": [a, b] })),
            ],
        );
        assert_eq!(rename_tag(&account, &b, " HOME "), Err("taken"));
        assert_eq!(rename_tag(&account, &b, "  "), Err("empty"));
        assert_eq!(rename_tag(&account, &b, "work"), Ok(None));
        let account = apply(
            &mut replica,
            &[rename_tag(&account, &b, "Office").unwrap().unwrap()],
        );
        assert_eq!(account.tag(&b).unwrap().title, "office");
        let account = apply(&mut replica, &delete_tag(&account, &a));
        assert!(account.tag(&a).unwrap().deleted);
        assert_eq!(account.tag(&b).unwrap().parent_id, None);
        assert_eq!(account.task(&id(10)).unwrap().tag_ids, vec![b]);
    }

    #[test]
    fn the_checklist_adds_renames_moves_and_removes() {
        let mut replica = seeded();
        let task = id(10);
        let account = replica.account().unwrap();
        let account = apply(&mut replica, &add_item(&account, &task, &id(50), "a", None));
        let account = apply(&mut replica, &add_item(&account, &task, &id(51), "c", None));
        let account = apply(
            &mut replica,
            &add_item(&account, &task, &id(52), "b", Some(&id(50))),
        );
        let titles =
            |a: &Account| -> Vec<String> { a.checklist_of(&task).iter().map(|i| i.title.clone()).collect() };
        assert_eq!(titles(&account), ["a", "b", "c"]);
        let account = apply(&mut replica, &move_item(&account, &task, &id(51), 0));
        assert_eq!(titles(&account), ["c", "a", "b"]);
        let account = apply(&mut replica, &rename_item(&account, &task, &id(50), "A"));
        let account = apply(&mut replica, &remove_item(&account, &task, &id(52)));
        assert_eq!(titles(&account), ["c", "A"]);
    }

    #[test]
    fn projects_and_areas_reorder_and_move() {
        let mut replica = seeded();
        let account = replica.account().unwrap();
        let ops = vec![
            new_project(&account, &id(3), Some(&id(1))),
            new_area(&account, &id(4)),
        ];
        let account = apply(&mut replica, &ops);
        assert!(account.project(&id(3)).unwrap().order > account.project(&id(2)).unwrap().order);
        let account = apply(&mut replica, &drop_project(&account, &id(3), &id(2), false));
        assert!(account.project(&id(3)).unwrap().order < account.project(&id(2)).unwrap().order);
        let account = apply(&mut replica, &drop_area(&account, &id(4), &id(1), false));
        assert!(account.area(&id(4)).unwrap().order < account.area(&id(1)).unwrap().order);
        let account = apply(&mut replica, &project_into_area(&account, &id(3), &id(4)));
        assert_eq!(
            account.project(&id(3)).unwrap().area_id.as_deref(),
            Some(id(4).as_str())
        );
        assert!(move_project(&account, &id(3), Some(&id(4))).is_none());
    }

    #[test]
    fn deleting_a_heading_keeps_its_tasks() {
        let mut replica = seeded();
        let account = replica.account().unwrap();
        apply(&mut replica, &[new_heading(&account, &id(60), &id(2))]);
        let account = apply(
            &mut replica,
            &[change("task", &id(10), json!({ "headingId": id(60) }))],
        );
        let account = apply(&mut replica, &delete_heading(&account, &id(60)));
        assert!(account.task(&id(10)).unwrap().heading_id.is_none());
        assert!(account.headings.iter().find(|h| h.id == id(60)).unwrap().deleted);
    }
}
