//! The Administration tab, for administrators only, as the web app's: the
//! accounts, who may register (with the invitations), the back-ups and the
//! mail status (api.md §5.4–5.8). Each part loads on its own; a part the
//! server does not have (404) is left out.

use super::super::sheets::MenuItem;
use super::super::*;
use super::{error_text, group, hint, say};
use serde_json::Value;

/// Back-ups shown before "Show all".
const SHOWN: usize = 8;

const MODES: [(&str, &str, &str); 3] = [
    (
        "closed",
        "Nobody",
        "Nobody can create a new account on this server.",
    ),
    (
        "invite",
        "People with an invitation",
        "Only someone with an invitation link from an administrator can create an account.",
    ),
    (
        "open",
        "Anyone",
        "Anyone who can reach this server can create an account.",
    ),
];

/// An error of these endpoints, in words.
fn admin_error(error: &dingen_core::api::ApiError) -> String {
    if let dingen_core::api::ApiError::Refused {
        error: code, body, ..
    } = error
    {
        let text = match code.as_str() {
            "self" => "You cannot do this to your own account.",
            "last_admin" => "This server needs at least one administrator.",
            "not_blocked" => "Block the account before you delete it.",
            "confirm_mismatch" => "That is not the email address of this account.",
            "shared_space" => {
                "This account owns a shared space that others are in. It cannot be deleted yet."
            }
            "invalid_backup" => {
                let reason = body["issues"]
                    .as_array()
                    .and_then(|i| i.first())
                    .and_then(Value::as_str)
                    .unwrap_or_default();
                return tr("This backup cannot be restored: {reason}").replace("{reason}", reason);
            }
            _ => "",
        };
        if !text.is_empty() {
            return tr(text).to_string();
        }
    }
    error_text(error)
}

/// A day for people, from an instant: "26 Nov 2026".
pub(super) fn day_text(instant: &str) -> String {
    glib::DateTime::from_iso8601(instant, None)
        .and_then(|t| t.to_local())
        .and_then(|t| t.format("%-d %b %Y"))
        .map(String::from)
        .unwrap_or_else(|_| instant.chars().take(10).collect())
}

/// A moment for people, from an instant: "26 Nov 2026 14:53".
fn moment_text(instant: &str) -> String {
    glib::DateTime::from_iso8601(instant, None)
        .and_then(|t| t.to_local())
        .and_then(|t| t.format("%-d %b %Y %H:%M"))
        .map(String::from)
        .unwrap_or_else(|_| instant.to_string())
}

/// A size in bytes for people: "1.2 MB".
pub(super) fn size_text(bytes: u64) -> String {
    let units = ["B", "KB", "MB", "GB"];
    let mut n = bytes as f64;
    let mut unit = 0;
    while n >= 1024.0 && unit < units.len() - 1 {
        n /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{bytes} B")
    } else {
        format!("{n:.1} {}", units[unit])
    }
}

/// A secret shown once, with Copy and Done.
fn reveal(slot: &gtk::Box, sentence: &str, secret: &str, name: &str) {
    clear(slot);
    let box_ = column(8);
    box_.add_css_class("token-reveal");
    box_.append(&hint(sentence));
    let code = label(secret, &["token"]);
    code.set_selectable(true);
    code.set_wrap(true);
    code.set_wrap_mode(pango::WrapMode::Char);
    code.set_widget_name(name);
    box_.append(&code);
    let buttons = row_box(8);
    let copy = gtk::Button::with_label(tr("Copy link"));
    copy.add_css_class("button-primary");
    let text = secret.to_string();
    copy.connect_clicked(move |button| {
        button.clipboard().set_text(&text);
        button.set_label(tr("Copied"));
    });
    buttons.append(&copy);
    let done = gtk::Button::with_label(tr("Done"));
    done.add_css_class("link");
    let s = slot.clone();
    done.connect_clicked(move |_| clear(&s));
    buttons.append(&done);
    box_.append(&buttons);
    slot.append(&box_);
}

pub(super) fn tab(ui: &Rc<Ui>) -> gtk::Widget {
    let root = column(28);
    root.set_widget_name("admin-tab");
    let users = group(tr("Users"));
    root.append(&users);
    fill_users(ui, &users, None);
    let registration = group(tr("Registration"));
    root.append(&registration);
    fill_registration(ui, &registration);
    let backups = group(tr("Backups"));
    backups.set_widget_name("admin:backups");
    root.append(&backups);
    fill_backups(ui, &backups, false, None);
    let mail = group(tr("Email"));
    mail.set_visible(false);
    root.append(&mail);
    fill_mail(ui, &mail);
    root.upcast()
}

