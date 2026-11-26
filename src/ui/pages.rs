//! The content column: one page per list, project or area, and the page's
//! buttons in the content head.

use super::rows::Spot;
use super::sheets::{chip_row, title_or, MenuItem};
use super::*;
use crate::edit::{self, Group, Op, OrderField};
use dingen_core::actions::{Action, MoveTarget};
use serde_json::json;

/// The area icons, in the web app's order.
const AREA_ICONS: [&str; 48] = [
    "home",
    "briefcase",
    "building",
    "heart",
    "heart-pulse",
    "dumbbell",
    "wrench",
    "hammer",
    "server",
    "cpu",
    "bot",
    "code",
    "laptop",
    "wallet",
    "piggy-bank",
    "bitcoin",
    "landmark",
    "receipt",
    "book-open",
    "graduation-cap",
    "pen-line",
    "palette",
    "camera",
    "music",
    "gamepad",
    "plane",
    "car",
    "bike",
    "trees",
    "sprout",
    "sun",
    "dog",
    "baby",
    "users",
    "shopping-cart",
    "utensils",
    "coffee",
    "gift",
    "calendar",
    "clipboard-list",
    "folder",
    "archive",
    "globe",
    "zap",
    "shield",
    "lightbulb",
    "star",
    "flag",
];

const AREA_COLORS: [&str; 10] = [
    "gray", "red", "orange", "yellow", "green", "mint", "blue", "indigo", "purple", "pink",
];

/// A text that saves when Enter is pressed or the focus leaves it; Escape
/// takes back what was typed.
pub(super) fn inline_entry(
    name: &str,
    value: &str,
    placeholder: &str,
    classes: &[&str],
    commit: impl Fn(String) + 'static,
) -> gtk::Entry {
    let entry = gtk::Entry::new();
    entry.set_widget_name(name);
    entry.set_text(value);
    entry.set_placeholder_text(Some(placeholder));
    entry.set_has_frame(false);
    for class in classes {
        entry.add_css_class(class);
    }
    let commit = Rc::new(commit);
    let saved = Rc::new(RefCell::new(value.to_string()));
    let (c, s) = (commit.clone(), saved.clone());
    let save = move |entry: &gtk::Entry| {
        let text = entry.text().to_string();
        if *s.borrow() != text {
            *s.borrow_mut() = text.clone();
            c(text);
        }
    };
    let on_enter = save.clone();
    entry.connect_activate(move |entry| on_enter(entry));
    let focus = gtk::EventControllerFocus::new();
    let (field, on_leave) = (entry.clone(), save);
    focus.connect_leave(move |_| on_leave(&field));
    entry.add_controller(focus);
    let keys = gtk::EventControllerKey::new();
    let (field, s) = (entry.clone(), saved);
    keys.connect_key_pressed(move |_, key, _, _| {
        if key == gtk::gdk::Key::Escape && field.text() != *s.borrow() {
            field.set_text(&s.borrow());
            return glib::Propagation::Stop;
        }
        glib::Propagation::Proceed
    });
    entry.add_controller(keys);
    entry
}

/// Notes: text over several lines that saves when the focus leaves it.
pub(super) fn notes_view(
    name: &str,
    value: &str,
    placeholder: &str,
    commit: impl Fn(String) + 'static,
) -> gtk::Widget {
    let view = gtk::TextView::new();
    view.set_widget_name(name);
    view.set_wrap_mode(gtk::WrapMode::WordChar);
    view.add_css_class("notes");
    settle_height(&view);
    view.buffer().set_text(value);
    let hint = label(placeholder, &["notes-hint"]);
    hint.set_can_target(false);
    hint.set_valign(gtk::Align::Start);
    hint.set_visible(value.is_empty());
    let overlay = gtk::Overlay::new();
    overlay.set_child(Some(&view));
    overlay.add_overlay(&hint);
    let shown = hint.clone();
    view.buffer()
        .connect_changed(move |buffer| shown.set_visible(buffer.char_count() == 0));
    let saved = RefCell::new(value.to_string());
    let focus = gtk::EventControllerFocus::new();
    let field = view.clone();
    focus.connect_leave(move |_| {
        let buffer = field.buffer();
        let (start, end) = buffer.bounds();
        let text = buffer.text(&start, &end, false).to_string();
        if *saved.borrow() != text {
            *saved.borrow_mut() = text.clone();
            commit(text);
        }
    });
    view.add_controller(focus);
    overlay.upcast()
}

impl Ui {
    /// Where a task lives, for the second line of its row.
    pub(super) fn place_of(account: &Account, task: &Task) -> Option<String> {
        if let Some(project) = task.project_id.as_deref().and_then(|id| account.project(id)) {
            return Some(title_or(&project.title, "New project"));
        }
        task.area_id
            .as_deref()
            .and_then(|id| account.area(id))
            .map(|a| title_or(&a.title, "New area"))
    }

