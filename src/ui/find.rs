//! Search (`/` or Ctrl+F, or the button in the sidebar's head): areas, open
//! projects and open tasks; choosing one goes there. And where a task is
//! shown, for search and for reminders.

use super::sheets::title_or;
use super::*;
use dingen_core::search::{self, Hit};

/// The page that shows a task: its project, its area, or the first list it is in.
pub(super) fn page_of_task(account: &Account, today: &str, id: &str) -> Page {
    let Some(task) = account.task(id) else {
        return Page::Today;
    };
    if let Some(project) = &task.project_id {
        return Page::Project(project.clone());
    }
    if let Some(area) = &task.area_id {
        return Page::Area(area.clone());
    }
    let lists = views::task_lists(account, today);
    let id = id.to_string();
    if lists.inbox.contains(&id) {
        Page::Inbox
    } else if lists.today.contains(&id) {
        Page::Today
    } else if lists.upcoming.iter().any(|d| d.id == id) {
        Page::Upcoming
    } else if lists.someday.contains(&id) {
        Page::Someday
    } else if lists.logbook.contains(&id) {
        Page::Logbook
    } else {
        Page::Anytime
    }
}

impl Ui {
    /// Goes to a task's page and opens it in the panel.
    pub(super) fn show_task(self: &Rc<Self>, id: &str) {
        if self.account.borrow().task(id).is_none() {
            // Not in the replica yet (a link at start-up): after the next sync.
            *self.link_task.borrow_mut() = Some(id.to_string());
            return;
        }
        let page = page_of_task(&self.account.borrow(), &today(), id);
        self.go(page);
        self.open(id);
        self.focus_row(id);
    }

