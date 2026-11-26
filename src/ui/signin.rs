//! Signing in, like Bitwarden: email and password for Dingen's own server,
//! and a quiet "Self-hosted" switch that reveals a field for another address.
//! The choice and the address are remembered.

use super::*;
use dingen_core::api::normalize_server;

/// The server people sign in to unless they host their own.
pub(super) const DEFAULT_SERVER: &str = "https://doe.dingen.app";

/// The server to sign in to: the default one, or the address typed for a
/// self-hosted one. `None` when self-hosted and nothing is typed.
pub(super) fn sign_in_server(self_hosted: bool, typed: &str) -> Option<String> {
    if !self_hosted {
        return Some(DEFAULT_SERVER.to_string());
    }
    let typed = typed.trim();
    (!typed.is_empty()).then(|| normalize_server(typed))
}

/// Is this server address the default one?
pub(super) fn is_default_server(server: &str) -> bool {
    normalize_server(server) == DEFAULT_SERVER
}

/// A message under a form, or nothing, taking no room then.
fn show_error(label: &gtk::Label, message: Option<&'static str>) {
    label.set_text(message.map(tr).unwrap_or_default());
    label.set_visible(message.is_some());
}

pub(super) struct SignIn {
    pub(super) stack: gtk::Stack,
    pub(super) self_hosted: gtk::CheckButton,
    pub(super) server_revealer: gtk::Revealer,
    pub(super) server: gtk::Entry,
    pub(super) email: gtk::Entry,
    pub(super) password: gtk::PasswordEntry,
    pub(super) code: gtk::Entry,
    pub(super) error: gtk::Label,
    pub(super) code_error: gtk::Label,
    pub(super) submit: gtk::Button,
    pub(super) verify: gtk::Button,
}

impl SignIn {
    /// Shows the password form with what is known and a message. A session on
    /// another server than the default opens the self-hosted field.
    pub(super) fn show(&self, server: &str, email: &str, message: Option<&'static str>) {
        if !server.is_empty() {
            let own = !is_default_server(server);
            self.self_hosted.set_active(own);
            if own {
                self.server.set_text(server);
            }
        }
        if !email.is_empty() {
            self.email.set_text(email);
        }
        self.password.set_text("");
        self.code.set_text("");
        show_error(&self.error, message);
        self.submit.set_sensitive(true);
        self.stack.set_visible_child_name("password");
        if self.self_hosted.is_active() && self.server.text().is_empty() {
            self.server.grab_focus();
        } else if self.email.text().is_empty() {
            self.email.grab_focus();
        } else {
            self.password.grab_focus();
        }
    }

    pub(super) fn show_code(&self, message: Option<&'static str>) {
        show_error(&self.code_error, message);
        self.code.set_text("");
        self.verify.set_sensitive(true);
        self.stack.set_visible_child_name("code");
        self.code.grab_focus();
    }

    /// Wires the forms to the worker.
    pub(super) fn connect(self: &Rc<Self>, send: impl Fn(Command) + Clone + 'static) {
        let s = self.clone();
        let send_sign_in = send.clone();
        let submit = move || {
            let self_hosted = s.self_hosted.is_active();
            let Some(server) = sign_in_server(self_hosted, &s.server.text()) else {
                s.server.grab_focus();
                return;
            };
            let (email, password) = (s.email.text(), s.password.text());
            if email.trim().is_empty() || password.is_empty() {
                return;
            }
            prefs::set("selfHosted", self_hosted.into());
            if self_hosted {
                prefs::set("server", server.clone().into());
            }
            show_error(&s.error, None);
            s.submit.set_sensitive(false);
            send_sign_in(Command::SignIn {
                server,
                email: email.trim().into(),
                password: password.into(),
            });
        };
        let on_submit = submit.clone();
        self.submit.connect_clicked(move |_| on_submit());
        let on_submit = submit.clone();
        self.password.connect_activate(move |_| on_submit());
        let next = self.email.clone();
        self.server.connect_activate(move |_| {
            next.grab_focus();
        });
        let next = self.password.clone();
        self.email.connect_activate(move |_| {
            next.grab_focus();
        });
        let s = self.clone();
        self.self_hosted.connect_toggled(move |check| {
            s.server_revealer.set_reveal_child(check.is_active());
            if check.is_active() {
                s.server.grab_focus();
            }
        });

        let s = self.clone();
        let verify = move || {
            let code = s.code.text();
            if code.trim().is_empty() {
                return;
            }
            s.verify.set_sensitive(false);
            send(Command::TwoStep { code: code.into() });
        };
        let on_verify = verify.clone();
        self.verify.connect_clicked(move |_| on_verify());
        self.code.connect_activate(move |_| verify());
    }
}

