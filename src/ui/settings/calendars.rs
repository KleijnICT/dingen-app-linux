//! The Calendars tab: calendars by their secret iCal address, with a name,
//! a colour and an area; rename, recolour, move to an area, remove. The
//! address itself stays on the server (api.md §2.2).

use super::super::*;
use super::{error_text, group, hint};
use serde_json::{json, Value};

const COLORS: [&str; 10] = [
    "gray", "red", "orange", "yellow", "green", "mint", "blue", "indigo", "purple", "pink",
];

fn calendar_error(error: &dingen_core::api::ApiError) -> String {
    if let dingen_core::api::ApiError::Refused { error: code, .. } = error {
        let text = match code.as_str() {
            "invalid_url" => "That is not a valid https:// or webcal:// address.",
            "feed_unreachable" => "The calendar could not be reached. Check the address.",
            "feed_invalid" => "The address does not return a calendar (ICS).",
            "feed_too_large" => "The calendar is too large (more than 10 MB).",
            _ => "",
        };
        if !text.is_empty() {
            return tr(text).to_string();
        }
    }
    error_text(error)
}

pub(super) fn tab(ui: &Rc<Ui>) -> gtk::Widget {
    let root = column(24);
    root.append(&hint(tr(
        "Show appointments from your calendars in Today and Upcoming. Dingen only reads them; it never writes to a calendar.",
    )));
    let list = column(16);
    list.set_widget_name("calendars:list");
    root.append(&list);

    let add = group(tr("Add calendar"));
    let name = gtk::Entry::new();
    a11y::placeholder(&name, Some(tr("Name, e.g. Work")));
    name.add_css_class("field");
    name.set_widget_name("calendar:new-name");
    let url = gtk::Entry::new();
    a11y::placeholder(&url, Some(tr("Secret iCal address (https:// or webcal://)")));
    url.add_css_class("field");
    url.set_widget_name("calendar:new-url");
    let error = label("", &["signin-error"]);
    error.set_wrap(true);
    error.set_visible(false);
    let button = gtk::Button::with_label(tr("Add calendar"));
    button.add_css_class("button-primary");
    button.set_halign(gtk::Align::Start);
    button.set_widget_name("calendar:add");
    add.append(&name);
    add.append(&url);
    add.append(&error);
    add.append(&button);
    add.append(&hint(tr(
        "Most calendar apps have a private iCal (ICS) link in the calendar's settings, such as \"Secret address in iCal format\" or \"Publish calendar\". The link stays on the server; only its host is shown.",
    )));
    root.append(&add);

    let refill = {
        let (ui, list) = (ui.clone(), list.clone());
        Rc::new(move || fill(&ui, &list))
    };
    refill();
    let submit = {
        let (ui, name, url, error, button, refill) = (
            ui.clone(),
            name.clone(),
            url.clone(),
            error.clone(),
            button.clone(),
            refill.clone(),
        );
        move || {
            let (n, u) = (name.text().trim().to_string(), url.text().trim().to_string());
            if n.is_empty() || u.is_empty() {
                return;
            }
            button.set_sensitive(false);
            button.set_label(tr("Checking…"));
            error.set_visible(false);
            let (ui2, name2, url2, error2, button2, refill2) = (
                ui.clone(),
                name.clone(),
                url.clone(),
                error.clone(),
                button.clone(),
                refill.clone(),
            );
            ui.rest(
                move |api| api.add_calendar(&n, &u, None, None),
                move |result| {
                    button2.set_sensitive(true);
                    button2.set_label(tr("Add calendar"));
                    match result {
                        Ok(_) => {
                            name2.set_text("");
                            url2.set_text("");
                            refill2();
                            ui2.fetch_calendar(true);
                        }
                        Err(e) => {
                            error2.set_text(&calendar_error(&e));
                            error2.set_visible(true);
                        }
                    }
                },
            );
        }
    };
    let s = submit.clone();
    button.connect_clicked(move |_| s());
    url.connect_activate(move |_| submit());
    root.upcast()
}

/// The calendars, each with its name, host, colour, area and Remove.
fn fill(ui: &Rc<Ui>, list: &gtk::Box) {
    let (ui2, list2) = (ui.clone(), list.clone());
    ui.rest(
        |api| api.calendars(),
        move |result| {
            clear(&list2);
            let calendars = match result {
                Ok(answer) => answer["calendars"].as_array().cloned().unwrap_or_default(),
                Err(e) => {
                    list2.append(&hint(&error_text(&e)));
                    return;
                }
            };
            if calendars.is_empty() {
                list2.append(&hint(tr("No calendars yet.")));
            }
            for calendar in calendars {
                list2.append(&row(&ui2, &list2, &calendar));
            }
        },
    );
}