    pub(super) fn open_search(self: &Rc<Self>) {
        if self.stack.visible_child_name().as_deref() != Some("main") {
            return;
        }
        let dialog = adw::Dialog::new();
        dialog.add_css_class("search-dialog");
        dialog.set_content_width(560);
        dialog.set_title(tr("Search"));
        let root = column(0);
        let head = row_box(10);
        head.add_css_class("search-field");
        head.append(&icon("search", self.palette().get("muted"), 18));
        let entry = gtk::Entry::new();
        entry.set_widget_name("edit:search");
        entry.set_placeholder_text(Some(tr("Search tasks, projects and areas")));
        entry.set_has_frame(false);
        entry.set_hexpand(true);
        entry.add_css_class("search-input");
        head.append(&entry);
        root.append(&head);
        let results = column(2);
        results.add_css_class("search-results");
        let scroll = gtk::ScrolledWindow::builder()
            .hscrollbar_policy(gtk::PolicyType::Never)
            .propagate_natural_height(true)
            .max_content_height(420)
            .child(&results)
            .build();
        root.append(&scroll);
        dialog.set_child(Some(&root));

        let hits: Rc<RefCell<Vec<Hit>>> = Rc::new(RefCell::new(vec![]));
        let active = Rc::new(Cell::new(0usize));
        let choose = {
            let (ui, dialog) = (self.clone(), dialog.clone());
            Rc::new(move |hit: &Hit| {
                dialog.close();
                match hit {
                    Hit::Area(id) => ui.go(Page::Area(id.clone())),
                    Hit::Project(id) => ui.go(Page::Project(id.clone())),
                    Hit::Task(id) => ui.show_task(id),
                }
            })
        };
        let draw = {
            let (ui, results, hits, active, choose, scroll) = (
                self.clone(),
                results.clone(),
                hits.clone(),
                active.clone(),
                choose.clone(),
                scroll.clone(),
            );
            Rc::new(move |query: &str| {
                clear(&results);
                // A dialog does not grow once shown: the list asks for its room.
                let rows = search::search(&ui.account.borrow(), query, 30).len().max(2) as i32;
                scroll.set_min_content_height(if query.trim().is_empty() {
                    0
                } else {
                    (rows * 40 + 12).min(420)
                });
                let account = ui.account.borrow();
                let palette = ui.palette();
                let containers = views::containers(&account);
                *hits.borrow_mut() = search::search(&account, query, 30);
                if query.trim().is_empty() {
                    results.set_visible(false);
                    return;
                }
                results.set_visible(true);
                if hits.borrow().is_empty() {
                    let empty = column(4);
                    empty.add_css_class("empty-state");
                    empty.append(&label(tr("Nothing found"), &["empty-title"]));
                    empty.append(&label(tr("Try another word, or fewer words."), &["empty-text"]));
                    results.append(&empty);
                    return;
                }
                for (i, hit) in hits.borrow().iter().enumerate() {
                    let content = row_box(10);
                    let (image, title, place): (gtk::Widget, String, Option<String>) = match hit {
                        Hit::Area(id) => {
                            let area = account.area(id);
                            let color = palette.area(area.and_then(|a| a.color.as_deref())).to_string();
                            (
                                area_icon(area.and_then(|a| a.icon.as_deref()), &color, 16).upcast(),
                                title_or(area.map(|a| a.title.as_str()).unwrap_or(""), "New area"),
                                None,
                            )
                        }
                        Hit::Project(id) => {
                            let project = account.project(id);
                            let progress = containers.progress_by_project.get(id).copied().unwrap_or(0.0);
                            let someday = project.is_some_and(|p| p.when == When::Someday);
                            (
                                progress_pie(progress, palette.get("accent"), someday).upcast(),
                                title_or(project.map(|p| p.title.as_str()).unwrap_or(""), "New project"),
                                None,
                            )
                        }
                        Hit::Task(id) => {
                            let task = account.task(id);
                            let check = gtk::Box::new(gtk::Orientation::Horizontal, 0);
                            check.add_css_class("check");
                            check.add_css_class("small");
                            check.set_valign(gtk::Align::Center);
                            (
                                check.upcast(),
                                title_or(task.map(|t| t.title.as_str()).unwrap_or(""), "Untitled"),
                                task.and_then(|t| Ui::place_of(&account, t)),
                            )
                        }
                    };
                    content.append(&image);
                    let name = label(&title, &["search-title"]);
                    name.set_hexpand(true);
                    name.set_ellipsize(pango::EllipsizeMode::End);
                    content.append(&name);
                    if let Some(place) = place {
                        content.append(&label(&place, &["meta"]));
                    }
                    let button = gtk::Button::new();
                    button.set_child(Some(&content));
                    button.add_css_class("search-hit");
                    button.set_widget_name(&format!("hit:{i}"));
                    if i == active.get() {
                        button.add_css_class("active");
                    }
                    let (choose, hit) = (choose.clone(), hit.clone());
                    button.connect_clicked(move |_| choose(&hit));
                    results.append(&button);
                }
            })
        };
        draw("");
        let (d, a) = (draw.clone(), active.clone());
        entry.connect_changed(move |entry| {
            a.set(0);
            d(&entry.text());
        });
        let (hits2, choose2, active2) = (hits.clone(), choose.clone(), active.clone());
        entry.connect_activate(move |_| {
            let hit = hits2.borrow().get(active2.get()).cloned();
            if let Some(hit) = hit {
                choose2(&hit);
            }
        });
        let keys = gtk::EventControllerKey::new();
        let (field, hits2) = (entry.clone(), hits.clone());
        keys.connect_key_pressed(move |_, key, _, _| {
            let count = hits2.borrow().len();
            let next = match key {
                gtk::gdk::Key::Down => (active.get() + 1).min(count.saturating_sub(1)),
                gtk::gdk::Key::Up => active.get().saturating_sub(1),
                _ => return glib::Propagation::Proceed,
            };
            active.set(next);
            draw(&field.text());
            glib::Propagation::Stop
        });
        entry.add_controller(keys);
        dialog.present(Some(&self.window));
        entry.grab_focus();
    }
}
