//! The list pages (Inbox, Today, Upcoming, Anytime, Someday) with the
//! web app's filters: a tag on every page, the duration on Today and
//! Anytime, the area on Today. Today shows "My order" or "By project", and
//! focus mode hides the sidebar. Anytime and Someday group their tasks by
//! project and area, in sidebar order.

use super::rows::Spot;
use super::sheets::{chip, chip_row, sheet_heading, title_or};
use super::*;
use crate::edit::OrderField;
use crate::lists::{self, Container};
use dingen_core::actions::MoveTarget;
use dingen_core::views::{ProjectLists, TaskLists};

/// The day a local profile last said OK to "New in Today", kept on this
/// device (an account keeps it on the server as `todaySeenOn`).
const LOCAL_TODAY_SEEN: &str = "localTodaySeenOn";

/// A chip of the filter sheet: its text, whether it is on, what it does.
type Choice = (String, bool, Rc<dyn Fn()>);

/// What the filter button of the page offers, set while drawing.
#[derive(Debug, Clone, Default)]
pub(super) struct PageFilters {
    /// `(id, title)` of the tags on the page.
    pub tags: Vec<(String, String)>,
    /// The list whose duration filter shows; `None` when there is none.
    pub duration_list: Option<&'static str>,
    /// The areas of Today's area filter.
    pub areas: Vec<(String, String)>,
}

impl PageFilters {
    fn any(&self, ui: &Ui) -> bool {
        !self.tags.is_empty()
            || ui.tag_filter.borrow().is_some()
            || self.duration_list.is_some()
            || !self.areas.is_empty()
    }
}

/// The name of a list for its stored filters.
fn list_name(page: &Page) -> &'static str {
    match page {
        Page::Inbox => "inbox",
        Page::Today => "today",
        Page::Upcoming => "upcoming",
        Page::Anytime => "anytime",
        Page::Someday => "someday",
        _ => "",
    }
}

pub(super) fn duration_filter(list: &str) -> Option<i64> {
    let raw = prefs::get_str("durationFilter").unwrap_or_default();
    lists::read_duration_filter(&raw, list)
}

pub(super) fn set_duration_filter(list: &str, max: Option<i64>) {
    let raw = prefs::get_str("durationFilter").unwrap_or_default();
    prefs::set(
        "durationFilter",
        lists::write_duration_filter(&raw, list, max).into(),
    );
}

pub(super) fn today_view_grouped() -> bool {
    prefs::get_str("todayView").as_deref() == Some("grouped")
}

impl Ui {
    /// Today's area filter, when its area still exists.
    fn today_area(&self, account: &Account) -> Option<String> {
        prefs::get_str("todayArea").filter(|id| account.area(id).is_some_and(|a| !a.deleted))
    }

    /// The tag filter of this page, while its tag still exists.
    pub(super) fn active_tag(&self, account: &Account) -> Option<String> {
        self.tag_filter
            .borrow()
            .clone()
            .filter(|id| account.tag(id).is_some_and(|t| !t.deleted))
    }

