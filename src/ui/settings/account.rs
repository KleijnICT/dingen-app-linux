//! The Account tab: who is signed in, the password, two-step verification
//! (api.md §3.2–3.3) and signing out.

use super::super::*;
use super::{error_text, group, hint, say};
use serde_json::Value;

fn password_entry(name: &str, placeholder: &str) -> gtk::PasswordEntry {
    let entry = gtk::PasswordEntry::new();
    entry.set_widget_name(name);
    entry.add_css_class("field");
    entry.set_show_peek_icon(true);
    a11y::placeholder(&entry, Some(placeholder));
    entry
}

fn status_line() -> gtk::Label {
    let line = label("", &["settings-hint"]);
    line.set_wrap(true);
    line.set_visible(false);
    line
}

/// A local profile's tab (spec/standalone.md §2.1, 12.2): No server, and
/// Link to a server.
fn no_server(ui: &Rc<Ui>) -> gtk::Widget {
    let root = column(28);
    let group = group(tr("No server"));
    group.append(&hint(tr("Your data is only on this device.")));
    let link = gtk::Button::with_label(tr("Link to a server…"));
    link.add_css_class("button-primary");
    link.set_halign(gtk::Align::Start);
    link.set_widget_name("settings:link");
    let handle = ui.clone();
    link.connect_clicked(move |button| {
        if let Some(dialog) = button
            .ancestor(adw::Dialog::static_type())
            .and_downcast::<adw::Dialog>()
        {
            dialog.close();
        }
        handle.start_link();
    });
    group.append(&link);
    root.append(&group);
    root.upcast()
}

pub(super) fn tab(ui: &Rc<Ui>) -> gtk::Widget {
    if ui.is_local() {
        return no_server(ui);
    }
    let root = column(28);
    let me = ui.me.borrow().clone().unwrap_or(Value::Null);
    let user = &me["user"];
    let has_password = user["hasPassword"] != Value::Bool(false);

    let who = group(tr("Account"));
    if let Some(session) = ui.session.borrow().as_ref() {
        who.append(&hint(
            &tr("Signed in as {email} at {app}.")
                .replace("{email}", &session.email)
                .replace("{app}", &session.server),
        ));
    }
    if user["homeAssistant"] == Value::Bool(true) {
        who.append(&hint(&tr("Home Assistant signs you in here. To use Dingen on its direct address (the app on your phone, MCP), sign in there with {email} and a password you set below.").replace("{email}", user["email"].as_str().unwrap_or_default())));
    }
    let sign_out = gtk::Button::with_label(tr("Sign out"));
    sign_out.add_css_class("button-secondary");
    sign_out.set_widget_name("settings:sign-out");
    sign_out.set_halign(gtk::Align::Start);
    let handle = ui.clone();
    sign_out.connect_clicked(move |button| {
        if let Some(dialog) = button
            .ancestor(adw::Dialog::static_type())
            .and_downcast::<adw::Dialog>()
        {
            dialog.close();
        }
        handle.ask_sign_out();
    });
    who.append(&sign_out);
    root.append(&who);

    root.append(&password_form(ui, has_password));
    // Two-step verification guards signing in with a password; without one there is nothing to guard.
    if has_password {
        root.append(&two_step(ui));
    }
    root.upcast()
}