    pub(super) fn heading(&self, text: &str, rule: bool, total: Option<i64>) -> gtk::Box {
        let heading = row_box(8);
        heading.add_css_class("section-heading");
        if rule {
            heading.add_css_class("rule");
        }
        let title = label(text, &[]);
        title.set_hexpand(true);
        heading.append(&title);
        if let Some(minutes) = total.filter(|m| *m > 0) {
            heading.append(&label(
                &misc::format_duration(minutes, hour_unit()),
                &["section-total"],
            ));
        }
        heading
    }

    pub(super) fn empty_state(&self, title: &'static str, text: &'static str) {
        let state = column(4);
        state.add_css_class("empty-state");
        state.append(&label(tr(title), &["empty-title"]));
        let sentence = label(tr(text), &["empty-text"]);
        sentence.set_wrap(true);
        flexible(&sentence);
        state.append(&sentence);
        self.content.append(&state);
    }

    /// The rows of a group of tasks that can be reordered and dropped into.
    #[allow(clippy::too_many_arguments)]
    fn group(
        self: &Rc<Self>,
        account: &Account,
        containers: &Containers,
        today: &str,
        tasks: &[&Task],
        target: Option<MoveTarget>,
        order_field: OrderField,
        daypart: Option<Option<String>>,
        place: bool,
        date: bool,
    ) -> Rc<Group> {
        let group = Rc::new(Group {
            target,
            order_field,
            daypart,
            rows: tasks.iter().map(|t| t.id.clone()).collect(),
        });
        for task in tasks {
            self.content
                .append(&self.task_row(account, containers, task, today, place, date, Some(&group)));
        }
        group
    }

    fn page_title(&self, text: &str) {
        let title = label(text, &["page-title"]);
        title.set_wrap(true);
        self.content.append(&title);
    }

