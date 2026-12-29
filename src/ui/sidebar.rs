//! The sidebar, like the web app's: the lists with their counts, the loose
//! projects, the areas with their projects (folded shut per device), and the
//! foot with New list, Settings and the sync status. Lists, projects and
//! areas take dropped tasks; projects and areas are dragged to reorder or
//! move. `[` folds it to a rail of icons; its edge drags it wider.

use super::rows::Spot;
use super::sheets::{menu_row, title_or};
use super::*;
use crate::layout::{self, Edge, Limits};
use serde_json::json;

/// What a sidebar list takes when a task is dropped on it.
fn list_spot(page: &Page) -> Option<Spot> {
    Some(Spot::List(match page {
        Page::Inbox => "inbox",
        Page::Today => "today",
        Page::Anytime => "anytime",
        Page::Someday => "someday",
        _ => return None,
    }))
}

/// The number beside a list in the sidebar (none when 0): the tasks in Inbox
/// and Today, and the projects and areas due for review.
pub(super) fn nav_count(page: &Page, lists: &views::TaskLists, review_due: usize) -> usize {
    match page {
        Page::Inbox => lists.inbox.len(),
        Page::Today => lists.today.len(),
        Page::Review => review_due,
        _ => 0,
    }
}

/// The mark of a fixed list: its icon in its colour, as before its row in
/// the sidebar and before its page title (spec/entities.md §10.2).
pub(super) fn list_mark(page: &Page, palette: &Palette, size: i32) -> gtk::Image {
    let (name, color) = match page {
        Page::Review => ("list-restart", "evening"),
        Page::Anytime => ("anytime", "fg"),
        _ => {
            let name = LISTS
                .iter()
                .find(|(p, _, _)| p == page)
                .map_or("inbox", |(_, _, n)| *n);
            (name, name)
        }
    };
    icon(name, palette.get(color), size)
}

impl Ui {
    #[allow(clippy::too_many_arguments)]
    fn nav_item(
        self: &Rc<Self>,
        page: Page,
        image: &impl IsA<gtk::Widget>,
        title: &str,
        count: usize,
        class: &str,
        active: bool,
        drop: Option<Spot>,
        drag: Option<String>,
    ) -> gtk::Button {
        let rail = self.rail_now();
        let content = row_box(10);
        content.append(image);
        if !rail {
            let name = label(title, if title.is_empty() { &["untitled"] } else { &[] });
            flexible(&name);
            name.set_ellipsize(pango::EllipsizeMode::End);
            content.append(&name);
            if count > 0 {
                content.append(&label(&count.to_string(), &["nav-count"]));
            }
        }
        let button = gtk::Button::new();
        button.set_child(Some(&content));
        button.add_css_class("nav-item");
        button.add_css_class(class);
        if rail {
            button.add_css_class("rail-item");
            a11y::tip(&button, Some(title));
            content.set_halign(gtk::Align::Center);
        } else if matches!(page, Page::Project(_) | Page::Area(_)) && !title.is_empty() {
            // A long title is cut off with an ellipsis (the sidebar keeps
            // its width); the whole title shows on hover.
            button.set_tooltip_text(Some(title));
        }
        let name = match &page {
            Page::Project(id) => format!("nav:project:{id}"),
            Page::Area(id) => format!("nav:area:{id}"),
            _ => format!("nav:{}", class),
        };
        button.set_widget_name(&name);
        if active {
            button.add_css_class("active");
        }
        let ui = self.clone();
        button.connect_clicked(move |_| ui.go(page.clone()));
        if let Some(spot) = drop {
            self.drop_target(&button, spot);
        }
        if let Some(payload) = drag {
            self.drag_source(&button, payload);
        }
        button
    }