/// Keeps the title of a group and removes the rest.
fn reset_group(group: &gtk::Box) {
    let title = group.first_child();
    let mut child = title.as_ref().and_then(|t| t.next_sibling());
    while let Some(widget) = child {
        child = widget.next_sibling();
        group.remove(&widget);
    }
}

// --- users ---

/// The users part; `message` (the answer to an action) shows above the list.
fn fill_users(ui: &Rc<Ui>, users: &gtk::Box, message: Option<String>) {
    let (ui2, users2) = (ui.clone(), users.clone());
    ui.rest(
        |api| api.users(),
        move |result| {
            reset_group(&users2);
            let list = match result {
                Ok(answer) => answer["users"].as_array().cloned().unwrap_or_default(),
                Err(e) => {
                    users2.append(&hint(&admin_error(&e)));
                    return;
                }
            };
            // Answers to actions (a reset link, a message) show above the list.
            let slot = column(8);
            if let Some(text) = &message {
                let line = hint(text);
                line.set_widget_name("admin:users-message");
                slot.append(&line);
            }
            users2.append(&slot);
            for user in &list {
                users2.append(&user_row(&ui2, &users2, &slot, user));
            }
        },
    );
}

fn user_row(ui: &Rc<Ui>, users: &gtk::Box, slot: &gtk::Box, user: &Value) -> gtk::Widget {
    let id = user["id"].as_str().unwrap_or_default().to_string();
    let email = user["email"].as_str().unwrap_or_default().to_string();
    let me = ui
        .session
        .borrow()
        .as_ref()
        .map(|s| s.user_id.trim_start_matches("user:") == id)
        .unwrap_or(false);
    let is_admin = user["isAdmin"] == true;
    let blocked = user["blockedAt"].as_str();
    let two_step = user["totpEnabled"] == true;

    let row = row_box(12);
    row.add_css_class("agent-item");
    row.set_widget_name(&format!("user:{email}"));
    let text = column(2);
    text.set_hexpand(true);
    let name = if me {
        format!("{email} {}", tr("(you)"))
    } else {
        email.clone()
    };
    text.append(&label(&name, &["settings-group-title"]));
    let mut facts: Vec<String> = vec![];
    if is_admin {
        facts.push(tr("Administrator").to_string());
    }
    if let Some(at) = blocked {
        facts.push(tr("Blocked since {date}").replace("{date}", &day_text(at)));
    }
    if two_step {
        facts.push(tr("Two-step verification on").to_string());
    }
    facts.push(tr("joined {date}").replace(
        "{date}",
        &day_text(user["createdAt"].as_str().unwrap_or_default()),
    ));
    facts.push(match user["lastActiveAt"].as_str() {
        Some(at) => tr("last active {date}").replace("{date}", &day_text(at)),
        None => tr("never active").to_string(),
    });
    let meta = label(&facts.join(" · "), &["settings-hint"]);
    meta.set_wrap(true);
    text.append(&meta);
    row.append(&text);

    let mut items = vec![];
    if blocked.is_none() {
        let (ui2, slot2, id2, email2) = (ui.clone(), slot.clone(), id.clone(), email.clone());
        items.push(MenuItem::action("Create reset link", "link", move || {
            let (slot3, email3, id3) = (slot2.clone(), email2.clone(), id2.clone());
            ui2.rest(
                move |api| api.reset_link(&id3),
                move |result| match result {
                    Ok(answer) => reveal(
                        &slot3,
                        &tr("Password reset link for {email}. It works once; send it only to them.")
                            .replace("{email}", &email3),
                        answer["url"].as_str().unwrap_or_default(),
                        "admin:reset-link",
                    ),
                    Err(e) => {
                        clear(&slot3);
                        slot3.append(&hint(&admin_error(&e)));
                    }
                },
            );
        }));
    }
    if two_step {
        let (ui2, users2, id2, email2) = (ui.clone(), users.clone(), id.clone(), email.clone());
        items.push(MenuItem::Action {
            label: "Turn off two-step verification",
            icon: "shield-check",
            danger: true,
            shortcut: None,
            confirm: Some(
                tr("Turn off two-step verification for {email}? They sign in with only their password until they turn it on again.")
                    .replace("{email}", &email),
            ),
            run: Rc::new(move || {
                let (ui3, users3, email3, id3) =
                    (ui2.clone(), users2.clone(), email2.clone(), id2.clone());
                ui2.rest(
                    move |api| api.disable_user_two_step(&id3).map(|_| Value::Null),
                    move |result| {
                        let text = match result {
                            Ok(_) => tr("Two-step verification is off for {email}.").replace("{email}", &email3),
                            Err(e) => admin_error(&e),
                        };
                        fill_users(&ui3, &users3, Some(text));
                    },
                );
            }),
        });
    }
    if !me {
        let change = |label: &'static str,
                      icon: &'static str,
                      admin: Option<bool>,
                      block: Option<bool>,
                      confirm: Option<String>| {
            let (ui2, users2, id2) = (ui.clone(), users.clone(), id.clone());
            MenuItem::Action {
                label,
                icon,
                danger: confirm.is_some(),
                shortcut: None,
                confirm,
                run: Rc::new(move || {
                    let (ui3, users3, id3) = (ui2.clone(), users2.clone(), id2.clone());
                    ui2.rest(
                        move |api| api.change_user(&id3, admin, block),
                        move |result| {
                            fill_users(&ui3, &users3, result.err().map(|e| admin_error(&e)));
                        },
                    );
                }),
            }
        };
        items.push(if is_admin {
            change("Remove as administrator", "user-round", Some(false), None, None)
        } else {
            change("Make administrator", "shield-check", Some(true), None, None)
        });
        if blocked.is_some() {
            items.push(change("Unblock", "rotate-ccw", None, Some(false), None));
            let (ui2, users2, slot2, id2, email2) =
                (ui.clone(), users.clone(), slot.clone(), id.clone(), email.clone());
            items.push(MenuItem::Action {
                label: "Delete permanently",
                icon: "trash",
                danger: true,
                shortcut: None,
                confirm: None,
                run: Rc::new(move || delete_form(&ui2, &users2, &slot2, &id2, &email2)),
            });
        } else {
            items.push(change(
                "Block",
                "x",
                None,
                Some(true),
                Some(
                    tr("Block {email}? They are signed out everywhere and their agents stop working. Their data stays.")
                        .replace("{email}", &email),
                ),
            ));
        }
    }
    if !items.is_empty() {
        row.append(&ui.more_menu("Actions", &format!("user-menu:{email}"), items));
    }
    row.upcast()
}

