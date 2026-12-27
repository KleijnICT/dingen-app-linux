//! The task panel on the right: every field of the open task, saved as it
//! changes. Only the title and OK always show; every other field shows with
//! a value, or once it is added from the Add row (the web app's
//! `fieldLayout`).

use super::pages::notes_view;
use super::rows::Spot;
use super::sheets::{chip, chip_row, date_button, title_or, MenuItem};
use super::*;
use crate::edit::{self, Op};
use dingen_core::actions::Action;
use serde_json::{json, Value};

/// The optional fields, in the order of the Add row.
const FIELDS: [(&str, &str, &str); 10] = [
    // (field, label in the Add row, its tooltip)
    ("notes", "Notes", "Add notes"),
    ("checklist", "Checklist", "Add checklist"),
    ("when", "When", "Plan when"),
    ("time", "Reminder", "Add reminder"),
    ("deadline", "Deadline", "Add deadline"),
    ("repeat", "Repeat", "Add repeat"),
    ("duration", "Duration", "Add duration"),
    ("list", "List", "Move to a list"),
    ("tags", "Tags", "Add tags"),
    ("assignee", "Assign", "Assign to someone"),
];

/// The fields a task just made in the panel shows open, to fill in at once
/// (as on the web): the rest stay in the Add row.
const NEW_TASK_FIELDS: [&str; 3] = ["notes", "when", "list"];

/// Which fields have a value.
pub(super) fn has_value(field: &str, task: &Task, checklist: usize) -> bool {
    match field {
        "notes" => !task.notes.trim().is_empty(),
        "checklist" => checklist > 0,
        "when" => task.when != When::Inbox,
        "time" => task.reminder.is_some(),
        "deadline" => task.deadline.is_some(),
        "repeat" => task.template_id.is_some(),
        "duration" => task.duration.is_some(),
        "list" => task.project_id.is_some() || task.area_id.is_some(),
        "tags" => !task.tag_ids.is_empty(),
        "assignee" => task.assignee_id.is_some(),
        _ => false,
    }
}

/// Whether a field can apply: a reminder needs a date, and only an open task
/// can start repeating.
fn applies(field: &str, task: &Task, checklist: usize, can_assign: bool) -> bool {
    match field {
        // Assigning needs someone to assign to.
        "assignee" => can_assign || task.assignee_id.is_some(),
        "time" => task.when.date().is_some(),
        "repeat" => task.is_open() || has_value("repeat", task, checklist),
        _ => true,
    }
}

/// The fields shown and the ones offered in the Add row.
pub(super) fn field_layout(
    task: &Task,
    added: &[&str],
    checklist: usize,
    can_assign: bool,
) -> (Vec<&'static str>, Vec<&'static str>) {
    let mut shown = vec![];
    let mut addable = vec![];
    for (field, _, _) in FIELDS {
        if !applies(field, task, checklist, can_assign) {
            continue;
        }
        if has_value(field, task, checklist) || added.contains(&field) {
            shown.push(field);
        } else {
            addable.push(field);
        }
    }
    (shown, addable)
}

/// "Today", "This Evening", "Friday 27 November · evening", "Someday".
fn when_text(task: &Task, today: &str) -> String {
    let evening = task.when.date().is_some() && task.daypart.as_deref() == Some("evening");
    match &task.when {
        When::Date(date) if date.as_str() <= today && evening => tr("This Evening").to_string(),
        When::Date(date) if date.as_str() <= today => tr("Today").to_string(),
        When::Date(date) if evening => {
            format!("{} · {}", date_words(date, today), tr("Evening").to_lowercase())
        }
        When::Date(date) => date_words(date, today),
        When::Inbox => tr("Inbox").to_string(),
        When::Anytime => tr("Anytime").to_string(),
        When::Someday => tr("Someday").to_string(),
    }
}

/// A row of the panel: a muted word, and the value next to it.
fn field_row(name: &str, value: &impl IsA<gtk::Widget>) -> gtk::Box {
    let row = row_box(0);
    row.add_css_class("panel-field");
    let label = label(name, &["panel-field-label"]);
    label.set_valign(gtk::Align::Start);
    label.set_width_request(88);
    // A field the value is typed or picked in is named after the word; a
    // button keeps the words it shows (its value) as its name.
    let control = value.as_ref();
    if control.is::<gtk::Entry>() || control.is::<gtk::DropDown>() || control.is::<gtk::SpinButton>() {
        a11y::labelled_by(control, &label);
    }
    row.append(&label);
    value.as_ref().set_hexpand(true);
    row.append(value);
    row
}

fn section(title: &str, count: Option<String>) -> gtk::Box {
    let section = column(2);
    section.add_css_class("panel-section");
    let head = row_box(8);
    head.add_css_class("panel-section-label");
    let name = label(title, &[]);
    name.set_hexpand(true);
    head.append(&name);
    if let Some(count) = count {
        head.append(&label(&count, &["panel-section-count"]));
    }
    section.append(&head);
    section
}

fn small_x(palette: &Palette, tooltip: &str, name: &str) -> gtk::Button {
    let button = gtk::Button::new();
    button.set_child(Some(&icon("x", palette.get("muted"), 14)));
    button.add_css_class("icon-button");
    button.add_css_class("small");
    a11y::tip(&button, Some(tooltip));
    button.set_widget_name(name);
    button.set_valign(gtk::Align::Center);
    button
}