    pub(super) fn render_list(
        self: &Rc<Self>,
        account: &Account,
        containers: &Containers,
        today: &str,
        page: &Page,
        lists: &TaskLists,
        projects: &ProjectLists,
    ) {
        let name = list_name(page);
        let ids: Vec<String> = match page {
            Page::Inbox => lists.inbox.clone(),
            Page::Today => lists.today.clone(),
            Page::Upcoming => lists.upcoming.iter().map(|d| d.id.clone()).collect(),
            Page::Anytime => lists.anytime.clone(),
            _ => lists.someday.clone(),
        };
        let base: Vec<&Task> = ids.iter().filter_map(|id| account.task(id)).collect();
        let area = (*page == Page::Today).then(|| self.today_area(account)).flatten();
        let max = lists::has_duration_filter(name)
            .then(|| duration_filter(name))
            .flatten();
        let tag = self.active_tag(account);
        let in_area = lists::filtered(account, base.clone(), area.as_deref(), None, None);
        let shown = lists::filtered(account, in_area.clone(), None, tag.as_deref(), max);
        let listed: Vec<String> = match page {
            Page::Today => projects.today.clone(),
            Page::Someday => projects.someday.clone(),
            _ => vec![],
        };
        let listed: Vec<String> = listed
            .into_iter()
            .filter(|p| area.is_none() || account.project(p).and_then(|p| p.area_id.clone()) == area)
            .collect();

        // What the filter button offers.
        *self.page_filters.borrow_mut() = PageFilters {
            tags: lists::present_tags(account, &in_area),
            duration_list: (lists::has_duration_filter(name)
                && (max.is_some() || base.iter().any(|t| t.duration.is_some())))
            .then_some(name),
            areas: if *page == Page::Today {
                lists::filter_areas(account, &base, &projects.today, area.as_deref())
                    .into_iter()
                    .map(|a| (a.id, title_or(&a.title, "New area")))
                    .collect()
            } else {
                vec![]
            },
        };

        let titles = [
            (Page::Inbox, "Inbox"),
            (Page::Today, "Today"),
            (Page::Upcoming, "Upcoming"),
            (Page::Anytime, "Anytime"),
            (Page::Someday, "Someday"),
        ];
        let title = titles
            .iter()
            .find(|(p, _)| p == page)
            .map(|(_, t)| *t)
            .unwrap_or("");
        self.page_title(tr(title));
        if *page == Page::Today {
            let total = misc::total_duration(shown.iter().map(|t| t.duration));
            let mut sub = date_words_long(today);
            if total > 0 {
                sub.push_str(&format!(" · {}", misc::format_duration(total, hour_unit())));
            }
            self.content.append(&label(&sub, &["page-sub"]));
        }
        self.active_filters(account, name, area.as_deref(), tag.as_deref(), max);
        if *page == Page::Today {
            self.new_in_today(today, &base);
        }

        let when = |when: When| Some(MoveTarget::When { when, daypart: None });
        match page {
            Page::Inbox => {
                self.group(
                    account,
                    containers,
                    today,
                    &shown,
                    when(When::Inbox),
                    OrderField::Order,
                    None,
                    false,
                    true,
                );
            }
            Page::Today => self.render_today(account, containers, today, &shown, &listed, area.as_deref()),
            Page::Upcoming => {
                let mut days: Vec<&str> = lists
                    .upcoming
                    .iter()
                    .filter(|d| shown.iter().any(|t| t.id == d.id))
                    .chain(&projects.upcoming)
                    .map(|d| d.date.as_str())
                    .collect();
                // Days with only appointments show too.
                let event_days = self.event_days();
                days.extend(event_days.iter().map(String::as_str));
                days.sort_unstable();
                days.dedup();
                for day in days {
                    let heading = self.heading(&date_words(day, today), true, None);
                    heading.set_widget_name(&format!("group:{day}"));
                    self.content.append(&heading);
                    if let Some(events) = self.day_events(account, day, None) {
                        self.content.append(&events);
                    }
                    for dated in projects.upcoming.iter().filter(|d| d.date == day) {
                        if let Some(project) = account.project(&dated.id) {
                            self.content
                                .append(&self.project_row(account, containers, project, None, today));
                        }
                    }
                    let tasks: Vec<&Task> = lists
                        .upcoming
                        .iter()
                        .filter(|d| d.date == day)
                        .filter_map(|d| shown.iter().find(|t| t.id == d.id).copied())
                        .collect();
                    let rows = self.group(
                        account,
                        containers,
                        today,
                        &tasks,
                        when(When::Date(day.to_string())),
                        OrderField::Order,
                        None,
                        true,
                        false,
                    );
                    self.drop_target(&heading, Spot::GroupEnd(rows));
                }
            }
            _ => {
                // Anytime and Someday: the projects, then the tasks per project and area.
                if !listed.is_empty() {
                    self.content.append(&self.heading(tr("Projects"), true, None));
                    for id in &listed {
                        if let Some(project) = account.project(id) {
                            self.content
                                .append(&self.project_row(account, containers, project, None, today));
                        }
                    }
                }
                for (container, tasks) in lists::group_by_container(account, &shown) {
                    let target = match &container {
                        Container::None => Some(MoveTarget::None),
                        Container::Project(id) => Some(MoveTarget::Project {
                            project_id: id.clone(),
                            heading_id: None,
                        }),
                        Container::Area(id) => Some(MoveTarget::Area { area_id: id.clone() }),
                    };
                    let heading = self.container_heading(account, containers, &container);
                    let rows = self.group(
                        account,
                        containers,
                        today,
                        &tasks,
                        target,
                        OrderField::Order,
                        None,
                        false,
                        false,
                    );
                    if let Some(heading) = heading {
                        self.drop_target(&heading, Spot::GroupEnd(rows));
                    }
                }
            }
        }

        let has_events = match page {
            Page::Today => !self.focus.get() && self.day_events(account, today, area.as_deref()).is_some(),
            Page::Upcoming => !self.event_days().is_empty(),
            _ => false,
        };
        if shown.is_empty() && listed.is_empty() && !has_events {
            let (title, text) = match page {
                Page::Inbox => (
                    "Your Inbox is empty",
                    "What you capture without a place lands here first.",
                ),
                Page::Today => (
                    "Nothing planned for today",
                    "Plan a task for today, or pick one from Anytime.",
                ),
                Page::Upcoming => (
                    "Nothing planned",
                    "Tasks with a later date show up here, day by day.",
                ),
                Page::Anytime => (
                    "Nothing available right now",
                    "Tasks you can start at any time show up here.",
                ),
                _ => (
                    "Nothing for someday",
                    "Park ideas here that you do not want to commit to yet.",
                ),
            };
            self.empty_state(title, text);
        }
    }

