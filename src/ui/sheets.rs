//! Sheets: the one surface for every menu and popover (DESIGN.md), and what
//! goes in them: menus with a question before a dangerous choice, the When
//! picker, dates, the list a task can move to.

use super::*;
use crate::edit::{self, Op};
use dingen_core::actions::MoveTarget;

/// What the When picker does with a choice: the when and the daypart.
/// The last argument says whether the daypart was kept from the task (a later
/// date) rather than chosen (Today, This Evening, the Evening switch): with
/// several tasks, a kept one is each task's own.
type WhenChange = Rc<dyn Fn(&When, Option<&str>, bool)>;

/// What a menu offers.
pub(super) enum MenuItem {
    /// Does something at once, or after a question.
    Action {
        label: &'static str,
        icon: &'static str,
        danger: bool,
        /// The key that does the same outside the menu.
        shortcut: Option<&'static str>,
        /// The question first, in the user's language.
        confirm: Option<String>,
        run: Rc<dyn Fn()>,
    },
    /// Opens a panel in place of the menu (When, Move, Tags, …).
    Panel {
        label: &'static str,
        icon: &'static str,
        build: Rc<dyn Fn(&gtk::Popover) -> gtk::Widget>,
    },
}

impl MenuItem {
    pub(super) fn action(label: &'static str, icon: &'static str, run: impl Fn() + 'static) -> MenuItem {
        MenuItem::Action {
            label,
            icon,
            danger: false,
            shortcut: None,
            confirm: None,
            run: Rc::new(run),
        }
    }

    /// A dangerous action that asks first.
    pub(super) fn danger(
        label: &'static str,
        question: &'static str,
        shortcut: Option<&'static str>,
        run: impl Fn() + 'static,
    ) -> MenuItem {
        MenuItem::Action {
            label,
            icon: "trash",
            danger: true,
            shortcut,
            confirm: Some(tr(question).to_string()),
            run: Rc::new(run),
        }
    }

    pub(super) fn panel(
        label: &'static str,
        icon: &'static str,
        build: impl Fn(&gtk::Popover) -> gtk::Widget + 'static,
    ) -> MenuItem {
        MenuItem::Panel {
            label,
            icon,
            build: Rc::new(build),
        }
    }
}

/// A row in a menu: an icon, a label and maybe a key.
pub(super) fn menu_row(palette: &Palette, icon_name: &str, text: &str, danger: bool) -> gtk::Button {
    let content = row_box(10);
    let color = if danger {
        palette.get("red")
    } else {
        palette.get("muted")
    };
    content.append(&icon(icon_name, color, 16));
    let name = label(text, &["menu-label"]);
    name.set_hexpand(true);
    content.append(&name);
    let button = gtk::Button::new();
    button.set_child(Some(&content));
    button.add_css_class("menu-item");
    if danger {
        button.add_css_class("danger");
    }
    button
}

/// A chip: a small rounded choice, filled when it is the current one.
pub(super) fn chip(text: &str, active: bool, small: bool) -> gtk::Button {
    let button = gtk::Button::with_label(text);
    button.add_css_class("chip");
    if small {
        button.add_css_class("small");
    }
    if active {
        button.add_css_class("active");
    }
    button
}

/// Chips that wrap onto more lines.
pub(super) fn chip_row() -> super::wrap::Wrap {
    let wrap = super::wrap::Wrap::default();
    wrap.add_css_class("chips");
    wrap
}

/// A heading inside a sheet.
pub(super) fn sheet_heading(text: &str) -> gtk::Label {
    label(text, &["sheet-heading"])
}

