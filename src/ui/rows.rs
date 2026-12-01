//! Rows: tasks and projects in a list, how they are chosen and completed,
//! and drag and drop. A click selects, a double click opens (with the panel
//! open a click shows the task in it), Ctrl adds or removes one, Shift a
//! range. Dragging a selected task carries the selection along.

use super::sheets::title_or;
use super::*;
use crate::edit::{self, Group, Op};
use dingen_core::actions::{Action, MoveTarget};
use gtk::gdk;

/// Where something can be dropped.
#[derive(Clone)]
pub(super) enum Spot {
    /// On a task row of a group: before or after it.
    Row {
        group: Rc<Group>,
        id: String,
    },
    /// On a group's heading: at its end.
    GroupEnd(Rc<Group>),
    /// On a list in the sidebar (`inbox`, `today`, …).
    List(&'static str),
    Project(String),
    Area(String),
    /// On a checklist item of a task.
    Item {
        task: String,
        item: String,
    },
}

impl Ui {
    /// Completes or reopens a task (spec/entities.md §11). A completed one
    /// lingers in its place (`linger::LINGER`), where a second click reopens
    /// it. In the Logbook a click reopens it, it goes back where it was, and
    /// it lingers in the Logbook as long, shown as open, where a second click
    /// completes it again.
    pub(super) fn toggle(self: &Rc<Self>, id: &str) {
        let (open, kept) = match self.account.borrow().task(id) {
            Some(task) => (task.is_open(), (task.status.clone(), task.completed_at.clone())),
            None => return,
        };
        let in_logbook = *self.page.borrow() == Page::Logbook;
        if open && in_logbook && self.reopened.borrow().contains(id) {
            // Completed again in the Logbook: it simply stays there.
            self.reopened.borrow_mut().stop(id);
        } else if open {
            let token = self.lingering.borrow_mut().start(id, ());
            let (ui, id2) = (self.clone(), id.to_string());
            glib::timeout_add_local_once(crate::linger::LINGER, move || {
                if ui.lingering.borrow_mut().expire(&id2, token) {
                    ui.render();
                }
            });
        } else {
            self.lingering.borrow_mut().stop(id);
            if in_logbook {
                let token = self.reopened.borrow_mut().start(id, kept);
                let (ui, id2) = (self.clone(), id.to_string());
                glib::timeout_add_local_once(crate::linger::LINGER, move || {
                    if ui.reopened.borrow_mut().expire(&id2, token) {
                        ui.render();
                    }
                });
            }
        }
        self.write(vec![Op::Act(Action::ToggleTask { task_id: id.into() })]);
    }

    /// A click on a task row.
    fn click_row(self: &Rc<Self>, id: &str, presses: i32, state: gdk::ModifierType) {
        if state.contains(gdk::ModifierType::CONTROL_MASK) {
            {
                let mut selection = self.selection.borrow_mut();
                match selection.iter().position(|s| s == id) {
                    Some(at) => {
                        selection.remove(at);
                    }
                    None => selection.push(id.to_string()),
                }
            }
            *self.anchor.borrow_mut() = Some(id.to_string());
            if self.selection.borrow().len() > 1 && self.open_task.borrow().is_some() {
                self.close_panel();
                self.render();
            } else {
                self.refresh_selection();
            }
        } else if state.contains(gdk::ModifierType::SHIFT_MASK) {
            let ids = self.rows.borrow().clone();
            let anchor = self.anchor.borrow().clone();
            *self.selection.borrow_mut() = keys::range(&ids, anchor.as_deref(), id);
            if self.selection.borrow().len() > 1 && self.open_task.borrow().is_some() {
                self.close_panel();
                self.render();
            } else {
                self.refresh_selection();
            }
        } else if presses >= 2 || self.open_task.borrow().is_some() {
            self.open(id);
        } else {
            *self.selection.borrow_mut() = vec![id.to_string()];
            *self.anchor.borrow_mut() = Some(id.to_string());
            self.refresh_selection();
        }
    }