    pub(super) fn render_sidebar(self: &Rc<Self>, account: &Account, containers: &Containers, today: &str) {
        let palette = self.palette();
        let rail = self.rail_now();
        self.apply_sidebar_shape();
        let lists = views::task_lists(account, today);
        // How many projects and areas are due, the number the Review page shows.
        let due = self.review_queue(account).len();
        let page = self.page.borrow().clone();
        clear(&self.sidebar_list);
        if rail {
            let search = icon_button("search", tr("Search"), &palette);
            search.set_widget_name("rail:search");
            search.set_halign(gtk::Align::Center);
            let ui = self.clone();
            search.connect_clicked(move |_| ui.open_search());
            self.sidebar_list.append(&search);
        }
        for (list, title, name) in LISTS {
            // Review sits between Someday and the Logbook.
            if list == Page::Logbook {
                let image = list_mark(&Page::Review, &palette, 18);
                self.sidebar_list.append(&self.nav_item(
                    Page::Review,
                    &image,
                    tr("Review"),
                    nav_count(&Page::Review, &lists, due),
                    "review",
                    page == Page::Review,
                    None,
                    None,
                ));
            }
            let count = nav_count(&list, &lists, due);
            let image = list_mark(&list, &palette, 18);
            let drop = list_spot(&list);
            let active = page == list;
            self.sidebar_list.append(&self.nav_item(
                list,
                &image,
                tr(title),
                count,
                name,
                active,
                drop,
                None,
            ));
        }
        let divider = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        divider.add_css_class("sidebar-divider");
        self.sidebar_list.append(&divider);

        if rail {
            // The areas only, lit on their own page and their projects' pages.
            let lit = match &page {
                Page::Area(id) => Some(id.clone()),
                Page::Project(id) => account.project(id).and_then(|p| p.area_id.clone()),
                _ => None,
            };
            for id in &containers.areas {
                let Some(area) = account.area(id) else { continue };
                let color = palette.area(area.color.as_deref()).to_string();
                let image: gtk::Widget = match area.icon.as_deref() {
                    Some(_) => area_icon(area.icon.as_deref(), &color, 18).upcast(),
                    None => {
                        // Without an icon of its own, its first letter in its colour.
                        let letter: String = area
                            .title
                            .trim()
                            .chars()
                            .take(1)
                            .flat_map(char::to_uppercase)
                            .collect();
                        if letter.is_empty() {
                            area_icon(None, &color, 18).upcast()
                        } else {
                            let text = label(&letter, &["rail-letter"]);
                            text.set_markup(&format!(
                                "<span foreground=\"{color}\">{}</span>",
                                glib::markup_escape_text(&letter)
                            ));
                            text.upcast()
                        }
                    }
                };
                let title = title_or(&area.title, "New area");
                let active = lit.as_deref() == Some(id.as_str());
                self.sidebar_list.append(&self.nav_item(
                    Page::Area(id.clone()),
                    &image,
                    &title,
                    0,
                    "area",
                    active,
                    Some(Spot::Area(id.clone())),
                    None,
                ));
            }
            return;
        }

        let project_item = |project: &Project, color: &str, nested: bool| {
            let progress = containers
                .progress_by_project
                .get(&project.id)
                .copied()
                .unwrap_or(0.0);
            let pie = progress_pie(progress, color, project.when == When::Someday);
            self.nav_item(
                Page::Project(project.id.clone()),
                &pie,
                &title_or(&project.title, "New project"),
                0,
                if nested { "project" } else { "loose" },
                page == Page::Project(project.id.clone()),
                Some(Spot::Project(project.id.clone())),
                Some(format!("project:{}", project.id)),
            )
        };
        for id in &containers.loose_projects {
            if let Some(project) = account.project(id) {
                self.sidebar_list
                    .append(&project_item(project, palette.get("accent"), false));
            }
        }
        let collapsed = self.collapsed_areas.borrow().clone();
        for id in &containers.areas {
            let Some(area) = account.area(id) else { continue };
            let color = palette.area(area.color.as_deref()).to_string();
            let image = area_icon(area.icon.as_deref(), &color, 18);
            let projects = containers.projects_by_area.get(id).cloned().unwrap_or_default();
            let row = gtk::Overlay::new();
            let item = self.nav_item(
                Page::Area(id.clone()),
                &image,
                &title_or(&area.title, "New area"),
                0,
                "area",
                page == Page::Area(id.clone()),
                Some(Spot::Area(id.clone())),
                Some(format!("area:{id}")),
            );
            if !projects.is_empty() {
                // Room for the fold button laid over the row's end, so a
                // long title ends in its ellipsis before it.
                item.add_css_class("foldable");
            }
            row.set_child(Some(&item));
            let closed = collapsed.contains(id);
            if !projects.is_empty() {
                let chevron = icon_button(
                    if closed { "chevron-right" } else { "chevron-down" },
                    if closed { tr("Expand") } else { tr("Collapse") },
                    &palette,
                );
                chevron.add_css_class("small");
                chevron.add_css_class("area-toggle");
                if closed {
                    chevron.add_css_class("closed");
                }
                chevron.set_widget_name(&format!("fold:{id}"));
                chevron.set_halign(gtk::Align::End);
                chevron.set_margin_end(4);
                let (ui, area_id) = (self.clone(), id.clone());
                chevron.connect_clicked(move |_| ui.toggle_area(&area_id));
                row.add_overlay(&chevron);
            }
            self.sidebar_list.append(&row);
            if closed {
                continue;
            }
            for project_id in &projects {
                if let Some(project) = account.project(project_id) {
                    let pie_color = if area.color.is_some() {
                        color.as_str()
                    } else {
                        palette.get("accent")
                    };
                    self.sidebar_list.append(&project_item(project, pie_color, true));
                }
            }
        }
    }