/// A date as a button that opens a calendar. `limit` keeps the choice on or
/// after (`Some(true)`) or on or before (`Some(false)`) a day.
pub(super) fn date_button(
    ui: &Rc<Ui>,
    date: Option<&str>,
    empty: &str,
    name: &str,
    classes: &[&str],
    pick: impl Fn(String) + 'static,
) -> gtk::MenuButton {
    let today = today();
    let text = date
        .map(|d| date_words(d, &today))
        .unwrap_or_else(|| empty.to_string());
    let shown = label(&text, &["field-button-text"]);
    let current = date.map(str::to_string);
    let pick = Rc::new(pick);
    let button = ui.sheet_button(&shown, None, classes, name, move |popover| {
        let calendar = gtk::Calendar::new();
        a11y::name(&calendar, tr("Pick a date"));
        calendar.add_css_class("date-picker");
        if let Some(day) = current.as_deref().and_then(local_date) {
            calendar.select_day(&day);
        }
        let (pick, popover) = (pick.clone(), popover.clone());
        calendar.connect_day_selected(move |calendar| {
            if let Ok(text) = calendar.date().format("%Y-%m-%d") {
                pick(text.to_string());
            }
            popover.popdown();
        });
        calendar.upcast()
    });
    button
}

impl Ui {
    /// A button that opens a sheet whose content is made when it opens, so
    /// it shows the data as it is then. While a sheet is open the window is
    /// not redrawn (that would close it); it is once the sheet closes.
    pub(super) fn sheet_button(
        self: &Rc<Self>,
        child: &impl IsA<gtk::Widget>,
        tooltip: Option<&str>,
        classes: &[&str],
        name: &str,
        build: impl Fn(&gtk::Popover) -> gtk::Widget + 'static,
    ) -> gtk::MenuButton {
        let button = gtk::MenuButton::new();
        button.set_child(Some(child));
        button.set_has_frame(false);
        a11y::tip(&button, tooltip);
        button.set_widget_name(name);
        for class in classes {
            button.add_css_class(class);
        }
        let popover = self.sheet();
        button.set_popover(Some(&popover));
        button.set_create_popup_func(move |button| {
            if let Some(popover) = button.popover() {
                let content = build(&popover);
                popover.set_child(Some(&content));
            }
        });
        button
    }

    /// An empty sheet; it keeps the window from redrawing while it is open.
    pub(super) fn sheet(self: &Rc<Self>) -> gtk::Popover {
        let popover = gtk::Popover::new();
        popover.add_css_class("sheet");
        popover.set_has_arrow(false);
        #[cfg(debug_assertions)]
        if std::env::var_os("DINGEN_DO").is_some() {
            // A popover that hides itself is closed at once by the compositor
            // on a window without the focus (see dev.rs).
            popover.set_autohide(false);
        }
        let ui = self.clone();
        popover.connect_show(move |_| ui.sheets_open.set(ui.sheets_open.get() + 1));
        let ui = self.clone();
        popover.connect_closed(move |_| {
            ui.sheets_open.set(ui.sheets_open.get().saturating_sub(1));
            if ui.sheets_open.get() == 0 && ui.dirty.get() {
                let ui = ui.clone();
                glib::idle_add_local_once(move || ui.render());
            }
        });
        popover
    }

    /// The "…" menu.
    pub(super) fn more_menu(
        self: &Rc<Self>,
        tooltip: &'static str,
        name: &str,
        items: Vec<MenuItem>,
    ) -> gtk::MenuButton {
        let items = Rc::new(items);
        let ui = self.clone();
        let image = icon("ellipsis", self.palette().get("muted"), 16);
        self.sheet_button(
            &image,
            Some(tr(tooltip)),
            &["icon-button"],
            name,
            move |popover| ui.menu_content(popover, &items),
        )
    }