/// Deleting a blocked account: type its address, then confirm.
fn delete_form(ui: &Rc<Ui>, users: &gtk::Box, slot: &gtk::Box, id: &str, email: &str) {
    clear(slot);
    let form = column(8);
    form.add_css_class("token-reveal");
    form.append(&hint(&tr(
        "This deletes {email} with all their data: tasks, projects, areas, agents and calendars. A backup is made first. Type the email address to confirm.",
    )
    .replace("{email}", email)));
    let typed = gtk::Entry::new();
    typed.add_css_class("field");
    a11y::placeholder(&typed, Some(tr("Email address of the account")));
    typed.set_widget_name("admin:delete-email");
    form.append(&typed);
    let error = label("", &["signin-error"]);
    error.set_wrap(true);
    error.set_visible(false);
    form.append(&error);
    let buttons = row_box(8);
    let delete = gtk::Button::with_label(tr("Delete account"));
    delete.add_css_class("button-danger");
    delete.set_widget_name("admin:delete");
    delete.set_sensitive(false);
    let (address, d) = (email.to_lowercase(), delete.clone());
    typed.connect_changed(move |t| d.set_sensitive(t.text().trim().to_lowercase() == address));
    let cancel = gtk::Button::with_label(tr("Cancel"));
    cancel.add_css_class("button-secondary");
    let s = slot.clone();
    cancel.connect_clicked(move |_| clear(&s));
    buttons.append(&delete);
    buttons.append(&cancel);
    form.append(&buttons);
    slot.append(&form);
    let (ui2, users2, id2, email2) = (ui.clone(), users.clone(), id.to_string(), email.to_string());
    delete.connect_clicked(move |button| {
        button.set_sensitive(false);
        let confirm = typed.text().trim().to_string();
        let (ui3, users3, email3, error2, id3) = (
            ui2.clone(),
            users2.clone(),
            email2.clone(),
            error.clone(),
            id2.clone(),
        );
        ui2.rest(
            move |api| api.delete_user(&id3, &confirm),
            move |result| match result {
                Ok(answer) => {
                    let file = answer["backup"].as_str().unwrap_or("—");
                    fill_users(
                        &ui3,
                        &users3,
                        Some(
                            tr("{email} is deleted. The backup made before is {file}.")
                                .replace("{email}", &email3)
                                .replace("{file}", file),
                        ),
                    );
                    // Deleting made a back-up: the list shows it.
                    let backups = users3
                        .parent()
                        .and_then(|root| find_named(&root, "admin:backups"))
                        .and_then(|w| w.downcast::<gtk::Box>().ok());
                    if let Some(backups) = backups {
                        fill_backups(&ui3, &backups, false, None);
                    }
                }
                Err(e) => {
                    error2.set_text(&admin_error(&e));
                    error2.set_visible(true);
                }
            },
        );
    });
}