    /// The menu of a right click on a task row.
    fn context_menu(self: &Rc<Self>, row: &gtk::Box, id: &str, x: f64, y: f64) {
        use super::sheets::MenuItem;
        if !self.selection.borrow().iter().any(|s| s == id) {
            *self.selection.borrow_mut() = vec![id.to_string()];
            *self.anchor.borrow_mut() = Some(id.to_string());
            self.refresh_selection();
        }
        let chosen = self.selection.borrow().clone();
        let account = self.account.borrow().clone();
        let open: Vec<String> = chosen
            .iter()
            .filter(|t| account.task(t).is_some_and(|t| t.is_open()))
            .cloned()
            .collect();
        let mut items = vec![];
        if chosen.len() == 1 {
            let (ui, tid) = (self.clone(), id.to_string());
            items.push(MenuItem::action("Open", "chevron-right", move || ui.open(&tid)));
            let done = account.task(id).is_some_and(|t| !t.is_open());
            let (ui, tid) = (self.clone(), id.to_string());
            items.push(MenuItem::action(
                if done { "Mark as open" } else { "Mark as done" },
                if done { "rotate-ccw" } else { "circle-check" },
                move || ui.toggle(&tid),
            ));
        }
        if !open.is_empty() {
            let (ui, tasks) = (self.clone(), open.clone());
            items.push(MenuItem::panel("When", "calendar-clock", move |popover| {
                let account = ui.account.borrow().clone();
                let Some(first) = tasks.first().and_then(|t| account.task(t)) else {
                    return column(0).upcast();
                };
                let (ui2, tasks2, several) = (ui.clone(), tasks.clone(), tasks.len() > 1);
                ui.when_picker(
                    popover,
                    first.when.clone(),
                    first.daypart.clone(),
                    false,
                    move |when, daypart| {
                        let account = ui2.account.borrow().clone();
                        let ops = tasks2
                            .iter()
                            .filter_map(|t| account.task(t))
                            .map(|task| {
                                // Several to a later date: each keeps its own evening.
                                let later = when.date().is_some_and(|d| d > today().as_str());
                                let part = if several && later && daypart.is_none() {
                                    task.daypart.as_deref()
                                } else {
                                    daypart
                                };
                                edit::change_task(&task.id, edit::when_fields(when, part))
                            })
                            .collect();
                        ui2.write(ops);
                    },
                )
            }));
            let (ui, tasks) = (self.clone(), open.clone());
            items.push(MenuItem::panel("Move", "folder-input", move |popover| {
                ui.move_list(popover, tasks.clone(), false)
            }));
            let (ui, tasks) = (self.clone(), open.clone());
            items.push(MenuItem::panel("Tags", "tag", move |_| {
                ui.bulk_tags(tasks.clone())
            }));
        }
        if chosen.len() == 1 {
            let (ui, tid) = (self.clone(), id.to_string());
            items.push(MenuItem::action("Duplicate", "copy", move || {
                ui.write(vec![Op::Act(Action::DuplicateTask { task_id: tid.clone() })])
            }));
            let (ui, tid) = (self.clone(), id.to_string());
            items.push(MenuItem::action("Copy link", "link", move || {
                ui.window.clipboard().set_text(&super::task_link(&tid))
            }));
        }
        let (ui, tasks) = (self.clone(), chosen.clone());
        let question = if chosen.len() > 1 {
            "Delete these tasks?"
        } else {
            "Delete this task?"
        };
        items.push(MenuItem::danger("Delete", question, Some("⌫"), move || {
            if tasks
                .iter()
                .any(|t| ui.open_task.borrow().as_deref() == Some(t.as_str()))
            {
                ui.close_panel();
            }
            ui.selection.borrow_mut().clear();
            let task_ids = ui.in_screen_order(&tasks);
            ui.write(vec![Op::Act(Action::DeleteTasks { task_ids })]);
        }));
        let popover = self.sheet();
        popover.set_parent(row);
        popover.set_pointing_to(Some(&gdk::Rectangle::new(x as i32, y as i32, 1, 1)));
        let content = self.menu_content(&popover, &Rc::new(items));
        popover.set_child(Some(&content));
        popover.connect_closed(|popover| {
            let popover = popover.clone();
            glib::idle_add_local_once(move || popover.unparent());
        });
        popover.popup();
    }