impl Ui {
    pub(super) fn render_panel(self: &Rc<Self>, account: &Account, today: &str) {
        let open = self.open_task.borrow().clone();
        let task = open
            .as_deref()
            .and_then(|id| account.task(id))
            .filter(|t| !t.deleted);
        let Some(task) = task else {
            // A task just made is on its way from the worker.
            if open.is_some() && *self.pending.borrow() == open {
                return;
            }
            if open.is_some() {
                *self.open_task.borrow_mut() = None;
                *self.capture.borrow_mut() = None;
                self.added.borrow_mut().clear();
            }
            self.panel.set_reveal_child(false);
            return;
        };
        let task = task.clone();
        let palette = self.palette();
        clear(&self.panel_body);
        clear(&self.panel_crumb);
        clear(&self.panel_actions);
        let id = task.id.clone();
        let done = !task.is_open();

        // The head: where the task lives, the menu and Close.
        self.panel_crumb_for(account, &task);
        self.panel_actions.append(&self.task_menu(&task));
        let close = icon_button("x", tr("Close"), &palette);
        close.set_widget_name("panel:close");
        close.set_action_name(Some("win.close-panel"));
        // Pressing it must not take the focus from the title: leaving the
        // title saves it, the panel is drawn again with the saved task, and
        // the button pressed is gone before it is released, so the click
        // was lost and the panel stayed open (Close saves the title itself).
        close.set_focus_on_click(false);
        self.panel_actions.append(&close);

        let editor = column(0);
        editor.add_css_class("task-editor");
        if done {
            editor.add_css_class("done");
        }
        let head = row_box(10);
        head.add_css_class("editor-head");
        let check = gtk::Button::new();
        check.add_css_class("check");
        check.set_widget_name("panel:check");
        check.set_valign(gtk::Align::Start);
        check.set_margin_top(4);
        a11y::tip(
            &check,
            Some(if done {
                tr("Mark as open")
            } else {
                tr("Mark as done")
            }),
        );
        if done {
            check.add_css_class("done");
            check.set_child(Some(&icon("check", palette.get("on_accent"), 12)));
        } else if task.when == When::Someday {
            check.add_css_class("someday");
        }
        let (ui, tid) = (self.clone(), id.clone());
        check.connect_clicked(move |_| ui.toggle(&tid));
        head.append(&check);
        head.append(&self.title_view(&task));
        editor.append(&head);

        let checklist = account.checklist_of(&id).len();
        let mut added = self.added.borrow().clone();
        if self.capture.borrow().is_some() {
            added.extend(NEW_TASK_FIELDS);
        }
        let can_assign = !self.agents.borrow().is_empty();
        let (shown, addable) = field_layout(&task, &added, checklist, can_assign);
        let has = |f: &str| shown.contains(&f);

        if has("notes") {
            let (ui, tid) = (self.clone(), id.clone());
            let notes = notes_view("edit:notes", &task.notes, tr("Notes"), move |notes| {
                ui.write(vec![edit::change_task(&tid, json!({ "notes": notes }))])
            });
            notes.add_css_class("editor-notes");
            editor.append(&notes);
        }
        if has("checklist") {
            editor.append(&self.checklist(account, &task));
        }
        let planning: Vec<&str> = ["when", "time", "deadline", "repeat", "duration"]
            .into_iter()
            .filter(|f| has(f))
            .collect();
        if !planning.is_empty() {
            let part = section(tr("Planning"), None);
            for field in planning {
                let row = match field {
                    "when" => field_row(tr("When"), &self.when_field(&task, today)),
                    "time" => field_row(tr("Time"), &self.reminder_field(&task, today)),
                    "deadline" => field_row(tr("Deadline"), &self.deadline_field(&task)),
                    "repeat" => field_row(tr("Repeat"), &self.repeat_field(account, &task, today)),
                    _ => field_row(tr("Duration"), &self.duration_field(&task)),
                };
                part.append(&row);
            }
            editor.append(&part);
        }
        if has("list") || has("tags") || has("assignee") {
            let part = section(tr("Organisation"), None);
            if has("list") {
                part.append(&field_row(tr("List"), &self.list_field(account, &task)));
            }
            if has("tags") {
                let (ui, tid) = (self.clone(), id.clone());
                let editor = self.tag_editor("task", task.tag_ids.clone(), move |mut ops, tag_ids| {
                    ops.push(edit::change_task(&tid, json!({ "tagIds": tag_ids })));
                    ui.write(ops);
                });
                part.append(&field_row(tr("Tags"), &editor));
            }
            if has("assignee") {
                part.append(&field_row(tr("Assigned"), &self.assignee_field(&task)));
            }
            editor.append(&part);
        }

        if !addable.is_empty() {
            let row = chip_row();
            row.add_css_class("panel-add");
            for field in addable {
                let (_, text, tooltip) = FIELDS
                    .iter()
                    .find(|(f, _, _)| *f == field)
                    .copied()
                    .unwrap_or_default();
                let content = row_box(4);
                content.append(&icon("plus", palette.get("muted"), 14));
                content.append(&label(tr(text), &[]));
                let button = gtk::Button::new();
                button.set_child(Some(&content));
                button.add_css_class("panel-add-button");
                // As Close: a press must not save the title and redraw the
                // panel before the click lands.
                button.set_focus_on_click(false);
                a11y::tip(&button, Some(tr(tooltip)));
                button.set_widget_name(&format!("add:{field}"));
                let ui = self.clone();
                button.connect_clicked(move |_| ui.add_field(field));
                row.append(&button);
            }
            editor.append(&row);
        }

        let footer = row_box(0);
        footer.add_css_class("panel-footer");
        footer.set_halign(gtk::Align::End);
        let ok = gtk::Button::with_label(tr("OK"));
        ok.add_css_class("button-primary");
        ok.add_css_class("panel-ok");
        ok.set_widget_name("panel:ok");
        ok.set_action_name(Some("win.close-panel"));
        // As Close: OK keeps the focus where it is (see there).
        ok.set_focus_on_click(false);
        footer.append(&ok);
        editor.append(&footer);
        self.panel_body.append(&editor);
        self.panel.set_reveal_child(true);
    }

    /// Adds a field from the Add row and gives it the focus; When and List
    /// open their sheet.
    fn add_field(self: &Rc<Self>, field: &'static str) {
        self.added.borrow_mut().push(field);
        let task = self.open_task.borrow().clone();
        if field == "repeat" {
            if let Some(task) = task
                .as_deref()
                .and_then(|id| self.account.borrow().task(id).cloned())
            {
                *self.repeat_draft.borrow_mut() =
                    Some((task.id.clone(), edit::default_rule(&task, &today())));
            }
        }
        if field == "time" {
            // A new reminder is suggested at 19:00 for the evening, else 09:00.
            if let Some(task) = task
                .as_deref()
                .and_then(|id| self.account.borrow().task(id).cloned())
            {
                let fields = edit::reminder(&task, Some((0, misc::daypart_start(task.daypart.as_deref()))));
                self.write(vec![edit::change_task(&task.id, Value::Object(fields))]);
            }
        }
        *self.focus_next.borrow_mut() = Some(
            match field {
                "notes" => "edit:notes",
                "checklist" => "edit:check-new",
                "tags" => "edit:tags:task",
                "duration" => "edit:duration",
                "deadline" => "field:deadline",
                _ => "",
            }
            .to_string(),
        );
        self.render();
        let popup = match field {
            "when" => Some("field:when"),
            "list" => Some("field:list"),
            "deadline" => Some("field:deadline"),
            _ => None,
        };
        if let Some(name) = popup {
            if let Some(button) = find_named(self.panel.upcast_ref(), name).and_downcast::<gtk::MenuButton>()
            {
                button.popup();
            }
        }
    }

    /// The title: Enter saves it; on a task just made with a title it makes
    /// the next one (quick capture), else it closes the panel.
    fn title_view(self: &Rc<Self>, task: &Task) -> gtk::TextView {
        let view = gtk::TextView::new();
        view.set_widget_name("edit:title");
        a11y::name(&view, tr("Title"));
        view.add_css_class("editor-title");
        view.set_wrap_mode(gtk::WrapMode::WordChar);
        view.set_hexpand(true);
        settle_height(&view);
        view.set_accepts_tab(false);
        view.buffer().set_text(&task.title);
        let keys = gtk::EventControllerKey::new();
        let ui = self.clone();
        keys.connect_key_pressed(move |_, key, _, _| {
            if key != gtk::gdk::Key::Return && key != gtk::gdk::Key::KP_Enter {
                return glib::Propagation::Proceed;
            }
            let title = ui.commit_panel().unwrap_or_default();
            let place = ui.capture.borrow().clone();
            match place.filter(|_| !title.trim().is_empty()) {
                Some(place) => ui.new_task_in(place),
                None => {
                    ui.close_panel();
                    ui.render();
                }
            }
            glib::Propagation::Stop
        });
        view.add_controller(keys);
        let focus = gtk::EventControllerFocus::new();
        let ui = self.clone();
        focus.connect_leave(move |_| {
            ui.commit_panel();
        });
        view.add_controller(focus);
        view
    }

    /// The open task, its title and its notes as typed in the panel.
    fn panel_typed(&self) -> Option<(String, String, Option<String>)> {
        let id = self.open_task.borrow().clone()?;
        let view = find_named(self.panel_body.upcast_ref(), "edit:title").and_downcast::<gtk::TextView>()?;
        let buffer = view.buffer();
        let (start, end) = buffer.bounds();
        // A title is one line.
        let typed = buffer.text(&start, &end, false).replace('\n', " ");
        let notes = find_named(self.panel_body.upcast_ref(), "edit:notes")
            .and_downcast::<gtk::TextView>()
            .map(|notes| {
                let buffer = notes.buffer();
                let (start, end) = buffer.bounds();
                buffer.text(&start, &end, false).to_string()
            });
        Some((id, typed, notes))
    }

    /// The edits that saving the panel would write.
    fn panel_edits(&self) -> (Option<String>, Vec<Op>) {
        let Some((id, typed, notes)) = self.panel_typed() else {
            return (None, Vec::new());
        };
        let account = self.account.borrow();
        let task = account.task(&id);
        let mut ops = Vec::new();
        if task.is_some_and(|t| t.title != typed) {
            ops.push(edit::change_task(&id, json!({ "title": typed })));
        }
        // The notes as typed, too.
        if let Some(text) = notes {
            if task.is_some_and(|t| t.notes != text) {
                ops.push(edit::change_task(&id, json!({ "notes": text })));
            }
        }
        (Some(typed), ops)
    }

    /// Something typed in the panel that is not saved yet.
    pub(super) fn panel_unsaved(&self) -> bool {
        !self.panel_edits().1.is_empty()
    }

