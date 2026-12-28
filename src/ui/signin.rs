//! Signing in, like Bitwarden: the server first, then email and password.
//! Dingen needs a server someone runs, so "Self-hosted" with its address
//! field is the first choice and the default; Dingen's own server, which is
//! by invitation, is the second. The choice and the address are remembered.

use super::*;
use dingen_core::api::normalize_server;

/// Dingen's own server (by invitation): the second choice.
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

/// What the password form is for.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Mode {
    SignIn,
    Register,
    Forgot,
    /// Ask the administrator for an invitation (api.md §5.5).
    Request,
}

/// How the sign-in screen hands a command to the worker.
type SendCommand = Rc<dyn Fn(Command)>;

/// Where to read how to run a server.
pub(super) const SERVER_DOCS: &str = "https://dingen.app/docs/";

/// The choice a first start shows: self-hosted, unless the remembered
/// choice says otherwise.
pub(super) fn self_hosted_at_start(remembered: Option<bool>) -> bool {
    remembered.unwrap_or(true)
}

pub(super) struct SignIn {
    pub(super) stack: gtk::Stack,
    /// The first of the two choices; the other is Dingen's own server.
    pub(super) self_hosted: gtk::CheckButton,
    pub(super) server_revealer: gtk::Revealer,
    pub(super) server: gtk::Entry,
    pub(super) email: gtk::Entry,
    pub(super) password: gtk::PasswordEntry,
    password_field: gtk::Box,
    /// The email address with its label: gone after a request is sent.
    email_field: gtk::Box,
    invite_revealer: gtk::Revealer,
    invite: gtk::Entry,
    intro: gtk::Label,
    pub(super) code: gtk::Entry,
    code_intro: gtk::Label,
    code_toggle: gtk::Button,
    pub(super) error: gtk::Label,
    notice: gtk::Label,
    pub(super) code_error: gtk::Label,
    pub(super) submit: gtk::Button,
    pub(super) verify: gtk::Button,
    forgot_link: gtk::Button,
    register_link: gtk::Button,
    back_link: gtk::Button,
    /// "Request an invitation", when the server takes requests.
    request_link: gtk::Button,
    /// The request's own fields: a name and a message, both optional.
    request_fields: gtk::Box,
    request_name: gtk::Entry,
    request_message: gtk::TextView,
    mode: Cell<Mode>,
    recovery: Cell<bool>,
    /// What the chosen server offers, once it is known.
    status: RefCell<Option<dingen_core::rest::Status>>,
    /// The demo accounts of a demo server, to sign in without a password.
    demo_box: gtk::Box,
    demo: RefCell<Vec<serde_json::Value>>,
    /// Use without a server: a local profile (spec/standalone.md §2.1),
    /// with its hint.
    local_button: gtk::Button,
    local_hint: gtk::Label,
    /// Linking a local profile to a server (spec/standalone.md §5.1): the
    /// same form, with its own title and intro, and Cancel.
    linking: Cell<bool>,
    link_title: gtk::Label,
    pub(super) link_cancel: gtk::Button,
    send: RefCell<Option<SendCommand>>,
}

impl SignIn {
    /// The server the form signs in to; `None` when self-hosted and empty.
    fn chosen_server(&self) -> Option<String> {
        let server = sign_in_server(self.self_hosted.is_active(), &self.server.text());
        // A test run (debug build with its own application id) never talks to
        // Dingen's own server, not even to ask what it offers.
        #[cfg(debug_assertions)]
        if std::env::var_os("DINGEN_APP_ID").is_some() && server.as_deref().is_some_and(is_default_server) {
            return None;
        }
        server
    }