    pub(super) fn menu_content(
        self: &Rc<Self>,
        popover: &gtk::Popover,
        items: &Rc<Vec<MenuItem>>,
    ) -> gtk::Widget {
        let palette = self.palette();
        let list = column(0);
        list.set_width_request(248);
        for (index, item) in items.iter().enumerate() {
            match item {
                MenuItem::Action {
                    label: text,
                    icon: name,
                    danger,
                    shortcut,
                    confirm,
                    run,
                } => {
                    let text: &'static str = text;
                    let row = menu_row(&palette, name, tr(text), *danger);
                    if let Some(key) = shortcut {
                        if let Some(content) = row.child().and_downcast::<gtk::Box>() {
                            content.append(&label(key, &["menu-kbd"]));
                        }
                    }
                    let (popover, run, confirm, items, ui) = (
                        popover.clone(),
                        run.clone(),
                        confirm.clone(),
                        items.clone(),
                        self.clone(),
                    );
                    row.connect_clicked(move |_| match &confirm {
                        Some(question) => {
                            let content = ui.question(&popover, question, tr(text), run.clone(), &items);
                            popover.set_child(Some(&content));
                        }
                        None => {
                            popover.popdown();
                            run();
                        }
                    });
                    list.append(&row);
                }
                MenuItem::Panel {
                    label: text,
                    icon: name,
                    build,
                } => {
                    let text: &'static str = text;
                    let row = menu_row(&palette, name, tr(text), false);
                    row.append_chevron(&palette);
                    let (popover, build, items, ui) =
                        (popover.clone(), build.clone(), items.clone(), self.clone());
                    row.connect_clicked(move |_| {
                        let page = column(4);
                        let back = menu_row(&ui.palette(), "chevron-left", tr(text), false);
                        back.add_css_class("menu-back");
                        let (popover2, items2, ui2) = (popover.clone(), items.clone(), ui.clone());
                        back.connect_clicked(move |_| {
                            let content = ui2.menu_content(&popover2, &items2);
                            popover2.set_child(Some(&content));
                        });
                        page.append(&back);
                        page.append(&build(&popover));
                        popover.set_child(Some(&page));
                    });
                    list.append(&row);
                }
            }
            let _ = index;
        }
        list.upcast()
    }

    /// The question before a dangerous choice, in the sheet itself.
    fn question(
        self: &Rc<Self>,
        popover: &gtk::Popover,
        question: &str,
        action: &str,
        run: Rc<dyn Fn()>,
        items: &Rc<Vec<MenuItem>>,
    ) -> gtk::Widget {
        let page = column(4);
        page.set_width_request(248);
        let text = label(question, &["menu-question"]);
        text.set_wrap(true);
        text.set_max_width_chars(30);
        page.append(&text);
        let buttons = row_box(8);
        buttons.set_halign(gtk::Align::End);
        let cancel = gtk::Button::with_label(tr("Cancel"));
        cancel.add_css_class("button-quiet");
        let (popover2, items, ui) = (popover.clone(), items.clone(), self.clone());
        cancel.connect_clicked(move |_| {
            let content = ui.menu_content(&popover2, &items);
            popover2.set_child(Some(&content));
        });
        let go = gtk::Button::with_label(action);
        go.add_css_class("button-danger");
        let popover = popover.clone();
        go.connect_clicked(move |_| {
            popover.popdown();
            run();
        });
        buttons.append(&cancel);
        buttons.append(&go);
        page.append(&buttons);
        page.upcast()
    }

    /// The one way to plan: Inbox, Today, This Evening, Tomorrow, Next week,
    /// Anytime, Someday or a date; under a later date a switch for its
    /// evening (entities.md §6.2). It keeps its own
    /// state, as the window is not redrawn while it is open.
    pub(super) fn when_picker(
        self: &Rc<Self>,
        popover: &gtk::Popover,
        when: When,
        daypart: Option<String>,
        for_project: bool,
        change: impl Fn(&When, Option<&str>, bool) + 'static,
    ) -> gtk::Widget {
        let state = Rc::new(RefCell::new((when, daypart)));
        let change: WhenChange = Rc::new(change);
        let root = column(4);
        root.add_css_class("when-picker");
        root.set_width_request(264);
        fill_when_picker(
            &root,
            popover,
            &state,
            for_project,
            &change,
            &Rc::new(self.palette()),
        );
        root.upcast()
    }