    /// Saves the title as typed; returns it.
    pub(super) fn commit_panel(&self) -> Option<String> {
        let (typed, ops) = self.panel_edits();
        for op in ops {
            self.write(vec![op]);
        }
        typed
    }

    fn panel_crumb_for(self: &Rc<Self>, account: &Account, task: &Task) {
        let palette = self.palette();
        let containers = views::containers(account);
        let step = |image: gtk::Widget, text: String, page: Page| {
            let content = row_box(6);
            content.append(&image);
            let name = label(&text, &[]);
            name.set_ellipsize(pango::EllipsizeMode::End);
            content.append(&name);
            let button = gtk::Button::new();
            button.set_child(Some(&content));
            button.add_css_class("button-quiet");
            button.add_css_class("crumb");
            let ui = self.clone();
            button.connect_clicked(move |_| ui.go(page.clone()));
            self.panel_crumb.append(&button);
        };
        if let Some(project) = task
            .project_id
            .as_deref()
            .and_then(|id| account.project(id))
            .filter(|p| !p.deleted)
        {
            let progress = containers
                .progress_by_project
                .get(&project.id)
                .copied()
                .unwrap_or(0.0);
            let pie = progress_pie(progress, palette.get("accent"), project.when == When::Someday);
            pie.set_content_width(14);
            pie.set_content_height(14);
            step(
                pie.upcast(),
                title_or(&project.title, "New project"),
                Page::Project(project.id.clone()),
            );
            if let Some(heading) = task
                .heading_id
                .as_deref()
                .and_then(|h| account.headings.iter().find(|x| x.id == h))
                .filter(|h| !h.deleted && !h.title.is_empty())
            {
                self.panel_crumb
                    .append(&label(&format!("› {}", heading.title), &["crumb"]));
            }
        } else if let Some(area) = task
            .area_id
            .as_deref()
            .and_then(|id| account.area(id))
            .filter(|a| !a.deleted)
        {
            let color = palette.area(area.color.as_deref()).to_string();
            step(
                area_icon(area.icon.as_deref(), &color, 14).upcast(),
                title_or(&area.title, "New area"),
                Page::Area(area.id.clone()),
            );
        }
    }

    /// Duplicate, convert to project, delete.
    fn task_menu(self: &Rc<Self>, task: &Task) -> gtk::MenuButton {
        let id = task.id.clone();
        let mut items = vec![];
        let (ui, tid) = (self.clone(), id.clone());
        items.push(MenuItem::action("Duplicate", "copy", move || {
            ui.commit_panel();
            let before: HashSet<String> = ui.account.borrow().tasks.iter().map(|t| t.id.clone()).collect();
            *ui.duplicate_from.borrow_mut() = Some(before);
            ui.write(vec![Op::Act(Action::DuplicateTask { task_id: tid.clone() })]);
        }));
        // Not for a finished task or one occurrence of a repeating task.
        if task.is_open() && task.template_id.is_none() {
            let (ui, tid) = (self.clone(), id.clone());
            items.push(MenuItem::action("Convert to project", "folder-plus", move || {
                ui.commit_panel();
                let before: HashSet<String> = ui
                    .account
                    .borrow()
                    .projects
                    .iter()
                    .map(|p| p.id.clone())
                    .collect();
                ui.write(vec![Op::Act(Action::ConvertTaskToProject {
                    task_id: tid.clone(),
                })]);
                ui.close_panel();
                *ui.convert_from.borrow_mut() = Some(before);
            }));
        }
        let (ui, tid) = (self.clone(), id.clone());
        items.push(MenuItem::action("Copy link", "link", move || {
            ui.window.clipboard().set_text(&super::task_link(&tid));
        }));
        let (ui, tid) = (self.clone(), id.clone());
        items.push(MenuItem::danger(
            "Delete",
            "Delete this task?",
            Some("⌫"),
            move || {
                ui.close_panel();
                ui.write(vec![Op::Act(Action::DeleteTask { task_id: tid.clone() })]);
            },
        ));
        self.more_menu("Task actions", "panel:menu", items)
    }

    fn when_field(self: &Rc<Self>, task: &Task, today: &str) -> gtk::Widget {
        let palette = self.palette();
        let content = row_box(8);
        if task.when.date().is_some_and(|d| d <= today) {
            let evening = task.daypart.as_deref() == Some("evening");
            content.append(&icon(
                if evening { "moon" } else { "today" },
                palette.get(if evening { "evening" } else { "today" }),
                16,
            ));
        }
        content.append(&label(&when_text(task, today), &["field-button-text"]));
        let (ui, id) = (self.clone(), task.id.clone());
        self.sheet_button(&content, None, &["field-button"], "field:when", move |popover| {
            let Some(task) = ui.account.borrow().task(&id).cloned() else {
                return column(0).upcast();
            };
            let (ui2, id2) = (ui.clone(), id.clone());
            ui.when_picker(
                popover,
                task.when.clone(),
                task.daypart.clone(),
                false,
                move |when, daypart, _| {
                    ui2.write(vec![edit::change_task(&id2, edit::when_fields(when, daypart))])
                },
            )
        })
        .upcast()
    }

    fn reminder_field(self: &Rc<Self>, task: &Task, today: &str) -> gtk::Widget {
        let palette = self.palette();
        let row = row_box(8);
        let Some(date) = task.when.date().map(str::to_string) else {
            return row.upcast();
        };
        let toggle = gtk::Button::new();
        let content = row_box(4);
        let on = task.reminder.is_some();
        content.append(&icon(
            "bell",
            palette.get(if on { "on_accent" } else { "fg" }),
            14,
        ));
        content.append(&label(tr("Reminder"), &[]));
        toggle.set_child(Some(&content));
        toggle.add_css_class("chip");
        toggle.add_css_class("small");
        toggle.set_widget_name("reminder:toggle");
        if on {
            toggle.add_css_class("active");
        }
        let (ui, id) = (self.clone(), task.id.clone());
        toggle.connect_clicked(move |_| {
            let Some(task) = ui.account.borrow().task(&id).cloned() else {
                return;
            };
            let wanted = match task.reminder {
                Some(_) => None,
                None => Some((0, misc::daypart_start(task.daypart.as_deref()))),
            };
            let fields = edit::reminder(&task, wanted);
            ui.write(vec![edit::change_task(&id, Value::Object(fields))]);
        });
        row.append(&toggle);
        if let Some(reminder) = task.reminder.clone() {
            let day = dates::add_days(&date, -reminder.days_before).unwrap_or(date.clone());
            let (ui, id, date2, time) = (self.clone(), task.id.clone(), date.clone(), reminder.time.clone());
            row.append(&date_button(
                self,
                Some(&day),
                "",
                "reminder:day",
                &["field-button"],
                move |picked| {
                    let Some(days) = dates::days_between(&picked, &date2).filter(|d| (0..=365).contains(d))
                    else {
                        return;
                    };
                    let Some(task) = ui.account.borrow().task(&id).cloned() else {
                        return;
                    };
                    let fields = edit::reminder(&task, Some((days, &time)));
                    ui.write(vec![edit::change_task(&id, Value::Object(fields))]);
                },
            ));
            let time = gtk::Entry::new();
            time.set_widget_name("edit:reminder-time");
            time.set_text(&reminder.time);
            time.set_width_chars(5);
            time.set_max_width_chars(5);
            time.add_css_class("chip");
            time.add_css_class("small");
            time.add_css_class("time-input");
            a11y::tip(&time, Some(tr("Reminder time")));
            let (ui, id, days) = (self.clone(), task.id.clone(), reminder.days_before);
            let save = move |entry: &gtk::Entry| {
                let text = entry.text().trim().to_string();
                // "9:30" is read as "09:30".
                let text = match text.split_once(':') {
                    Some((h, m)) if h.len() == 1 => format!("0{h}:{m}"),
                    _ => text,
                };
                if !dates::is_time_of_day(&text) {
                    return;
                }
                let Some(task) = ui.account.borrow().task(&id).cloned() else {
                    return;
                };
                let fields = edit::reminder(&task, Some((days, &text)));
                ui.write(vec![edit::change_task(&id, Value::Object(fields))]);
            };
            let on_enter = save.clone();
            time.connect_activate(move |entry| on_enter(entry));
            let focus = gtk::EventControllerFocus::new();
            let field = time.clone();
            focus.connect_leave(move |_| save(&field));
            time.add_controller(focus);
            row.append(&time);
        }
        let _ = today;
        row.upcast()
    }