    /// A project's or area's name over its tasks, as a link to its page;
    /// nothing for the tasks without either.
    /// The heading of a project's or area's tasks in a list grouped by
    /// project (spec/entities.md §10.1): a project's progress ring as in the
    /// sidebar (its area's colour, else the accent; dotted for Someday), an
    /// area's own icon in its own colour, then the name; it opens the place.
    fn container_heading(
        self: &Rc<Self>,
        account: &Account,
        containers: &Containers,
        container: &Container,
    ) -> Option<gtk::Box> {
        let palette = self.palette();
        let (title, image, page): (String, gtk::Widget, Page) = match container {
            Container::None => return None,
            Container::Project(id) => {
                let project = account.project(id);
                let progress = containers.progress_by_project.get(id).copied().unwrap_or(0.0);
                let someday = project.is_some_and(|p| p.when == When::Someday);
                // The colour of its area, as in the sidebar; else the accent.
                let color = project
                    .and_then(|p| p.area_id.as_deref())
                    .and_then(|a| account.area(a))
                    .and_then(|a| a.color.as_deref())
                    .map(|c| palette.area(Some(c)).to_string())
                    .unwrap_or_else(|| palette.get("accent").to_string());
                let pie = progress_pie(progress, &color, someday);
                pie.set_content_width(16);
                pie.set_content_height(16);
                (
                    title_or(project.map(|p| p.title.as_str()).unwrap_or(""), "New project"),
                    pie.upcast(),
                    Page::Project(id.clone()),
                )
            }
            Container::Area(id) => {
                let area = account.area(id);
                let color = palette.area(area.and_then(|a| a.color.as_deref())).to_string();
                (
                    title_or(area.map(|a| a.title.as_str()).unwrap_or(""), "New area"),
                    area_icon(area.and_then(|a| a.icon.as_deref()), &color, 16).upcast(),
                    Page::Area(id.clone()),
                )
            }
        };
        let heading = row_box(8);
        heading.add_css_class("section-heading");
        heading.add_css_class("rule");
        let content = row_box(6);
        image.set_valign(gtk::Align::Center);
        content.append(&image);
        content.append(&label(&title, &[]));
        let link = gtk::Button::new();
        link.set_child(Some(&content));
        link.add_css_class("group-link");
        link.set_halign(gtk::Align::Start);
        let ui = self.clone();
        link.connect_clicked(move |_| ui.go(page.clone()));
        heading.append(&link);
        self.content.append(&heading);
        Some(heading)
    }