    /// Every place a task can go: nowhere, a loose project, an area and its
    /// projects; with `headings`, the headings of the task's own project.
    pub(super) fn move_list(
        self: &Rc<Self>,
        popover: &gtk::Popover,
        tasks: Vec<String>,
        headings: bool,
    ) -> gtk::Widget {
        let account = self.account.borrow();
        let palette = self.palette();
        let containers = views::containers(&account);
        let Some(first) = tasks.first().and_then(|id| account.task(id)) else {
            return column(0).upcast();
        };
        let place = |t: &Task| match (&t.project_id, &t.area_id) {
            (Some(p), _) => format!("project:{p}"),
            (None, Some(a)) => format!("area:{a}"),
            _ => "none".to_string(),
        };
        let current = tasks
            .iter()
            .filter_map(|id| account.task(id))
            .all(|t| place(t) == place(first))
            .then(|| place(first));
        let list = column(0);
        list.add_css_class("move-list");
        let item =
            |key: String, text: &str, image: gtk::Widget, target: MoveTarget, depth: i32, pressed: bool| {
                let content = row_box(8);
                content.append(&image);
                let name = label(text, &[]);
                name.set_ellipsize(pango::EllipsizeMode::End);
                content.append(&name);
                let button = gtk::Button::new();
                button.set_child(Some(&content));
                button.add_css_class("move-item");
                button.set_widget_name(&format!("move:{key}"));
                if depth > 0 {
                    content.set_margin_start(depth * 22);
                }
                if pressed {
                    button.add_css_class("pressed");
                }
                let (ui, tasks, popover) = (self.clone(), tasks.clone(), popover.clone());
                button.connect_clicked(move |_| {
                    ui.write_selection(edit::move_tasks(&tasks, &target), Undone::Moved, tasks.len());
                    popover.popdown();
                });
                list.append(&button);
            };
        let none = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        none.add_css_class("move-none");
        none.set_valign(gtk::Align::Center);
        item(
            "none".into(),
            tr("No project or area"),
            none.upcast(),
            MoveTarget::None,
            0,
            current.as_deref() == Some("none"),
        );
        let project_items = |id: &str, depth: i32| {
            let Some(project) = account.project(id) else {
                return;
            };
            let progress = containers.progress_by_project.get(id).copied().unwrap_or(0.0);
            let pie = progress_pie(progress, palette.get("accent"), project.when == When::Someday);
            let own = first.project_id.as_deref() == Some(id);
            let project_headings: Vec<&dingen_core::model::Heading> = if headings && own {
                containers
                    .headings_by_project
                    .get(id)
                    .into_iter()
                    .flatten()
                    .filter_map(|h| account.headings.iter().find(|x| &x.id == h))
                    .collect()
            } else {
                vec![]
            };
            let key = format!("project:{id}");
            let pressed = current.as_deref() == Some(key.as_str())
                && (project_headings.is_empty() || first.heading_id.is_none());
            item(
                key,
                &title_or(&project.title, "New project"),
                pie.upcast(),
                MoveTarget::Project {
                    project_id: id.to_string(),
                    heading_id: None,
                },
                depth,
                pressed,
            );
            for heading in project_headings {
                item(
                    format!("heading:{}", heading.id),
                    &title_or(&heading.title, "New heading"),
                    icon("corner-down-right", palette.get("muted"), 14).upcast(),
                    MoveTarget::Project {
                        project_id: id.to_string(),
                        heading_id: Some(heading.id.clone()),
                    },
                    depth + 1,
                    first.heading_id.as_deref() == Some(heading.id.as_str()),
                );
            }
        };
        for id in &containers.loose_projects {
            project_items(id, 0);
        }
        for area_id in &containers.areas {
            let Some(area) = account.area(area_id) else {
                continue;
            };
            let color = palette.area(area.color.as_deref()).to_string();
            let key = format!("area:{area_id}");
            item(
                key.clone(),
                &title_or(&area.title, "New area"),
                area_icon(area.icon.as_deref(), &color, 16).upcast(),
                MoveTarget::Area {
                    area_id: area_id.clone(),
                },
                0,
                current.as_deref() == Some(key.as_str()),
            );
            for id in containers.projects_by_area.get(area_id).into_iter().flatten() {
                project_items(id, 1);
            }
        }
        let scroll = gtk::ScrolledWindow::builder()
            .hscrollbar_policy(gtk::PolicyType::Never)
            .propagate_natural_height(true)
            .max_content_height(420)
            .child(&list)
            .build();
        scroll.set_width_request(264);
        scroll.upcast()
    }