    pub(super) fn render_content(self: &Rc<Self>, account: &Account, containers: &Containers, today: &str) {
        clear(&self.content);
        clear(&self.crumb);
        self.rows.borrow_mut().clear();
        let page = self.page.borrow().clone();
        let tasks: HashMap<&str, &Task> = account.tasks.iter().map(|t| (t.id.as_str(), t)).collect();
        let of = |ids: &[String]| -> Vec<&Task> {
            ids.iter()
                .filter_map(|id| tasks.get(id.as_str()).copied())
                .collect()
        };
        let lists = views::task_lists(account, today);
        let projects = views::project_lists(account, today);
        let when = |when: When| Some(MoveTarget::When { when, daypart: None });

        match &page {
            Page::Inbox => {
                self.page_title(tr("Inbox"));
                self.group(
                    account,
                    containers,
                    today,
                    &of(&lists.inbox),
                    when(When::Inbox),
                    OrderField::Order,
                    None,
                    false,
                    true,
                );
                if lists.inbox.is_empty() {
                    self.empty_state(
                        "Your Inbox is empty",
                        "What you capture without a place lands here first.",
                    );
                }
            }
            Page::Today => {
                self.page_title(tr("Today"));
                let all = of(&lists.today);
                let total = misc::total_duration(all.iter().map(|t| t.duration));
                let mut sub = date_words_long(today);
                if total > 0 {
                    sub.push_str(&format!(" · {}", misc::format_duration(total, hour_unit())));
                }
                self.content.append(&label(&sub, &["page-sub"]));
                for id in &projects.today {
                    if let Some(project) = account.project(id) {
                        self.content
                            .append(&self.project_row(account, containers, project, None, today));
                    }
                }
                // Only a task planned for a day has a daypart that counts.
                let of_part = |part: Option<&str>| -> Vec<&Task> {
                    all.iter()
                        .copied()
                        .filter(|t| t.daypart.as_deref().filter(|_| t.when.date().is_some()) == part)
                        .collect()
                };
                self.group(
                    account,
                    containers,
                    today,
                    &of_part(None),
                    None,
                    OrderField::TodayOrder,
                    Some(None),
                    true,
                    false,
                );
                for (part, name) in [
                    ("morning", "Morning"),
                    ("afternoon", "Afternoon"),
                    ("evening", "Evening"),
                ] {
                    let group = of_part(Some(part));
                    if group.is_empty() {
                        continue;
                    }
                    let total = misc::total_duration(group.iter().map(|t| t.duration));
                    let heading = self.heading(tr(name), true, Some(total));
                    heading.set_widget_name(&format!("group:{part}"));
                    self.content.append(&heading);
                    let rows = self.group(
                        account,
                        containers,
                        today,
                        &group,
                        None,
                        OrderField::TodayOrder,
                        Some(Some(part.to_string())),
                        true,
                        false,
                    );
                    self.drop_target(&heading, Spot::GroupEnd(rows));
                }
                if lists.today.is_empty() && projects.today.is_empty() {
                    self.empty_state(
                        "Nothing planned for today",
                        "Plan a task for today, or pick one from Anytime.",
                    );
                }
            }
            Page::Upcoming => {
                self.page_title(tr("Upcoming"));
                let mut days: Vec<&str> = lists
                    .upcoming
                    .iter()
                    .chain(&projects.upcoming)
                    .map(|d| d.date.as_str())
                    .collect();
                days.sort_unstable();
                days.dedup();
                for day in days {
                    let heading = self.heading(&date_words(day, today), true, None);
                    heading.set_widget_name(&format!("group:{day}"));
                    self.content.append(&heading);
                    for dated in projects.upcoming.iter().filter(|d| d.date == day) {
                        if let Some(project) = account.project(&dated.id) {
                            self.content
                                .append(&self.project_row(account, containers, project, None, today));
                        }
                    }
                    let ids: Vec<String> = lists
                        .upcoming
                        .iter()
                        .filter(|d| d.date == day)
                        .map(|d| d.id.clone())
                        .collect();
                    let rows = self.group(
                        account,
                        containers,
                        today,
                        &of(&ids),
                        when(When::Date(day.to_string())),
                        OrderField::Order,
                        None,
                        true,
                        false,
                    );
                    self.drop_target(&heading, Spot::GroupEnd(rows));
                }
                if lists.upcoming.is_empty() && projects.upcoming.is_empty() {
                    self.empty_state(
                        "Nothing planned",
                        "Tasks with a later date show up here, day by day.",
                    );
                }
            }
            Page::Anytime => {
                self.page_title(tr("Anytime"));
                self.group(
                    account,
                    containers,
                    today,
                    &of(&lists.anytime),
                    when(When::Anytime),
                    OrderField::Order,
                    None,
                    true,
                    false,
                );
                if lists.anytime.is_empty() {
                    self.empty_state(
                        "Nothing available right now",
                        "Tasks you can start at any time show up here.",
                    );
                }
            }
            Page::Someday => {
                self.page_title(tr("Someday"));
                for id in &projects.someday {
                    if let Some(project) = account.project(id) {
                        self.content
                            .append(&self.project_row(account, containers, project, None, today));
                    }
                }
                self.group(
                    account,
                    containers,
                    today,
                    &of(&lists.someday),
                    when(When::Someday),
                    OrderField::Order,
                    None,
                    true,
                    false,
                );
                if lists.someday.is_empty() && projects.someday.is_empty() {
                    self.empty_state(
                        "Nothing for someday",
                        "Park ideas here that you do not want to commit to yet.",
                    );
                }
            }
            Page::Logbook => self.render_logbook(account, containers, today, &lists, &projects),
            Page::Project(id) => {
                if let Some(project) = account.project(id) {
                    self.render_project(account, containers, today, project);
                }
            }
            Page::Area(id) => {
                if let Some(area) = account.area(id) {
                    self.render_area(account, containers, today, area);
                }
            }
        }
    }

    fn render_logbook(
        self: &Rc<Self>,
        account: &Account,
        containers: &Containers,
        today: &str,
        lists: &views::TaskLists,
        projects: &views::ProjectLists,
    ) {
        self.page_title(tr("Logbook"));
        // Tasks and projects together, newest first, a heading per day.
        let mut entries: Vec<(String, gtk::Widget)> = vec![];
        for id in &lists.logbook {
            if let Some(task) = account.task(id) {
                let row = self.task_row(account, containers, task, today, true, false, None);
                entries.push((task.completed_at.clone().unwrap_or_default(), row.upcast()));
            }
        }
        for id in &projects.logbook {
            if let Some(project) = account.project(id) {
                let row = self.project_row(account, containers, project, None, today);
                entries.push((project.completed_at.clone().unwrap_or_default(), row.upcast()));
            }
        }
        entries.sort_by(|a, b| b.0.cmp(&a.0));
        // The rows are in drawing order for the keys.
        let order: Vec<String> = entries
            .iter()
            .filter_map(|(_, w)| w.widget_name().strip_prefix("row:").map(str::to_string))
            .collect();
        *self.rows.borrow_mut() = order;
        let mut last_day = String::new();
        for (completed_at, row) in &entries {
            let day = day_of_instant(completed_at);
            if day != last_day {
                self.content
                    .append(&self.heading(&date_words(&day, today), true, None));
                last_day = day;
            }
            self.content.append(row);
        }
        if entries.is_empty() {
            self.empty_state("Nothing completed yet", "What you complete is kept here.");
        }
    }