// --- registration and invitations ---

fn fill_registration(ui: &Rc<Ui>, group: &gtk::Box) {
    let (ui2, group2) = (ui.clone(), group.clone());
    ui.rest(
        |api| api.registration().map(Value::String),
        move |result| {
            reset_group(&group2);
            let mode = match result {
                Ok(mode) => mode.as_str().unwrap_or("closed").to_string(),
                Err(e) => {
                    group2.append(&hint(&admin_error(&e)));
                    return;
                }
            };
            let line = row_box(12);
            let who = label(tr("Who can create an account"), &[]);
            line.append(&who);
            let names: Vec<&str> = MODES.iter().map(|(_, name, _)| tr(name)).collect();
            let choice = gtk::DropDown::from_strings(&names);
            a11y::labelled_by(&choice, &who);
            choice.set_widget_name("admin:registration");
            choice.set_selected(MODES.iter().position(|(id, _, _)| *id == mode).unwrap_or(0) as u32);
            line.append(&choice);
            group2.append(&line);
            let help = MODES
                .iter()
                .find(|(id, _, _)| *id == mode)
                .map(|m| m.2)
                .unwrap_or("");
            group2.append(&hint(tr(help)));
            let error = label("", &["signin-error"]);
            error.set_visible(false);
            group2.append(&error);
            if mode == "invite" {
                let invitations = column(12);
                group2.append(&invitations);
                invitations_part(&ui2, &invitations);
                let requests = column(8);
                requests.set_widget_name("admin:requests");
                group2.append(&requests);
                requests_part(&ui2, &requests);
            }
            let (ui3, group3) = (ui2.clone(), group2.clone());
            choice.connect_selected_notify(move |d| {
                let Some((next, _, _)) = MODES.get(d.selected() as usize) else {
                    return;
                };
                if *next == mode {
                    return;
                }
                let (ui4, group4) = (ui3.clone(), group3.clone());
                let error2 = error.clone();
                ui3.rest(
                    move |api| api.set_registration(next).map(|_| Value::Null),
                    move |result| match result {
                        Ok(_) => fill_registration(&ui4, &group4),
                        Err(e) => {
                            error2.set_text(&admin_error(&e));
                            error2.set_visible(true);
                        }
                    },
                );
            });
        },
    );
}