    #[allow(clippy::too_many_arguments)]
    fn render_today(
        self: &Rc<Self>,
        account: &Account,
        containers: &Containers,
        today: &str,
        shown: &[&Task],
        listed: &[String],
        area: Option<&str>,
    ) {
        let focus = self.focus.get();
        // Today as in Things (entities.md §6.2): the appointments of the day
        // together on top, then the projects and the tasks of the day in their
        // Today order, then This Evening.
        if !focus {
            if let Some(events) = self.day_events(account, today, area) {
                self.content.append(&events);
            }
            for id in listed {
                if let Some(project) = account.project(id) {
                    self.content
                        .append(&self.project_row(account, containers, project, None, today));
                }
            }
        }
        // Only a task planned for a day has an evening that counts.
        let sections = dingen_core::today::today_sections(shown.iter().map(|t| {
            (
                t.id.as_str(),
                t.daypart.as_deref().filter(|_| t.when.date().is_some()),
            )
        }));
        let of = |ids: &[String]| -> Vec<&Task> {
            ids.iter()
                .filter_map(|id| shown.iter().find(|t| &t.id == id).copied())
                .collect()
        };
        let day = of(&sections.day);
        let evening = of(&sections.evening);
        self.today_section(account, containers, today, &day, None);
        // This Evening, only with a task in it; while something is dragged it
        // shows anyway, as a place to drop (show_drop_zones).
        let total = misc::total_duration(evening.iter().map(|t| t.duration));
        let heading = self.heading(tr("This Evening"), true, Some(total));
        heading.add_css_class("evening-heading");
        heading.prepend(&icon("moon", self.palette().get("evening"), 14));
        heading.set_widget_name("group:evening");
        self.content.append(&heading);
        self.today_section(account, containers, today, &evening, Some(&heading));
    }

    /// One section of Today's tasks: the tasks of the day (`heading` None) or
    /// This Evening. Dropping in it plans a task for today, without or with
    /// the evening. Empty, its place to drop shows only while dragging.
    fn today_section(
        self: &Rc<Self>,
        account: &Account,
        containers: &Containers,
        today: &str,
        items: &[&Task],
        heading: Option<&gtk::Box>,
    ) {
        let daypart = Some(heading.map(|_| "evening".to_string()));
        let target = MoveTarget::When {
            when: When::Date(today.to_string()),
            daypart: daypart.clone(),
        };
        if items.is_empty() {
            let rows = Rc::new(crate::edit::Group {
                target: Some(target),
                order_field: OrderField::TodayOrder,
                daypart: daypart.clone(),
                rows: vec![],
            });
            // The list of the day has no heading: an empty one gets a quiet
            // place to drop that, like This Evening's, shows only while dragging.
            let zone = match heading {
                Some(heading) => heading.clone(),
                None => {
                    let zone = self.heading(tr("Today"), false, None);
                    zone.set_widget_name("group:day");
                    self.content.append(&zone);
                    zone
                }
            };
            zone.add_css_class("drop-zone");
            zone.set_visible(false);
            self.drop_target(&zone, Spot::GroupEnd(rows));
            return;
        }
        if !today_view_grouped() {
            // "My order": one list per section with its own order.
            let rows = self.group(
                account,
                containers,
                today,
                items,
                None,
                OrderField::TodayOrder,
                daypart.clone(),
                true,
                false,
            );
            if let Some(heading) = heading {
                self.drop_target(heading, Spot::GroupEnd(rows));
            }
            return;
        }
        // "By project": each project's and area's order.
        let mut sorted = items.to_vec();
        sorted.sort_by(|a, b| dingen_core::order::compare((&a.order, &a.id), (&b.order, &b.id)));
        if let Some(heading) = heading {
            let rows = Rc::new(crate::edit::Group {
                target: Some(target),
                order_field: OrderField::TodayOrder,
                daypart: daypart.clone(),
                rows: vec![],
            });
            self.drop_target(heading, Spot::GroupEnd(rows));
        }
        for (container, tasks) in lists::group_by_container(account, &sorted) {
            let target = match &container {
                Container::None => Some(MoveTarget::None),
                Container::Project(id) => Some(MoveTarget::Project {
                    project_id: id.clone(),
                    heading_id: None,
                }),
                Container::Area(id) => Some(MoveTarget::Area { area_id: id.clone() }),
            };
            let sub = self.container_heading(account, containers, &container);
            if let Some(sub) = &sub {
                sub.remove_css_class("rule");
                sub.add_css_class("subgroup");
            }
            let rows = self.group(
                account,
                containers,
                today,
                &tasks,
                target,
                OrderField::Order,
                daypart.clone(),
                false,
                false,
            );
            if let Some(sub) = sub {
                self.drop_target(&sub, Spot::GroupEnd(rows));
            }
        }
    }