    /// Assigned to nobody, to the user, or to an agent that reaches the task.
    fn assignee_field(self: &Rc<Self>, task: &Task) -> gtk::Widget {
        let row = row_box(8);
        if let Some(id) = task.assignee_id.as_deref() {
            row.append(&super::members::avatar(self, self.member(id).as_ref(), id, 20));
        }
        let me = self
            .members
            .borrow()
            .iter()
            .find(|m| m["kind"] == "user")
            .and_then(|m| m["id"].as_str().map(str::to_string));
        let mut choices: Vec<(Option<String>, String)> = vec![(None, tr("Unassigned").to_string())];
        if let Some(me) = &me {
            choices.push((Some(me.clone()), tr("Me").to_string()));
        }
        for agent in self.assignable_agents(task) {
            let id = format!("agent:{}", agent["id"].as_str().unwrap_or_default());
            choices.push((Some(id), agent["name"].as_str().unwrap_or_default().to_string()));
        }
        if let Some(current) = &task.assignee_id {
            if !choices.iter().any(|(id, _)| id.as_ref() == Some(current)) {
                let name = self
                    .member(current)
                    .and_then(|m| m["name"].as_str().map(str::to_string))
                    .unwrap_or_else(|| tr("Someone else").to_string());
                choices.push((Some(current.clone()), name));
            }
        }
        let names: Vec<&str> = choices.iter().map(|(_, n)| n.as_str()).collect();
        let dropdown = gtk::DropDown::from_strings(&names);
        dropdown.set_widget_name("field:assignee");
        a11y::tip(&dropdown, Some(tr("Assigned to")));
        dropdown.set_selected(
            choices
                .iter()
                .position(|(id, _)| *id == task.assignee_id)
                .unwrap_or(0) as u32,
        );
        let (ui, tid, current) = (self.clone(), task.id.clone(), task.assignee_id.clone());
        dropdown.connect_selected_notify(move |d| {
            let Some((choice, _)) = choices.get(d.selected() as usize) else {
                return;
            };
            if *choice != current {
                ui.write(vec![edit::change_task(&tid, json!({ "assigneeId": choice }))]);
            }
        });
        row.append(&dropdown);
        row.upcast()
    }

    fn deadline_field(self: &Rc<Self>, task: &Task) -> gtk::Widget {
        let row = row_box(8);
        let (ui, id) = (self.clone(), task.id.clone());
        row.append(&date_button(
            self,
            task.deadline.as_deref(),
            tr("Pick a date"),
            "field:deadline",
            &["field-button"],
            move |date| ui.write(vec![edit::change_task(&id, json!({ "deadline": date }))]),
        ));
        if task.deadline.is_some() {
            let clear_button = small_x(&self.palette(), tr("Remove deadline"), "deadline:clear");
            let (ui, id) = (self.clone(), task.id.clone());
            clear_button.connect_clicked(move |_| {
                ui.write(vec![edit::change_task(&id, json!({ "deadline": null }))])
            });
            row.append(&clear_button);
        }
        row.upcast()
    }

    fn duration_field(self: &Rc<Self>, task: &Task) -> gtk::Widget {
        let flow = chip_row();
        for minutes in edit::DURATION_CHOICES {
            let text = misc::format_duration(minutes, hour_unit());
            let button = chip(&text, task.duration == Some(minutes), true);
            button.set_widget_name(&format!("duration:{minutes}"));
            let (ui, id, current) = (self.clone(), task.id.clone(), task.duration);
            button.connect_clicked(move |_| {
                let value = (current != Some(minutes)).then_some(minutes);
                ui.write(vec![edit::change_task(&id, json!({ "duration": value }))]);
            });
            flow.append(&button);
        }
        let custom = task.duration.filter(|d| !edit::DURATION_CHOICES.contains(d));
        let entry = gtk::Entry::new();
        entry.set_widget_name("edit:duration");
        a11y::placeholder(&entry, Some(tr("other")));
        a11y::tip(&entry, Some(tr("Other duration, in minutes")));
        entry.set_width_chars(6);
        entry.set_max_width_chars(6);
        entry.add_css_class("chip");
        entry.add_css_class("small");
        entry.add_css_class("duration-input");
        if let Some(minutes) = custom {
            entry.set_text(&misc::format_duration(minutes, hour_unit()));
            entry.add_css_class("active");
        }
        let (ui, id, current) = (self.clone(), task.id.clone(), task.duration);
        let save = move |entry: &gtk::Entry| {
            let Some(minutes) = dingen_core::misc::parse_duration(&entry.text()) else {
                return;
            };
            if Some(minutes) != current {
                ui.write(vec![edit::change_task(&id, json!({ "duration": minutes }))]);
            }
        };
        let on_enter = save.clone();
        entry.connect_activate(move |entry| on_enter(entry));
        let focus = gtk::EventControllerFocus::new();
        let field = entry.clone();
        focus.connect_leave(move |_| save(&field));
        entry.add_controller(focus);
        flow.append(&entry);
        if task.duration.is_some() {
            let clear_button = small_x(&self.palette(), tr("Remove duration"), "duration:clear");
            let (ui, id) = (self.clone(), task.id.clone());
            clear_button.connect_clicked(move |_| {
                ui.write(vec![edit::change_task(&id, json!({ "duration": null }))])
            });
            flow.append(&clear_button);
        }
        flow.upcast()
    }

    fn list_field(self: &Rc<Self>, account: &Account, task: &Task) -> gtk::Widget {
        let palette = self.palette();
        let containers = views::containers(account);
        let content = row_box(8);
        let project = task.project_id.as_deref().and_then(|id| account.project(id));
        let area = task
            .area_id
            .as_deref()
            .and_then(|id| account.area(id))
            .filter(|_| project.is_none());
        let name = match (project, area) {
            (Some(p), _) => {
                let progress = containers.progress_by_project.get(&p.id).copied().unwrap_or(0.0);
                let pie = progress_pie(progress, palette.get("accent"), p.when == When::Someday);
                pie.set_content_width(14);
                pie.set_content_height(14);
                content.append(&pie);
                let mut name = title_or(&p.title, "New project");
                if let Some(heading) = task
                    .heading_id
                    .as_deref()
                    .and_then(|h| account.headings.iter().find(|x| x.id == h))
                {
                    name.push_str(&format!(" › {}", title_or(&heading.title, "New heading")));
                }
                name
            }
            (None, Some(a)) => {
                let color = palette.area(a.color.as_deref()).to_string();
                content.append(&area_icon(a.icon.as_deref(), &color, 14));
                title_or(&a.title, "New area")
            }
            _ => {
                let none = gtk::Box::new(gtk::Orientation::Horizontal, 0);
                none.add_css_class("move-none");
                none.set_valign(gtk::Align::Center);
                content.append(&none);
                tr("No project or area").to_string()
            }
        };
        let text = label(&name, &["field-button-text"]);
        text.set_wrap(true);
        content.append(&text);
        let (ui, id) = (self.clone(), task.id.clone());
        self.sheet_button(&content, None, &["field-button"], "field:list", move |popover| {
            ui.move_list(popover, vec![id.clone()], true)
        })
        .upcast()
    }