/// Where requests for an invitation go (the sign-in screen's "Request an
/// invitation", api.md §5.5); empty is off. Not shown by a server without it.
fn requests_part(ui: &Rc<Ui>, root: &gtk::Box) {
    let root2 = root.clone();
    let ui2 = ui.clone();
    ui.rest(
        |api| {
            let address = api.invitation_request_address()?;
            let mail = api.mail().map(|m| m["configured"] == true).unwrap_or(false);
            Ok(serde_json::json!({ "address": address, "mail": mail }))
        },
        move |result| {
            let answer = match result {
                Ok(answer) => answer,
                // An older server without the route: nothing to set.
                Err(dingen_core::api::ApiError::Refused { status: 404, .. }) => return,
                Err(e) => {
                    root2.append(&hint(&admin_error(&e)));
                    return;
                }
            };
            let saved = Rc::new(RefCell::new(answer["address"].as_str().unwrap_or_default().to_string()));
            let name = label(tr("Email invitation requests to"), &["field-name"]);
            name.set_halign(gtk::Align::Start);
            let address = entry("", gtk::InputPurpose::Email);
            address.set_widget_name("admin:request-address");
            address.set_max_length(dingen_core::rest::REQUEST_EMAIL_MAX as i32);
            address.set_text(&saved.borrow());
            a11y::labelled_by(&address, &name);
            root2.append(&name);
            root2.append(&address);
            root2.append(&hint(tr(
                "With an address here, the sign-in screen offers “Request an invitation”. A request is emailed to this address and not kept on the server. Leave it empty to turn this off.",
            )));
            if answer["mail"] != true {
                root2.append(&hint(tr(
                    "Email is not set up on this server, so the sign-in screen does not offer this yet.",
                )));
            }
            let save = gtk::Button::with_label(tr("Save"));
            save.add_css_class("button-secondary");
            save.set_halign(gtk::Align::Start);
            save.set_widget_name("admin:request-save");
            save.set_sensitive(false);
            root2.append(&save);
            let message = hint("");
            message.set_visible(false);
            root2.append(&message);
            let (s, button) = (saved.clone(), save.clone());
            address.connect_changed(move |e| button.set_sensitive(e.text().trim() != s.borrow().as_str()));
            let ui3 = ui2.clone();
            let button_for_click = save.clone();
            let commit = move || {
                let typed = address.text().trim().to_string();
                save.set_sensitive(false);
                let (address2, message2, saved2, save2) =
                    (address.clone(), message.clone(), saved.clone(), save.clone());
                ui3.rest(
                    move |api| {
                        let stored = api.set_invitation_request_address(
                            Some(typed.as_str()).filter(|t| !t.is_empty()),
                            crate::i18n::language(),
                        )?;
                        Ok(serde_json::json!(stored))
                    },
                    move |result| match result {
                        Ok(stored) => {
                            let stored = stored.as_str().unwrap_or_default().to_string();
                            *saved2.borrow_mut() = stored.clone();
                            address2.set_text(&stored);
                            let text = if stored.is_empty() {
                                tr("The sign-in screen no longer offers “Request an invitation”.").to_string()
                            } else {
                                tr("Requests are emailed to {email}.").replace("{email}", &stored)
                            };
                            say(&message2, Some(&text), false);
                        }
                        Err(e) => {
                            let text = match &e {
                                dingen_core::api::ApiError::Refused { error, .. } if error == "invalid_body" => {
                                    tr("That is not an email address.").to_string()
                                }
                                e => admin_error(e),
                            };
                            say(&message2, Some(&text), true);
                            save2.set_sensitive(true);
                        }
                    },
                );
            };
            button_for_click.connect_clicked(move |_| commit());
        },
    );
}

fn invitations_part(ui: &Rc<Ui>, root: &gtk::Box) {
    root.append(&hint(tr(
        "Invite someone with a link that works once and expires after 14 days. Anyone with the link can create an account, so send it only to the person you mean.",
    )));
    let create = gtk::Button::with_label(tr("Create invitation link"));
    create.add_css_class("button-primary");
    create.set_halign(gtk::Align::Start);
    create.set_widget_name("admin:invite");
    root.append(&create);
    let slot = column(8);
    root.append(&slot);
    let list = column(8);
    root.append(&list);
    fill_invitations(ui, &list);
    let (ui2, slot2, list2) = (ui.clone(), slot.clone(), list.clone());
    create.connect_clicked(move |_| {
        let server = ui2
            .session
            .borrow()
            .as_ref()
            .map(|s| s.server.trim_end_matches('/').to_string())
            .unwrap_or_default();
        let (ui3, slot3, list3) = (ui2.clone(), slot2.clone(), list2.clone());
        ui2.rest(
            |api| api.create_invitation(),
            move |result| {
                match result {
                    Ok(answer) => {
                        let token = answer["token"].as_str().unwrap_or_default();
                        reveal(
                            &slot3,
                            tr("Copy this link now; it is shown only once."),
                            &format!("{server}/?invite={token}"),
                            "admin:invite-link",
                        );
                    }
                    Err(e) => {
                        clear(&slot3);
                        slot3.append(&hint(&admin_error(&e)));
                    }
                }
                fill_invitations(&ui3, &list3);
            },
        );
    });
}

/// What an invitation is now, in words.
fn invitation_status(invitation: &Value) -> String {
    let date = |field: &str| day_text(invitation[field].as_str().unwrap_or_default());
    match invitation["status"].as_str().unwrap_or_default() {
        "used" => tr("used by {email} on {date}")
            .replace(
                "{email}",
                invitation["usedBy"].as_str().unwrap_or(tr("a removed account")),
            )
            .replace("{date}", &date("usedAt")),
        "revoked" => tr("withdrawn on {date}").replace("{date}", &date("revokedAt")),
        "expired" => tr("expired on {date}").replace("{date}", &date("expiresAt")),
        _ => tr("open until {date}").replace("{date}", &date("expiresAt")),
    }
}