    /// Writes operations to the replica; the window is redrawn when the
    /// worker has them.
    pub(super) fn write(&self, ops: Vec<Op>) {
        self.write_with(ops, None);
    }

    /// An action on the selection (complete, delete, move, When): with two
    /// or more tasks it shows the notice with Undo (spec/entities.md §11).
    pub(super) fn write_selection(&self, ops: Vec<Op>, kind: Undone, count: usize) {
        self.write_with(ops, Undoable::of(kind, count));
    }

    fn write_with(&self, ops: Vec<Op>, undo: Option<Undoable>) {
        // Every edit of the user in the app comes through here (sync never
        // does): a completing one sounds, once (spec/entities.md §11).
        // Ticking a checklist item sounds higher; one sound per edit. Which
        // one is decided on the account before the edit; the edit is sent
        // first, and the sound never waits (src/sound.rs): a broken output
        // costs the sound, not the edit or the window.
        let account = self.account.borrow();
        let completes = edit::completes(&account, &ops);
        let ticks = !completes && edit::ticks_item(&account, &ops);
        drop(account);
        self.send_write(ops, undo);
        if completes {
            crate::sound::completed();
        } else if ticks {
            crate::sound::item_ticked();
        }
    }

    /// An edit that does not sound: Mark as done in a reminder's
    /// notification (decided 2 Dec 2026: the sound is for the app's own
    /// controls, not for a notification outside it).
    pub(super) fn write_without_sound(&self, ops: Vec<Op>) {
        self.send_write(ops, None);
    }

    fn send_write(&self, ops: Vec<Op>, undo: Option<Undoable>) {
        // Something new shows at once, before the worker sends it back.
        for op in &ops {
            if let Op::Create {
                entity_type,
                id,
                fields,
            } = op
            {
                let now = dingen_core::dates::instant_from_ms(dingen_core::hlc::wall_now());
                if let Some(entity) = dingen_core::entities::new_entity(entity_type, id, &now, fields) {
                    self.account.borrow_mut().add(entity_type, &entity);
                    self.made.borrow_mut().push((entity_type, entity));
                }
            }
        }
        if !ops.is_empty() {
            // Changed fields show at once too; the account the worker sends
            // back confirms them (`unconfirmed`).
            let seq = self.writes_sent.get() + 1;
            self.writes_sent.set(seq);
            let now = dingen_core::dates::instant_from_ms(dingen_core::hlc::wall_now());
            let changes = edit::field_changes(&self.account.borrow(), &today(), &now, &ops);
            for (entity_type, id, fields) in changes {
                self.account.borrow_mut().change(&entity_type, &id, &fields);
                self.unconfirmed.borrow_mut().push((seq, entity_type, id, fields));
            }
            self.send(Command::Write {
                ops,
                today: today(),
                undo,
            });
        }
    }
}

/// The title of something, or what it is called while it has none.
pub(super) fn title_or(title: &str, untitled: &'static str) -> String {
    if title.trim().is_empty() {
        tr(untitled).to_string()
    } else {
        title.to_string()
    }
}