    fn repeat_field(self: &Rc<Self>, account: &Account, task: &Task, today: &str) -> gtk::Widget {
        let template = task
            .template_id
            .as_deref()
            .and_then(|id| account.task(id))
            .filter(|t| !t.deleted);
        let draft = self
            .repeat_draft
            .borrow()
            .as_ref()
            .filter(|(id, _)| *id == task.id)
            .map(|(_, rule)| rule.clone());
        let Some(rule) = draft else {
            let palette = self.palette();
            let content = row_box(6);
            let on = template.is_some();
            content.append(&icon(
                "repeat",
                palette.get(if on { "on_accent" } else { "fg" }),
                13,
            ));
            let text = template
                .and_then(describe_repeat)
                .unwrap_or_else(|| tr("Repeat…").to_string());
            content.append(&label(&text, &[]));
            let button = gtk::Button::new();
            button.set_child(Some(&content));
            button.add_css_class("chip");
            button.add_css_class("small");
            button.set_widget_name("repeat:open");
            if on {
                button.add_css_class("active");
            }
            let (ui, id, current) = (
                self.clone(),
                task.id.clone(),
                template.and_then(|t| t.raw.get("repeat").cloned()),
            );
            let start = edit::default_rule(task, today);
            button.connect_clicked(move |_| {
                let rule = current
                    .clone()
                    .filter(|r| !r.is_null())
                    .unwrap_or_else(|| start.clone());
                *ui.repeat_draft.borrow_mut() = Some((id.clone(), rule));
                ui.render();
            });
            button.set_halign(gtk::Align::Start);
            return button.upcast();
        };
        self.repeat_form(task, template.is_some(), rule)
    }

    /// The repeat rule as a small form: every n units, on schedule or after
    /// completion, weekdays, from, until, deadline days after.
    fn repeat_form(self: &Rc<Self>, task: &Task, repeating: bool, rule: Value) -> gtk::Widget {
        let form = column(8);
        form.add_css_class("repeat-editor");
        let id = task.id.clone();
        let set = {
            let (ui, id) = (self.clone(), id.clone());
            move |key: &str, value: Value| {
                if let Some((_, rule)) = ui.repeat_draft.borrow_mut().as_mut().filter(|(t, _)| *t == id) {
                    rule[key] = value;
                }
                ui.render();
            }
        };
        let text = |key: &str| rule.get(key).and_then(Value::as_str).map(str::to_string);
        let unit = text("unit").unwrap_or_else(|| "week".into());
        let basis = text("basis").unwrap_or_else(|| "schedule".into());

        let line = row_box(8);
        let every_label = label(tr("Every"), &[]);
        line.append(&every_label);
        let every = gtk::SpinButton::with_range(1.0, 999.0, 1.0);
        a11y::labelled_by(&every, &every_label);
        every.set_widget_name("edit:repeat-every");
        every.set_value(rule.get("every").and_then(Value::as_i64).unwrap_or(1) as f64);
        let s = set.clone();
        every.connect_value_changed(move |spin| s("every", json!(spin.value_as_int())));
        line.append(&every);
        let units = ["day", "week", "month", "year"];
        let names: Vec<&str> = ["days", "weeks", "months", "years"]
            .iter()
            .map(|n| tr(n))
            .collect();
        let dropdown = gtk::DropDown::from_strings(&names);
        dropdown.set_widget_name("repeat:unit");
        a11y::labelled_by(&dropdown, &every_label);
        dropdown.set_selected(units.iter().position(|u| *u == unit).unwrap_or(1) as u32);
        let s = set.clone();
        dropdown.connect_selected_notify(move |d| {
            if let Some(unit) = units.get(d.selected() as usize) {
                s("unit", json!(unit));
            }
        });
        line.append(&dropdown);
        form.append(&line);

        let bases = chip_row();
        for (key, name) in [("schedule", "On schedule"), ("completion", "After completion")] {
            let button = chip(tr(name), basis == key, true);
            button.set_widget_name(&format!("repeat:{key}"));
            let s = set.clone();
            button.connect_clicked(move |_| s("basis", json!(key)));
            bases.append(&button);
        }
        form.append(&bases);

        if unit == "week" && basis == "schedule" {
            let chosen: Vec<i64> = rule
                .get("weekdays")
                .and_then(Value::as_array)
                .map(|a| a.iter().filter_map(Value::as_i64).collect())
                .unwrap_or_default();
            let days = chip_row();
            // Monday first, as the calendar on the wall; 2026-11-01 is a Sunday.
            for day in [1, 2, 3, 4, 5, 6, 0] {
                // 0 is Sunday; the names are Monday first.
                let name = crate::i18n::day_name((day as usize + 6) % 7, true).to_string();
                let button = chip(&name, chosen.contains(&day), true);
                button.set_widget_name(&format!("repeat:day:{day}"));
                let (s, chosen) = (set.clone(), chosen.clone());
                button.connect_clicked(move |_| {
                    let mut next = chosen.clone();
                    match next.iter().position(|d| *d == day) {
                        Some(at) => {
                            next.remove(at);
                        }
                        None => next.push(day),
                    }
                    s("weekdays", json!(next));
                });
                days.append(&button);
            }
            form.append(&days);
        }

        let line = row_box(8);
        line.append(&label(tr("From"), &[]));
        let s = set.clone();
        line.append(&date_button(
            self,
            text("start").as_deref(),
            "",
            "repeat:start",
            &["field-button"],
            move |date| s("start", json!(date)),
        ));
        form.append(&line);
        let line = row_box(8);
        line.append(&label(tr("Until"), &[]));
        let s = set.clone();
        line.append(&date_button(
            self,
            text("until").as_deref(),
            tr("no end"),
            "repeat:until",
            &["field-button"],
            move |date| s("until", json!(date)),
        ));
        if text("until").is_some() {
            let clear_button = small_x(&self.palette(), tr("no end"), "repeat:until-clear");
            let s = set.clone();
            clear_button.connect_clicked(move |_| s("until", Value::Null));
            line.append(&clear_button);
        }
        form.append(&line);
        let line = row_box(8);
        let days_label = label(tr("Deadline, days after"), &[]);
        line.append(&days_label);
        let days = gtk::Entry::new();
        a11y::labelled_by(&days, &days_label);
        days.set_widget_name("edit:repeat-deadline");
        days.set_width_chars(4);
        days.set_max_width_chars(4);
        a11y::placeholder(&days, Some("–"));
        days.add_css_class("chip");
        days.add_css_class("small");
        if let Some(n) = rule.get("deadlineDays").and_then(Value::as_i64) {
            days.set_text(&n.to_string());
        }
        let s = set.clone();
        let save = move |entry: &gtk::Entry| {
            let text = entry.text();
            let value = text.trim().parse::<i64>().ok().filter(|n| (0..=3650).contains(n));
            s("deadlineDays", json!(value));
        };
        let on_enter = save.clone();
        days.connect_activate(move |entry| on_enter(entry));
        let focus = gtk::EventControllerFocus::new();
        let field = days.clone();
        focus.connect_leave(move |_| save(&field));
        days.add_controller(focus);
        line.append(&days);
        form.append(&line);

        let buttons = row_box(12);
        let save = gtk::Button::with_label(tr("Save"));
        save.add_css_class("link");
        save.set_widget_name("repeat:save");
        let (ui, tid) = (self.clone(), id.clone());
        save.connect_clicked(move |_| {
            let rule = ui.repeat_draft.borrow_mut().take().map(|(_, r)| r);
            if let Some(rule) = rule {
                ui.write(vec![Op::Act(Action::SetRepeat {
                    task_id: tid.clone(),
                    rule,
                })]);
            }
            ui.render();
        });
        buttons.append(&save);
        if repeating {
            let stop = gtk::Button::with_label(tr("Stop repeating"));
            stop.add_css_class("link");
            stop.add_css_class("danger");
            stop.set_widget_name("repeat:stop");
            let (ui, tid) = (self.clone(), id.clone());
            stop.connect_clicked(move |_| {
                *ui.repeat_draft.borrow_mut() = None;
                ui.added.borrow_mut().retain(|f| *f != "repeat");
                ui.write(vec![Op::Act(Action::StopRepeat { task_id: tid.clone() })]);
            });
            buttons.append(&stop);
        }
        let cancel = gtk::Button::with_label(tr("Cancel"));
        cancel.add_css_class("link");
        cancel.set_widget_name("repeat:cancel");
        let ui = self.clone();
        cancel.connect_clicked(move |_| {
            *ui.repeat_draft.borrow_mut() = None;
            ui.added.borrow_mut().retain(|f| *f != "repeat");
            ui.render();
        });
        buttons.append(&cancel);
        form.append(&buttons);
        form.upcast()
    }