    /// Folds an area's projects in the sidebar, or unfolds them; kept per device.
    fn toggle_area(self: &Rc<Self>, id: &str) {
        {
            let mut collapsed = self.collapsed_areas.borrow_mut();
            if !collapsed.remove(id) {
                collapsed.insert(id.to_string());
            }
            let ids: Vec<&String> = collapsed.iter().collect();
            prefs::set("collapsedAreas", json!(ids));
        }
        self.render();
    }

    /// The sidebar full or as a rail, at its width.
    fn apply_sidebar_shape(&self) {
        // In the review the sidebar folds to a rail, unless unfolded there.
        let reviewing = *self.page.borrow() == Page::Review;
        let rail = self.rail.get() || (reviewing && !self.review_open.get());
        self.review_slot.set_visible(reviewing);
        self.review_slot.set_width_request(self.sidebar_width.get());
        // Focus mode on Today: the sidebar steps aside.
        let hidden = self.focus.get() && *self.page.borrow() == Page::Today;
        self.sidebar_box.set_visible(!hidden);
        let palette = self.palette();
        self.sidebar_box.set_width_request(if rail {
            layout::RAIL
        } else {
            self.sidebar_width.get()
        });
        if rail {
            self.sidebar_box.add_css_class("rail");
        } else {
            self.sidebar_box.remove_css_class("rail");
        }
        self.sidebar_brand.set_visible(!rail);
        self.sidebar_search.set_visible(!rail);
        self.new_list_slot.set_visible(!rail);
        self.status_row.set_visible(!rail);
        self.sidebar_grip.set_visible(!rail && !hidden);
        self.foot_row.set_halign(if rail {
            gtk::Align::Center
        } else {
            gtk::Align::Fill
        });
        let fold = if rail {
            "panel-left-open"
        } else {
            "panel-left-close"
        };
        self.sidebar_fold
            .set_child(Some(&icon(fold, palette.get("muted"), 16)));
        a11y::tip(
            &self.sidebar_fold,
            Some(if rail {
                tr("Expand sidebar")
            } else {
                tr("Collapse sidebar")
            }),
        );
        self.sidebar_fold
            .set_halign(if rail { gtk::Align::Center } else { gtk::Align::End });
        self.sidebar_fold.set_hexpand(rail);
    }

    /// Whether the sidebar is a rail now: the user's fold, or the review's.
    pub(super) fn rail_now(&self) -> bool {
        self.rail.get() || (*self.page.borrow() == Page::Review && !self.review_open.get())
    }

    /// Folds the sidebar to a rail of icons, or unfolds it; kept per device.
    pub(super) fn toggle_rail(self: &Rc<Self>) {
        if *self.page.borrow() == Page::Review {
            self.review_open.set(!self.review_open.get());
            return self.render();
        }
        self.rail.set(!self.rail.get());
        prefs::set("sidebarCollapsed", json!(self.rail.get()));
        self.render();
    }

    /// The content of the New list sheet: a project or an area.
    pub(super) fn new_list_sheet(self: &Rc<Self>, popover: &gtk::Popover) -> gtk::Widget {
        let palette = self.palette();
        let list = column(0);
        list.set_width_request(264);
        let entry = |image: gtk::Widget, title: &'static str, hint: &'static str, name: &str| {
            let row = menu_row(&palette, "plus", "", false);
            let content = row_box(10);
            image.set_valign(gtk::Align::Start);
            image.set_margin_top(2);
            content.append(&image);
            let text = column(2);
            text.append(&label(tr(title), &["menu-strong"]));
            let small = label(tr(hint), &["menu-hint"]);
            small.set_wrap(true);
            small.set_max_width_chars(30);
            text.append(&small);
            content.append(&text);
            row.set_child(Some(&content));
            row.set_widget_name(name);
            row
        };
        let project = entry(
            progress_pie(0.0, palette.get("accent"), false).upcast(),
            "New project",
            "A goal with an end, made of tasks.",
            "new-list:project",
        );
        let (ui, popover2) = (self.clone(), popover.clone());
        project.connect_clicked(move |_| {
            popover2.popdown();
            ui.add_project(None);
        });
        list.append(&project);
        let area = entry(
            area_icon(None, palette.get("muted"), 16).upcast(),
            "New area",
            "A part of life with no end, like work or home.",
            "new-list:area",
        );
        let (ui, popover2) = (self.clone(), popover.clone());
        area.connect_clicked(move |_| {
            popover2.popdown();
            ui.add_area();
        });
        list.append(&area);
        list.upcast()
    }