fn fill_invitations(ui: &Rc<Ui>, list: &gtk::Box) {
    let (ui2, list2) = (ui.clone(), list.clone());
    ui.rest(
        |api| api.invitations(),
        move |result| {
            clear(&list2);
            let invitations = match result {
                Ok(answer) => answer["invitations"].as_array().cloned().unwrap_or_default(),
                Err(e) => {
                    list2.append(&hint(&admin_error(&e)));
                    return;
                }
            };
            if invitations.is_empty() {
                list2.append(&hint(tr("No invitations yet.")));
            }
            for invitation in invitations {
                let row = row_box(12);
                row.add_css_class("agent-item");
                let text = column(2);
                text.set_hexpand(true);
                text.append(&label(
                    &tr("Created {date}").replace(
                        "{date}",
                        &day_text(invitation["createdAt"].as_str().unwrap_or_default()),
                    ),
                    &["settings-group-title"],
                ));
                text.append(&label(&invitation_status(&invitation), &["settings-hint"]));
                row.append(&text);
                if invitation["status"] == "open" {
                    let withdraw = gtk::Button::with_label(tr("Withdraw"));
                    withdraw.add_css_class("button-secondary");
                    withdraw.set_valign(gtk::Align::Center);
                    let id = invitation["id"].as_str().unwrap_or_default().to_string();
                    withdraw.set_widget_name(&format!("invitation:{id}"));
                    let (ui3, list3) = (ui2.clone(), list2.clone());
                    withdraw.connect_clicked(move |_| {
                        let (ui4, list4, id2) = (ui3.clone(), list3.clone(), id.clone());
                        ui3.rest(
                            move |api| api.withdraw_invitation(&id2).map(|_| Value::Null),
                            move |_| fill_invitations(&ui4, &list4),
                        );
                    });
                    row.append(&withdraw);
                }
                list2.append(&row);
            }
        },
    );
}

// --- back-ups ---

fn backup_kind(kind: &str) -> &'static str {
    match kind {
        "daily" => "Nightly",
        "pre-update" => "Before an update",
        "pre-restore" => "Before a restore",
        "pre-delete" => "Before deleting an account",
        _ => "Made by hand",
    }
}

/// The back-ups part; `message` (after "Back up now") shows under the button.
fn fill_backups(ui: &Rc<Ui>, group: &gtk::Box, all: bool, message: Option<String>) {
    let (ui2, group2) = (ui.clone(), group.clone());
    ui.rest(
        |api| api.backups(),
        move |result| {
            reset_group(&group2);
            let answer = match result {
                Ok(answer) => answer,
                // A server without back-ups: the part is left out.
                Err(dingen_core::api::ApiError::Refused { status: 404, .. }) => {
                    group2.set_visible(false);
                    return;
                }
                Err(e) => {
                    group2.append(&hint(&admin_error(&e)));
                    return;
                }
            };
            group2.set_visible(true);
            group2.append(&hint(tr(
                "Dingen makes a backup every night and before every update. Download one to keep a copy somewhere else.",
            )));
            let now = gtk::Button::with_label(tr("Back up now"));
            now.add_css_class("button-secondary");
            now.set_halign(gtk::Align::Start);
            now.set_widget_name("admin:backup-now");
            group2.append(&now);
            let slot = column(8);
            if let Some(text) = &message {
                let line = hint(text);
                line.set_widget_name("admin:backup-message");
                slot.append(&line);
            }
            group2.append(&slot);
            let (ui3, group3) = (ui2.clone(), group2.clone());
            now.connect_clicked(move |button| {
                button.set_sensitive(false);
                button.set_label(tr("Making a backup…"));
                let (ui4, group4) = (ui3.clone(), group3.clone());
                ui3.rest(
                    |api| api.create_backup(),
                    move |result| {
                        let text = match result {
                            Ok(_) => tr("Backup made.").to_string(),
                            Err(e) => admin_error(&e),
                        };
                        fill_backups(&ui4, &group4, all, Some(text));
                    },
                );
            });
            let backups = answer["backups"].as_array().cloned().unwrap_or_default();
            let can_restore = answer["canRestore"] == true;
            if backups.is_empty() {
                group2.append(&label(tr("No backups yet"), &["empty-title"]));
                group2.append(&hint(tr(
                    "The nightly backups and the ones before updates show up here.",
                )));
            }
            let shown = if all { backups.len() } else { SHOWN.min(backups.len()) };
            for backup in &backups[..shown] {
                group2.append(&backup_row(&ui2, &group2, &slot, backup, can_restore));
            }
            if backups.len() > shown {
                let more = gtk::Button::with_label(
                    &tr("Show all {count}").replace("{count}", &backups.len().to_string()),
                );
                more.add_css_class("link");
                more.set_halign(gtk::Align::Start);
                let (ui3, group3) = (ui2.clone(), group2.clone());
                more.connect_clicked(move |_| fill_backups(&ui3, &group3, true, None));
                group2.append(&more);
            }
        },
    );
}