    /// The checklist: tick, title, remove, and a field for the next item.
    /// Enter in an item adds one below it; in the last one it goes to the
    /// new field. Backspace in an empty item removes it.
    fn checklist(self: &Rc<Self>, account: &Account, task: &Task) -> gtk::Box {
        let palette = self.palette();
        let items = account.checklist_of(&task.id);
        let done = items.iter().filter(|i| i.done).count();
        let count = (!items.is_empty()).then(|| {
            tr("{done} of {total}")
                .replace("{done}", &done.to_string())
                .replace("{total}", &items.len().to_string())
        });
        let part = section(tr("Checklist"), count);
        let tid = task.id.clone();
        let last = items.last().map(|i| i.id.clone());
        for item in &items {
            let row = row_box(8);
            row.add_css_class("checklist-item");
            row.set_widget_name(&format!("item:{}", item.id));
            if item.done {
                row.add_css_class("done");
            }
            let check = gtk::Button::new();
            check.add_css_class("check");
            check.add_css_class("small");
            // On the first line of a long item.
            check.set_valign(gtk::Align::Start);
            check.set_margin_top(7);
            check.set_widget_name(&format!("item-check:{}", item.id));
            a11y::tip(
                &check,
                Some(if item.done {
                    tr("Mark item as open")
                } else {
                    tr("Mark item as done")
                }),
            );
            if item.done {
                check.add_css_class("done");
                check.set_child(Some(&icon("check", palette.get("on_accent"), 10)));
            }
            let (ui, iid, now) = (self.clone(), item.id.clone(), item.done);
            check.connect_clicked(move |_| {
                ui.write(vec![edit::change("checklistItem", &iid, json!({ "done": !now }))])
            });
            row.append(&check);
            let (field, view) = item_field(
                &format!("edit:item:{}", item.id),
                &item.title,
                tr("Checklist item"),
                item.done.then(|| palette.get("muted")),
            );
            let saved = item.title.clone();
            let save = {
                let (ui, tid, iid, saved) = (self.clone(), tid.clone(), item.id.clone(), saved.clone());
                move |view: &gtk::TextView| {
                    let text = item_text(view);
                    if text != saved {
                        let account = ui.account.borrow().clone();
                        ui.write(edit::rename_item(&account, &tid, &iid, &text));
                    }
                }
            };
            let focus = gtk::EventControllerFocus::new();
            let (on_leave, field_view) = (save.clone(), view.clone());
            focus.connect_leave(move |_| on_leave(&field_view));
            view.add_controller(focus);
            let keys = gtk::EventControllerKey::new();
            let previous = items
                .iter()
                .position(|i| i.id == item.id)
                .and_then(|at| at.checked_sub(1))
                .map(|at| items[at].id.clone());
            let is_last = last.as_deref() == Some(item.id.as_str());
            let (ui, tid2, iid, field_view) = (self.clone(), tid.clone(), item.id.clone(), view.clone());
            keys.connect_key_pressed(move |_, key, _, _| {
                if is_enter(key) {
                    save(&field_view);
                    if is_last {
                        *ui.focus_next.borrow_mut() = Some("edit:check-new".into());
                        ui.render();
                    } else {
                        let new = dingen_core::ids::ulid();
                        let account = ui.account.borrow().clone();
                        *ui.focus_next.borrow_mut() = Some(format!("edit:item:{new}"));
                        ui.write(edit::add_item(&account, &tid2, &new, "", Some(&iid)));
                    }
                    return glib::Propagation::Stop;
                }
                if key == gtk::gdk::Key::BackSpace && field_view.buffer().char_count() == 0 {
                    let account = ui.account.borrow().clone();
                    *ui.focus_next.borrow_mut() = previous.as_ref().map(|p| format!("edit:item:{p}"));
                    ui.write(edit::remove_item(&account, &tid2, &iid));
                    return glib::Propagation::Stop;
                }
                glib::Propagation::Proceed
            });
            view.add_controller(keys);
            row.append(&field);
            let remove = small_x(&palette, tr("Remove item"), &format!("item-remove:{}", item.id));
            remove.add_css_class("checklist-remove");
            remove.set_valign(gtk::Align::Start);
            remove.set_margin_top(3);
            let (ui, tid2, iid) = (self.clone(), tid.clone(), item.id.clone());
            remove.connect_clicked(move |_| {
                let account = ui.account.borrow().clone();
                ui.write(edit::remove_item(&account, &tid2, &iid));
            });
            row.append(&remove);
            self.drag_source(&row, format!("item:{}:{}", tid, item.id));
            self.drop_target(
                &row,
                Spot::Item {
                    task: tid.clone(),
                    item: item.id.clone(),
                },
            );
            part.append(&row);
        }
        let new_row = row_box(8);
        new_row.add_css_class("checklist-new");
        let plus = icon("plus", palette.get("muted"), 14);
        plus.set_valign(gtk::Align::Start);
        plus.set_margin_top(7);
        new_row.append(&plus);
        let (field, view) = item_field("edit:check-new", "", tr("New item"), None);
        let append = {
            let (ui, tid) = (self.clone(), tid.clone());
            move |view: &gtk::TextView| {
                let title = item_text(view).trim().to_string();
                if title.is_empty() {
                    return;
                }
                view.buffer().set_text("");
                let account = ui.account.borrow().clone();
                *ui.focus_next.borrow_mut() = Some("edit:check-new".into());
                ui.write(edit::add_item(
                    &account,
                    &tid,
                    &dingen_core::ids::ulid(),
                    &title,
                    None,
                ));
            }
        };
        let focus = gtk::EventControllerFocus::new();
        let (on_leave, field_view) = (append.clone(), view.clone());
        focus.connect_leave(move |_| on_leave(&field_view));
        view.add_controller(focus);
        let keys = gtk::EventControllerKey::new();
        let (ui, field_view) = (self.clone(), view.clone());
        keys.connect_key_pressed(move |_, key, _, _| {
            let empty = field_view.buffer().char_count() == 0;
            if is_enter(key) {
                append(&field_view);
                return glib::Propagation::Stop;
            }
            if key == gtk::gdk::Key::BackSpace && empty {
                if let Some(last) = &last {
                    *ui.focus_next.borrow_mut() = Some(format!("edit:item:{last}"));
                    ui.render();
                    return glib::Propagation::Stop;
                }
            }
            if key == gtk::gdk::Key::Escape && !empty {
                field_view.buffer().set_text("");
                return glib::Propagation::Stop;
            }
            glib::Propagation::Proceed
        });
        view.add_controller(keys);
        new_row.append(&field);
        part.append(&new_row);
        part
    }

    /// Chips for the tags plus a field that suggests existing tags and makes
    /// new ones. `change` gets the operations to make new tags and the new
    /// list of tag ids.
    pub(super) fn tag_editor(
        self: &Rc<Self>,
        key: &str,
        current: Vec<String>,
        change: impl Fn(Vec<Op>, Vec<String>) + 'static,
    ) -> gtk::Widget {
        let root = column(6);
        root.add_css_class("tag-editor");
        let state = Rc::new(RefCell::new(current));
        let change: Rc<dyn Fn(Vec<Op>, Vec<String>)> = Rc::new(change);
        fill_tag_editor(self, &root, key, &state, &change, "");
        root.upcast()
    }

    /// Tags for several tasks at once: each tag on all of them, or off all.
    pub(super) fn bulk_tags(self: &Rc<Self>, tasks: Vec<String>) -> gtk::Widget {
        let root = column(4);
        root.set_width_request(264);
        fill_bulk_tags(self, &root, &Rc::new(tasks));
        root.upcast()
    }