    /// Shows the form for a mode: its intro, fields, button and links.
    pub(super) fn set_mode(&self, mode: Mode) {
        self.mode.set(mode);
        let status = self.status.borrow().clone();
        let first = status.as_ref().is_some_and(|s| !s.has_users);
        let linking = self.linking.get();
        let intro = match mode {
            Mode::SignIn if linking => {
                "Sign in or create an account. Your data on this device then moves to that account and syncs."
            }
            Mode::SignIn => "Sign in to continue.",
            Mode::Register if first => "Welcome. Create the first account on this server.",
            Mode::Register => "Create an account.",
            Mode::Forgot => {
                "Enter your email address. If it belongs to an account, you get a link to choose a new password."
            }
            Mode::Request => {
                "This server is by invitation only. Ask its administrator for an invitation; if they invite you, you get a link by email."
            }
        };
        self.intro.set_text(tr(intro));
        self.password_field
            .set_visible(matches!(mode, Mode::SignIn | Mode::Register));
        self.email_field.set_visible(true);
        self.request_fields.set_visible(mode == Mode::Request);
        let invite = mode == Mode::Register
            && status
                .as_ref()
                .is_some_and(|s| s.registration == "invite" && s.has_users);
        self.invite_revealer.set_reveal_child(invite);
        self.submit.set_label(tr(match mode {
            Mode::SignIn => "Sign in",
            Mode::Register => "Create account",
            Mode::Forgot => "Send link",
            Mode::Request => "Send request",
        }));
        self.submit.set_visible(true);
        self.submit.set_sensitive(true);
        let can_register = status
            .as_ref()
            .is_some_and(|s| s.registration_open || s.registration == "invite");
        self.forgot_link
            .set_visible(mode == Mode::SignIn && status.as_ref().is_some_and(|s| s.password_reset));
        self.register_link
            .set_visible(matches!(mode, Mode::SignIn | Mode::Register) && can_register && !first);
        self.request_link
            .set_visible(mode == Mode::SignIn && status.as_ref().is_some_and(|s| s.invitation_request));
        self.register_link.set_label(tr(if mode == Mode::SignIn {
            "No account yet? Register"
        } else {
            "Already have an account? Sign in"
        }));
        self.back_link
            .set_visible(matches!(mode, Mode::Forgot | Mode::Request));
        self.demo_box
            .set_visible(mode == Mode::SignIn && !self.demo.borrow().is_empty());
        self.local_button.set_visible(mode == Mode::SignIn && !linking);
        self.local_hint.set_visible(mode == Mode::SignIn && !linking);
        self.link_title.set_visible(linking);
        self.link_cancel.set_visible(linking);
        show_error(&self.error, None);
        self.notice.set_visible(false);
    }

    /// What the server offers: a fresh server goes straight to its first account.
    pub(super) fn show_status(
        &self,
        server: &str,
        status: Option<dingen_core::rest::Status>,
        demo: Vec<serde_json::Value>,
    ) {
        if self.chosen_server().as_deref() != Some(server) {
            return;
        }
        let first = status.as_ref().is_some_and(|s| !s.has_users);
        *self.status.borrow_mut() = status;
        self.fill_demo(server, demo);
        let mode = if first { Mode::Register } else { self.mode.get() };
        self.set_mode(mode);
    }

    /// The form for linking (on) or for the first screen (off).
    pub(super) fn set_linking(&self, on: bool) {
        self.linking.set(on);
        self.set_mode(Mode::SignIn);
    }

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
        let mode = if self.mode.get() == Mode::Forgot {
            Mode::SignIn
        } else {
            self.mode.get()
        };
        self.set_mode(mode);
        show_error(&self.error, message);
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

    /// The answer to "Forgot password?": the link is on its way, or why not.
    pub(super) fn show_forgot(&self, message: Option<&'static str>) {
        self.submit.set_sensitive(true);
        match message {
            Some(message) => show_error(&self.error, Some(message)),
            None => {
                let email = self.email.text().trim().to_string();
                self.notice.set_text(
                    &tr("If {email} belongs to an account, a link is on its way. It works once, for one hour. Check your spam folder too.")
                        .replace("{email}", &email),
                );
                self.notice.set_visible(true);
                self.submit.set_visible(false);
            }
        }
    }

    /// The answer to a request for an invitation: one confirmation that
    /// promises nothing and the way back, or why it was not sent.
    pub(super) fn show_request(&self, message: Option<&'static str>) {
        self.submit.set_sensitive(true);
        match message {
            Some(message) => show_error(&self.error, Some(message)),
            None => {
                let email = self.email.text().trim().to_string();
                self.notice.set_text(
                    &tr("Your request is on its way to the administrator of this server. If they invite you, you get a link at {email}.")
                        .replace("{email}", &email),
                );
                self.notice.set_visible(true);
                self.submit.set_visible(false);
                self.email_field.set_visible(false);
                self.request_fields.set_visible(false);
                self.request_name.set_text("");
                self.request_message.buffer().set_text("");
            }
        }
    }