    /// Makes a grip on an edge drag the sidebar or the panel wider, and take
    /// the arrow keys, Home, End and Enter (back to the default).
    pub(super) fn connect_grip(self: &Rc<Self>, grip: &gtk::Box, edge: Edge) {
        let (limits, key): (Limits, &str) = match edge {
            Edge::Right => (layout::SIDEBAR, "sidebarWidth"),
            Edge::Left => (layout::PANEL, "panelWidth"),
        };
        grip.add_css_class("resize-grip");
        grip.set_cursor_from_name(Some("col-resize"));
        grip.set_focusable(true);
        grip.set_widget_name(match edge {
            Edge::Right => "grip:sidebar",
            Edge::Left => "grip:panel",
        });
        a11y::tip(
            grip,
            Some(match edge {
                Edge::Right => tr("Resize sidebar"),
                Edge::Left => tr("Resize task panel"),
            }),
        );
        let drag = gtk::GestureDrag::new();
        let start = Rc::new(Cell::new(0));
        let (ui, s) = (self.clone(), start.clone());
        let g = grip.clone();
        drag.connect_drag_begin(move |_, _, _| {
            g.add_css_class("resizing");
            s.set(ui.width_of(edge));
        });
        let (ui, s) = (self.clone(), start.clone());
        drag.connect_drag_update(move |_, dx, _| {
            let max = layout::max_width(limits, ui.room_for(edge));
            ui.set_width(edge, layout::drag_width(s.get(), dx, edge, limits.min, max), None);
        });
        let ui = self.clone();
        let g = grip.clone();
        drag.connect_drag_end(move |_, _, _| {
            g.remove_css_class("resizing");
            prefs::set(key, json!(ui.width_of(edge)));
        });
        grip.add_controller(drag);
        let keys = gtk::EventControllerKey::new();
        let ui = self.clone();
        keys.connect_key_pressed(move |_, k, _, state| {
            let name = k.name().map(|n| n.to_string()).unwrap_or_default();
            let width = if name == "Return" || name == "KP_Enter" {
                Some(limits.default)
            } else {
                let max = layout::max_width(limits, ui.room_for(edge));
                let shift = state.contains(gtk::gdk::ModifierType::SHIFT_MASK);
                layout::key_width(&name, shift, ui.width_of(edge), edge, limits.min, max)
            };
            match width {
                Some(width) => {
                    ui.set_width(edge, width, Some(key));
                    glib::Propagation::Stop
                }
                None => glib::Propagation::Proceed,
            }
        });
        grip.add_controller(keys);
    }

    fn width_of(&self, edge: Edge) -> i32 {
        match edge {
            Edge::Right => self.sidebar_width.get(),
            Edge::Left => self.panel_width.get(),
        }
    }

    /// The window less what sits beside the list, for the part at `edge`.
    fn room_for(&self, edge: Edge) -> i32 {
        let window = self.window.width();
        match edge {
            Edge::Right => {
                window
                    - if self.panel.reveals_child() {
                        self.panel_width.get()
                    } else {
                        0
                    }
            }
            Edge::Left => {
                window
                    - if self.rail.get() {
                        layout::RAIL
                    } else {
                        self.sidebar_width.get()
                    }
            }
        }
    }

    fn set_width(&self, edge: Edge, width: i32, save: Option<&str>) {
        match edge {
            Edge::Right => {
                self.sidebar_width.set(width);
                if !self.rail.get() {
                    self.sidebar_box.set_width_request(width);
                }
            }
            Edge::Left => {
                self.panel_width.set(width);
                self.panel_box.set_width_request(width);
            }
        }
        if let Some(key) = save {
            prefs::set(key, json!(width));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn review_shows_how_many_are_due() {
        let lists = views::TaskLists {
            inbox: vec!["a".into(), "b".into()],
            today: vec!["c".into()],
            ..Default::default()
        };
        assert_eq!(nav_count(&Page::Review, &lists, 3), 3);
        assert_eq!(nav_count(&Page::Review, &lists, 0), 0);
        assert_eq!(nav_count(&Page::Inbox, &lists, 3), 2);
        assert_eq!(nav_count(&Page::Today, &lists, 3), 1);
        assert_eq!(nav_count(&Page::Logbook, &lists, 3), 0);
    }
}