    /// "New in Today": the tasks that arrived by themselves since the user
    /// last said OK (`todaySeenOn`, on every device), with a dot each and a
    /// banner; which ones is the core's rule (`today::new_in_today`).
    /// A local profile keeps that day on this device (spec/standalone.md §2.2).
    fn new_in_today(self: &Rc<Self>, today: &str, tasks: &[&Task]) {
        let local = self.is_local();
        let seen = if local {
            prefs::get_str(LOCAL_TODAY_SEEN)
        } else {
            self.me
                .borrow()
                .as_ref()
                .and_then(|me| me["user"]["todaySeenOn"].as_str().map(str::to_string))
        };
        let set = self.when_set.borrow();
        let set_on: HashMap<String, Option<String>> = tasks
            .iter()
            .map(|t| {
                let day = set.get(&t.id).and_then(|ms| {
                    glib::DateTime::from_unix_local((*ms / 1000) as i64)
                        .ok()
                        .and_then(|d| d.format("%Y-%m-%d").ok())
                        .map(String::from)
                });
                (t.id.clone(), day)
            })
            .collect();
        let owned: Vec<Task> = tasks.iter().map(|t| (*t).clone()).collect();
        let fresh = dingen_core::today::new_in_today(&owned, &set_on, today, seen.as_deref());
        *self.fresh.borrow_mut() = fresh.iter().cloned().collect();
        if fresh.is_empty() || (!local && self.me.borrow().is_none()) {
            return;
        }
        let banner = row_box(10);
        banner.add_css_class("notice-banner");
        let dot = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        dot.add_css_class("task-new-dot");
        dot.set_valign(gtk::Align::Center);
        banner.append(&dot);
        let text = if fresh.len() == 1 {
            tr("1 new task in Today").to_string()
        } else {
            tr("{n} new tasks in Today").replace("{n}", &fresh.len().to_string())
        };
        let words = label(&text, &[]);
        words.set_hexpand(true);
        banner.append(&words);
        let ok = chip(tr("OK"), false, true);
        ok.set_widget_name("today-new:ok");
        let (ui, day) = (self.clone(), today.to_string());
        ok.connect_clicked(move |_| {
            if ui.is_local() {
                prefs::set(LOCAL_TODAY_SEEN, serde_json::json!(day));
                ui.render();
                return;
            }
            // Shown at once; the account remembers it for every device.
            if let Some(me) = ui.me.borrow_mut().as_mut() {
                me["user"]["todaySeenOn"] = serde_json::json!(day);
            }
            let (ui2, day2) = (ui.clone(), day.clone());
            ui.rest(
                move |api| api.today_seen(&day2).map(|_| serde_json::Value::Null),
                move |_| ui2.load_me(),
            );
            ui.render();
        });
        banner.append(&ok);
        self.content.append(&banner);
    }