    fn set_recovery(&self, on: bool) {
        self.recovery.set(on);
        self.code_intro.set_text(tr(if on {
            "Enter one of your recovery codes. Each one works once."
        } else {
            "Enter the 6-digit code from your authenticator app."
        }));
        a11y::placeholder(&self.code, Some(tr(if on { "Recovery code" } else { "Code" })));
        self.code_toggle.set_label(tr(if on {
            "Use the code from the app"
        } else {
            "Use a recovery code"
        }));
        self.code.set_text("");
        show_error(&self.code_error, None);
    }

    /// Wires the forms to the worker.
    /// The demo accounts as buttons, as on the web app's sign-in screen.
    fn fill_demo(&self, server: &str, accounts: Vec<serde_json::Value>) {
        clear(&self.demo_box);
        if !accounts.is_empty() {
            self.demo_box
                .append(&label(tr("Demo accounts"), &["signin-demo-title"]));
        }
        for account in &accounts {
            let email = account["email"].as_str().unwrap_or_default().to_string();
            let content = column(2);
            content.append(&label(
                &tr("Sign in as {name}").replace("{name}", account["name"].as_str().unwrap_or(&email)),
                &[],
            ));
            if let Some(description) = account["description"].as_str() {
                content.append(&label(description, &["settings-hint"]));
            }
            let button = gtk::Button::new();
            button.set_child(Some(&content));
            button.add_css_class("demo-account");
            button.set_widget_name(&format!("demo:{email}"));
            let (send, server) = (self.send.borrow().clone(), server.to_string());
            button.connect_clicked(move |_| {
                if let Some(send) = &send {
                    send(Command::DemoSignIn {
                        server: server.clone(),
                        email: email.clone(),
                    });
                }
            });
            self.demo_box.append(&button);
        }
        if !accounts.is_empty() {
            let note = label(
                tr("This is a demo server. All data resets on every deployment."),
                &["settings-hint"],
            );
            note.set_wrap(true);
            self.demo_box.append(&note);
        }
        *self.demo.borrow_mut() = accounts;
        self.demo_box
            .set_visible(self.mode.get() == Mode::SignIn && !self.demo.borrow().is_empty());
    }