    /// Marks the selected rows without drawing them again, so a second click
    /// still lands on the same row (a double click).
    pub(super) fn refresh_selection(self: &Rc<Self>) {
        let selection = self.selection.borrow().clone();
        let open = self.open_task.borrow().clone();
        let mut all = vec![];
        collect_named(self.content.upcast_ref(), "row:", &mut all);
        for row in all {
            let id = row.widget_name();
            let id = id.trim_start_matches("row:");
            let chosen = selection.iter().any(|s| s == id) || open.as_deref() == Some(id);
            if chosen {
                row.add_css_class("selected");
            } else {
                row.remove_css_class("selected");
            }
        }
        let account = self.account.borrow().clone();
        self.render_toolbar(&account);
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn task_row(
        self: &Rc<Self>,
        account: &Account,
        containers: &Containers,
        task: &Task,
        today: &str,
        show_place: bool,
        show_date: bool,
        group: Option<&Rc<Group>>,
    ) -> gtk::Box {
        let palette = self.palette();
        let lingering = self.lingering.borrow().contains(&task.id);
        // Reopened in the Logbook, it stands there as open for a while.
        let reopened = self.reopened.borrow().contains(&task.id);
        let done = (!task.is_open() || lingering) && !reopened;
        let row = row_box(10);
        row.add_css_class("task-row");
        row.set_widget_name(&format!("row:{}", task.id));
        row.set_focusable(true);
        self.rows.borrow_mut().push(task.id.clone());

        let check = gtk::Button::new();
        check.add_css_class("check");
        check.set_valign(gtk::Align::Center);
        check.set_widget_name(&format!("check:{}", task.id));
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
        let (ui, id) = (self.clone(), task.id.clone());
        check.connect_clicked(move |_| ui.toggle(&id));
        row.append(&check);

        let text = column(0);
        text.set_hexpand(true);
        text.set_valign(gtk::Align::Center);
        let title = if task.title.trim().is_empty() {
            label(tr("New task"), &["task-title", "untitled"])
        } else {
            label(&task.title, &["task-title"])
        };
        title.set_ellipsize(pango::EllipsizeMode::End);
        // The row, reached with the keyboard, is read out as its title.
        a11y::labelled_by(&row, &title);
        if self.fresh.borrow().contains(&task.id) && *self.page.borrow() == Page::Today {
            // New in Today: a dot before the title.
            let line = row_box(6);
            let dot = gtk::Box::new(gtk::Orientation::Horizontal, 0);
            dot.add_css_class("task-new-dot");
            dot.set_valign(gtk::Align::Center);
            dot.set_tooltip_text(Some(tr("New in Today")));
            line.append(&dot);
            line.append(&title);
            text.append(&line);
        } else {
            text.append(&title);
        }
        if let Some(place) = show_place.then(|| Self::place_of(account, task)).flatten() {
            let sub = label(&place, &["task-sub"]);
            sub.set_ellipsize(pango::EllipsizeMode::End);
            text.append(&sub);
        }
        row.append(&text);
        row.append(&self.row_meta(account, containers, task, today, show_date));

        if done {
            row.add_css_class("done");
        }
        let chosen = self.selection.borrow().contains(&task.id)
            || self.open_task.borrow().as_deref() == Some(task.id.as_str());
        if chosen {
            row.add_css_class("selected");
        }

        let click = gtk::GestureClick::new();
        click.set_button(gdk::BUTTON_PRIMARY);
        let (ui, id) = (self.clone(), task.id.clone());
        click.connect_released(move |gesture, presses, _, _| {
            let state = gesture.current_event_state();
            if let Some(row) = gesture.widget() {
                row.grab_focus();
            }
            ui.click_row(&id, presses, state);
        });
        row.add_controller(click);

        // A right click: the actions for this task, or for the selection it is part of.
        let menu = gtk::GestureClick::new();
        menu.set_button(gdk::BUTTON_SECONDARY);
        let (ui, id) = (self.clone(), task.id.clone());
        menu.connect_pressed(move |gesture, _, x, y| {
            if let Some(row) = gesture.widget().and_downcast::<gtk::Box>() {
                ui.context_menu(&row, &id, x, y);
            }
        });
        row.add_controller(menu);

        // Dragging: the selection goes along when this task is part of it.
        self.drag_source(&row, format!("task:{}", task.id));
        if let Some(group) = group {
            self.drop_target(
                &row,
                Spot::Row {
                    group: group.clone(),
                    id: task.id.clone(),
                },
            );
        }
        row
    }

    /// The meta of a row on its right: tags, checklist, reminder, repeat,
    /// duration, date and deadline.
    fn row_meta(
        &self,
        account: &Account,
        containers: &Containers,
        task: &Task,
        today: &str,
        show_date: bool,
    ) -> gtk::Box {
        let palette = self.palette();
        let meta = row_box(8);
        meta.set_valign(gtk::Align::Center);
        let muted = palette.get("muted").to_string();
        // An agent's avatar; tasks assigned to the user look like their others.
        if let Some(id) = task.assignee_id.as_deref().filter(|id| id.starts_with("agent:")) {
            meta.append(&super::members::avatar(self, self.member(id).as_ref(), id, 18));
        }
        for tag in task
            .tag_ids
            .iter()
            .filter_map(|id| account.tag(id))
            .filter(|t| !t.deleted)
        {
            meta.append(&label(&tag.title, &["chip-tag"]));
        }
        if let Some(list) = containers.checklist_by_task.get(&task.id).filter(|l| l.total > 0) {
            let part = row_box(3);
            part.append(&icon("checklist", &muted, 14));
            part.append(&label(&format!("{}/{}", list.done, list.total), &["meta"]));
            meta.append(&part);
        }
        if let Some((_, time)) = misc::reminder_moment(task) {
            let part = row_box(3);
            part.append(&icon("bell", &muted, 13));
            part.append(&label(&time, &["meta"]));
            meta.append(&part);
        }
        if task.template_id.is_some() {
            meta.append(&icon("repeat", &muted, 13));
        }
        // The evening mark of a planned task, where rows show their day
        // (Upcoming, and lists with dates); Today has its section for it.
        let upcoming = *self.page.borrow() == Page::Upcoming;
        if task.is_open()
            && (show_date || upcoming)
            && task.when.date().is_some()
            && task.daypart.as_deref() == Some("evening")
        {
            let part = row_box(3);
            part.add_css_class("evening-mark");
            part.append(&icon("moon", palette.get("evening"), 12));
            part.append(&label(&tr("Evening").to_lowercase(), &["meta"]));
            meta.append(&part);
        }
        if let Some(minutes) = task.duration {
            meta.append(&label(&misc::format_duration(minutes, hour_unit()), &["meta"]));
        }
        if let Some(date) = task.when.date().filter(|_| show_date && task.is_open()) {
            meta.append(&label(&short_date(date, today), &["meta"]));
        }
        if let Some(deadline) = task.deadline.as_deref().filter(|_| task.is_open()) {
            let overdue = deadline <= today;
            let part = row_box(3);
            part.append(&icon(
                "flag",
                if overdue { palette.get("red") } else { &muted },
                12,
            ));
            let text = label(&short_date(deadline, today), &["meta"]);
            if overdue {
                text.add_css_class("overdue");
            }
            part.append(&text);
            meta.append(&part);
        }
        meta
    }

    pub(super) fn project_row(
        self: &Rc<Self>,
        account: &Account,
        containers: &Containers,
        project: &Project,
        date: Option<&str>,
        today: &str,
    ) -> gtk::Button {
        let palette = self.palette();
        let color = project
            .area_id
            .as_deref()
            .and_then(|id| account.area(id))
            .and_then(|a| a.color.as_deref())
            .map(|c| palette.area(Some(c)).to_string())
            .unwrap_or_else(|| palette.get("accent").to_string());
        let progress = if project.is_open() {
            containers
                .progress_by_project
                .get(&project.id)
                .copied()
                .unwrap_or(0.0)
        } else {
            1.0
        };
        let content = row_box(10);
        content.append(&progress_pie(progress, &color, project.when == When::Someday));
        let title = label(&title_or(&project.title, "New project"), &["task-title"]);
        title.set_hexpand(true);
        title.set_ellipsize(pango::EllipsizeMode::End);
        content.append(&title);
        if let Some(date) = date {
            content.append(&label(&short_date(date, today), &["meta"]));
        }
        let button = gtk::Button::new();
        button.set_child(Some(&content));
        button.add_css_class("task-row");
        button.set_widget_name(&format!("project-row:{}", project.id));
        if !project.is_open() {
            button.add_css_class("done");
        }
        let (ui, id) = (self.clone(), project.id.clone());
        button.connect_clicked(move |_| ui.go(Page::Project(id.clone())));
        button
    }

    // --- Drag and drop ---

    /// Makes a widget draggable with a payload: `task:<id>`, `project:<id>`,
    /// `area:<id>` or `item:<task>:<id>`.
    pub(super) fn drag_source(self: &Rc<Self>, widget: &impl IsA<gtk::Widget>, payload: String) {
        let source = gtk::DragSource::new();
        source.set_actions(gdk::DragAction::MOVE);
        let value = payload.clone();
        source.connect_prepare(move |_, _, _| Some(gdk::ContentProvider::for_value(&value.to_value())));
        let ui = self.clone();
        source.connect_drag_begin(move |source, _| {
            // Empty groups are places to drop while something is dragged.
            ui.show_drop_zones(true);
            if let Some(widget) = source.widget() {
                widget.add_css_class("dragging");
                let paintable = gtk::WidgetPaintable::new(Some(&widget));
                source.set_icon(Some(&paintable), 12, 12);
            }
        });
        // However the drag ends (dropped, dropped where nothing takes it,
        // cancelled with Escape), nothing stays dimmed or marked.
        let ui = self.clone();
        source.connect_drag_cancel(move |_, _, _| {
            ui.end_drag();
            false
        });
        let ui = self.clone();
        source.connect_drag_end(move |_, _, _| ui.end_drag());
        widget.add_controller(source);
        #[cfg(debug_assertions)]
        dev::register_source(&widget.as_ref().widget_name(), &payload);
    }

    /// After a drag: the drop zones hidden, and no row dimmed or marked as
    /// a place to drop, wherever they are now (the lists may have been drawn
    /// again while dragging).
    pub(super) fn end_drag(&self) {
        self.show_drop_zones(false);
        clear_drag_marks(self.window.upcast_ref());
    }

    /// Shows or hides the empty groups that only take drops.
    pub(super) fn show_drop_zones(&self, show: bool) {
        let mut all = vec![];
        collect_named(self.content.upcast_ref(), "group:", &mut all);
        for zone in all.iter().filter(|w| w.has_css_class("drop-zone")) {
            zone.set_visible(show);
        }
    }

    /// Makes a widget a place to drop on.
    pub(super) fn drop_target(self: &Rc<Self>, widget: &impl IsA<gtk::Widget>, spot: Spot) {
        let target = gtk::DropTarget::new(glib::Type::STRING, gdk::DragAction::MOVE);
        let widget_ref = widget.as_ref().clone();
        target.connect_enter(move |target, _, _| {
            if let Some(widget) = target.widget() {
                widget.add_css_class("drop-over");
            }
            gdk::DragAction::MOVE
        });
        target.connect_leave(|target| {
            if let Some(widget) = target.widget() {
                widget.remove_css_class("drop-over");
            }
        });
        let (ui, spot2) = (self.clone(), spot.clone());
        target.connect_drop(move |_, value, _, y| {
            let below = y > f64::from(widget_ref.height()) / 2.0;
            ui.end_drag();
            let Ok(payload) = value.get::<String>() else {
                return false;
            };
            // Drawing again inside the drop would pull the row away from under it.
            let ui = ui.clone();
            let spot = spot2.clone();
            glib::idle_add_local_once(move || ui.drop_payload(&payload, &spot, below));
            true
        });
        widget.add_controller(target);
        #[cfg(debug_assertions)]
        {
            let (ui, name) = (self.clone(), widget.as_ref().widget_name().to_string());
            dev::register_target(
                &name,
                Rc::new(move |payload: &str, below: bool| ui.drop_payload(payload, &spot, below)),
            );
        }
    }

    /// Tasks in the order of the list on screen, for an action on a
    /// selection (spec/entities.md §9.3); ones not on screen go last, as given.
    pub(super) fn in_screen_order(&self, ids: &[String]) -> Vec<String> {
        screen_order(&self.rows.borrow(), ids)
    }

    /// The tasks a drag carries, top to bottom: the open ones of the selection
    /// (and the dragged one) when it is part of it, else just that one.
    fn dragged(&self, id: &str) -> Vec<String> {
        let selection = self.selection.borrow();
        if !selection.iter().any(|s| s == id) {
            return vec![id.to_string()];
        }
        let account = self.account.borrow();
        self.rows
            .borrow()
            .iter()
            .filter(|r| selection.contains(r))
            .filter(|r| r.as_str() == id || account.task(r).is_some_and(|t| t.is_open()))
            .cloned()
            .collect()
    }

    pub(super) fn drop_payload(self: &Rc<Self>, payload: &str, spot: &Spot, below: bool) {
        let (kind, id) = payload.split_once(':').unwrap_or(("", ""));
        let account = self.account.borrow().clone();
        let today = today();
        let ops = match (kind, spot) {
            ("task", spot) => {
                let moving = self.dragged(id);
                match spot {
                    Spot::Row { group, id: over } => {
                        if moving.contains(over) {
                            return;
                        }
                        let staying: Vec<&String> =
                            group.rows.iter().filter(|r| !moving.contains(r)).collect();
                        let Some(at) = staying.iter().position(|r| *r == over) else {
                            return;
                        };
                        edit::drop_tasks(&account, &today, &moving, group, if below { at + 1 } else { at })
                    }
                    Spot::GroupEnd(group) => {
                        let staying = group.rows.iter().filter(|r| !moving.contains(r)).count();
                        edit::drop_tasks(&account, &today, &moving, group, staying)
                    }
                    Spot::List(list) => match edit::list_target(list, &today) {
                        Some(target) => edit::move_tasks(&moving, &target),
                        None => return,
                    },
                    Spot::Project(project) => edit::move_tasks(
                        &moving,
                        &MoveTarget::Project {
                            project_id: project.clone(),
                            heading_id: None,
                        },
                    ),
                    Spot::Area(area) => edit::move_tasks(
                        &moving,
                        &MoveTarget::Area {
                            area_id: area.clone(),
                        },
                    ),
                    Spot::Item { .. } => return,
                }
            }
            ("project", Spot::Project(over)) if over != id => edit::drop_project(&account, id, over, below),
            ("project", Spot::Area(area)) => edit::project_into_area(&account, id, area),
            ("area", Spot::Area(over)) if over != id => edit::drop_area(&account, id, over, below),
            ("item", Spot::Item { task, item }) => {
                let Some((from_task, moved)) = id.split_once(':') else {
                    return;
                };
                if from_task != task || moved == item {
                    return;
                }
                let items = account.checklist_of(task);
                let others: Vec<&str> = items
                    .iter()
                    .map(|i| i.id.as_str())
                    .filter(|i| *i != moved)
                    .collect();
                let Some(at) = others.iter().position(|i| i == item) else {
                    return;
                };
                edit::move_item(&account, task, moved, if below { at + 1 } else { at })
            }
            _ => return,
        };
        self.write(ops);
    }
}

/// Every descendant whose widget name starts with `prefix`.
/// `ids` in the order of `rows` (the list on screen), the others after them
/// in the order given.
pub(super) fn screen_order(rows: &[String], ids: &[String]) -> Vec<String> {
    let mut ordered: Vec<String> = rows.iter().filter(|r| ids.contains(r)).cloned().collect();
    ordered.extend(ids.iter().filter(|id| !rows.contains(id)).cloned());
    ordered
}

/// The marks of a drag under `root`: the dimmed row and the drop markers.
pub(super) fn clear_drag_marks(root: &gtk::Widget) {
    for class in ["dragging", "drop-over"] {
        root.remove_css_class(class);
    }
    let mut child = root.first_child();
    while let Some(widget) = child {
        clear_drag_marks(&widget);
        child = widget.next_sibling();
    }
}

pub(super) fn collect_named(root: &gtk::Widget, prefix: &str, out: &mut Vec<gtk::Widget>) {
    let mut child = root.first_child();
    while let Some(widget) = child {
        if widget.widget_name().starts_with(prefix) {
            out.push(widget.clone());
        }
        collect_named(&widget, prefix, out);
        child = widget.next_sibling();
    }
}

#[cfg(test)]
mod tests {
    use super::screen_order;

    #[test]
    fn a_selection_is_handled_in_the_order_on_screen() {
        let rows: Vec<String> = ["a", "b", "c", "d"].map(String::from).to_vec();
        let picked: Vec<String> = ["d", "x", "b"].map(String::from).to_vec();
        assert_eq!(screen_order(&rows, &picked), ["b", "d", "x"]);
    }
}