    /// The filters that are on, as chips under the title; × turns one off.
    fn active_filters(
        self: &Rc<Self>,
        account: &Account,
        list: &str,
        area: Option<&str>,
        tag: Option<&str>,
        max: Option<i64>,
    ) {
        let mut chips: Vec<(String, &'static str)> = vec![];
        if let Some(area) = area.and_then(|a| account.area(a)) {
            chips.push((title_or(&area.title, "New area"), "area"));
        }
        if let Some(tag) = tag.and_then(|t| account.tag(t)) {
            chips.push((tag.title.clone(), "tag"));
        }
        if let Some(max) = max {
            chips.push((
                tr("≤ {d}").replace("{d}", &misc::format_duration(max, hour_unit())),
                "duration",
            ));
        }
        if chips.is_empty() {
            return;
        }
        let row = chip_row();
        row.add_css_class("active-filters");
        let palette = self.palette();
        for (text, kind) in chips {
            let content = row_box(2);
            content.add_css_class("tag-chip");
            content.append(&label(&text, &[]));
            let clear_button = gtk::Button::new();
            clear_button.set_child(Some(&icon("x", palette.get("muted"), 12)));
            clear_button.add_css_class("tag-remove");
            clear_button.set_widget_name(&format!("filter-clear:{kind}"));
            a11y::tip(
                &clear_button,
                Some(&tr("Remove filter {name}").replace("{name}", &text)),
            );
            let (ui, list) = (self.clone(), list.to_string());
            clear_button.connect_clicked(move |_| {
                match kind {
                    "area" => prefs::set("todayArea", serde_json::Value::Null),
                    "tag" => *ui.tag_filter.borrow_mut() = None,
                    _ => set_duration_filter(&list, None),
                }
                ui.render();
            });
            content.append(&clear_button);
            row.append(&content);
        }
        self.content.append(&row);
    }

    /// The page's own buttons in the content head: the filter, and on Today
    /// focus mode and the view.
    pub(super) fn page_buttons(self: &Rc<Self>, page: &Page) {
        let palette = self.palette();
        let muted = palette.get("muted").to_string();
        let filters = self.page_filters.borrow().clone();
        let account = self.account.borrow().clone();
        let lists_page = matches!(
            page,
            Page::Inbox | Page::Today | Page::Upcoming | Page::Anytime | Page::Someday
        );
        let on = self.active_tag(&account).is_some()
            || (lists_page
                && filters
                    .duration_list
                    .is_some_and(|l| duration_filter(l).is_some()))
            || (*page == Page::Today && self.today_area(&account).is_some());
        if filters.any(self) {
            let ui = self.clone();
            let list = list_name(page);
            let button = self.sheet_button(
                &icon("list-filter", if on { palette.get("accent") } else { &muted }, 16),
                Some(tr("Filter")),
                &["icon-button"],
                "toolbar:filter",
                move |popover| ui.filter_sheet(popover, list),
            );
            self.toolbar.append(&button);
        }
        if *page == Page::Review && self.review_selected(&account).is_some() {
            let content = row_box(6);
            content.append(&icon("check", palette.get("fg"), 14));
            content.append(&label(tr("Mark reviewed"), &[]));
            let mark = gtk::Button::new();
            mark.set_child(Some(&content));
            mark.add_css_class("button-quiet");
            mark.add_css_class("review-mark");
            mark.set_widget_name("toolbar:mark-reviewed");
            let ui = self.clone();
            mark.connect_clicked(move |_| ui.mark_reviewed());
            self.toolbar.append(&mark);
        }
        if *page == Page::Today {
            let focus = icon_button(
                "focus",
                tr("Only today's tasks, full width (F; Esc to leave)"),
                &palette,
            );
            focus.set_widget_name("toolbar:focus");
            if self.focus.get() {
                focus.set_child(Some(&icon("focus", palette.get("accent"), 18)));
                focus.add_css_class("on");
            }
            let ui = self.clone();
            focus.connect_clicked(move |_| ui.toggle_focus());
            self.toolbar.append(&focus);
            let ui = self.clone();
            let view = self.sheet_button(
                &icon("ellipsis", &muted, 16),
                Some(tr("View options")),
                &["icon-button"],
                "toolbar:view",
                move |popover| {
                    let list = column(0);
                    list.set_width_request(200);
                    for (grouped, text) in [(false, "My order"), (true, "By project")] {
                        let row = super::sheets::menu_row(
                            &ui.palette(),
                            if today_view_grouped() == grouped {
                                "check"
                            } else {
                                "plus"
                            },
                            tr(text),
                            false,
                        );
                        if today_view_grouped() != grouped {
                            // Only the current choice carries a mark.
                            if let Some(content) = row.child().and_downcast::<gtk::Box>() {
                                if let Some(first) = content.first_child() {
                                    first.set_opacity(0.0);
                                }
                            }
                        }
                        row.set_widget_name(&format!("view:{}", if grouped { "grouped" } else { "manual" }));
                        let (ui2, popover2) = (ui.clone(), popover.clone());
                        row.connect_clicked(move |_| {
                            prefs::set("todayView", (if grouped { "grouped" } else { "manual" }).into());
                            // Marked first: closing the sheet draws the page again.
                            ui2.dirty.set(true);
                            popover2.popdown();
                        });
                        list.append(&row);
                    }
                    list.upcast()
                },
            );
            self.toolbar.append(&view);
        }
    }

    /// The filter sheet: area (Today), tags, duration (Today and Anytime).
    fn filter_sheet(self: &Rc<Self>, popover: &gtk::Popover, list: &'static str) -> gtk::Widget {
        let filters = self.page_filters.borrow().clone();
        let account = self.account.borrow().clone();
        let root = column(4);
        root.set_width_request(280);
        let section = |title: &str, choices: Vec<Choice>, name: &str| {
            root.append(&sheet_heading(title));
            let row = chip_row();
            row.add_css_class("sheet-chips");
            for (text, active, choose) in choices {
                let button = chip(&text, active, true);
                button.set_widget_name(&format!("filter:{name}:{text}"));
                let popover = popover.clone();
                button.connect_clicked(move |_| {
                    choose();
                    popover.popdown();
                });
                row.append(&button);
            }
            root.append(&row);
        };
        let refresh = |ui: &Rc<Ui>| ui.dirty.set(true);
        if !filters.areas.is_empty() {
            let current = self.today_area(&account);
            let mut choices: Vec<Choice> = vec![(tr("All").to_string(), current.is_none(), {
                let ui = self.clone();
                Rc::new(move || {
                    prefs::set("todayArea", serde_json::Value::Null);
                    refresh(&ui);
                })
            })];
            for (id, title) in &filters.areas {
                let (ui, id2, active) = (self.clone(), id.clone(), current.as_deref() == Some(id.as_str()));
                choices.push((
                    title.clone(),
                    active,
                    Rc::new(move || {
                        prefs::set(
                            "todayArea",
                            if active {
                                serde_json::Value::Null
                            } else {
                                id2.clone().into()
                            },
                        );
                        refresh(&ui);
                    }),
                ));
            }
            section(tr("Area"), choices, "area");
        }
        let current_tag = self.active_tag(&account);
        if !filters.tags.is_empty() || current_tag.is_some() {
            let mut choices: Vec<Choice> = vec![(tr("All").to_string(), current_tag.is_none(), {
                let ui = self.clone();
                Rc::new(move || {
                    *ui.tag_filter.borrow_mut() = None;
                    refresh(&ui);
                })
            })];
            for (id, title) in &filters.tags {
                let (ui, id2, active) = (
                    self.clone(),
                    id.clone(),
                    current_tag.as_deref() == Some(id.as_str()),
                );
                choices.push((
                    title.clone(),
                    active,
                    Rc::new(move || {
                        *ui.tag_filter.borrow_mut() = (!active).then(|| id2.clone());
                        refresh(&ui);
                    }),
                ));
            }
            section(tr("Tags"), choices, "tag");
        }
        if filters.duration_list.is_some() {
            let current = duration_filter(list);
            let mut choices: Vec<Choice> = vec![];
            for max in lists::DURATION_FILTERS.iter().copied().map(Some).chain([None]) {
                let text = match max {
                    Some(m) => tr("≤ {d}").replace("{d}", &misc::format_duration(m, hour_unit())),
                    None => tr("Off").to_string(),
                };
                let ui = self.clone();
                choices.push((
                    text,
                    current == max,
                    Rc::new(move || {
                        set_duration_filter(list, max);
                        refresh(&ui);
                    }),
                ));
            }
            section(tr("Duration"), choices, "duration");
        }
        root.upcast()
    }

    /// Focus mode on Today: only the day's tasks, without the sidebar.
    pub(super) fn toggle_focus(self: &Rc<Self>) {
        self.focus.set(!self.focus.get());
        prefs::set("focusMode", self.focus.get().into());
        self.render();
    }
}