pub(super) fn build_signin() -> (gtk::Box, SignIn) {
    let form = |text: &str| {
        let form = column(12);
        form.set_width_request(320);
        form.set_halign(gtk::Align::Center);
        form.set_valign(gtk::Align::Center);
        form.append(&label("Dingen", &["signin-title"]));
        let text = label(text, &["signin-text"]);
        text.set_wrap(true);
        text.set_max_width_chars(36);
        form.append(&text);
        form
    };
    let primary = |text: &str| {
        let button = gtk::Button::with_label(text);
        button.add_css_class("button-primary");
        button
    };
    let field = |name: &str, input: &gtk::Widget| {
        let field = column(4);
        field.append(&label(name, &["field-name"]));
        field.append(input);
        field
    };

    let password_form = form(tr("Sign in to continue."));
    let server = entry("doe.dingen.app", gtk::InputPurpose::Url);
    let email = entry("", gtk::InputPurpose::Email);
    server.set_widget_name("server");
    email.set_widget_name("email");
    let password = gtk::PasswordEntry::new();
    password.set_widget_name("password");
    password.set_show_peek_icon(true);
    password.add_css_class("field");
    let error = label("", &["signin-error"]);
    error.set_wrap(true);
    error.set_visible(false);
    let submit = primary(tr("Sign in"));
    let self_hosted = gtk::CheckButton::with_label(tr("Self-hosted"));
    self_hosted.add_css_class("quiet-check");
    self_hosted.set_halign(gtk::Align::Start);
    self_hosted.set_active(prefs::get_bool("selfHosted"));
    if let Some(saved) = prefs::get_str("server") {
        server.set_text(&saved);
    }
    let server_revealer = gtk::Revealer::builder()
        .transition_type(gtk::RevealerTransitionType::SlideDown)
        .transition_duration(150)
        .reveal_child(self_hosted.is_active())
        .child(&field(tr("Server address"), server.upcast_ref()))
        .build();
    password_form.append(&server_revealer);
    password_form.append(&field(tr("Email address"), email.upcast_ref()));
    password_form.append(&field(tr("Password"), password.upcast_ref()));
    password_form.append(&error);
    password_form.append(&submit);
    password_form.append(&self_hosted);

    let code_form = form(tr(
        "Enter the code from your authenticator app, or a recovery code",
    ));
    let code = entry(tr("Code"), gtk::InputPurpose::FreeForm);
    code.set_widget_name("code");
    let code_error = label("", &["signin-error"]);
    code_error.set_wrap(true);
    code_error.set_visible(false);
    let verify = primary(tr("Verify"));
    let back = gtk::Button::with_label(tr("Back"));
    back.add_css_class("button-quiet");
    code_form.append(&code);
    code_form.append(&code_error);
    code_form.append(&verify);
    code_form.append(&back);

    let stack = gtk::Stack::new();
    stack.add_named(&password_form, Some("password"));
    stack.add_named(&code_form, Some("code"));
    stack.set_vexpand(true);
    let handle = gtk::WindowHandle::new();
    let controls = row_box(0);
    let spacer = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    spacer.set_hexpand(true);
    controls.append(&spacer);
    controls.append(&window_controls());
    controls.set_height_request(48);
    handle.set_child(Some(&controls));
    let page = column(0);
    page.append(&handle);
    page.append(&stack);

    let back_stack = stack.clone();
    back.connect_clicked(move |_| back_stack.set_visible_child_name("password"));
    (
        page,
        SignIn {
            stack,
            self_hosted,
            server_revealer,
            server,
            email,
            password,
            code,
            error,
            code_error,
            submit,
            verify,
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_default_server_unless_self_hosted() {
        assert_eq!(
            sign_in_server(false, "example.org").as_deref(),
            Some(DEFAULT_SERVER)
        );
        assert_eq!(
            sign_in_server(true, " tasks.example.org/ ").as_deref(),
            Some("https://tasks.example.org")
        );
        assert_eq!(
            sign_in_server(true, "http://localhost:8183").as_deref(),
            Some("http://localhost:8183")
        );
        assert_eq!(sign_in_server(true, "  "), None);
    }

    #[test]
    fn knows_the_default_server_in_any_spelling() {
        assert!(is_default_server("doe.dingen.app"));
        assert!(is_default_server("https://doe.dingen.app/"));
        assert!(!is_default_server("http://localhost:8183"));
    }
}
