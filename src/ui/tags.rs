//! Managing tags, in the settings sheet: add, rename, nest under another
//! tag, delete (it comes off its tasks; the tags under it move to the top),
//! with the number of open tasks of each.

use super::sheets::MenuItem;
use super::*;
use crate::edit;
use serde_json::json;

/// Tags as a tree (the core's `tag_tree::tree`): each with its depth.
fn tree(account: &Account) -> Vec<(dingen_core::model::Tag, usize)> {
    dingen_core::tag_tree::tree(&account.tags)
        .into_iter()
        .filter_map(|(id, depth)| account.tag(&id).cloned().map(|t| (t, depth)))
        .collect()
}

impl Ui {
    /// The tags page of the settings sheet.
    pub(super) fn tags_page(self: &Rc<Self>, back: impl Fn() + 'static) -> gtk::Widget {
        let root = column(6);
        root.set_width_request(300);
        let head = super::sheets::menu_row(&self.palette(), "chevron-left", tr("Tags"), false);
        head.add_css_class("menu-back");
        head.connect_clicked(move |_| back());
        root.append(&head);
        let body = column(4);
        root.append(&body);
        fill_tags(self, &body, None);
        root.upcast()
    }
}

fn fill_tags(ui: &Rc<Ui>, body: &gtk::Box, message: Option<String>) {
    clear(body);
    let account = ui.account.borrow().clone();
    let palette = ui.palette();
    let refill = {
        let (ui, body) = (ui.clone(), body.clone());
        move |message: Option<String>| {
            // The worker sends the change back in a moment.
            let (ui, body) = (ui.clone(), body.clone());
            glib::timeout_add_local_once(std::time::Duration::from_millis(150), move || {
                fill_tags(&ui, &body, message)
            });
        }
    };

    let add = gtk::Entry::new();
    add.set_widget_name("edit:new-tag");
    add.set_placeholder_text(Some(tr("New tag…")));
    add.add_css_class("field");
    let (ui2, refill2) = (ui.clone(), refill.clone());
    add.connect_activate(move |entry| {
        let account = ui2.account.borrow().clone();
        let typed = entry.text().to_string();
        let taken = edit::rename_tag(&account, "", &typed) == Err("taken");
        if taken {
            let name = misc::normalize_tag(&typed);
            refill2(Some(
                tr("There is already a tag called “{name}”.").replace("{name}", &name),
            ));
            return;
        }
        if let Some((_, Some(create))) = edit::tag_for_name(&account, &typed, &dingen_core::ids::ulid()) {
            ui2.write(vec![create]);
        }
        entry.set_text("");
        refill2(None);
    });
    body.append(&add);
    if let Some(message) = message {
        let text = label(&message, &["signin-error"]);
        text.set_wrap(true);
        body.append(&text);
    }

    let tags = tree(&account);
    if tags.is_empty() {
        let hint = label(
            tr("No tags yet. Type a name above and press Enter."),
            &["sheet-text"],
        );
        hint.set_wrap(true);
        body.append(&hint);
        return;
    }
    let counts = dingen_core::tag_tree::open_task_counts(&account.tasks);
    let list = column(0);
    for (tag, depth) in tags {
        let row = row_box(6);
        row.add_css_class("tag-row");
        row.set_margin_start(depth as i32 * 16);
        let entry = gtk::Entry::new();
        entry.set_widget_name(&format!("edit:tag:{}", tag.title));
        entry.set_text(&tag.title);
        entry.set_has_frame(false);
        entry.add_css_class("tag-input");
        entry.set_hexpand(true);
        entry.set_tooltip_text(Some(&tr("New name for {name}").replace("{name}", &tag.title)));
        let (ui2, id, refill2) = (ui.clone(), tag.id.clone(), refill.clone());
        let rename = move |entry: &gtk::Entry| {
            let account = ui2.account.borrow().clone();
            match edit::rename_tag(&account, &id, &entry.text()) {
                Ok(Some(op)) => {
                    ui2.write(vec![op]);
                    refill2(None);
                }
                Ok(None) => {}
                Err("taken") => {
                    let name = misc::normalize_tag(&entry.text());
                    refill2(Some(
                        tr("There is already a tag called “{name}”.").replace("{name}", &name),
                    ));
                }
                Err(_) => refill2(None),
            }
        };
        let on_enter = rename.clone();
        entry.connect_activate(move |entry| on_enter(entry));
        let focus = gtk::EventControllerFocus::new();
        let field = entry.clone();
        focus.connect_leave(move |_| rename(&field));
        entry.add_controller(focus);
        row.append(&entry);
        let count = counts.get(&tag.id).copied().unwrap_or(0);
        let number = label(&count.to_string(), &["nav-count"]);
        number.set_tooltip_text(Some(
            &tr("Open tasks: {count}").replace("{count}", &count.to_string()),
        ));
        row.append(&number);

        // Move under another tag, or delete.
        let (ui2, id, refill2) = (ui.clone(), tag.id.clone(), refill.clone());
        let move_under = MenuItem::panel("Move under…", "corner-down-right", move |popover| {
            let account = ui2.account.borrow().clone();
            let current = account.tag(&id).and_then(|t| t.parent_id.clone());
            let list = column(0);
            list.add_css_class("move-list");
            let mut choices = vec![(None, tr("Top level").to_string())];
            choices.extend(
                dingen_core::tag_tree::valid_parents(&account.tags, &id, &Default::default())
                    .into_iter()
                    .filter_map(|(tag, _)| account.tag(&tag).map(|t| (Some(t.id.clone()), t.title.clone()))),
            );
            for (parent, name) in choices {
                let button = gtk::Button::with_label(&name);
                button.add_css_class("move-item");
                button.set_widget_name(&format!("tag-parent:{name}"));
                if parent == current {
                    button.add_css_class("pressed");
                }
                let (ui3, id2, popover2, refill3) =
                    (ui2.clone(), id.clone(), popover.clone(), refill2.clone());
                button.connect_clicked(move |_| {
                    ui3.write(vec![edit::change("tag", &id2, json!({ "parentId": parent }))]);
                    popover2.popdown();
                    refill3(None);
                });
                list.append(&button);
            }
            list.upcast()
        });
        let has_children = account
            .tags
            .iter()
            .any(|t| !t.deleted && t.parent_id.as_deref() == Some(tag.id.as_str()));
        let question: &'static str = if has_children {
            "Delete “{name}”? It comes off its tasks; the tasks stay. The tags directly under it move to the top level."
        } else {
            "Delete “{name}”? It comes off its tasks; the tasks stay."
        };
        let (ui2, id, refill2) = (ui.clone(), tag.id.clone(), refill.clone());
        let delete = MenuItem::Action {
            label: "Delete",
            icon: "trash",
            danger: true,
            shortcut: None,
            confirm: Some(tr(question).replace("{name}", &tag.title)),
            run: Rc::new(move || {
                let account = ui2.account.borrow().clone();
                ui2.write(edit::delete_tag(&account, &id));
                refill2(None);
            }),
        };
        let menu = ui.more_menu(
            "Actions",
            &format!("tag-menu:{}", tag.title),
            vec![move_under, delete],
        );
        let _ = &palette;
        row.append(&menu);
        list.append(&row);
    }
    body.append(&list);
}
