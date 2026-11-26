//! The content column: one page per list, project or area.

use super::*;

impl Ui {
    /// Where a task lives, for the second line of its row.
    pub(super) fn place_of(account: &Account, task: &Task) -> Option<String> {
        if let Some(project) = task.project_id.as_deref().and_then(|id| account.project(id)) {
            return Some(project.title.clone());
        }
        task.area_id
            .as_deref()
            .and_then(|id| account.area(id))
            .map(|a| a.title.clone())
    }

    pub(super) fn task_row(
        self: &Rc<Self>,
        account: &Account,
        containers: &Containers,
        task: &Task,
        today: &str,
        show_place: bool,
        show_date: bool,
    ) -> gtk::Button {
        let palette = self.palette();
        let content = row_box(10);
        let check = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        check.add_css_class("check");
        check.set_valign(gtk::Align::Center);
        if !task.is_open() {
            check.add_css_class("done");
            check.append(&icon("check", palette.get("on_accent"), 12));
        }
        content.append(&check);

        let text = column(0);
        text.set_hexpand(true);
        text.set_valign(gtk::Align::Center);
        let title = label(&task.title, &["task-title"]);
        title.set_ellipsize(pango::EllipsizeMode::End);
        text.append(&title);
        if let Some(place) = show_place.then(|| Self::place_of(account, task)).flatten() {
            let sub = label(&place, &["task-sub"]);
            sub.set_ellipsize(pango::EllipsizeMode::End);
            text.append(&sub);
        }
        content.append(&text);

        let meta = row_box(8);
        meta.set_valign(gtk::Align::Center);
        let muted = palette.get("muted").to_string();
        for tag in task
            .tag_ids
            .iter()
            .filter_map(|id| account.tag(id))
            .filter(|t| !t.deleted)
        {
            meta.append(&label(&tag.title, &["chip"]));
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
        content.append(&meta);

        let button = gtk::Button::new();
        button.set_child(Some(&content));
        button.add_css_class("task-row");
        if !task.is_open() {
            button.add_css_class("done");
        }
        if self.open_task.borrow().as_deref() == Some(task.id.as_str()) {
            button.add_css_class("selected");
        }
        let (ui, id) = (self.clone(), task.id.clone());
        button.connect_clicked(move |_| {
            let same = ui.open_task.borrow().as_deref() == Some(id.as_str());
            *ui.open_task.borrow_mut() = if same { None } else { Some(id.clone()) };
            ui.render();
        });
        button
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
        let title = label(&project.title, &["task-title"]);
        title.set_hexpand(true);
        title.set_ellipsize(pango::EllipsizeMode::End);
        content.append(&title);
        if let Some(date) = date {
            content.append(&label(&short_date(date, today), &["meta"]));
        }
        let button = gtk::Button::new();
        button.set_child(Some(&content));
        button.add_css_class("task-row");
        if !project.is_open() {
            button.add_css_class("done");
        }
        let (ui, id) = (self.clone(), project.id.clone());
        button.connect_clicked(move |_| ui.go(Page::Project(id.clone())));
        button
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

    pub(super) fn render_content(self: &Rc<Self>, account: &Account, containers: &Containers, today: &str) {
        clear(&self.content);
        clear(&self.crumb);
        let page = self.page.borrow().clone();
        let tasks: HashMap<&str, &Task> = account.tasks.iter().map(|t| (t.id.as_str(), t)).collect();
        let row = |id: &String, place: bool, date: bool| {
            tasks
                .get(id.as_str())
                .map(|task| self.task_row(account, containers, task, today, place, date))
        };
        let title = |text: &str| {
            let title = label(text, &["page-title"]);
            title.set_wrap(true);
            self.content.append(&title);
        };
        let lists = views::task_lists(account, today);
        let projects = views::project_lists(account, today);

        match &page {
            Page::Inbox => {
                title(tr("Inbox"));
                lists
                    .inbox
                    .iter()
                    .filter_map(|id| row(id, false, true))
                    .for_each(|r| self.content.append(&r));
                if lists.inbox.is_empty() {
                    self.empty_state(
                        "Your Inbox is empty",
                        "What you capture without a place lands here first.",
                    );
                }
            }
            Page::Today => {
                title(tr("Today"));
                let total = misc::total_duration(
                    lists
                        .today
                        .iter()
                        .filter_map(|id| tasks.get(id.as_str()))
                        .map(|t| t.duration),
                );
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
                let of_part = |part: Option<&str>| -> Vec<&Task> {
                    lists
                        .today
                        .iter()
                        .filter_map(|id| tasks.get(id.as_str()).copied())
                        // Only a task planned for a day has a daypart that counts.
                        .filter(|t| t.daypart.as_deref().filter(|_| t.when.date().is_some()) == part)
                        .collect()
                };
                for task in of_part(None) {
                    self.content
                        .append(&self.task_row(account, containers, task, today, true, false));
                }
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
                    self.content.append(&self.heading(tr(name), true, Some(total)));
                    for task in group {
                        self.content
                            .append(&self.task_row(account, containers, task, today, true, false));
                    }
                }
                if lists.today.is_empty() && projects.today.is_empty() {
                    self.empty_state(
                        "Nothing planned for today",
                        "Plan a task for today, or pick one from Anytime.",
                    );
                }
            }
            Page::Upcoming => {
                title(tr("Upcoming"));
                let mut days: Vec<&str> = lists
                    .upcoming
                    .iter()
                    .chain(&projects.upcoming)
                    .map(|d| d.date.as_str())
                    .collect();
                days.sort_unstable();
                days.dedup();
                for day in days {
                    self.content
                        .append(&self.heading(&date_words(day, today), true, None));
                    for dated in projects.upcoming.iter().filter(|d| d.date == day) {
                        if let Some(project) = account.project(&dated.id) {
                            self.content
                                .append(&self.project_row(account, containers, project, None, today));
                        }
                    }
                    for dated in lists.upcoming.iter().filter(|d| d.date == day) {
                        if let Some(r) = row(&dated.id, true, false) {
                            self.content.append(&r);
                        }
                    }
                }
                if lists.upcoming.is_empty() && projects.upcoming.is_empty() {
                    self.empty_state(
                        "Nothing planned",
                        "Tasks with a later date show up here, day by day.",
                    );
                }
            }
            Page::Anytime => {
                title(tr("Anytime"));
                lists
                    .anytime
                    .iter()
                    .filter_map(|id| row(id, true, false))
                    .for_each(|r| self.content.append(&r));
                if lists.anytime.is_empty() {
                    self.empty_state(
                        "Nothing available right now",
                        "Tasks you can start at any time show up here.",
                    );
                }
            }
            Page::Someday => {
                title(tr("Someday"));
                for id in &projects.someday {
                    if let Some(project) = account.project(id) {
                        self.content
                            .append(&self.project_row(account, containers, project, None, today));
                    }
                }
                lists
                    .someday
                    .iter()
                    .filter_map(|id| row(id, true, false))
                    .for_each(|r| self.content.append(&r));
                if lists.someday.is_empty() && projects.someday.is_empty() {
                    self.empty_state(
                        "Nothing for someday",
                        "Park ideas here that you do not want to commit to yet.",
                    );
                }
            }
            Page::Logbook => {
                title(tr("Logbook"));
                // Tasks and projects together, newest first, a heading per day.
                let mut entries: Vec<(String, gtk::Button)> = vec![];
                for id in &lists.logbook {
                    if let (Some(task), Some(r)) = (tasks.get(id.as_str()), row(id, true, false)) {
                        entries.push((task.completed_at.clone().unwrap_or_default(), r));
                    }
                }
                for id in &projects.logbook {
                    if let Some(project) = account.project(id) {
                        let r = self.project_row(account, containers, project, None, today);
                        entries.push((project.completed_at.clone().unwrap_or_default(), r));
                    }
                }
                entries.sort_by(|a, b| b.0.cmp(&a.0));
                let mut last_day = String::new();
                for (completed_at, r) in &entries {
                    let day = day_of_instant(completed_at);
                    if day != last_day {
                        self.content
                            .append(&self.heading(&date_words(&day, today), true, None));
                        last_day = day;
                    }
                    self.content.append(r);
                }
                if entries.is_empty() {
                    self.empty_state("Nothing completed yet", "What you complete is kept here.");
                }
            }
            Page::Project(id) => {
                let Some(project) = account.project(id) else {
                    return;
                };
                if let Some(area) = project
                    .area_id
                    .as_deref()
                    .and_then(|a| account.area(a))
                    .filter(|a| !a.deleted)
                {
                    let crumb = gtk::Button::with_label(&format!("{} ›", area.title));
                    crumb.add_css_class("button-quiet");
                    crumb.add_css_class("crumb");
                    let (ui, area_id) = (self.clone(), area.id.clone());
                    crumb.connect_clicked(move |_| ui.go(Page::Area(area_id.clone())));
                    self.crumb.append(&crumb);
                }
                title(&project.title);
                if !project.notes.is_empty() {
                    let notes = label(&project.notes, &["page-notes"]);
                    notes.set_wrap(true);
                    notes.set_selectable(true);
                    self.content.append(&notes);
                }
                let all: Vec<&Task> = containers
                    .tasks_by_project
                    .get(id)
                    .into_iter()
                    .flatten()
                    .filter_map(|t| tasks.get(t.as_str()).copied())
                    .collect();
                let headings = containers
                    .headings_by_project
                    .get(id)
                    .cloned()
                    .unwrap_or_default();
                let known = |t: &Task| t.heading_id.as_ref().filter(|h| headings.contains(h)).cloned();
                for task in all.iter().filter(|t| t.is_open() && known(t).is_none()) {
                    self.content
                        .append(&self.task_row(account, containers, task, today, false, true));
                }
                for heading_id in &headings {
                    let Some(heading) = account.headings.iter().find(|h| &h.id == heading_id) else {
                        continue;
                    };
                    self.content.append(&self.heading(&heading.title, true, None));
                    for task in all
                        .iter()
                        .filter(|t| t.is_open() && known(t).as_ref() == Some(heading_id))
                    {
                        self.content
                            .append(&self.task_row(account, containers, task, today, false, true));
                    }
                }
                self.completed_section(account, containers, &all, today);
                if all.is_empty() && headings.is_empty() {
                    self.empty_state("No tasks yet", "Tasks in this project show up here.");
                }
            }
            Page::Area(id) => {
                let Some(area) = account.area(id) else { return };
                title(&area.title);
                let area_projects = containers.projects_by_area.get(id).cloned().unwrap_or_default();
                for project_id in &area_projects {
                    if let Some(project) = account.project(project_id) {
                        let date = project.when.date();
                        self.content
                            .append(&self.project_row(account, containers, project, date, today));
                    }
                }
                let all: Vec<&Task> = containers
                    .tasks_by_area
                    .get(id)
                    .into_iter()
                    .flatten()
                    .filter_map(|t| tasks.get(t.as_str()).copied())
                    .collect();
                for task in all.iter().filter(|t| t.is_open()) {
                    self.content
                        .append(&self.task_row(account, containers, task, today, false, true));
                }
                self.completed_section(account, containers, &all, today);
                if all.is_empty() && area_projects.is_empty() {
                    self.empty_state(
                        "Nothing in this area yet",
                        "Projects and tasks in this area stay together here.",
                    );
                }
            }
        }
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
                .append(&self.task_row(account, containers, task, today, false, false));
        }
    }
}