    fn render_project(
        self: &Rc<Self>,
        account: &Account,
        containers: &Containers,
        today: &str,
        project: &Project,
    ) {
        let palette = self.palette();
        let id = project.id.clone();
        if let Some(area) = project
            .area_id
            .as_deref()
            .and_then(|a| account.area(a))
            .filter(|a| !a.deleted)
        {
            let content = row_box(6);
            let color = palette.area(area.color.as_deref()).to_string();
            content.append(&area_icon(area.icon.as_deref(), &color, 14));
            content.append(&label(&title_or(&area.title, "New area"), &[]));
            let crumb = gtk::Button::new();
            crumb.set_child(Some(&content));
            crumb.add_css_class("button-quiet");
            crumb.add_css_class("crumb");
            let (ui, area_id) = (self.clone(), area.id.clone());
            crumb.connect_clicked(move |_| ui.go(Page::Area(area_id.clone())));
            self.crumb.append(&crumb);
        }

        // The head: the progress as a button that completes it, the title, the menu.
        let head = row_box(10);
        head.add_css_class("page-head");
        let progress = containers.progress_by_project.get(&id).copied().unwrap_or(0.0);
        let done = !project.is_open();
        let pie = progress_pie(
            if done { 1.0 } else { progress },
            palette.get(if done { "muted" } else { "accent" }),
            project.when == When::Someday,
        );
        pie.set_content_width(26);
        pie.set_content_height(26);
        let check = gtk::Button::new();
        check.set_child(Some(&pie));
        check.add_css_class("project-check");
        check.set_widget_name("project-check");
        check.set_tooltip_text(Some(if done {
            tr("Reopen project")
        } else {
            tr("Complete project")
        }));
        let (ui, pid) = (self.clone(), id.clone());
        check.connect_clicked(move |_| {
            ui.write(vec![Op::Act(Action::ToggleProject {
                project_id: pid.clone(),
            })])
        });
        head.append(&check);
        let (ui, pid) = (self.clone(), id.clone());
        let title = inline_entry(
            "edit:project-title",
            &project.title,
            tr("Desired outcome, e.g. Bathroom is tiled"),
            &["title-input"],
            move |title| ui.write(vec![edit::change("project", &pid, json!({ "title": title }))]),
        );
        title.set_hexpand(true);
        if project.title.is_empty() && self.pending.borrow().is_none() && self.focus_next.borrow().is_none() {
            *self.focus_next.borrow_mut() = Some("edit:project-title".into());
        }
        head.append(&title);
        head.append(&self.project_menu(project));
        self.content.append(&head);

        let (ui, pid) = (self.clone(), id.clone());
        let notes = notes_view("edit:project-notes", &project.notes, tr("Notes"), move |notes| {
            ui.write(vec![edit::change("project", &pid, json!({ "notes": notes }))])
        });
        notes.add_css_class("page-notes");
        self.content.append(&notes);

        // What is planned: when, deadline, tags.
        let meta = row_box(8);
        meta.add_css_class("page-meta");
        if project.when != When::Anytime {
            let text = match &project.when {
                When::Someday => tr("Someday").to_string(),
                When::Date(date) => date_words(date, today),
                _ => String::new(),
            };
            meta.append(&label(&text, &["chip-tag"]));
        }
        if let Some(deadline) = project.deadline.as_deref() {
            let part = row_box(3);
            let late = deadline <= today;
            part.append(&icon("flag", palette.get(if late { "red" } else { "muted" }), 12));
            let text = label(&short_date(deadline, today), &["meta"]);
            if late {
                text.add_css_class("overdue");
            }
            part.append(&text);
            meta.append(&part);
        }
        for tag in project
            .tag_ids
            .iter()
            .filter_map(|t| account.tag(t))
            .filter(|t| !t.deleted)
        {
            meta.append(&label(&tag.title, &["chip-tag"]));
        }
        if meta.first_child().is_some() {
            self.content.append(&meta);
        }

        let tasks: HashMap<&str, &Task> = account.tasks.iter().map(|t| (t.id.as_str(), t)).collect();
        let all: Vec<&Task> = containers
            .tasks_by_project
            .get(&id)
            .into_iter()
            .flatten()
            .filter_map(|t| tasks.get(t.as_str()).copied())
            .collect();
        let headings = containers
            .headings_by_project
            .get(&id)
            .cloned()
            .unwrap_or_default();
        let known = |t: &Task| t.heading_id.as_ref().filter(|h| headings.contains(h)).cloned();
        let root: Vec<&Task> = all
            .iter()
            .copied()
            .filter(|t| t.is_open() && known(t).is_none())
            .collect();
        self.group(
            account,
            containers,
            today,
            &root,
            Some(MoveTarget::Project {
                project_id: id.clone(),
                heading_id: None,
            }),
            OrderField::Order,
            None,
            false,
            true,
        );
        for heading_id in &headings {
            let Some(heading) = account.headings.iter().find(|h| &h.id == heading_id) else {
                continue;
            };
            let row = row_box(8);
            row.add_css_class("heading-row");
            row.set_widget_name(&format!("heading:{heading_id}"));
            let (ui, hid) = (self.clone(), heading_id.clone());
            let input = inline_entry(
                &format!("edit:heading:{heading_id}"),
                &heading.title,
                tr("New heading"),
                &["heading-input"],
                move |title| ui.write(vec![edit::change("heading", &hid, json!({ "title": title }))]),
            );
            input.set_hexpand(true);
            row.append(&input);
            let (ui, hid) = (self.clone(), heading_id.clone());
            row.append(&self.more_menu(
                "Heading actions",
                &format!("heading-menu:{heading_id}"),
                vec![MenuItem::Action {
                    label: "Delete heading",
                    icon: "trash",
                    danger: true,
                    shortcut: None,
                    confirm: None,
                    run: Rc::new(move || {
                        let account = ui.account.borrow().clone();
                        ui.write(edit::delete_heading(&account, &hid));
                    }),
                }],
            ));
            self.content.append(&row);
            let in_heading: Vec<&Task> = all
                .iter()
                .copied()
                .filter(|t| t.is_open() && known(t).as_ref() == Some(heading_id))
                .collect();
            let group = self.group(
                account,
                containers,
                today,
                &in_heading,
                Some(MoveTarget::Project {
                    project_id: id.clone(),
                    heading_id: Some(heading_id.clone()),
                }),
                OrderField::Order,
                None,
                false,
                true,
            );
            self.drop_target(&row, Spot::GroupEnd(group));
        }
        self.completed_section(account, containers, &all, today);
        if all.is_empty() && headings.is_empty() {
            self.empty_state("No tasks yet", "Tasks in this project show up here.");
        }
    }