fn row(ui: &Rc<Ui>, list: &gtk::Box, calendar: &Value) -> gtk::Widget {
    let id = calendar["id"].as_str().unwrap_or_default().to_string();
    let name = calendar["name"].as_str().unwrap_or_default().to_string();
    let color = calendar["color"].as_str().map(str::to_string);
    let area = calendar["areaId"].as_str().map(str::to_string);
    let card = column(8);
    card.add_css_class("calendar-card");
    card.set_widget_name(&format!("calendar:{name}"));
    let change = {
        let (ui, id, list) = (ui.clone(), id.clone(), list.clone());
        Rc::new(move |fields: Value| {
            let (ui2, list2, id2) = (ui.clone(), list.clone(), id.clone());
            ui.rest(
                move |api| api.change_calendar(&id2, &fields),
                move |_| {
                    fill(&ui2, &list2);
                    ui2.fetch_calendar(true);
                },
            );
        })
    };

    let top = row_box(8);
    let entry = gtk::Entry::new();
    entry.set_text(&name);
    entry.set_has_frame(false);
    entry.add_css_class("heading-input");
    entry.set_hexpand(true);
    a11y::tip(&entry, Some(tr("Calendar name")));
    entry.set_widget_name(&format!("calendar-name:{name}"));
    let c = change.clone();
    let saved = name.clone();
    entry.connect_activate(move |entry| {
        let text = entry.text().trim().to_string();
        if !text.is_empty() && text != saved {
            c(json!({ "name": text }));
        }
    });
    top.append(&entry);
    top.append(&label(
        calendar["host"].as_str().unwrap_or_default(),
        &["settings-hint"],
    ));
    let remove = gtk::Button::with_label(tr("Remove"));
    remove.add_css_class("button-secondary");
    remove.set_widget_name(&format!("calendar-remove:{name}"));
    top.append(&remove);
    card.append(&top);

    // Asking before removing, in the card itself.
    let question = row_box(8);
    question.set_visible(false);
    let text = label(
        &tr("Remove “{name}”? Its events disappear from Dingen; the calendar itself is not touched.")
            .replace("{name}", &name),
        &["settings-hint"],
    );
    text.set_wrap(true);
    text.set_hexpand(true);
    question.append(&text);
    let cancel = gtk::Button::with_label(tr("Cancel"));
    cancel.add_css_class("button-secondary");
    let confirm = gtk::Button::with_label(tr("Remove"));
    confirm.add_css_class("button-danger");
    confirm.set_widget_name(&format!("calendar-confirm:{name}"));
    question.append(&cancel);
    question.append(&confirm);
    card.append(&question);
    let shown = question.clone();
    remove.connect_clicked(move |_| shown.set_visible(true));
    let shown = question.clone();
    cancel.connect_clicked(move |_| shown.set_visible(false));
    let (ui2, id2, list2) = (ui.clone(), id.clone(), list.clone());
    confirm.connect_clicked(move |_| {
        let (ui3, list3, id3) = (ui2.clone(), list2.clone(), id2.clone());
        ui2.rest(
            move |api| api.remove_calendar(&id3).map(|_| Value::Null),
            move |_| {
                fill(&ui3, &list3);
                ui3.fetch_calendar(true);
            },
        );
    });

    let swatches = super::super::sheets::chip_row();
    for c in COLORS {
        let swatch = gtk::Button::new();
        swatch.add_css_class("swatch");
        swatch.add_css_class(&format!("swatch-{c}"));
        a11y::tip(&swatch, Some(a11y::color_word(c)));
        swatch.set_widget_name(&format!("calendar-color:{name}:{c}"));
        if color.as_deref().unwrap_or("gray") == c {
            swatch.add_css_class("pressed");
        }
        let change = change.clone();
        swatch.connect_clicked(move |_| {
            change(json!({ "color": if c == "gray" { Value::Null } else { json!(c) } }))
        });
        swatches.append(&swatch);
    }
    card.append(&swatches);

    // The area, for Today's area filter.
    let account = ui.account.borrow();
    let mut areas: Vec<(Option<String>, String)> = vec![(None, tr("No area").to_string())];
    for area_id in views::containers(&account).areas {
        if let Some(a) = account.area(&area_id) {
            areas.push((
                Some(a.id.clone()),
                super::super::sheets::title_or(&a.title, "New area"),
            ));
        }
    }
    let names: Vec<&str> = areas.iter().map(|(_, n)| n.as_str()).collect();
    let line = row_box(8);
    let area_label = label(tr("Area"), &["settings-hint"]);
    line.append(&area_label);
    let dropdown = gtk::DropDown::from_strings(&names);
    a11y::labelled_by(&dropdown, &area_label);
    dropdown.set_widget_name(&format!("calendar-area:{name}"));
    dropdown.set_selected(areas.iter().position(|(id, _)| *id == area).unwrap_or(0) as u32);
    let ids: Vec<Option<String>> = areas.iter().map(|(id, _)| id.clone()).collect();
    dropdown.connect_selected_notify(move |d| {
        if let Some(choice) = ids.get(d.selected() as usize) {
            change(json!({ "areaId": choice }));
        }
    });
    line.append(&dropdown);
    card.append(&line);
    card.append(&hint(tr(
        "With an area filter on in Today, appointments from calendars of another area are hidden.",
    )));
    card.upcast()
}