fn backup_row(
    ui: &Rc<Ui>,
    group: &gtk::Box,
    slot: &gtk::Box,
    backup: &Value,
    can_restore: bool,
) -> gtk::Widget {
    let name = backup["name"].as_str().unwrap_or_default().to_string();
    let at = backup["at"].as_str().unwrap_or_default().to_string();
    let row = row_box(12);
    row.add_css_class("agent-item");
    row.set_widget_name(&format!("backup:{name}"));
    let text = column(2);
    text.set_hexpand(true);
    text.append(&label(&moment_text(&at), &["settings-group-title"]));
    text.append(&label(
        &format!(
            "{} · {}",
            tr(backup_kind(backup["kind"].as_str().unwrap_or_default())),
            size_text(backup["size"].as_u64().unwrap_or(0))
        ),
        &["settings-hint"],
    ));
    row.append(&text);
    let (ui2, slot2, name2) = (ui.clone(), slot.clone(), name.clone());
    let mut items = vec![MenuItem::action("Download", "arrow-down-up", move || {
        download_backup(&ui2, &slot2, &name2)
    })];
    if can_restore {
        let (ui2, group2, slot2, name2) = (ui.clone(), group.clone(), slot.clone(), name.clone());
        items.push(MenuItem::Action {
            label: "Restore",
            icon: "rotate-ccw",
            danger: true,
            shortcut: None,
            confirm: None,
            run: Rc::new(move || restore_form(&ui2, &group2, &slot2, &name2, &at)),
        });
    }
    row.append(&ui.more_menu("Actions", &format!("backup-menu:{name}"), items));
    row.upcast()
}

/// Saves a back-up where the user chooses.
fn download_backup(ui: &Rc<Ui>, slot: &gtk::Box, name: &str) {
    let dialog = gtk::FileDialog::new();
    dialog.set_initial_name(Some(name));
    let (ui2, slot2, name2) = (ui.clone(), slot.clone(), name.to_string());
    dialog.save(Some(&ui.window), None::<&gio::Cancellable>, move |chosen| {
        let Some(path) = chosen.ok().and_then(|f| f.path()) else {
            return;
        };
        let shown = path.display().to_string();
        let slot3 = slot2.clone();
        ui2.rest(
            move |api| {
                let bytes = api.download_backup(&name2)?;
                Ok(match std::fs::write(&path, bytes) {
                    Ok(()) => Value::Null,
                    Err(e) => Value::String(e.to_string()),
                })
            },
            move |result| {
                clear(&slot3);
                let text = match result {
                    Ok(Value::String(problem)) => problem,
                    Ok(_) => tr("Saved as {file}.").replace("{file}", &shown),
                    Err(e) => admin_error(&e),
                };
                slot3.append(&hint(&text));
            },
        );
    });
}

/// Restoring the whole server: type the word, then confirm.
fn restore_form(ui: &Rc<Ui>, group: &gtk::Box, slot: &gtk::Box, name: &str, at: &str) {
    clear(slot);
    let word = tr("restore");
    let form = column(8);
    form.add_css_class("token-reveal");
    form.append(&hint(&tr(
        "Put back the backup of {date}? Everything changed after it is lost, for every account. A backup of the current state is made first, then the server restarts.",
    )
    .replace("{date}", &moment_text(at))));
    let typed = gtk::Entry::new();
    typed.add_css_class("field");
    a11y::placeholder(
        &typed,
        Some(&tr("Type “{word}” to confirm").replace("{word}", word)),
    );
    typed.set_widget_name("admin:restore-word");
    form.append(&typed);
    let error = label("", &["signin-error"]);
    error.set_wrap(true);
    error.set_visible(false);
    form.append(&error);
    let buttons = row_box(8);
    let restore = gtk::Button::with_label(tr("Restore"));
    restore.add_css_class("button-danger");
    restore.set_widget_name("admin:restore");
    restore.set_sensitive(false);
    let r = restore.clone();
    typed.connect_changed(move |t| r.set_sensitive(t.text().trim().to_lowercase() == word.to_lowercase()));
    let cancel = gtk::Button::with_label(tr("Cancel"));
    cancel.add_css_class("button-secondary");
    let s = slot.clone();
    cancel.connect_clicked(move |_| clear(&s));
    buttons.append(&restore);
    buttons.append(&cancel);
    form.append(&buttons);
    slot.append(&form);
    let (ui2, group2, slot2, name2) = (ui.clone(), group.clone(), slot.clone(), name.to_string());
    restore.connect_clicked(move |button| {
        button.set_sensitive(false);
        let (ui3, group3, slot3, error2, name3) = (
            ui2.clone(),
            group2.clone(),
            slot2.clone(),
            error.clone(),
            name2.clone(),
        );
        ui2.rest(
            move |api| api.restore_backup(&name3),
            move |result| match result {
                Ok(_) => {
                    clear(&slot3);
                    slot3.append(&hint(tr(
                        "Restoring. The server restarts; this page reloads when it is back.",
                    )));
                    wait_for_server(&ui3, &group3, 0);
                }
                Err(e) => {
                    error2.set_text(&admin_error(&e));
                    error2.set_visible(true);
                }
            },
        );
    });
}

