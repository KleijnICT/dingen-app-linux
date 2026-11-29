//! Review, like the web app's: the projects and areas due for review in a
//! list beside the sidebar (which folds to a rail), the chosen one as its
//! own page with "Mark reviewed", which moves on to the next. When each is
//! due, the order and what comes next are the core's (`review`).

use super::*;
use crate::edit;
use dingen_core::review::{self, Entry, Every};
use serde_json::json;

/// The local date of an instant, for `reviewedAt` on this device's clock.
fn local_date_of(instant: &str) -> String {
    day_of_instant(instant)
}

/// "3 weeks ago", "1 dag geleden".
pub(super) fn ago(n: i64, unit: &str) -> String {
    let dutch = crate::i18n::language() == "nl";
    let one = n == 1;
    let word = match (unit, dutch, one) {
        ("day", false, true) => "day",
        ("day", false, false) => "days",
        ("week", false, true) => "week",
        ("week", false, false) => "weeks",
        ("month", false, true) => "month",
        ("month", false, false) => "months",
        ("year", false, true) => "year",
        ("year", false, false) => "years",
        ("day", true, true) => "dag",
        ("day", true, false) => "dagen",
        ("week", true, true) => "week",
        ("week", true, false) => "weken",
        ("month", true, true) => "maand",
        ("month", true, false) => "maanden",
        (_, true, _) => "jaar",
        _ => "years",
    };
    if dutch {
        format!("{n} {word} geleden")
    } else {
        format!("{n} {word} ago")
    }
}

impl Ui {
    /// The review queue on this device's clock.
    pub(super) fn review_queue(&self, account: &Account) -> Vec<Entry> {
        review::queue(account, &today(), &local_date_of)
    }

    /// The item shown on the Review page: the one picked, else the first due.
    pub(super) fn review_selected(&self, account: &Account) -> Option<(&'static str, String)> {
        let live = |id: &str| -> Option<(&'static str, String)> {
            if account.project(id).is_some_and(|p| !p.deleted) {
                Some(("project", id.to_string()))
            } else if account.area(id).is_some_and(|a| !a.deleted) {
                Some(("area", id.to_string()))
            } else {
                None
            }
        };
        let picked = self.review_pick.borrow().clone();
        picked
            .as_deref()
            .and_then(live)
            .or_else(|| self.review_queue(account).first().and_then(|e| live(&e.id)))
    }

    /// The Review page: the chosen item as its own page.
    pub(super) fn render_review(self: &Rc<Self>, account: &Account, containers: &Containers, today: &str) {
        self.render_review_list(account, containers);
        match self.review_selected(account) {
            Some(("project", id)) => {
                if let Some(project) = account.project(&id) {
                    self.render_project(account, containers, today, project);
                }
            }
            Some((_, id)) => {
                if let Some(area) = account.area(&id) {
                    self.render_area(account, containers, today, area);
                }
            }
            None => {
                self.page_title(tr("Review"));
                self.empty_state(
                    "Nothing to review",
                    "Projects and areas come back here when their review is due.",
                );
            }
        }
    }

    /// The list of what is due beside the sidebar, each with when it was last
    /// reviewed and its open tasks.
    fn render_review_list(self: &Rc<Self>, account: &Account, containers: &Containers) {
        clear(&self.review_list);
        let palette = self.palette();
        let queue = self.review_queue(account);
        self.review_count.set_text(&queue.len().to_string());
        let selected = self.review_selected(account).map(|(_, id)| id);
        let due_areas: Vec<&str> = queue
            .iter()
            .filter(|e| e.kind == "area")
            .map(|e| e.id.as_str())
            .collect();
        let today = today();
        for entry in &queue {
            let (image, title, raw, nested): (gtk::Widget, String, Option<&dingen_core::model::Obj>, bool) =
                if entry.kind == "area" {
                    let area = account.area(&entry.id);
                    let color = palette.area(area.and_then(|a| a.color.as_deref())).to_string();
                    (
                        area_icon(area.and_then(|a| a.icon.as_deref()), &color, 18).upcast(),
                        super::sheets::title_or(area.map(|a| a.title.as_str()).unwrap_or(""), "New area"),
                        area.map(|a| &a.raw),
                        false,
                    )
                } else {
                    let project = account.project(&entry.id);
                    let progress = containers
                        .progress_by_project
                        .get(&entry.id)
                        .copied()
                        .unwrap_or(0.0);
                    let someday = project.is_some_and(|p| p.when == When::Someday);
                    let in_due_area = project
                        .and_then(|p| p.area_id.as_deref())
                        .is_some_and(|a| due_areas.contains(&a));
                    (
                        progress_pie(progress, palette.get("accent"), someday).upcast(),
                        super::sheets::title_or(
                            project.map(|p| p.title.as_str()).unwrap_or(""),
                            "New project",
                        ),
                        project.map(|p| &p.raw),
                        in_due_area,
                    )
                };
            let reviewed = raw.and_then(|raw| review::reviewed_on(raw, &local_date_of));
            let last = match review::age(reviewed.as_deref(), &today) {
                None => tr("never reviewed").to_string(),
                Some((0, "day")) => tr("last reviewed today").to_string(),
                Some((n, unit)) => tr("last reviewed {when}").replace("{when}", &ago(n, unit)),
            };
            let open = review::open_count(entry.kind, &entry.id, &account.tasks);
            let note = format!("{last} · {}", tr("{n} open").replace("{n}", &open.to_string()));
            let content = row_box(10);
            image.set_valign(gtk::Align::Start);
            image.set_margin_top(2);
            content.append(&image);
            let text = column(0);
            let name = label(&title, &[]);
            name.set_ellipsize(pango::EllipsizeMode::End);
            text.append(&name);
            let small = label(&note, &["task-sub"]);
            small.set_wrap(true);
            text.append(&small);
            content.append(&text);
            let button = gtk::Button::new();
            button.set_child(Some(&content));
            button.add_css_class("nav-item");
            button.add_css_class("review-item");
            if nested {
                button.add_css_class("project");
            }
            button.set_widget_name(&format!("review:{}", entry.id));
            if selected.as_deref() == Some(entry.id.as_str()) {
                button.add_css_class("active");
            }
            let (ui, id) = (self.clone(), entry.id.clone());
            button.connect_clicked(move |_| {
                *ui.review_pick.borrow_mut() = Some(id.clone());
                ui.close_panel();
                ui.render();
                ui.content_scroll.vadjustment().set_value(0.0);
            });
            self.review_list.append(&button);
        }
        if queue.is_empty() {
            let text = label(tr("Nothing to review"), &["settings-hint"]);
            text.set_margin_start(10);
            self.review_list.append(&text);
        }
    }