    /// The project's "…" menu: complete, when, deadline, tags, move, delete.
    fn project_menu(self: &Rc<Self>, project: &Project) -> gtk::MenuButton {
        let id = project.id.clone();
        let done = !project.is_open();
        let (ui, pid) = (self.clone(), id.clone());
        let toggle = MenuItem::action(
            if done {
                "Reopen project"
            } else {
                "Complete project"
            },
            if done { "rotate-ccw" } else { "circle-check" },
            move || {
                ui.write(vec![Op::Act(Action::ToggleProject {
                    project_id: pid.clone(),
                })])
            },
        );
        let (ui, pid) = (self.clone(), id.clone());
        let when = MenuItem::panel("When", "calendar-clock", move |popover| {
            let Some(project) = ui.account.borrow().project(&pid).cloned() else {
                return column(0).upcast();
            };
            let (ui2, pid2) = (ui.clone(), pid.clone());
            ui.when_picker(popover, project.when.clone(), None, true, move |when, _| {
                ui2.write(vec![edit::change(
                    "project",
                    &pid2,
                    json!({ "when": when.to_json() }),
                )])
            })
        });
        let (ui, pid) = (self.clone(), id.clone());
        let deadline = MenuItem::panel("Deadline", "flag", move |popover| {
            let current = ui.account.borrow().project(&pid).and_then(|p| p.deadline.clone());
            let (ui2, pid2) = (ui.clone(), pid.clone());
            ui.deadline_picker(popover, current.as_deref(), move |deadline| {
                ui2.write(vec![edit::change(
                    "project",
                    &pid2,
                    json!({ "deadline": deadline }),
                )])
            })
        });
        let (ui, pid) = (self.clone(), id.clone());
        let tags = MenuItem::panel("Tags", "tag", move |_| {
            let (ui2, pid2) = (ui.clone(), pid.clone());
            let current = ui
                .account
                .borrow()
                .project(&pid)
                .map(|p| p.tag_ids.clone())
                .unwrap_or_default();
            ui.tag_editor(&format!("project:{pid}"), current, move |ops, tag_ids| {
                let mut ops = ops;
                ops.push(edit::change("project", &pid2, json!({ "tagIds": tag_ids })));
                ui2.write(ops);
            })
        });
        let (ui, pid) = (self.clone(), id.clone());
        let move_to = MenuItem::panel("Move", "folder-input", move |popover| ui.area_list(popover, &pid));
        let (ui, pid, area) = (self.clone(), id.clone(), project.area_id.clone());
        let delete = MenuItem::danger(
            "Delete project",
            "Delete this project and its tasks?",
            None,
            move || {
                ui.write(vec![Op::Act(Action::DeleteProject {
                    project_id: pid.clone(),
                })]);
                ui.go(match &area {
                    Some(area) => Page::Area(area.clone()),
                    None => Page::Anytime,
                });
            },
        );
        self.more_menu(
            "Project actions",
            "project-menu",
            vec![toggle, when, deadline, tags, move_to, delete],
        )
    }