    /// A calendar for a deadline, and a way to remove it.
    pub(super) fn deadline_picker(
        self: &Rc<Self>,
        popover: &gtk::Popover,
        current: Option<&str>,
        change: impl Fn(Option<String>) + 'static,
    ) -> gtk::Widget {
        let root = column(6);
        let calendar = gtk::Calendar::new();
        a11y::name(&calendar, tr("Pick a date"));
        calendar.add_css_class("date-picker");
        if let Some(day) = current.and_then(local_date) {
            calendar.select_day(&day);
        }
        let change = Rc::new(change);
        let (c, p) = (change.clone(), popover.clone());
        calendar.connect_day_selected(move |calendar| {
            if let Ok(text) = calendar.date().format("%Y-%m-%d") {
                c(Some(text.to_string()));
            }
            p.popdown();
        });
        root.append(&calendar);
        if current.is_some() {
            let remove = gtk::Button::with_label(tr("Remove deadline"));
            remove.add_css_class("button-quiet");
            let p = popover.clone();
            remove.connect_clicked(move |_| {
                change(None);
                p.popdown();
            });
            root.append(&remove);
        }
        root.upcast()
    }
}

fn fill_tag_editor(
    ui: &Rc<Ui>,
    root: &gtk::Box,
    key: &str,
    state: &Rc<RefCell<Vec<String>>>,
    change: &Rc<dyn Fn(Vec<Op>, Vec<String>)>,
    typed: &str,
) {
    clear(root);
    let account = ui.account.borrow().clone();
    let palette = ui.palette();
    let chips = chip_row();
    for tag_id in state.borrow().iter() {
        let Some(tag) = account.tag(tag_id).filter(|t| !t.deleted) else {
            continue;
        };
        let content = row_box(2);
        content.add_css_class("tag-chip");
        content.append(&label(&tag.title, &[]));
        let remove = gtk::Button::new();
        remove.set_child(Some(&icon("x", palette.get("muted"), 12)));
        remove.add_css_class("tag-remove");
        a11y::tip(
            &remove,
            Some(&tr("Remove tag {name}").replace("{name}", &tag.title)),
        );
        remove.set_widget_name(&format!("tag-remove:{}", tag.title));
        let (ui2, root2, key2, state2, change2, tid) = (
            ui.clone(),
            root.clone(),
            key.to_string(),
            state.clone(),
            change.clone(),
            tag_id.clone(),
        );
        remove.connect_clicked(move |_| {
            state2.borrow_mut().retain(|t| *t != tid);
            change2(vec![], state2.borrow().clone());
            fill_tag_editor(&ui2, &root2, &key2, &state2, &change2, "");
        });
        content.append(&remove);
        chips.append(&content);
    }
    let entry = gtk::Entry::new();
    entry.set_widget_name(&format!("edit:tags:{key}"));
    a11y::placeholder(&entry, Some(tr("Add tag…")));
    entry.set_has_frame(false);
    entry.add_css_class("tag-input");
    entry.set_text(typed);
    chips.append(&entry);
    root.append(&chips);

    // Existing tags that match what is typed, to pick with a click.
    let suggestions = chip_row();
    suggestions.add_css_class("tag-suggestions");
    let fill_suggestions = {
        let (ui, suggestions, state, root, key, change) = (
            ui.clone(),
            suggestions.clone(),
            state.clone(),
            root.clone(),
            key.to_string(),
            change.clone(),
        );
        move |typed: &str| {
            suggestions.remove_all();
            let typed = misc::normalize_tag(typed);
            if typed.is_empty() {
                suggestions.set_visible(false);
                return;
            }
            let account = ui.account.borrow();
            let mut tags: Vec<_> = account
                .tags
                .iter()
                .filter(|t| {
                    !t.deleted
                        && !state.borrow().contains(&t.id)
                        && misc::normalize_tag(&t.title).contains(&typed)
                })
                .collect();
            tags.sort_by(|a, b| dingen_core::order::compare((&a.order, &a.id), (&b.order, &b.id)));
            for tag in tags.into_iter().take(8) {
                let button = chip(&tag.title, false, true);
                button.set_widget_name(&format!("tag-suggest:{}", tag.title));
                let (ui2, root2, key2, state2, change2, tid) = (
                    ui.clone(),
                    root.clone(),
                    key.clone(),
                    state.clone(),
                    change.clone(),
                    tag.id.clone(),
                );
                button.connect_clicked(move |_| {
                    state2.borrow_mut().push(tid.clone());
                    change2(vec![], state2.borrow().clone());
                    fill_tag_editor(&ui2, &root2, &key2, &state2, &change2, "");
                });
                suggestions.append(&button);
            }
            suggestions.set_visible(suggestions.first_child().is_some());
        }
    };
    fill_suggestions(typed);
    root.append(&suggestions);
    entry.connect_changed(move |entry| fill_suggestions(&entry.text()));
    let add = {
        let (ui, root, key, state, change) = (
            ui.clone(),
            root.clone(),
            key.to_string(),
            state.clone(),
            change.clone(),
        );
        move |entry: &gtk::Entry| {
            let typed = entry.text().to_string();
            let account = ui.account.borrow().clone();
            let Some((tag, create)) = edit::tag_for_name(&account, &typed, &dingen_core::ids::ulid()) else {
                return;
            };
            if !state.borrow().contains(&tag) {
                state.borrow_mut().push(tag);
            }
            change(create.into_iter().collect(), state.borrow().clone());
            *ui.focus_next.borrow_mut() = Some(format!("edit:tags:{key}"));
            fill_tag_editor(&ui, &root, &key, &state, &change, "");
            if let Some(entry) = find_named(root.upcast_ref(), &format!("edit:tags:{key}")) {
                entry.grab_focus();
            }
        }
    };
    entry.connect_activate(add);
    let keys = gtk::EventControllerKey::new();
    let (ui2, root2, key2, state2, change2, field) = (
        ui.clone(),
        root.clone(),
        key.to_string(),
        state.clone(),
        change.clone(),
        entry.clone(),
    );
    keys.connect_key_pressed(move |_, k, _, _| {
        if k == gtk::gdk::Key::BackSpace && field.text().is_empty() && !state2.borrow().is_empty() {
            state2.borrow_mut().pop();
            change2(vec![], state2.borrow().clone());
            *ui2.focus_next.borrow_mut() = Some(format!("edit:tags:{key2}"));
            fill_tag_editor(&ui2, &root2, &key2, &state2, &change2, "");
            return glib::Propagation::Stop;
        }
        if k == gtk::gdk::Key::Escape && !field.text().is_empty() {
            field.set_text("");
            return glib::Propagation::Stop;
        }
        glib::Propagation::Proceed
    });
    entry.add_controller(keys);
}