fn fill_when_picker(
    root: &gtk::Box,
    popover: &gtk::Popover,
    state: &Rc<RefCell<(When, Option<String>)>>,
    for_project: bool,
    change: &WhenChange,
    palette: &Rc<Palette>,
) {
    clear(root);
    let today = today();
    let (when, daypart) = state.borrow().clone();
    root.append(&sheet_heading(tr("When")));
    let chips = chip_row();
    let choices = edit::when_choices(&when, daypart.as_deref(), &today, for_project);
    for choice in choices.clone() {
        let button = chip(tr(choice.key), choice.active, false);
        button.set_widget_name(&format!("when:{}", choice.key));
        if choice.key == "This Evening" {
            prepend_moon(&button, palette);
        }
        let (root2, popover2, state2, change2, palette2) = (
            root.clone(),
            popover.clone(),
            state.clone(),
            change.clone(),
            palette.clone(),
        );
        button.connect_clicked(move |_| {
            // A later date keeps the task's own evening.
            let part = match choice.daypart {
                Some(part) => part.map(str::to_string),
                None => state2.borrow().1.clone(),
            };
            change2(&choice.when, part.as_deref(), choice.daypart.is_none());
            *state2.borrow_mut() = (choice.when.clone(), part);
            if choice.close {
                popover2.popdown();
            } else {
                fill_when_picker(&root2, &popover2, &state2, for_project, &change2, &palette2);
            }
        });
        chips.append(&button);
    }
    // Any other day, from a calendar.
    let date = when.date().map(str::to_string);
    let other = date
        .as_deref()
        .filter(|_| !choices.iter().any(|c| c.active))
        .map(|d| short_date(d, &today));
    let pick = chip(
        other.as_deref().unwrap_or(tr("Pick a date")),
        other.is_some(),
        false,
    );
    pick.set_widget_name("when:date");
    chips.append(&pick);
    root.append(&chips);
    let calendar = gtk::Calendar::new();
    a11y::name(&calendar, tr("Pick a date"));
    calendar.add_css_class("date-picker");
    if let Some(day) = date.as_deref().and_then(local_date) {
        calendar.select_day(&day);
    }
    let revealer = gtk::Revealer::builder()
        .child(&calendar)
        .reveal_child(false)
        .transition_type(gtk::RevealerTransitionType::SlideDown)
        .build();
    root.append(&revealer);
    let shown = revealer.clone();
    pick.connect_clicked(move |_| shown.set_reveal_child(!shown.reveals_child()));
    let (root2, popover2, state2, change2, palette2) = (
        root.clone(),
        popover.clone(),
        state.clone(),
        change.clone(),
        palette.clone(),
    );
    let today2 = today.clone();
    calendar.connect_day_selected(move |calendar| {
        let Ok(text) = calendar.date().format("%Y-%m-%d") else {
            return;
        };
        let picked = text.to_string();
        // A later day keeps the evening; today from the calendar is plain Today.
        let later = picked.as_str() > today2.as_str();
        let part = if later { state2.borrow().1.clone() } else { None };
        let choice = When::Date(picked);
        change2(&choice, part.as_deref(), later);
        *state2.borrow_mut() = (choice, part);
        if for_project || !later {
            popover2.popdown();
        } else {
            fill_when_picker(&root2, &popover2, &state2, for_project, &change2, &palette2);
        }
    });
    // Under a later date, one switch plans the task for that evening.
    if !for_project && date.as_deref().is_some_and(|d| d > today.as_str()) {
        let evening = dingen_core::misc::evening_only(daypart.as_deref()).is_some();
        let switch = chip(tr("Evening"), evening, true);
        switch.set_widget_name("when:evening-switch");
        prepend_moon(&switch, palette);
        let parts = chip_row();
        let (popover2, state2, change2) = (popover.clone(), state.clone(), change.clone());
        switch.connect_clicked(move |_| {
            let when = state2.borrow().0.clone();
            let part = (!evening).then_some("evening");
            change2(&when, part, false);
            state2.borrow_mut().1 = part.map(str::to_string);
            popover2.popdown();
        });
        parts.append(&switch);
        root.append(&parts);
    }
}

/// The evening's moon before the words of a chip.
fn prepend_moon(button: &gtk::Button, palette: &Palette) {
    let Some(text) = button.label() else {
        return;
    };
    let content = row_box(5);
    content.append(&icon("moon", palette.get("evening"), 13));
    content.append(&label(&text, &[]));
    button.set_child(Some(&content));
}

/// A chevron at the end of a menu row that opens a panel.
trait Chevron {
    fn append_chevron(&self, palette: &Palette);
}

impl Chevron for gtk::Button {
    fn append_chevron(&self, palette: &Palette) {
        if let Some(content) = self.child().and_downcast::<gtk::Box>() {
            content.append(&icon("chevron-right", palette.get("muted"), 14));
        }
    }
}