/// Set a password (an account without one) or change it.
fn password_form(ui: &Rc<Ui>, has_password: bool) -> gtk::Widget {
    let form = group(tr(if has_password {
        "Change password"
    } else {
        "Set a password"
    }));
    let current = password_entry("account:current", tr("Current password"));
    let next = password_entry("account:new", tr("New password (at least 8 characters)"));
    if has_password {
        form.append(&current);
    }
    form.append(&next);
    // Changing a password signs out the other devices too, unless the user
    // says not to (decided 3 Dec 2026, D2; spec/api.md §3.2).
    let others = gtk::CheckButton::with_label(tr("Also sign out on your other devices"));
    others.set_widget_name("account:sign-out-others");
    others.set_active(true);
    if has_password {
        form.append(&others);
        form.append(&hint(tr("Other browsers and the apps on your phone and computer will ask for the new password. You stay signed in here. Agents and Claude connections keep working; you manage them under Agents.")));
    }
    let save = gtk::Button::with_label(tr("Save password"));
    save.add_css_class("button-primary");
    save.set_halign(gtk::Align::Start);
    save.set_widget_name("account:save-password");
    form.append(&save);
    let line = status_line();
    line.set_widget_name("account:password-said");
    form.append(&line);
    let (ui, current2, next2, line2) = (ui.clone(), current.clone(), next.clone(), line.clone());
    let others2 = others.clone();
    let submit = move || {
        let (old, new) = (current2.text().to_string(), next2.text().to_string());
        if new.chars().count() < 8 {
            return say(
                &line2,
                Some(tr("The new password needs at least 8 characters.")),
                true,
            );
        }
        let (current3, next3, line3) = (current2.clone(), next2.clone(), line2.clone());
        let sign_out = has_password && others2.is_active();
        ui.rest(
            move |api| {
                let mut body = serde_json::json!({ "password": new });
                if has_password {
                    body["currentPassword"] = old.clone().into();
                    body["signOutOthers"] = sign_out.into();
                }
                api.call("POST", "/api/auth/password", Some(&body))
            },
            move |result| match result {
                Ok(answer) => {
                    current3.set_text("");
                    next3.set_text("");
                    let text = saved_text(answer["signedOut"].as_u64().unwrap_or(0));
                    say(&line3, Some(&text), false);
                }
                Err(e) => {
                    let wrong = matches!(&e, dingen_core::api::ApiError::Refused { error, .. } if error == "invalid_credentials");
                    let text = if wrong {
                        tr("The current password is not correct.").to_string()
                    } else {
                        error_text(&e)
                    };
                    say(&line3, Some(&text), true);
                }
            },
        );
    };
    let on_click = submit.clone();
    save.connect_clicked(move |_| on_click());
    next.connect_activate(move |_| submit());
    form.upcast()
}

/// What saving a new password says: how many other devices were signed out.
fn saved_text(signed_out: u64) -> String {
    match signed_out {
        0 => tr("Password saved.").to_string(),
        1 => tr("Password saved. Signed out on 1 other device.").to_string(),
        n => tr("Password saved. Signed out on {n} other devices.").replace("{n}", &n.to_string()),
    }
}

/// What the two-step part shows.
#[derive(Clone)]
enum Step {
    Idle,
    Setup { secret: String, uri: String },
    Codes(Vec<String>),
    TurnOff,
}

fn two_step(ui: &Rc<Ui>) -> gtk::Widget {
    let part = group(tr("Two-step verification"));
    part.append(&hint(tr(
        "Besides your password, ask for a code from an authenticator app when you sign in. Agents keep working with their tokens.",
    )));
    let body = column(10);
    body.set_widget_name("two-step");
    part.append(&body);
    show(ui, &body, Step::Idle, None);
    part.upcast()
}

/// The secret in groups of four, easier to type over.
fn grouped(secret: &str) -> String {
    secret
        .chars()
        .collect::<Vec<_>>()
        .chunks(4)
        .map(|c| c.iter().collect::<String>())
        .collect::<Vec<_>>()
        .join(" ")
}

/// A QR code of a text, dark on light.
fn qr_code(ui: &Ui, text: &str) -> gtk::Widget {
    let Ok(code) = qrcode::QrCode::new(text.as_bytes()) else {
        return column(0).upcast();
    };
    let width = code.width();
    let dark: Vec<bool> = code
        .to_colors()
        .iter()
        .map(|c| *c == qrcode::Color::Dark)
        .collect();
    let palette = ui.palette();
    let (on, off) = (
        gtk::gdk::RGBA::parse(palette.get("qr_dark")).unwrap_or(gtk::gdk::RGBA::BLACK),
        gtk::gdk::RGBA::parse(palette.get("qr_light")).unwrap_or(gtk::gdk::RGBA::WHITE),
    );
    let area = gtk::DrawingArea::new();
    // Four modules of quiet zone around it.
    let modules = width + 8;
    let scale = 4;
    area.set_content_width((modules * scale) as i32);
    area.set_content_height((modules * scale) as i32);
    area.set_halign(gtk::Align::Start);
    area.set_tooltip_text(Some(tr("QR code for your authenticator app")));
    area.set_draw_func(move |_, cr, w, _| {
        let size = w as f64 / modules as f64;
        cr.set_source_rgba(off.red() as f64, off.green() as f64, off.blue() as f64, 1.0);
        let _ = cr.paint();
        cr.set_source_rgba(on.red() as f64, on.green() as f64, on.blue() as f64, 1.0);
        for (i, is_dark) in dark.iter().enumerate() {
            if *is_dark {
                let (x, y) = ((i % width + 4) as f64, (i / width + 4) as f64);
                cr.rectangle(x * size, y * size, size, size);
            }
        }
        let _ = cr.fill();
    });
    area.upcast()
}