    /// Marks the shown item reviewed (now) and moves on to the next.
    pub(super) fn mark_reviewed(self: &Rc<Self>) {
        let account = self.account.borrow().clone();
        let Some((kind, id)) = self.review_selected(&account) else {
            return;
        };
        let queue: Vec<String> = self.review_queue(&account).into_iter().map(|e| e.id).collect();
        *self.review_pick.borrow_mut() = review::select_after(&queue, &id);
        let now = dingen_core::dates::instant_from_ms(dingen_core::hlc::wall_now());
        self.write(vec![edit::change(kind, &id, json!({ "reviewedAt": now }))]);
        self.content_scroll.vadjustment().set_value(0.0);
    }

    /// "Review every N days/weeks/months/years" for a project or area, saved at
    /// once; the default (every week) is stored as null.
    pub(super) fn review_every_panel(self: &Rc<Self>, kind: &'static str, id: &str) -> gtk::Widget {
        let account = self.account.borrow().clone();
        let raw = match kind {
            "project" => account.project(id).map(|p| p.raw.clone()),
            _ => account.area(id).map(|a| a.raw.clone()),
        }
        .unwrap_or_default();
        let every = Every::read(&raw);
        let root = column(8);
        root.set_width_request(264);
        root.add_css_class("review-every");
        let line = row_box(8);
        let every_label = label(tr("Review every"), &[]);
        line.append(&every_label);
        let n = gtk::SpinButton::with_range(1.0, 999.0, 1.0);
        a11y::labelled_by(&n, &every_label);
        n.set_value(every.n as f64);
        n.set_widget_name("review-every:n");
        line.append(&n);
        let units = ["day", "week", "month", "year"];
        let names: Vec<&str> = ["days", "weeks", "months", "years"]
            .iter()
            .map(|u| tr(u))
            .collect();
        let unit = gtk::DropDown::from_strings(&names);
        a11y::labelled_by(&unit, &every_label);
        unit.set_selected(units.iter().position(|u| *u == every.unit).unwrap_or(1) as u32);
        unit.set_widget_name("review-every:unit");
        line.append(&unit);
        root.append(&line);
        let next = label("", &["settings-hint"]);
        root.append(&next);
        let show_next = {
            let (next, id, ui) = (next.clone(), id.to_string(), self.clone());
            move |every: Every| {
                let account = ui.account.borrow();
                let raw = match kind {
                    "project" => account.project(&id).map(|p| p.raw.clone()),
                    _ => account.area(&id).map(|a| a.raw.clone()),
                }
                .unwrap_or_default();
                let date = review::next_review_on(
                    review::reviewed_on(&raw, &local_date_of).as_deref(),
                    every,
                    &today(),
                );
                next.set_text(&tr("Next review: {date}").replace("{date}", &date_words(&date, &today())));
            }
        };
        show_next(every);
        let save = {
            let (ui, id, n, unit, show_next) = (
                self.clone(),
                id.to_string(),
                n.clone(),
                unit.clone(),
                show_next.clone(),
            );
            move || {
                let every = Every {
                    n: n.value_as_int() as i64,
                    unit: units[unit.selected() as usize % 4],
                };
                let value = if every == review::WEEKLY {
                    serde_json::Value::Null
                } else {
                    json!({ "n": every.n, "unit": every.unit })
                };
                ui.write(vec![edit::change(kind, &id, json!({ "reviewEvery": value }))]);
                show_next(every);
            }
        };
        let s = save.clone();
        n.connect_value_changed(move |_| s());
        let s = save.clone();
        unit.connect_selected_notify(move |_| s());
        let back = gtk::Button::with_label(tr("Back to every week"));
        back.add_css_class("link");
        back.set_halign(gtk::Align::Start);
        let (n2, unit2) = (n.clone(), unit.clone());
        back.connect_clicked(move |_| {
            n2.set_value(1.0);
            unit2.set_selected(1);
        });
        root.append(&back);
        root.upcast()
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn ago_in_words() {
        if crate::i18n::language() == "en" {
            assert_eq!(super::ago(1, "day"), "1 day ago");
            assert_eq!(super::ago(3, "week"), "3 weeks ago");
        }
    }
}