fn fill_bulk_tags(ui: &Rc<Ui>, root: &gtk::Box, tasks: &Rc<Vec<String>>) {
    clear(root);
    let palette = ui.palette();
    let account = ui.account.borrow().clone();
    let entry = gtk::Entry::new();
    entry.set_widget_name("edit:bulk-tags");
    a11y::placeholder(&entry, Some(tr("Add tag…")));
    entry.add_css_class("field");
    let (ui2, root2, tasks2) = (ui.clone(), root.clone(), tasks.clone());
    entry.connect_activate(move |entry| {
        let account = ui2.account.borrow().clone();
        let Some((tag, create)) = edit::tag_for_name(&account, &entry.text(), &dingen_core::ids::ulid())
        else {
            return;
        };
        let mut ops: Vec<Op> = create.into_iter().collect();
        for task in tasks2.iter().filter_map(|id| account.task(id)) {
            if !task.tag_ids.contains(&tag) {
                let mut ids = task.tag_ids.clone();
                ids.push(tag.clone());
                ops.push(edit::change_task(&task.id, json!({ "tagIds": ids })));
            }
        }
        ui2.write(ops);
        entry.set_text("");
        let _ = &root2;
    });
    root.append(&entry);
    let mut tags: Vec<_> = account.tags.iter().filter(|t| !t.deleted).collect();
    tags.sort_by(|a, b| dingen_core::order::compare((&a.order, &a.id), (&b.order, &b.id)));
    if tags.is_empty() {
        let hint = label(tr("No tags yet. Type a name to add one."), &["sheet-text"]);
        hint.set_wrap(true);
        root.append(&hint);
        return;
    }
    let list = column(0);
    list.add_css_class("move-list");
    for tag in tags {
        let chosen: Vec<&Task> = tasks.iter().filter_map(|id| account.task(id)).collect();
        let with = chosen.iter().filter(|t| t.tag_ids.contains(&tag.id)).count();
        let all = with == chosen.len() && with > 0;
        let content = row_box(8);
        // A tick on all of them; a dash after the name on some of them.
        let mark = icon("check", palette.get(if all { "accent" } else { "surface" }), 14);
        content.append(&mark);
        content.append(&label(&tag.title, &[]));
        if with > 0 && !all {
            content.append(&label("–", &["meta"]));
        }
        let button = gtk::Button::new();
        button.set_child(Some(&content));
        button.add_css_class("move-item");
        button.set_widget_name(&format!("bulk-tag:{}", tag.title));
        let (ui2, root2, tasks2, tag_id) = (ui.clone(), root.clone(), tasks.clone(), tag.id.clone());
        button.connect_clicked(move |_| {
            let account = ui2.account.borrow().clone();
            let chosen: Vec<&Task> = tasks2.iter().filter_map(|id| account.task(id)).collect();
            // On all of them, unless all have it already: then off all.
            let all = chosen.iter().all(|t| t.tag_ids.contains(&tag_id));
            let ops: Vec<Op> = chosen
                .iter()
                .filter_map(|t| {
                    let mut ids = t.tag_ids.clone();
                    if all {
                        ids.retain(|x| *x != tag_id);
                    } else if !ids.contains(&tag_id) {
                        ids.push(tag_id.clone());
                    } else {
                        return None;
                    }
                    Some(edit::change_task(&t.id, json!({ "tagIds": ids })))
                })
                .collect();
            ui2.write(ops);
            // The sheet stays open; its marks follow once the worker has the change.
            let (ui3, root3, tasks3) = (ui2.clone(), root2.clone(), tasks2.clone());
            glib::timeout_add_local_once(std::time::Duration::from_millis(150), move || {
                fill_bulk_tags(&ui3, &root3, &tasks3)
            });
        });
        list.append(&button);
    }
    root.append(&list);
}

/// The text of a checklist item: one line that wraps within the panel, long
/// words and addresses included (as on the web), also while it is edited.
/// Enter is handled by the caller (it never makes a line break). Returns the
/// widget to place and the view.
///
/// A text view does not measure its height for the width it gets (it
/// answers with the height of its last layout), so a label with the same
/// text and wrapping lies under it and gives the size; the view is laid
/// over it at exactly that size. The label shows the placeholder while the
/// text is empty and is invisible otherwise.
///
/// `done`: the muted colour, struck through (a text tag: the style sheet's
/// text decoration does not reach a text view's text).
pub(super) fn item_field(
    name: &str,
    text: &str,
    placeholder: &str,
    done: Option<&str>,
) -> (gtk::Widget, gtk::TextView) {
    let view = gtk::TextView::new();
    view.set_widget_name(name);
    view.set_wrap_mode(gtk::WrapMode::WordChar);
    view.set_accepts_tab(false);
    view.add_css_class("checklist-input");
    view.buffer().set_text(text);
    if let Some(muted) = done {
        let tag = gtk::TextTag::builder()
            .foreground(muted)
            .strikethrough(true)
            .build();
        let buffer = view.buffer();
        buffer.tag_table().add(&tag);
        let whole = move |buffer: &gtk::TextBuffer| {
            let (start, end) = buffer.bounds();
            buffer.apply_tag(&tag, &start, &end);
        };
        whole(&buffer);
        buffer.connect_changed(whole);
    }
    a11y::name(&view, placeholder);
    let sizer = gtk::Label::new(None);
    sizer.add_css_class("checklist-sizer");
    sizer.set_wrap(true);
    sizer.set_wrap_mode(gtk::pango::WrapMode::WordChar);
    sizer.set_xalign(0.0);
    sizer.set_yalign(0.0);
    // Takes the width it is given rather than asking for one line's.
    sizer.set_max_width_chars(1);
    sizer.set_hexpand(true);
    sizer.set_can_target(false);
    let mirror = {
        let (sizer, placeholder) = (sizer.clone(), placeholder.to_string());
        move |text: &str| {
            if text.is_empty() {
                sizer.set_text(&placeholder);
                sizer.add_css_class("hint");
            } else {
                sizer.set_text(text);
                sizer.remove_css_class("hint");
            }
        }
    };
    mirror(text);
    view.buffer().connect_changed(move |buffer| {
        let (start, end) = buffer.bounds();
        mirror(&buffer.text(&start, &end, false));
    });
    let overlay = gtk::Overlay::new();
    overlay.add_css_class("checklist-field");
    overlay.set_hexpand(true);
    overlay.set_child(Some(&sizer));
    overlay.add_overlay(&view);
    (overlay.upcast(), view)
}

/// What a checklist item's view holds, as one line (a pasted line break
/// becomes a space).
pub(super) fn item_text(view: &gtk::TextView) -> String {
    let buffer = view.buffer();
    let (start, end) = buffer.bounds();
    buffer.text(&start, &end, false).replace(['\r', '\n'], " ")
}

fn is_enter(key: gtk::gdk::Key) -> bool {
    key == gtk::gdk::Key::Return || key == gtk::gdk::Key::KP_Enter
}

#[cfg(test)]
mod tests {
    use super::*;
    use dingen_core::model::Obj;

    fn task(fields: serde_json::Value) -> Task {
        let mut o: Obj = json!({ "id": "t", "title": "x", "notes": "", "status": "open",
            "when": { "kind": "inbox" }, "tagIds": [], "order": "a0" })
        .as_object()
        .cloned()
        .unwrap();
        o.extend(fields.as_object().cloned().unwrap());
        Task::read(&o)
    }

    #[test]
    fn fields_show_with_a_value_or_once_added() {
        let plain = task(json!({}));
        let (shown, addable) = field_layout(&plain, &[], 0, false);
        assert!(shown.is_empty());
        assert!(!addable.contains(&"time"), "a reminder needs a date");
        let dated = task(json!({ "when": { "kind": "date", "date": "2026-11-26" }, "duration": 15 }));
        let (shown, addable) = field_layout(&dated, &["notes"], 0, false);
        assert_eq!(shown, ["notes", "when", "duration"]);
        assert!(addable.contains(&"time"));
        let done = task(json!({ "status": "completed" }));
        let (_, addable) = field_layout(&done, &[], 0, false);
        assert!(!addable.contains(&"repeat"), "only an open task starts repeating");
    }

    #[test]
    fn a_new_task_shows_notes_when_and_list_open() {
        let plain = task(json!({}));
        let (shown, addable) = field_layout(&plain, &NEW_TASK_FIELDS, 0, false);
        assert_eq!(shown, ["notes", "when", "list"]);
        for folded in ["checklist", "deadline", "repeat", "duration", "tags"] {
            assert!(addable.contains(&folded), "{folded} stays in the Add row");
        }
    }

    #[test]
    fn when_reads_like_the_web_app() {
        let today = "2026-11-26";
        assert_eq!(
            when_text(
                &task(json!({ "when": { "kind": "date", "date": "2026-11-20" } })),
                today
            ),
            tr("Today")
        );
        let evening = task(json!({ "when": { "kind": "date", "date": today }, "daypart": "evening" }));
        assert_eq!(when_text(&evening, today), tr("This Evening"));
        // A stored afternoon reads as none (entities.md §6.1).
        let afternoon = task(json!({ "when": { "kind": "date", "date": today }, "daypart": "afternoon" }));
        assert_eq!(when_text(&afternoon, today), tr("Today"));
        assert_eq!(
            when_text(&task(json!({ "when": { "kind": "someday" } })), today),
            tr("Someday")
        );
    }
}
