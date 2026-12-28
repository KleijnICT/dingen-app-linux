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
                    move |when, daypart, kept| {
                        let account = ui2.account.borrow().clone();
                        let ops = tasks2
                            .iter()
                            .filter_map(|t| account.task(t))
                            .map(|task| {
                                // Several to a later date: each keeps its own evening.
                                let part = if several {
                                    edit::daypart_for_each(kept, daypart, task.daypart.as_deref())
                                } else {
                                    daypart
                                };
                                edit::change_task(&task.id, edit::when_fields(when, part))
                            })
                            .collect::<Vec<_>>();
                        let count = ops.len();
                        ui2.write_selection(ops, Undone::Rescheduled, count);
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
            let count = task_ids.len();
            ui.write_selection(
                vec![Op::Act(Action::DeleteTasks { task_ids })],
                Undone::Deleted,
                count,
            );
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
        self.stop_edge();
        self.drop_mark.borrow_mut().take();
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

    /// Makes a widget a place to drop on. While something is dragged over
    /// it, a row shows a line where it would land (above or below it, as
    /// the web app's rows make room there); a heading or a sidebar item
    /// lights up as a whole.
    pub(super) fn drop_target(self: &Rc<Self>, widget: &impl IsA<gtk::Widget>, spot: Spot) {
        let target = gtk::DropTarget::new(glib::Type::STRING, gdk::DragAction::MOVE);
        let widget_ref = widget.as_ref().clone();
        let lined = matches!(spot, Spot::Row { .. } | Spot::Item { .. });
        let (ui, w) = (self.clone(), widget_ref.clone());
        target.connect_enter(move |_, _, y| {
            ui.mark_drop(Some((&w, drop_mark(lined, below(&w, y)))));
            gdk::DragAction::MOVE
        });
        let (ui, w) = (self.clone(), widget_ref.clone());
        target.connect_motion(move |_, _, y| {
            ui.mark_drop(Some((&w, drop_mark(lined, below(&w, y)))));
            gdk::DragAction::MOVE
        });
        let (ui, w) = (self.clone(), widget_ref.clone());
        target.connect_leave(move |_| ui.unmark_drop(&w));
        let (ui, spot2) = (self.clone(), spot.clone());
        target.connect_drop(move |_, value, _, y| {
            let below = below(&widget_ref, y);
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
        // Rows and headings in the list: also found from the space between
        // and below them (`gap_target`).
        if matches!(spot, Spot::Row { .. } | Spot::GroupEnd(_)) {
            self.drop_spots
                .borrow_mut()
                .push((widget.as_ref().downgrade(), spot.clone()));
        }
        #[cfg(debug_assertions)]
        {
            let (ui, name) = (self.clone(), widget.as_ref().widget_name().to_string());
            dev::register_target(
                &name,
                Rc::new(move |payload: &str, below: bool| ui.drop_payload(payload, &spot, below)),
            );
        }
    }

    /// The list takes a drop between its rows and below the last one too:
    /// it lands next to the nearest row (or in the group of the heading
    /// above), with the same line as on the row itself.
    pub(super) fn gap_target(self: &Rc<Self>, area: &gtk::Widget) {
        let target = gtk::DropTarget::new(glib::Type::STRING, gdk::DragAction::MOVE);
        let (ui, a) = (self.clone(), area.clone());
        let hover = move |y: f64| match ui.gap_spot(&a, y) {
            Some((widget, spot, below)) => {
                let lined = matches!(spot, Spot::Row { .. });
                ui.mark_drop(Some((&widget, drop_mark(lined, below))));
                gdk::DragAction::MOVE
            }
            None => {
                ui.mark_drop(None);
                gdk::DragAction::empty()
            }
        };
        let hover = Rc::new(hover);
        let h = hover.clone();
        target.connect_enter(move |_, _, y| h(y));
        target.connect_motion(move |_, _, y| hover(y));
        let ui = self.clone();
        target.connect_leave(move |_| ui.mark_drop(None));
        let (ui, a) = (self.clone(), area.clone());
        target.connect_drop(move |_, value, _, y| {
            let spot = ui.gap_spot(&a, y);
            ui.end_drag();
            let (Some((_, spot, below)), Ok(payload)) = (spot, value.get::<String>()) else {
                return false;
            };
            let ui = ui.clone();
            glib::idle_add_local_once(move || ui.drop_payload(&payload, &spot, below));
            true
        });
        area.add_controller(target);
        #[cfg(debug_assertions)]
        {
            let (ui, a) = (self.clone(), area.clone());
            dev::register_gap(
                area,
                Rc::new(move |payload: &str, y: f64| {
                    if let Some((_, spot, below)) = ui.gap_spot(&a, y) {
                        ui.drop_payload(payload, &spot, below);
                    }
                }),
            );
        }
    }

    /// The row or heading a drop at `y` (in `area`) belongs to, and whether
    /// it lands below it: after the nearest one above; before the first row
    /// of a group when just under its heading; before the first of all
    /// above everything.
    fn gap_spot(&self, area: &gtk::Widget, y: f64) -> Option<(gtk::Widget, Spot, bool)> {
        let mut places: Vec<(f32, gtk::Widget, Spot)> = self
            .drop_spots
            .borrow()
            .iter()
            .filter_map(|(w, spot)| {
                let w = w.upgrade()?;
                if !w.is_drawable() || !w.is_ancestor(area) {
                    return None;
                }
                let bounds = w.compute_bounds(area)?;
                Some((bounds.y(), w, spot.clone()))
            })
            .collect();
        places.sort_by(|a, b| a.0.total_cmp(&b.0));
        let y = y as f32;
        let Some(at) = places.iter().rposition(|p| p.0 <= y) else {
            let (_, w, spot) = places.into_iter().next()?;
            return Some((w, spot, false));
        };
        if let Spot::GroupEnd(group) = &places[at].2 {
            if let Some((_, w, Spot::Row { group: of, id })) = places.get(at + 1) {
                if Rc::ptr_eq(group, of) {
                    let spot = Spot::Row {
                        group: of.clone(),
                        id: id.clone(),
                    };
                    return Some((w.clone(), spot, false));
                }
            }
        }
        let (_, w, spot) = places.swap_remove(at);
        Some((w, spot, true))
    }

    /// Marks where a drop would land; one place at a time.
    fn mark_drop(&self, mark: Option<(&gtk::Widget, &'static str)>) {
        let mut marked = self.drop_mark.borrow_mut();
        if let (Some((old, class)), Some((new, to))) = (marked.as_ref(), mark) {
            if old == new && *class == to {
                return;
            }
        }
        if let Some((old, class)) = marked.take() {
            old.remove_css_class(class);
        }
        if let Some((widget, class)) = mark {
            widget.add_css_class(class);
            *marked = Some((widget.clone(), class));
        }
    }

    fn unmark_drop(&self, widget: &gtk::Widget) {
        let is_it = self.drop_mark.borrow().as_ref().is_some_and(|(w, _)| w == widget);
        if is_it {
            self.mark_drop(None);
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
        let mut question = None;
        // Tasks dragged: two or more show the notice with Undo.
        let mut moved = 0;
        let ops = match (kind, spot) {
            ("task", spot) => {
                let moving = self.dragged(id);
                moved = moving.len();
                if let Spot::Row { group, .. } | Spot::GroupEnd(group) = spot {
                    question = move_question(&account, &moving, group);
                }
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
        match question {
            Some(question) => self.ask_to_move(&question, ops, moved),
            None => {
                self.write_selection(ops, Undone::Moved, moved);
                // It shows where it landed at once, not when the worker is done.
                self.render();
            }
        }
    }

    /// A drop that would put tasks in another project or area asks first
    /// (decided 3 Dec 2026, D1); Cancel leaves them where they were.
    fn ask_to_move(self: &Rc<Self>, question: &str, ops: Vec<Op>, moved: usize) {
        let dialog = adw::AlertDialog::new(Some(question), None);
        dialog.add_responses(&[("cancel", tr("Cancel")), ("move", tr("Move"))]);
        dialog.set_response_appearance("move", adw::ResponseAppearance::Suggested);
        dialog.set_default_response(Some("move"));
        dialog.set_close_response("cancel");
        dialog.set_widget_name("dialog:move");
        let ui = self.clone();
        dialog.connect_response(None, move |_, response| {
            if response == "move" {
                ui.write_selection(ops.clone(), Undone::Moved, moved);
                ui.render();
            }
        });
        dialog.present(Some(&self.window));
        #[cfg(debug_assertions)]
        dev::register_dialog(&dialog);
    }
}

/// Whether a task is in the project or area of a group already.
type InIt = Box<dyn Fn(&dingen_core::model::Task) -> bool>;

/// The question for tasks dropped in a group of another project or area:
/// `None` when the group is no project or area, or every task that comes
/// from elsewhere is in it already (then the drop only changes an order or
/// the evening).
fn move_question(account: &Account, moving: &[String], group: &Group) -> Option<String> {
    let (place, in_it): (String, InIt) = match group.target.as_ref()? {
        MoveTarget::Project { project_id, .. } => {
            let title = account
                .project(project_id)
                .map(|p| p.title.as_str())
                .unwrap_or("");
            let id = project_id.clone();
            (
                title_or(title, "New project"),
                Box::new(move |t: &dingen_core::model::Task| t.project_id.as_deref() == Some(id.as_str())),
            )
        }
        MoveTarget::Area { area_id } => {
            let title = account.area(area_id).map(|a| a.title.as_str()).unwrap_or("");
            let id = area_id.clone();
            (
                title_or(title, "New area"),
                Box::new(move |t: &dingen_core::model::Task| {
                    t.project_id.is_none() && t.area_id.as_deref() == Some(id.as_str())
                }),
            )
        }
        MoveTarget::None => (
            String::new(),
            Box::new(|t: &dingen_core::model::Task| t.project_id.is_none() && t.area_id.is_none()),
        ),
        MoveTarget::When { .. } => return None,
    };
    let out = matches!(group.target, Some(MoveTarget::None));
    let leaving: Vec<&dingen_core::model::Task> = moving
        .iter()
        .filter(|id| !group.rows.contains(id))
        .filter_map(|id| account.task(id))
        .filter(|t| !in_it(t))
        .collect();
    // The words are the web app's (spec/entities.md §11, "Dropping on
    // another group").
    let question = match (leaving.as_slice(), out) {
        ([], _) => return None,
        ([task], false) if moving.len() == 1 => {
            tr("Move \"{task}\" to {target}?").replace("{task}", &title_or(&task.title, "Untitled"))
        }
        ([task], true) if moving.len() == 1 => tr("Move \"{task}\" out of its project or area?")
            .replace("{task}", &title_or(&task.title, "Untitled")),
        (_, false) => tr("Move {n} tasks to {target}?").replace("{n}", &moving.len().to_string()),
        (_, true) => {
            tr("Move {n} tasks out of their project or area?").replace("{n}", &moving.len().to_string())
        }
    };
    Some(question.replace("{target}", &place))
}

/// Whether a drop at `y` on `widget` lands below it.
fn below(widget: &gtk::Widget, y: f64) -> bool {
    y > f64::from(widget.height()) / 2.0
}

/// The mark of a place to drop: a line above or below a row, or the whole
/// of a heading or a sidebar item.
fn drop_mark(lined: bool, below: bool) -> &'static str {
    match (lined, below) {
        (false, _) => "drop-over",
        (true, false) => "drop-before",
        (true, true) => "drop-after",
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
    for class in ["dragging", "drop-over", "drop-before", "drop-after"] {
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
    use super::{move_question, screen_order};
    use crate::edit::Group;
    use crate::edit::OrderField;
    use dingen_core::actions::MoveTarget;
    use dingen_core::model::Account;
    use serde_json::json;

    fn account() -> Account {
        let now = "2026-12-03T10:00:00.000Z";
        let mut account = Account::default();
        let mut add = |kind: &str, id: &str, fields: serde_json::Value| {
            let fields = fields.as_object().cloned().unwrap();
            let entity = dingen_core::entities::new_entity(kind, id, now, &fields).unwrap();
            account.add(kind, &entity);
        };
        add("area", "A", json!({ "title": "Home" }));
        add("project", "P", json!({ "title": "Website" }));
        add(
            "task",
            "t1",
            json!({ "title": "Water the plants", "areaId": "A" }),
        );
        add("task", "t2", json!({ "title": "", "projectId": "P" }));
        add("task", "t3", json!({ "title": "Homepage", "projectId": "P" }));
        account
    }

    fn group(target: MoveTarget, rows: &[&str]) -> Group {
        Group {
            target: Some(target),
            order_field: OrderField::Order,
            daypart: None,
            rows: rows.iter().map(|r| r.to_string()).collect(),
        }
    }

    #[test]
    fn a_drop_in_another_project_or_area_asks_first() {
        let account = account();
        let ids = |ids: &[&str]| ids.iter().map(|i| i.to_string()).collect::<Vec<_>>();
        let website = group(
            MoveTarget::Project {
                project_id: "P".into(),
                heading_id: None,
            },
            &["t3"],
        );
        assert_eq!(
            move_question(&account, &ids(&["t1"]), &website).as_deref(),
            Some("Move \"Water the plants\" to Website?")
        );
        // Its own project (another group of it, as under This Evening): no question.
        assert_eq!(move_question(&account, &ids(&["t2"]), &website), None);
        // A selection asks once, for all of it.
        assert_eq!(
            move_question(&account, &ids(&["t1", "t2"]), &website).as_deref(),
            Some("Move 2 tasks to Website?")
        );
        let home = group(MoveTarget::Area { area_id: "A".into() }, &["t1"]);
        assert_eq!(
            move_question(&account, &ids(&["t2"]), &home).as_deref(),
            Some("Move \"Untitled\" to Home?")
        );
        let loose = group(MoveTarget::None, &[]);
        assert_eq!(
            move_question(&account, &ids(&["t3"]), &loose).as_deref(),
            Some("Move \"Homepage\" out of its project or area?")
        );
        // A group that only plans a day or the evening never asks.
        let day = group(
            MoveTarget::When {
                when: dingen_core::model::When::Anytime,
                daypart: None,
            },
            &[],
        );
        assert_eq!(move_question(&account, &ids(&["t3"]), &day), None);
    }

    #[test]
    fn a_selection_is_handled_in_the_order_on_screen() {
        let rows: Vec<String> = ["a", "b", "c", "d"].map(String::from).to_vec();
        let picked: Vec<String> = ["d", "x", "b"].map(String::from).to_vec();
        assert_eq!(screen_order(&rows, &picked), ["b", "d", "x"]);
    }
}