    /// Where a project can go: no area, or one of the areas.
    fn area_list(self: &Rc<Self>, popover: &gtk::Popover, project: &str) -> gtk::Widget {
        let account = self.account.borrow();
        let palette = self.palette();
        let current = account.project(project).and_then(|p| p.area_id.clone());
        let list = column(0);
        list.add_css_class("move-list");
        let item = |area: Option<&dingen_core::model::Area>| {
            let content = row_box(8);
            match area {
                Some(a) => {
                    let color = palette.area(a.color.as_deref()).to_string();
                    content.append(&area_icon(a.icon.as_deref(), &color, 16));
                    content.append(&label(&title_or(&a.title, "New area"), &[]));
                }
                None => {
                    let none = gtk::Box::new(gtk::Orientation::Horizontal, 0);
                    none.add_css_class("move-none");
                    content.append(&none);
                    content.append(&label(tr("No area"), &[]));
                }
            }
            let button = gtk::Button::new();
            button.set_child(Some(&content));
            button.add_css_class("move-item");
            let target = area.map(|a| a.id.clone());
            if target == current {
                button.add_css_class("pressed");
            }
            button.set_widget_name(&format!("area-move:{}", target.as_deref().unwrap_or("none")));
            let (ui, popover, pid) = (self.clone(), popover.clone(), project.to_string());
            button.connect_clicked(move |_| {
                let account = ui.account.borrow().clone();
                ui.write(
                    edit::move_project(&account, &pid, target.as_deref())
                        .into_iter()
                        .collect(),
                );
                popover.popdown();
            });
            list.append(&button);
        };
        item(None);
        for area_id in views::containers(&account).areas {
            item(account.area(&area_id));
        }
        list.upcast()
    }

    fn render_area(
        self: &Rc<Self>,
        account: &Account,
        containers: &Containers,
        today: &str,
        area: &dingen_core::model::Area,
    ) {
        let id = area.id.clone();
        let head = row_box(10);
        head.add_css_class("page-head");
        head.append(&self.area_appearance(area));
        let (ui, aid) = (self.clone(), id.clone());
        let title = inline_entry(
            "edit:area-title",
            &area.title,
            tr("Area title"),
            &["title-input"],
            move |title| ui.write(vec![edit::change("area", &aid, json!({ "title": title }))]),
        );
        title.set_hexpand(true);
        if area.title.is_empty() && self.pending.borrow().is_none() && self.focus_next.borrow().is_none() {
            *self.focus_next.borrow_mut() = Some("edit:area-title".into());
        }
        head.append(&title);
        let (ui, aid) = (self.clone(), id.clone());
        head.append(&self.more_menu(
            "Area actions",
            "area-menu",
            vec![MenuItem::danger(
                "Delete area",
                "Delete this area with all its projects and tasks?",
                None,
                move || {
                    ui.write(vec![Op::Act(Action::DeleteArea { area_id: aid.clone() })]);
                    ui.go(Page::Today);
                },
            )],
        ));
        self.content.append(&head);

        let area_projects = containers.projects_by_area.get(&id).cloned().unwrap_or_default();
        for project_id in &area_projects {
            if let Some(project) = account.project(project_id) {
                let date = project.when.date();
                self.content
                    .append(&self.project_row(account, containers, project, date, today));
            }
        }
        let tasks: HashMap<&str, &Task> = account.tasks.iter().map(|t| (t.id.as_str(), t)).collect();
        let all: Vec<&Task> = containers
            .tasks_by_area
            .get(&id)
            .into_iter()
            .flatten()
            .filter_map(|t| tasks.get(t.as_str()).copied())
            .collect();
        let open: Vec<&Task> = all.iter().copied().filter(|t| t.is_open()).collect();
        self.group(
            account,
            containers,
            today,
            &open,
            Some(MoveTarget::Area { area_id: id.clone() }),
            OrderField::Order,
            None,
            false,
            true,
        );
        self.completed_section(account, containers, &all, today);
        if all.is_empty() && area_projects.is_empty() {
            self.empty_state(
                "Nothing in this area yet",
                "Projects and tasks in this area stay together here.",
            );
        }
    }

    /// The area's icon in its colour, as a button to choose both.
    fn area_appearance(self: &Rc<Self>, area: &dingen_core::model::Area) -> gtk::MenuButton {
        let palette = self.palette();
        let color = palette.area(area.color.as_deref()).to_string();
        let image = area_icon(area.icon.as_deref(), &color, 26);
        let (ui, id) = (self.clone(), area.id.clone());
        self.sheet_button(
            &image,
            Some(tr("Icon and colour")),
            &["area-appearance"],
            "area-appearance",
            move |_| {
                let Some(area) = ui.account.borrow().area(&id).cloned() else {
                    return column(0).upcast();
                };
                let root = column(8);
                root.set_width_request(300);
                // The choices are written at once; the sheet keeps its own copy of them.
                fill_appearance(&root, &ui, &id, area.icon.clone(), area.color.clone());
                root.upcast()
            },
        )
    }