/// After a restore: asks `/api/health` each second until the server is
/// back, then syncs and shows the back-ups again (protocol.md §9.5 covers
/// what the sync does then).
fn wait_for_server(ui: &Rc<Ui>, group: &gtk::Box, tries: u32) {
    let delay = if tries == 0 { 1500 } else { 1000 };
    let (ui2, group2) = (ui.clone(), group.clone());
    glib::timeout_add_local_once(std::time::Duration::from_millis(delay), move || {
        let (ui3, group3) = (ui2.clone(), group2.clone());
        ui2.rest(
            |api| api.health().map(|_| Value::Null),
            move |result| {
                if result.is_ok() || tries >= 120 {
                    ui3.send(Command::Sync);
                    ui3.load_me();
                    fill_backups(&ui3, &group3, false, None);
                } else {
                    wait_for_server(&ui3, &group3, tries + 1);
                }
            },
        );
    });
}

// --- mail ---

fn fill_mail(ui: &Rc<Ui>, group: &gtk::Box) {
    let (ui2, group2) = (ui.clone(), group.clone());
    ui.rest(
        |api| api.mail(),
        move |result| {
            reset_group(&group2);
            let Ok(status) = result else {
                group2.set_visible(false);
                return;
            };
            group2.set_visible(true);
            if status["configured"] != true {
                group2.append(&hint(tr(
                    "Email is not set up, so people cannot reset a forgotten password themselves; create a reset link for them above. Set the SMTP variables to turn it on (see the README).",
                )));
                return;
            }
            group2.append(&hint(&tr("Email is set up. Messages are sent from {from}.").replace(
                "{from}",
                status["from"].as_str().unwrap_or_default(),
            )));
            let test = gtk::Button::with_label(tr("Send test email"));
            test.add_css_class("button-secondary");
            test.set_halign(gtk::Align::Start);
            test.set_widget_name("admin:test-mail");
            group2.append(&test);
            let message = hint("");
            message.set_visible(false);
            group2.append(&message);
            let ui3 = ui2.clone();
            test.connect_clicked(move |button| {
                button.set_sensitive(false);
                let (button2, message2) = (button.clone(), message.clone());
                let language = crate::i18n::language().to_string();
                ui3.rest(
                    move |api| api.test_mail(&language),
                    move |result| {
                        button2.set_sensitive(true);
                        let text = match result {
                            Ok(answer) => tr("Test email sent to {email}.")
                                .replace("{email}", answer["to"].as_str().unwrap_or_default()),
                            Err(dingen_core::api::ApiError::Refused { error, body, .. })
                                if error == "mail_failed" =>
                            {
                                format!(
                                    "{} ({})",
                                    tr("Something went wrong ({code}).").replace("{code}", &error),
                                    body["detail"].as_str().unwrap_or_default()
                                )
                            }
                            Err(e) => admin_error(&e),
                        };
                        message2.set_text(&text);
                        message2.set_visible(true);
                    },
                );
            });
        },
    );
}

#[cfg(test)]
mod tests {
    use super::size_text;

    #[test]
    fn sizes() {
        assert_eq!(size_text(512), "512 B");
        assert_eq!(size_text(1536), "1.5 KB");
        assert_eq!(size_text(5 * 1024 * 1024), "5.0 MB");
    }
}
