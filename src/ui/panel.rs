//! The task panel on the right.

use super::*;

impl Ui {
    pub(super) fn render_panel(self: &Rc<Self>, account: &Account, today: &str) {
        let open = self.open_task.borrow().clone();
        let Some(task) = open
            .as_deref()
            .and_then(|id| account.task(id))
            .filter(|t| !t.deleted)
        else {
            *self.open_task.borrow_mut() = None;
            self.panel.set_reveal_child(false);
            return;
        };
        let palette = self.palette();
        clear(&self.panel_body);

        // The head says where the task lives: project › heading, or area.
        let mut place = Self::place_of(account, task).unwrap_or_default();
        if let Some(heading) = task
            .heading_id
            .as_deref()
            .and_then(|id| account.headings.iter().find(|h| h.id == id))
        {
            place.push_str(&format!(" › {}", heading.title));
        }
        self.panel_crumb.set_text(&place);

        let head = row_box(10);
        let check = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        check.add_css_class("check");
        check.set_valign(gtk::Align::Start);
        check.set_margin_top(3);
        if !task.is_open() {
            check.add_css_class("done");
        }
        head.append(&check);
        let title = label(&task.title, &["panel-title"]);
        title.set_wrap(true);
        title.set_selectable(true);
        flexible(&title);
        head.append(&title);
        self.panel_body.append(&head);

        if !task.notes.is_empty() {
            let notes = label(&task.notes, &["panel-notes"]);
            notes.set_wrap(true);
            flexible(&notes);
            notes.set_selectable(true);
            self.panel_body.append(&notes);
        }

        let field = |name: &str, value: &str| {
            let row = row_box(8);
            row.add_css_class("field-row");
            let name = label(tr_dynamic(name), &["field-label"]);
            name.set_valign(gtk::Align::Start);
            row.append(&name);
            let value = label(value, &[]);
            value.set_wrap(true);
            flexible(&value);
            row.append(&value);
            self.panel_body.append(&row);
        };
        let when = match &task.when {
            When::Inbox => tr("Inbox").to_string(),
            When::Anytime => tr("Anytime").to_string(),
            When::Someday => tr("Someday").to_string(),
            When::Date(date) => date_words(date, today),
        };
        match task.status.as_str() {
            "open" => field("When", &when),
            status => {
                let name = if status == "canceled" {
                    "Canceled"
                } else {
                    "Completed"
                };
                let day = task
                    .completed_at
                    .as_deref()
                    .map(day_of_instant)
                    .unwrap_or_default();
                field(name, &date_words(&day, today));
            }
        }
        if let Some(part) = task.daypart.as_deref().filter(|_| task.when.date().is_some()) {
            let name = match part {
                "morning" => "Morning",
                "afternoon" => "Afternoon",
                _ => "Evening",
            };
            field("Daypart", tr_dynamic(name));
        }
        if let Some(deadline) = task.deadline.as_deref() {
            field("Deadline", &date_words(deadline, today));
        }
        if let Some(minutes) = task.duration {
            field("Duration", &misc::format_duration(minutes, hour_unit()));
        }
        if let Some(reminder) = task.reminder.as_ref().filter(|_| task.when.date().is_some()) {
            let text = match reminder.days_before {
                0 => reminder.time.clone(),
                1 => tr("1 day before, {time}").replace("{time}", &reminder.time),
                n => tr("{n} days before, {time}")
                    .replace("{n}", &n.to_string())
                    .replace("{time}", &reminder.time),
            };
            field("Reminder", &text);
        }
        let template = task
            .template_id
            .as_deref()
            .and_then(|id| account.task(id))
            .filter(|t| !t.deleted);
        if let Some(text) = template.and_then(describe_repeat) {
            field("Repeat", &text);
        }
        let tags: Vec<&str> = task
            .tag_ids
            .iter()
            .filter_map(|id| account.tag(id))
            .filter(|t| !t.deleted)
            .map(|t| t.title.as_str())
            .collect();
        if !tags.is_empty() {
            let row = row_box(8);
            row.add_css_class("field-row");
            row.append(&label(tr("Tags"), &["field-label"]));
            let chips = row_box(6);
            for tag in tags {
                chips.append(&label(tag, &["chip"]));
            }
            row.append(&chips);
            self.panel_body.append(&row);
        }

        let items = account.checklist_of(&task.id);
        if !items.is_empty() {
            self.panel_body
                .append(&self.heading(tr("Checklist"), false, None));
            for item in items {
                let row = row_box(10);
                row.add_css_class("field-row");
                let box_ = gtk::Box::new(gtk::Orientation::Horizontal, 0);
                box_.add_css_class("check");
                box_.add_css_class("small");
                box_.set_valign(gtk::Align::Center);
                if item.done {
                    box_.add_css_class("done");
                    box_.append(&icon("check", palette.get("on_accent"), 10));
                }
                row.append(&box_);
                let text = label(&item.title, if item.done { &["item-done"] } else { &[] });
                text.set_wrap(true);
                flexible(&text);
                row.append(&text);
                self.panel_body.append(&row);
            }
        }
        self.panel.set_reveal_child(true);
    }
}