    /// The completed and canceled tasks of a container, newest first.
    pub(super) fn completed_section(
        self: &Rc<Self>,
        account: &Account,
        containers: &Containers,
        all: &[&Task],
        today: &str,
    ) {
        let mut done: Vec<&&Task> = all.iter().filter(|t| !t.is_open()).collect();
        if done.is_empty() {
            return;
        }
        done.sort_by(|a, b| b.completed_at.cmp(&a.completed_at));
        self.content.append(&self.heading(tr("Completed"), false, None));
        for task in done {
            self.content
                .append(&self.task_row(account, containers, task, today, false, false, None));
        }
    }

    /// The page's buttons in the content head: New task, New heading or
    /// project, and for the selection When, Move, Tags and Delete.
    pub(super) fn render_toolbar(self: &Rc<Self>, account: &Account) {
        clear(&self.toolbar);
        if self.stack.visible_child_name().as_deref() != Some("main") {
            return;
        }
        let palette = self.palette();
        let page = self.page.borrow().clone();
        let selection: Vec<String> = self.selection.borrow().clone();
        let targets: Vec<String> = selection
            .iter()
            .filter(|id| account.task(id).is_some_and(|t| t.is_open()))
            .cloned()
            .collect();
        let many = selection.len() > 1;

        if self.asking_delete.get() && many {
            let question = label(
                &tr("Delete these {n} tasks?").replace("{n}", &selection.len().to_string()),
                &["toolbar-question"],
            );
            self.toolbar.append(&question);
            let cancel = gtk::Button::with_label(tr("Cancel"));
            cancel.add_css_class("button-quiet");
            let ui = self.clone();
            cancel.connect_clicked(move |_| {
                ui.asking_delete.set(false);
                ui.refresh_selection();
            });
            self.toolbar.append(&cancel);
            let delete =
                gtk::Button::with_label(&tr("Delete {n}").replace("{n}", &selection.len().to_string()));
            delete.add_css_class("button-danger");
            delete.set_widget_name("toolbar:confirm-delete");
            let ui = self.clone();
            delete.connect_clicked(move |_| {
                ui.asking_delete.set(false);
                let ids = std::mem::take(&mut *ui.selection.borrow_mut());
                ui.close_panel();
                ui.write(
                    ids.into_iter()
                        .map(|task_id| Op::Act(Action::DeleteTask { task_id }))
                        .collect(),
                );
            });
            self.toolbar.append(&delete);
            return;
        }

        if many {
            let count = label(
                &tr("{n} selected").replace("{n}", &selection.len().to_string()),
                &["selection-count"],
            );
            self.toolbar.append(&count);
        } else if page != Page::Logbook {
            let add = icon_button("circle-plus", tr("New task"), &palette);
            add.set_widget_name("toolbar:new-task");
            add.set_action_name(Some("win.new-task"));
            self.toolbar.append(&add);
            match &page {
                Page::Project(id) => {
                    let heading = icon_button("heading", tr("New heading"), &palette);
                    heading.set_widget_name("toolbar:new-heading");
                    let (ui, pid) = (self.clone(), id.clone());
                    heading.connect_clicked(move |_| {
                        let hid = dingen_core::ids::ulid();
                        let op = edit::new_heading(&ui.account.borrow(), &hid, &pid);
                        *ui.focus_next.borrow_mut() = Some(format!("edit:heading:{hid}"));
                        ui.write(vec![op]);
                    });
                    self.toolbar.append(&heading);
                }
                Page::Area(id) => {
                    let project = icon_button("folder-plus", tr("New project"), &palette);
                    project.set_widget_name("toolbar:new-project");
                    let (ui, aid) = (self.clone(), id.clone());
                    project.connect_clicked(move |_| ui.add_project(Some(aid.clone())));
                    self.toolbar.append(&project);
                }
                _ => {}
            }
        }
        if page == Page::Logbook && !many {
            return;
        }
        let enabled = !targets.is_empty();
        let muted = palette.get("muted").to_string();
        let (ui, chosen) = (self.clone(), targets.clone());
        let when = self.sheet_button(
            &icon("calendar-clock", &muted, 16),
            Some(tr("When")),
            &["icon-button"],
            "toolbar:when",
            move |popover| {
                let account = ui.account.borrow().clone();
                let Some(first) = chosen.first().and_then(|id| account.task(id)) else {
                    return column(0).upcast();
                };
                let (ui2, chosen2) = (ui.clone(), chosen.clone());
                let several = chosen.len() > 1;
                ui.when_picker(
                    popover,
                    first.when.clone(),
                    first.daypart.clone(),
                    false,
                    move |when, daypart| {
                        let account = ui2.account.borrow().clone();
                        // With several, a date keeps each task's own daypart.
                        let ops = chosen2
                            .iter()
                            .filter_map(|id| account.task(id))
                            .map(|task| {
                                let part = if several && when.date().is_some() && daypart.is_none() {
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
            },
        );
        when.set_sensitive(enabled);
        self.toolbar.append(&when);
        let (ui, chosen) = (self.clone(), targets.clone());
        let move_to = self.sheet_button(
            &icon("folder-input", &muted, 16),
            Some(tr("Move")),
            &["icon-button"],
            "toolbar:move",
            move |popover| ui.move_list(popover, chosen.clone(), false),
        );
        move_to.set_sensitive(enabled);
        self.toolbar.append(&move_to);
        let (ui, chosen) = (self.clone(), targets.clone());
        let tags = self.sheet_button(
            &icon("tag", &muted, 16),
            Some(tr("Tags")),
            &["icon-button"],
            "toolbar:tags",
            move |_| ui.bulk_tags(chosen.clone()),
        );
        tags.set_sensitive(enabled);
        self.toolbar.append(&tags);
        if many {
            let delete = icon_button("trash", tr("Delete"), &palette);
            delete.set_widget_name("toolbar:delete");
            let ui = self.clone();
            delete.connect_clicked(move |_| {
                ui.asking_delete.set(true);
                ui.refresh_selection();
            });
            self.toolbar.append(&delete);
        }
    }

    /// A new project (in an area, or loose), opened with its title to type.
    pub(super) fn add_project(self: &Rc<Self>, area: Option<String>) {
        let id = dingen_core::ids::ulid();
        let op = edit::new_project(&self.account.borrow(), &id, area.as_deref());
        *self.pending.borrow_mut() = Some(id.clone());
        *self.focus_next.borrow_mut() = Some("edit:project-title".into());
        self.write(vec![op]);
        self.go(Page::Project(id));
    }

    /// A new area, opened with its name to type.
    #[allow(dead_code)] // The sidebar's New list (item 4).
    pub(super) fn add_area(self: &Rc<Self>) {
        let id = dingen_core::ids::ulid();
        let op = edit::new_area(&self.account.borrow(), &id);
        *self.pending.borrow_mut() = Some(id.clone());
        *self.focus_next.borrow_mut() = Some("edit:area-title".into());
        self.write(vec![op]);
        self.go(Page::Area(id));
    }
}

fn fill_appearance(
    root: &gtk::Box,
    ui: &Rc<Ui>,
    id: &str,
    current_icon: Option<String>,
    current_color: Option<String>,
) {
    clear(root);
    let palette = ui.palette();
    let color = palette.area(current_color.as_deref()).to_string();
    let icons = gtk::FlowBox::new();
    icons.set_selection_mode(gtk::SelectionMode::None);
    icons.set_max_children_per_line(8);
    icons.set_min_children_per_line(8);
    icons.set_homogeneous(true);
    for name in std::iter::once(None).chain(AREA_ICONS.iter().map(|n| Some(*n))) {
        let button = gtk::Button::new();
        button.set_child(Some(&area_icon(name, &color, 18)));
        button.add_css_class("picker-item");
        button.set_widget_name(&format!("area-icon:{}", name.unwrap_or("default")));
        if current_icon.as_deref() == name {
            button.add_css_class("pressed");
        }
        let (root2, ui2, id2, color2) = (root.clone(), ui.clone(), id.to_string(), current_color.clone());
        button.connect_clicked(move |_| {
            ui2.write(vec![edit::change("area", &id2, json!({ "icon": name }))]);
            fill_appearance(&root2, &ui2, &id2, name.map(str::to_string), color2.clone());
        });
        icons.append(&button);
    }
    root.append(&icons);
    let colors = chip_row();
    for name in AREA_COLORS {
        let swatch = gtk::Button::new();
        swatch.add_css_class("swatch");
        swatch.add_css_class(&format!("swatch-{name}"));
        swatch.set_widget_name(&format!("area-color:{name}"));
        if current_color.as_deref().unwrap_or("gray") == name {
            swatch.add_css_class("pressed");
        }
        let (root2, ui2, id2, icon2) = (root.clone(), ui.clone(), id.to_string(), current_icon.clone());
        swatch.connect_clicked(move |_| {
            let value = (name != "gray").then_some(name);
            ui2.write(vec![edit::change("area", &id2, json!({ "color": value }))]);
            fill_appearance(&root2, &ui2, &id2, icon2.clone(), value.map(str::to_string));
        });
        colors.append(&swatch);
    }
    root.append(&colors);
}
