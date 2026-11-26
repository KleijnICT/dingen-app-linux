//! The sidebar: the lists, projects and areas, and its foot.

use super::*;

impl Ui {
    pub(super) fn nav_item(
        self: &Rc<Self>,
        page: Page,
        image: &impl IsA<gtk::Widget>,
        title: &str,
        count: usize,
        class: &str,
    ) -> gtk::Button {
        let content = row_box(10);
        content.append(image);
        let name = label(title, &[]);
        flexible(&name);
        name.set_ellipsize(pango::EllipsizeMode::End);
        content.append(&name);
        if count > 0 {
            content.append(&label(&count.to_string(), &["nav-count"]));
        }
        let button = gtk::Button::new();
        button.set_child(Some(&content));
        button.add_css_class("nav-item");
        button.add_css_class(class);
        if *self.page.borrow() == page {
            button.add_css_class("active");
        }
        let ui = self.clone();
        button.connect_clicked(move |_| ui.go(page.clone()));
        button
    }

    pub(super) fn render_sidebar(self: &Rc<Self>, account: &Account, containers: &Containers, today: &str) {
        let palette = self.palette();
        let lists = views::task_lists(account, today);
        clear(&self.sidebar_list);
        for (page, title, name) in LISTS {
            let count = match page {
                Page::Inbox => lists.inbox.len(),
                Page::Today => lists.today.len(),
                _ => 0,
            };
            let image = icon(name, palette.get(if name == "anytime" { "fg" } else { name }), 18);
            self.sidebar_list
                .append(&self.nav_item(page, &image, tr(title), count, "list"));
        }
        let divider = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        divider.add_css_class("sidebar-divider");
        self.sidebar_list.append(&divider);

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
                &project.title,
                0,
                if nested { "project" } else { "loose" },
            )
        };
        for id in &containers.loose_projects {
            if let Some(project) = account.project(id) {
                self.sidebar_list
                    .append(&project_item(project, palette.get("accent"), false));
            }
        }
        for id in &containers.areas {
            let Some(area) = account.area(id) else { continue };
            let color = palette.area(area.color.as_deref()).to_string();
            let image = area_icon(area.icon.as_deref(), &color, 18);
            self.sidebar_list
                .append(&self.nav_item(Page::Area(id.clone()), &image, &area.title, 0, "area"));
            for project_id in containers.projects_by_area.get(id).into_iter().flatten() {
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

    /// Opens Search (item 5 fills it in).
    pub(super) fn open_search(self: &Rc<Self>) {}

    /// Folds the sidebar to a rail of icons, or unfolds it.
    pub(super) fn toggle_rail(self: &Rc<Self>) {}
}