    pub(super) fn connect(self: &Rc<Self>, send: impl Fn(Command) + Clone + 'static) {
        *self.send.borrow_mut() = Some(Rc::new(send.clone()));
        let start_local = send.clone();
        self.local_button
            .connect_clicked(move |_| start_local(Command::StartLocal));
        let s = self.clone();
        let send_form = send.clone();
        let submit = move || {
            let self_hosted = s.self_hosted.is_active();
            let Some(server) = s.chosen_server() else {
                s.server.grab_focus();
                return;
            };
            let (email, password) = (s.email.text().trim().to_string(), s.password.text().to_string());
            let mode = s.mode.get();
            let needs_password = matches!(mode, Mode::SignIn | Mode::Register);
            if email.is_empty() || (needs_password && password.is_empty()) {
                return;
            }
            prefs::set("selfHosted", self_hosted.into());
            if self_hosted {
                prefs::set("server", server.clone().into());
            }
            show_error(&s.error, None);
            s.submit.set_sensitive(false);
            send_form(match mode {
                Mode::SignIn => Command::SignIn {
                    server,
                    email,
                    password,
                },
                Mode::Register => Command::Register {
                    server,
                    email,
                    password,
                    invite: crate::worker::invite_secret(&s.invite.text()),
                },
                Mode::Forgot => Command::Forgot {
                    server,
                    email,
                    language: crate::i18n::language().into(),
                },
                Mode::Request => {
                    let buffer = s.request_message.buffer();
                    Command::RequestInvitation {
                        server,
                        email,
                        name: s.request_name.text().to_string(),
                        message: buffer
                            .text(&buffer.start_iter(), &buffer.end_iter(), false)
                            .to_string(),
                    }
                }
            });
        };
        let on_submit = submit.clone();
        self.submit.connect_clicked(move |_| on_submit());
        let on_submit = submit.clone();
        self.password.connect_activate(move |_| on_submit());
        let on_submit = submit.clone();
        self.invite.connect_activate(move |_| on_submit());
        let next = self.email.clone();
        self.server.connect_activate(move |_| {
            next.grab_focus();
        });
        let (s, on_submit) = (self.clone(), submit.clone());
        self.email.connect_activate(move |_| match s.mode.get() {
            Mode::Forgot => on_submit(),
            Mode::Request => {
                s.request_name.grab_focus();
            }
            _ => {
                s.password.grab_focus();
            }
        });
        let next = self.request_message.clone();
        self.request_name.connect_activate(move |_| {
            next.grab_focus();
        });

        // What the server offers, asked again when another one is chosen.
        let ask = {
            let (s, send) = (self.clone(), send.clone());
            move || {
                *s.status.borrow_mut() = None;
                if let Some(server) = s.chosen_server() {
                    send(Command::Status { server });
                }
                let mode = s.mode.get();
                s.set_mode(match mode {
                    Mode::Forgot | Mode::Request => Mode::SignIn,
                    mode => mode,
                });
            }
        };
        let (s, on_toggle) = (self.clone(), ask.clone());
        self.self_hosted.connect_toggled(move |check| {
            s.server_revealer.set_reveal_child(check.is_active());
            if check.is_active() {
                s.server.grab_focus();
            }
            on_toggle();
        });
        let on_leave = ask.clone();
        let focus = gtk::EventControllerFocus::new();
        focus.connect_leave(move |_| on_leave());
        self.server.add_controller(focus);
        ask();

        let s = self.clone();
        self.forgot_link.connect_clicked(move |_| {
            s.set_mode(Mode::Forgot);
            s.email.grab_focus();
        });
        let s = self.clone();
        self.request_link.connect_clicked(move |_| {
            s.set_mode(Mode::Request);
            s.email.grab_focus();
        });
        let s = self.clone();
        self.register_link.connect_clicked(move |_| {
            s.set_mode(if s.mode.get() == Mode::SignIn {
                Mode::Register
            } else {
                Mode::SignIn
            });
            s.email.grab_focus();
        });
        let s = self.clone();
        self.back_link.connect_clicked(move |_| s.set_mode(Mode::SignIn));
        let s = self.clone();
        self.code_toggle.connect_clicked(move |_| {
            s.set_recovery(!s.recovery.get());
            s.code.grab_focus();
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

/// Keeps the text of a view within `max` characters (a paste is cut off).
fn keep_within(view: &gtk::TextView, max: usize) {
    view.buffer().connect_changed(move |buffer| {
        let text = buffer.text(&buffer.start_iter(), &buffer.end_iter(), false);
        if text.chars().count() > max {
            let mut start = buffer.iter_at_offset(max as i32);
            let mut end = buffer.end_iter();
            buffer.delete(&mut start, &mut end);
        }
    });
}

fn link(text: &str, name: &str) -> gtk::Button {
    let button = gtk::Button::with_label(text);
    button.add_css_class("link");
    button.set_halign(gtk::Align::Start);
    button.set_widget_name(name);
    button
}

pub(super) fn build_signin() -> (gtk::Box, SignIn) {
    let form = || {
        let form = column(12);
        form.set_width_request(320);
        form.set_halign(gtk::Align::Center);
        form.set_valign(gtk::Align::Center);
        // The app icon next to the name, as on the web (32 px).
        let title = row_box(12);
        title.add_css_class("signin-brand");
        title.append(&crate::icons::app_mark(32));
        title.append(&label("Dingen", &["signin-title"]));
        form.append(&title);
        form
    };
    let intro_label = |text: &str| {
        let text = label(text, &["signin-text"]);
        text.set_wrap(true);
        text.set_max_width_chars(36);
        text
    };
    let primary = |text: &str| {
        let button = gtk::Button::with_label(text);
        button.add_css_class("button-primary");
        button
    };
    let field = |name: &str, input: &gtk::Widget| {
        let field = column(4);
        let shown = label(name, &["field-name"]);
        a11y::labelled_by(input, &shown);
        field.append(&shown);
        field.append(input);
        field
    };

    let password_form = form();
    let link_title = label(tr("Link to a server"), &["signin-text"]);
    link_title.add_css_class("heading");
    link_title.set_xalign(0.0);
    link_title.set_visible(false);
    password_form.append(&link_title);
    let intro = intro_label(tr("Sign in to continue."));
    password_form.append(&intro);
    let server = entry("doe.dingen.app", gtk::InputPurpose::Url);
    let email = entry("", gtk::InputPurpose::Email);
    server.set_widget_name("server");
    email.set_widget_name("email");
    email.set_max_length(dingen_core::rest::REQUEST_EMAIL_MAX as i32);
    let password = gtk::PasswordEntry::new();
    password.set_widget_name("password");
    password.set_show_peek_icon(true);
    password.add_css_class("field");
    let invite = entry(tr("Invitation link"), gtk::InputPurpose::Url);
    invite.set_widget_name("invite");
    let error = label("", &["signin-error"]);
    error.set_wrap(true);
    error.set_visible(false);
    let notice = label("", &["signin-notice"]);
    notice.set_wrap(true);
    notice.set_max_width_chars(36);
    notice.set_visible(false);
    let submit = primary(tr("Sign in"));
    submit.set_widget_name("submit");
    // The server: self-hosted (the default) or Dingen's own, by invitation.
    let self_hosted = gtk::CheckButton::with_label(tr("Self-hosted"));
    self_hosted.add_css_class("quiet-check");
    self_hosted.set_halign(gtk::Align::Start);
    self_hosted.set_widget_name("choice:self-hosted");
    let own_server = gtk::CheckButton::with_label(tr("Dingen's own server, by invitation"));
    own_server.add_css_class("quiet-check");
    own_server.set_halign(gtk::Align::Start);
    own_server.set_widget_name("choice:own-server");
    own_server.set_group(Some(&self_hosted));
    let hosted = self_hosted_at_start(prefs::get("selfHosted").and_then(|v| v.as_bool()));
    self_hosted.set_active(hosted);
    own_server.set_active(!hosted);
    let choice = column(2);
    choice.append(&self_hosted);
    choice.append(&own_server);
    let needs_server = intro_label(tr("Dingen needs a server that you, or someone you know, run."));
    needs_server.add_css_class("settings-hint");
    let how = link(tr("How to run a server"), "link:server-docs");
    how.connect_clicked(|button| open_uri(button, SERVER_DOCS));
    if let Some(saved) = prefs::get_str("server") {
        server.set_text(&saved);
    }
    let server_revealer = gtk::Revealer::builder()
        .transition_type(gtk::RevealerTransitionType::SlideDown)
        .transition_duration(150)
        .reveal_child(self_hosted.is_active())
        .child(&{
            let part = field(tr("Server address"), server.upcast_ref());
            part.append(&needs_server);
            part.append(&how);
            part
        })
        .build();
    let password_field = field(tr("Password"), password.upcast_ref());
    let invite_revealer = gtk::Revealer::builder()
        .transition_type(gtk::RevealerTransitionType::SlideDown)
        .transition_duration(150)
        .child(&field(tr("Invitation link"), invite.upcast_ref()))
        .build();
    password_form.append(&choice);
    password_form.append(&server_revealer);
    let email_field = field(tr("Email address"), email.upcast_ref());
    password_form.append(&email_field);
    password_form.append(&password_field);
    // The request's fields: a name on one line and a message on several,
    // within the server's limits (api.md §5.5).
    let request_name = entry("", gtk::InputPurpose::Name);
    request_name.set_widget_name("request-name");
    request_name.set_max_length(dingen_core::rest::REQUEST_NAME_MAX as i32);
    let request_message = gtk::TextView::new();
    request_message.set_widget_name("request-message");
    request_message.set_wrap_mode(gtk::WrapMode::WordChar);
    request_message.add_css_class("request-message");
    request_message.set_height_request(88);
    request_message.set_accepts_tab(false);
    keep_within(&request_message, dingen_core::rest::REQUEST_MESSAGE_MAX);
    let request_fields = column(12);
    request_fields.append(&field(tr("Name (optional)"), request_name.upcast_ref()));
    request_fields.append(&field(tr("Message (optional)"), request_message.upcast_ref()));
    request_fields.set_visible(false);
    password_form.append(&request_fields);
    password_form.append(&invite_revealer);
    password_form.append(&error);
    password_form.append(&notice);
    password_form.append(&submit);
    let forgot_link = link(tr("Forgot password?"), "link:forgot");
    let register_link = link(tr("No account yet? Register"), "link:register");
    let back_link = link(tr("Back to sign in"), "link:back");
    let request_link = link(tr("Request an invitation"), "link:request");
    request_link.set_visible(false);
    forgot_link.set_visible(false);
    register_link.set_visible(false);
    back_link.set_visible(false);
    password_form.append(&forgot_link);
    password_form.append(&request_link);
    password_form.append(&register_link);
    password_form.append(&back_link);
    let demo_box = column(8);
    demo_box.add_css_class("demo-accounts");
    demo_box.set_visible(false);
    password_form.append(&demo_box);
    // Or no server at all: everything stays on this device.
    let local_button = gtk::Button::with_label(tr("Use without a server"));
    local_button.add_css_class("signin-local");
    local_button.set_widget_name("signin:local");
    password_form.append(&local_button);
    let local_hint = label(
        tr("Your data stays on this device. You can link a server later to sync."),
        &["settings-hint"],
    );
    local_hint.set_wrap(true);
    local_hint.set_max_width_chars(36);
    local_hint.set_xalign(0.0);
    password_form.append(&local_hint);
    let link_cancel = link(tr("Cancel"), "link:cancel");
    link_cancel.set_visible(false);
    password_form.append(&link_cancel);

    let code_form = form();
    let code_intro = intro_label(tr("Enter the 6-digit code from your authenticator app."));
    code_form.append(&code_intro);
    let code = entry(tr("Code"), gtk::InputPurpose::FreeForm);
    code.set_widget_name("code");
    let code_error = label("", &["signin-error"]);
    code_error.set_wrap(true);
    code_error.set_visible(false);
    let verify = primary(tr("Verify"));
    let code_toggle = link(tr("Use a recovery code"), "link:recovery");
    let back = link(tr("Back to sign in"), "link:code-back");
    code_form.append(&code);
    code_form.append(&code_error);
    code_form.append(&verify);
    code_form.append(&code_toggle);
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
            password_field,
            email_field,
            invite_revealer,
            invite,
            intro,
            code,
            code_intro,
            code_toggle,
            error,
            notice,
            code_error,
            submit,
            verify,
            forgot_link,
            register_link,
            back_link,
            request_link,
            request_fields,
            request_name,
            request_message,
            mode: Cell::new(Mode::SignIn),
            recovery: Cell::new(false),
            status: RefCell::new(None),
            demo_box,
            demo: RefCell::new(vec![]),
            local_button,
            local_hint,
            linking: Cell::new(false),
            link_title,
            link_cancel,
            send: RefCell::new(None),
        },
    )
}

/// The page when the keyring does not answer while the stored session is
/// opened (`session::KEYRING`): what is wrong, and Try again, instead of an
/// empty window that waits for good.
pub(super) fn build_keyring_page() -> (gtk::Box, gtk::Button) {
    let page = column(12);
    page.set_width_request(320);
    page.set_halign(gtk::Align::Center);
    page.set_valign(gtk::Align::Center);
    let title = row_box(12);
    title.add_css_class("signin-brand");
    title.append(&crate::icons::app_mark(32));
    title.append(&label("Dingen", &["signin-title"]));
    page.append(&title);
    let heading = label(tr("The keyring does not answer"), &["empty-title"]);
    heading.set_halign(gtk::Align::Start);
    page.append(&heading);
    let text = label(
        tr("Dingen keeps your sign-in in the system keyring, and it did not answer. If it asks for its password, unlock it, then try again."),
        &["signin-text"],
    );
    text.set_wrap(true);
    text.set_max_width_chars(36);
    page.append(&text);
    let again = gtk::Button::with_label(tr("Try again"));
    again.add_css_class("button-primary");
    again.set_widget_name("keyring:again");
    page.append(&again);
    (page, again)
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
    fn self_hosted_is_the_first_choice_unless_remembered() {
        assert!(self_hosted_at_start(None));
        assert!(self_hosted_at_start(Some(true)));
        assert!(!self_hosted_at_start(Some(false)));
    }

    #[test]
    fn knows_the_default_server_in_any_spelling() {
        assert!(is_default_server("doe.dingen.app"));
        assert!(is_default_server("https://doe.dingen.app/"));
        assert!(!is_default_server("http://localhost:8183"));
    }
}