fn show(ui: &Rc<Ui>, body: &gtk::Box, step: Step, error: Option<String>) {
    clear(body);
    let line = status_line();
    if let Some(error) = &error {
        say(&line, Some(error), true);
    }
    let button = |text: &str, name: &str, primary: bool| {
        let b = gtk::Button::with_label(text);
        b.add_css_class(if primary {
            "button-primary"
        } else {
            "button-secondary"
        });
        b.set_halign(gtk::Align::Start);
        b.set_widget_name(name);
        b
    };
    match step {
        Step::Idle => {
            let (ui2, body2) = (ui.clone(), body.clone());
            ui.rest(
                |api| api.two_step_status(),
                move |result| {
                    let status = match result {
                        Ok(status) => status,
                        Err(e) => {
                            body2.append(&hint(&error_text(&e)));
                            return;
                        }
                    };
                    if status["enabled"] == Value::Bool(true) {
                        let count = status["recoveryCodesLeft"].as_u64().unwrap_or(0);
                        body2.append(&hint(
                            &tr("On. {count} recovery codes left.").replace("{count}", &count.to_string()),
                        ));
                        let off = button(tr("Turn off"), "two-step:turn-off", false);
                        let (ui3, body3) = (ui2.clone(), body2.clone());
                        off.connect_clicked(move |_| show(&ui3, &body3, Step::TurnOff, None));
                        body2.append(&off);
                    } else {
                        let on = button(tr("Turn on"), "two-step:turn-on", false);
                        let (ui3, body3) = (ui2.clone(), body2.clone());
                        on.connect_clicked(move |_| {
                            let (ui4, body4) = (ui3.clone(), body3.clone());
                            ui3.rest(
                                |api| api.two_step_setup(),
                                move |result| match result {
                                    Ok(answer) => show(
                                        &ui4,
                                        &body4,
                                        Step::Setup {
                                            secret: answer["secret"].as_str().unwrap_or_default().into(),
                                            uri: answer["uri"].as_str().unwrap_or_default().into(),
                                        },
                                        None,
                                    ),
                                    Err(e) => show(&ui4, &body4, Step::Idle, Some(error_text(&e))),
                                },
                            );
                        });
                        body2.append(&on);
                    }
                },
            );
        }
        Step::Setup { secret, uri } => {
            body.append(&hint(tr(
                "Scan this QR code with your authenticator app, or type in the key:",
            )));
            let pair = row_box(20);
            pair.append(&qr_code(ui, &uri));
            let key = column(4);
            key.append(&label(tr("Key"), &["settings-hint"]));
            let text = label(&grouped(&secret), &["two-step-key"]);
            text.set_selectable(true);
            text.set_wrap(true);
            text.set_max_width_chars(20);
            text.set_widget_name("two-step:key");
            key.append(&text);
            pair.append(&key);
            body.append(&pair);
            let code = gtk::Entry::new();
            a11y::placeholder(&code, Some(tr("Code from the app")));
            code.add_css_class("field");
            code.set_widget_name("two-step:code");
            code.set_max_width_chars(10);
            code.set_halign(gtk::Align::Start);
            body.append(&code);
            let actions = row_box(12);
            let confirm = button(tr("Confirm"), "two-step:confirm", true);
            let cancel = button(tr("Cancel"), "two-step:cancel", false);
            actions.append(&confirm);
            actions.append(&cancel);
            body.append(&actions);
            let (ui2, body2) = (ui.clone(), body.clone());
            cancel.connect_clicked(move |_| show(&ui2, &body2, Step::Idle, None));
            let (ui2, body2, field) = (ui.clone(), body.clone(), code.clone());
            let submit = move || {
                let typed = field.text().replace(' ', "");
                let (ui3, body3, step) = (
                    ui2.clone(),
                    body2.clone(),
                    Step::Setup {
                        secret: secret.clone(),
                        uri: uri.clone(),
                    },
                );
                ui2.rest(
                    move |api| api.two_step_enable(&typed).map(|codes| serde_json::json!(codes)),
                    move |result| match result {
                        Ok(codes) => {
                            let codes = codes
                                .as_array()
                                .map(|a| a.iter().filter_map(Value::as_str).map(str::to_string).collect())
                                .unwrap_or_default();
                            show(&ui3, &body3, Step::Codes(codes), None)
                        }
                        Err(e) => show(&ui3, &body3, step, Some(error_text(&e))),
                    },
                );
            };
            let on_click = submit.clone();
            confirm.connect_clicked(move |_| on_click());
            code.connect_activate(move |_| submit());
        }
        Step::Codes(codes) => {
            body.append(&hint(tr(
                "Two-step verification is on. Keep these recovery codes somewhere safe: each one works once, for when you do not have your phone. You see them only now.",
            )));
            let list = label(&codes.join("\n"), &["recovery-codes"]);
            list.set_selectable(true);
            list.set_widget_name("two-step:codes");
            body.append(&list);
            let actions = row_box(12);
            let copy = button(tr("Copy codes"), "two-step:copy", false);
            let text = codes.join("\n");
            copy.connect_clicked(move |button| {
                button.clipboard().set_text(&text);
                button.set_label(tr("Copied"));
            });
            let done = button(tr("Done"), "two-step:done", true);
            let (ui2, body2) = (ui.clone(), body.clone());
            done.connect_clicked(move |_| show(&ui2, &body2, Step::Idle, None));
            actions.append(&copy);
            actions.append(&done);
            body.append(&actions);
        }
        Step::TurnOff => {
            body.append(&hint(tr(
                "Enter your password, or a code from the app, to turn two-step verification off.",
            )));
            let proof = password_entry("two-step:proof", tr("Password or code"));
            body.append(&proof);
            let actions = row_box(12);
            let off = button(tr("Turn off"), "two-step:confirm-off", true);
            let cancel = button(tr("Cancel"), "two-step:cancel", false);
            actions.append(&off);
            actions.append(&cancel);
            body.append(&actions);
            let (ui2, body2) = (ui.clone(), body.clone());
            cancel.connect_clicked(move |_| show(&ui2, &body2, Step::Idle, None));
            let (ui2, body2, field) = (ui.clone(), body.clone(), proof.clone());
            let submit = move || {
                let value = field.text().trim().to_string();
                // Six digits are a code from the app; a password has at least eight characters.
                let digits: String = value.chars().filter(|c| !c.is_whitespace()).collect();
                let is_code = digits.len() == 6 && digits.chars().all(|c| c.is_ascii_digit());
                let (ui3, body3) = (ui2.clone(), body2.clone());
                let typed = field.text().to_string();
                ui2.rest(
                    move |api| {
                        if is_code {
                            api.two_step_disable(None, Some(&digits))
                        } else {
                            api.two_step_disable(Some(&typed), None)
                        }
                        .map(|_| Value::Null)
                    },
                    move |result| match result {
                        Ok(_) => show(&ui3, &body3, Step::Idle, None),
                        Err(e) => {
                            let wrong = matches!(&e, dingen_core::api::ApiError::Refused { error, .. } if error == "invalid_credentials" || error == "invalid_code");
                            let text = if wrong {
                                tr("That password or code is not correct.").to_string()
                            } else {
                                error_text(&e)
                            };
                            show(&ui3, &body3, Step::TurnOff, Some(text))
                        }
                    },
                );
            };
            let on_click = submit.clone();
            off.connect_clicked(move |_| on_click());
            proof.connect_activate(move |_| submit());
        }
    }
    body.append(&line);
}
