//! Everything that waits: the network and the disk. It runs on its own thread,
//! takes commands from the window and answers with events.

use crate::edit::{self, Op};
use crate::session::Session;
use crate::undo::Undoable;
use dingen_core::actions::Write;
use dingen_core::api::{Api, ApiError, Login, User};
use dingen_core::model::Account;
use dingen_core::replica::{LocalProfile, Replica, ReplicaError};
use dingen_core::{dates, hlc, ids};
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};

/// How long after a local edit the changes go out: a burst of edits makes one sync.
const SYNC_AFTER_EDIT: Duration = Duration::from_millis(300);

pub enum Command {
    /// Open the stored session, if there is one.
    Start,
    /// Use without a server: a new local profile, opened at once
    /// (spec/standalone.md §2.1).
    StartLocal,
    /// Link this local profile: the next sign-in links (§5.1).
    LinkBegin,
    /// The window left the link's sign-in form.
    LinkCancel,
    /// The answer to "This account already has data" (§6).
    LinkChoice(LinkChoice),
    SignIn {
        server: String,
        email: String,
        password: String,
    },
    TwoStep {
        code: String,
    },
    /// What a server offers on its sign-in screen.
    Status {
        server: String,
    },
    /// Makes an account (with an invitation's secret) and signs in.
    Register {
        server: String,
        email: String,
        password: String,
        invite: Option<String>,
    },
    /// Signs in as a demo account of a demo server, without a password.
    DemoSignIn {
        server: String,
        email: String,
    },
    /// Asks for a reset link by mail.
    Forgot {
        server: String,
        email: String,
        language: String,
    },
    /// Asks the administrator for an invitation (api.md §5.5).
    RequestInvitation {
        server: String,
        email: String,
        name: String,
        message: String,
    },
    Sync,
    /// Whether the desktop has a network (gio's NetworkMonitor). While it has
    /// none the worker does not try to reach the server: it answers at once,
    /// so local edits never wait behind a sync that cannot succeed.
    Network(bool),
    /// Local edits: each operation is written against the account as the
    /// ones before it left it. `today` is the user's local date.
    /// With `undo`, an action on a selection: the worker answers with
    /// `Event::Undo`, what Undo writes (spec/entities.md §11).
    Write {
        ops: Vec<Op>,
        today: String,
        undo: Option<Undoable>,
    },
    SignOut,
    /// Sign out and go on without a server with a copy (spec/standalone.md §7).
    SignOutWithCopy,
    /// Answered once every command before it is done: what was written is in
    /// the replica (before a restart).
    Flush(std::sync::mpsc::Sender<()>),
    /// A call to an endpoint besides sync (api.md), answered with `Event::Rest`.
    Rest {
        id: u64,
        call: RestCall,
    },
    /// Work on the replica itself (a local profile's export), answered
    /// with `Event::Rest` as a call to the server is.
    Local {
        id: u64,
        call: LocalCall,
    },
}

/// A call to the server with the signed-in session, run on the worker.
pub type RestCall = Box<dyn FnOnce(&Api) -> Result<serde_json::Value, ApiError> + Send>;
/// Work on the replica, run on the worker.
pub type LocalCall = Box<dyn FnOnce(&mut Replica) -> Result<serde_json::Value, ApiError> + Send>;

#[derive(Debug, Clone, PartialEq)]
pub enum Status {
    Syncing,
    Synced,
    Offline,
    /// The server no longer accepts this version of the app.
    Outdated(String),
    /// A local profile: no server to sync with (spec/standalone.md §2).
    Local,
}

/// What to do with an account that already has data (§6).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LinkChoice {
    Merge,
    AccountOnly,
    Cancel,
}

pub enum Event {
    /// A link is under way (§5.1, step 4): the window says Linking….
    Linking,
    /// The account of the link has data: ask (§6), with its e-mail address.
    LinkHasData {
        account: String,
    },
    /// The link stopped; the app goes on stand-alone (§5.3, 12.3).
    LinkFailed {
        message: String,
    },
    /// Show the sign-in form, with what is known and a message.
    NeedSignIn {
        server: String,
        email: String,
        message: Option<&'static str>,
    },
    /// The keyring did not answer within its limit while opening the stored
    /// session (`session::KEYRING`): a page that says so, with Try again
    /// (which sends `Start`).
    KeyringSilent,
    /// The account has two-step verification: ask for a code.
    NeedCode {
        message: Option<&'static str>,
    },
    SignedIn {
        session: Session,
        notice: Option<String>,
    },
    /// The status of a server, or `None` when it cannot be reached.
    ServerStatus {
        server: String,
        status: Option<dingen_core::rest::Status>,
        /// The demo accounts of a demo server (`{email, name, description}`).
        demo: Vec<serde_json::Value>,
    },
    /// The answer to a `Command::Rest`.
    Rest {
        id: u64,
        result: Result<serde_json::Value, ApiError>,
    },
    /// The answer to Forgot: `None` when the link is on its way.
    Forgot {
        message: Option<&'static str>,
    },
    /// The answer to RequestInvitation: `None` when it is on its way.
    InvitationRequest {
        message: Option<&'static str>,
    },
    /// The account as the replica has it, after this many `Write`s (so the
    /// window knows which of its own edits are in it).
    Account(Box<Account>, u64),
    /// An action on a selection was written: its notice, and the writes that
    /// put everything back.
    Undo(Undoable, Vec<Write>),
    /// When each task's `when` was set (wall time, milliseconds), for "New in Today".
    WhenSet(std::collections::HashMap<String, u64>),
    Status(Status),
}

pub(crate) struct Worker {
    pub(crate) events: async_channel::Sender<Event>,
    pub(crate) session: Option<Session>,
    pub(crate) api: Option<Api>,
    pub(crate) replica: Option<Replica>,
    /// The window asked to link this local profile: the next sign-in links
    /// (spec/standalone.md §5).
    pub(crate) linking: bool,
    /// A link that waits for the answer to "This account already has data".
    pub(crate) link_pending: Option<crate::worker_link::Pending>,
    /// A sign-in that waits for its second step.
    pub(crate) pending: Option<(Api, String, String)>,
    /// When the next sync is due after local edits.
    sync_due: Option<Instant>,
    /// The desktop has a network.
    online: bool,
    /// How many `Write`s are in the replica.
    written: u64,
}

fn sign_in_message(error: &ApiError) -> &'static str {
    match error {
        ApiError::Refused { error, .. } => match error.as_str() {
            "invalid_credentials" => "Email address or password is incorrect.",
            "invalid_body" => "Check the email address and use a password of at least 8 characters.",
            "account_blocked" => "This account is blocked. Ask the administrator of this server.",
            "too_many_attempts" => "Too many attempts. Try again in fifteen minutes.",
            "invalid_code" => "That code is not correct. Try the newest one from the app.",
            "challenge_expired" => "Signing in took too long. Sign in again.",
            "email_taken" => "An account with this email address already exists.",
            "registration_closed" => "Registration is closed on this server.",
            "invite_required" => "This server is invite-only. Ask its administrator for an invitation link.",
            "invite_invalid" => "This invitation link is not valid. Ask for a new one.",
            "invite_expired" => "This invitation link has expired. Ask for a new one.",
            "invite_used" => "This invitation link has already been used. Sign in, or ask for a new one.",
            "invite_revoked" => "This invitation link has been withdrawn. Ask for a new one.",
            "mail_not_configured" | "public_url_not_set" => "This server cannot send mail.",
            _ => "Signing in failed.",
        },
        ApiError::Unreachable(_) => "The server could not be reached.",
        _ => "Signing in failed.",
    }
}

/// Why a request for an invitation was not sent, in words (api.md §5.5).
fn request_message(error: &ApiError) -> &'static str {
    match error {
        ApiError::Refused { status: 429, .. } => "Too many requests. Try again in an hour.",
        ApiError::Refused { status: 404, .. } => "This server does not take requests for an invitation.",
        ApiError::Refused { error, .. } if error == "mail_failed" => {
            "The request could not be sent. Try again later."
        }
        ApiError::Refused { error, .. } if error == "invalid_body" => "Check the email address.",
        other => sign_in_message(other),
    }
}

/// The secret of an invitation: the `invite` parameter of a pasted link, or
/// the secret itself.
pub fn invite_secret(typed: &str) -> Option<String> {
    let typed = typed.trim();
    if typed.is_empty() {
        return None;
    }
    let query = typed.split_once('?').map(|(_, q)| q).unwrap_or("");
    let from_link = query
        .split(['&', '#'])
        .find_map(|pair| pair.strip_prefix("invite="))
        .map(str::to_string);
    Some(from_link.unwrap_or_else(|| typed.to_string()))
}

impl Worker {
    pub(crate) fn send(&self, event: Event) {
        let _ = self.events.send_blocking(event);
    }

    fn ask_sign_in(&self, message: Option<&'static str>) {
        let (server, email) = self
            .session
            .as_ref()
            .map(|s| (s.server.clone(), s.email.clone()))
            .unwrap_or_default();
        self.send(Event::NeedSignIn {
            server,
            email,
            message,
        });
    }

    pub(crate) fn show_account(&self) {
        if let Some(Ok(account)) = self.replica.as_ref().map(Replica::account) {
            if let Some(Ok(set)) = self.replica.as_ref().map(|r| r.field_set_at("task", "when")) {
                self.send(Event::WhenSet(set));
            }
            self.send(Event::Account(Box::new(account), self.written));
        }
    }

    fn start(&mut self) {
        self.session = Session::load();
        let Some(session) = self.session.clone() else {
            return self.ask_sign_in(None);
        };
        if session.local {
            // A link that did not finish goes on, or back (§5.3).
            if let Some(link) = crate::worker_link::unfinished(&session) {
                return self.resume_link(session, link);
            }
            return self.open_local(session, None);
        }
        let token = match session.token() {
            Ok(Some(token)) => token,
            Ok(None) => return self.ask_sign_in(None),
            // Not "starting" for good: the window says so and can try again.
            Err(_) => return self.send(Event::KeyringSilent),
        };
        self.open(
            session,
            Api::new(
                &self
                    .session
                    .as_ref()
                    .map(|s| s.server.clone())
                    .unwrap_or_default(),
                Some(token),
            ),
            None,
        );
    }

    /// A new local profile (Use without a server): its replica, then the
    /// session file that makes it the one that opens from now on.
    fn start_local(&mut self) {
        let profile = LocalProfile::new();
        let session = Session::local(&profile.user_id);
        let made = Replica::open(&session.replica_file()).and_then(|mut replica| {
            replica.make_local_with(profile)?;
            Ok(replica)
        });
        match made {
            Ok(replica) => {
                self.replica = Some(replica);
                session.save();
                // The window tells once that nothing is backed up (§4.3).
                self.open_local(session, None);
            }
            Err(_) => self.ask_sign_in(Some("Starting without a server failed.")),
        }
    }

    /// Opens a local profile: its replica, no server, no keyring, no sync.
    pub(crate) fn open_local(&mut self, session: Session, notice: Option<String>) {
        if self.replica.as_ref().is_none_or(|r| r.local_profile().is_none()) {
            match Replica::open(&session.replica_file()) {
                Ok(replica) if replica.local_profile().is_some() => self.replica = Some(replica),
                // Not a local profile's replica (or none): nothing is made
                // up in its place; back to the first screen.
                _ => return self.ask_sign_in(Some("Starting without a server failed.")),
            }
        }
        self.api = None;
        self.session = Some(session.clone());
        self.send(Event::SignedIn { session, notice });
        self.show_account();
        self.send(Event::Status(Status::Local));
    }

    /// Shows what is in the replica at once, then syncs.
    fn open(&mut self, session: Session, api: Api, notice: Option<String>) {
        match Replica::open(&session.replica_file()) {
            Ok(replica) => self.replica = Some(replica),
            Err(_) => return self.ask_sign_in(Some("Signing in failed.")),
        }
        self.api = Some(api);
        self.session = Some(session.clone());
        self.send(Event::SignedIn { session, notice });
        self.show_account();
        self.sync();
    }

    fn sign_in(&mut self, server: String, email: String, password: String) {
        let mut api = Api::new(&server, None);
        match api.health() {
            Ok(health) if health.usable() => {}
            Ok(_) => return self.failed_sign_in(&server, &email, "This address is not a Dingen server."),
            Err(_) => return self.failed_sign_in(&server, &email, "The server could not be reached."),
        }
        match api.login(&email, &password) {
            Ok(Login::SignedIn { user, token, .. }) => self.signed_in(api, user, token, None),
            Ok(Login::TwoStep { challenge }) => {
                self.pending = Some((api, challenge, email));
                self.send(Event::NeedCode { message: None });
            }
            Err(error) => self.failed_sign_in(&server, &email, sign_in_message(&error)),
        }
    }

    fn failed_sign_in(&self, server: &str, email: &str, message: &'static str) {
        self.send(Event::NeedSignIn {
            server: server.into(),
            email: email.into(),
            message: Some(message),
        });
    }

    fn two_step(&mut self, code: String) {
        let Some((mut api, challenge, email)) = self.pending.take() else {
            return self.ask_sign_in(None);
        };
        match api.two_step(&challenge, code.trim()) {
            Ok(Login::SignedIn {
                user,
                token,
                recovery_codes_left,
            }) => {
                // A recovery code works once: say how many are left.
                let notice = recovery_codes_left.map(|n| {
                    crate::i18n::tr("You used a recovery code. {n} left.").replace("{n}", &n.to_string())
                });
                self.signed_in(api, user, token, notice)
            }
            // A wrong code may be tried again on the same challenge.
            Err(error @ ApiError::Refused { .. })
                if sign_in_message(&error)
                    == "That code is not correct. Try the newest one from the app." =>
            {
                self.pending = Some((api, challenge, email));
                self.send(Event::NeedCode {
                    message: Some("That code is not correct. Try the newest one from the app."),
                });
            }
            Err(error) => self.failed_sign_in(api.server(), &email, sign_in_message(&error)),
            Ok(Login::TwoStep { .. }) => self.failed_sign_in(api.server(), &email, "Signing in failed."),
        }
    }

    fn signed_in(&mut self, api: Api, user: User, token: String, notice: Option<String>) {
        if std::mem::take(&mut self.linking) {
            return self.link_signed_in(api, user, token);
        }
        let session = Session {
            server: api.server().to_string(),
            email: user.email,
            user_id: user.id,
            local: false,
        };
        session.save();
        let stored = session.store_token(&token);
        let notice = notice.or_else(|| {
            (!stored).then(|| {
                crate::i18n::tr(
                    "The system keyring is not available, so you will be asked to sign in again next time.",
                )
                .to_string()
            })
        });
        self.open(session, api, notice);
    }

    fn status(&self, server: String) {
        let api = Api::new(&server, None);
        let status = api
            .health()
            .ok()
            .filter(|h| h.usable())
            .and_then(|_| api.status().ok());
        let demo = match &status {
            Some(s) if s.demo => api
                .demo_accounts()
                .ok()
                .and_then(|a| a["accounts"].as_array().cloned())
                .unwrap_or_default(),
            _ => vec![],
        };
        self.send(Event::ServerStatus { server, status, demo });
    }

    fn register(&mut self, server: String, email: String, password: String, invite: Option<String>) {
        let mut api = Api::new(&server, None);
        match api.register(&email, &password, invite.as_deref()) {
            Ok(Login::SignedIn { user, token, .. }) => self.signed_in(api, user, token, None),
            Ok(Login::TwoStep { .. }) => self.failed_sign_in(&server, &email, "Signing in failed."),
            Err(error) => self.failed_sign_in(&server, &email, sign_in_message(&error)),
        }
    }

    fn demo_sign_in(&mut self, server: String, email: String) {
        let mut api = Api::new(&server, None);
        match api.demo_sign_in(&email) {
            Ok(Login::SignedIn { user, token, .. }) => self.signed_in(api, user, token, None),
            Ok(Login::TwoStep { .. }) => self.failed_sign_in(&server, &email, "Signing in failed."),
            Err(error) => self.failed_sign_in(&server, &email, sign_in_message(&error)),
        }
    }

    fn forgot(&self, server: String, email: String, language: String) {
        let message = match Api::new(&server, None).forgot(&email, &language) {
            Ok(()) => None,
            Err(error) => Some(sign_in_message(&error)),
        };
        self.send(Event::Forgot { message });
    }

    fn request_invitation(&self, server: String, email: String, name: String, message: String) {
        let message = match Api::new(&server, None).request_invitation(&email, &name, &message) {
            Ok(()) => None,
            Err(error) => Some(request_message(&error)),
        };
        self.send(Event::InvitationRequest { message });
    }

    /// The network came or went: going, the status says Offline at once;
    /// coming back, a sync round runs (the window also asks for one).
    fn network(&mut self, online: bool) {
        let was = std::mem::replace(&mut self.online, online);
        if self.api.is_none() || was == online {
            return;
        }
        if online {
            self.sync_due = None;
            self.sync();
        } else {
            self.send(Event::Status(Status::Offline));
        }
    }

    fn rest(&mut self, id: u64, call: RestCall) {
        let Some(api) = self.api.as_ref() else {
            return self.send(Event::Rest {
                id,
                result: Err(ApiError::Unauthorized),
            });
        };
        if !self.online {
            self.send(Event::Rest {
                id,
                result: Err(ApiError::Unreachable("no network".into())),
            });
            return;
        }
        let result = call(api);
        if result == Err(ApiError::Unauthorized) {
            // The replica and its queue stay; the same user continues after signing in.
            self.api = None;
            self.ask_sign_in(Some("Your session has ended. Sign in again."));
        }
        self.send(Event::Rest { id, result });
    }

    pub(crate) fn sync(&mut self) {
        if self.api.is_none() || self.replica.is_none() {
            return;
        }
        if !self.online {
            // No attempt without a network (it would only wait for a time-out).
            self.send(Event::Status(Status::Offline));
            return;
        }
        let (Some(api), Some(replica)) = (self.api.as_ref(), self.replica.as_mut()) else {
            return;
        };
        let _ = self.events.send_blocking(Event::Status(Status::Syncing));
        match replica.sync(api) {
            Ok(report) => {
                if report.changed {
                    self.show_account();
                }
                self.send(Event::Status(Status::Synced));
            }
            Err(ReplicaError::Api(ApiError::Unauthorized)) => {
                // The replica and its queue stay; the same user continues after signing in.
                self.api = None;
                self.ask_sign_in(Some("Your session has ended. Sign in again."));
            }
            Err(ReplicaError::Api(ApiError::Outdated { message })) => {
                self.api = None;
                self.send(Event::Status(Status::Outdated(message)));
            }
            Err(_) => self.send(Event::Status(Status::Offline)),
        }
    }

    /// Writes local edits to the replica, shows them at once and syncs a
    /// moment later.
    fn write(&mut self, ops: Vec<Op>, today: String, undo: Option<Undoable>) {
        self.written += 1;
        let Some(replica) = self.replica.as_mut() else {
            return;
        };
        let now = dates::instant_from_ms(hlc::wall_now());
        // For Undo: the account just before the action.
        let before = undo.and_then(|_| replica.account().ok());
        let written = edit::write_all(replica, &ops, &today, &now, &mut ids::ulid);
        if let (Some(notice), Some(before), Ok(writes)) = (undo, before, &written) {
            let back = crate::undo::undo_writes(&before, writes);
            if !back.is_empty() {
                self.send(Event::Undo(notice, back));
            }
        }
        if let Err(error) = written {
            // A fixed message: the error may hold what was written (a title).
            eprintln!("dingen: writing to the replica failed");
            #[cfg(debug_assertions)]
            eprintln!("dev: {error}");
            #[cfg(not(debug_assertions))]
            let _ = error;
        }
        self.show_account();
        self.sync_due = Some(Instant::now() + SYNC_AFTER_EDIT);
    }

    fn sign_out(&mut self) {
        if let Some(mut api) = self.api.take() {
            let _ = api.logout();
        }
        self.replica = None;
        if let Some(session) = self.session.take() {
            session.clear_token();
            let file = session.replica_file();
            for suffix in ["", "-wal", "-shm"] {
                let _ = std::fs::remove_file(format!("{}{suffix}", file.display()));
            }
            Session::forget();
            self.send(Event::NeedSignIn {
                server: session.server,
                email: String::new(),
                message: None,
            });
        }
    }
}

/// Starts the worker thread.
pub fn spawn(commands: Receiver<Command>, events: async_channel::Sender<Event>) {
    std::thread::spawn(move || {
        let mut worker = Worker {
            events,
            session: None,
            api: None,
            replica: None,
            linking: false,
            link_pending: None,
            pending: None,
            sync_due: None,
            online: true,
            written: 0,
        };
        loop {
            let command = match worker.sync_due {
                Some(due) => match commands.recv_timeout(due.saturating_duration_since(Instant::now())) {
                    Ok(command) => command,
                    Err(RecvTimeoutError::Timeout) => {
                        worker.sync_due = None;
                        worker.sync();
                        continue;
                    }
                    Err(RecvTimeoutError::Disconnected) => break,
                },
                None => match commands.recv() {
                    Ok(command) => command,
                    Err(_) => break,
                },
            };
            match command {
                Command::Start => worker.start(),
                Command::StartLocal => worker.start_local(),
                Command::LinkBegin => worker.linking = true,
                Command::LinkCancel => {
                    worker.linking = false;
                    worker.pending = None;
                }
                Command::LinkChoice(choice) => worker.link_choice(choice),
                Command::SignIn {
                    server,
                    email,
                    password,
                } => worker.sign_in(server, email, password),
                Command::TwoStep { code } => worker.two_step(code),
                Command::Status { server } => worker.status(server),
                Command::Register {
                    server,
                    email,
                    password,
                    invite,
                } => worker.register(server, email, password, invite),
                Command::Forgot {
                    server,
                    email,
                    language,
                } => worker.forgot(server, email, language),
                Command::RequestInvitation {
                    server,
                    email,
                    name,
                    message,
                } => worker.request_invitation(server, email, name, message),
                Command::DemoSignIn { server, email } => worker.demo_sign_in(server, email),
                Command::Sync => {
                    worker.sync_due = None;
                    worker.sync();
                }
                Command::Network(online) => worker.network(online),
                Command::Write { ops, today, undo } => worker.write(ops, today, undo),
                Command::SignOut => worker.sign_out(),
                Command::SignOutWithCopy => worker.sign_out_with_copy(),
                Command::Flush(done) => {
                    let _ = done.send(());
                }
                Command::Rest { id, call } => worker.rest(id, call),
                Command::Local { id, call } => {
                    let result = match worker.replica.as_mut() {
                        Some(replica) => call(replica),
                        None => Err(ApiError::Unauthorized),
                    };
                    worker.send(Event::Rest { id, result });
                    // An import changed the records: show them.
                    worker.show_account();
                }
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::{invite_secret, request_message};
    use dingen_core::api::ApiError;
    use serde_json::Value;

    /// Without a network the worker tries nothing: Offline at once, and a
    /// call is answered at once, so local edits never wait behind it.
    #[test]
    fn offline_nothing_waits_for_the_network() {
        use super::{Event, Status, Worker};
        use dingen_core::api::Api;
        use dingen_core::replica::Replica;
        let (events, received) = async_channel::unbounded();
        let mut worker = Worker {
            events,
            session: None,
            // An address that is never answered: a try would hang.
            api: Some(Api::new("http://10.255.255.1:9", Some("t".into()))),
            replica: Some(Replica::in_memory().unwrap()),
            linking: false,
            link_pending: None,
            pending: None,
            sync_due: None,
            online: true,
            written: 0,
        };
        let started = std::time::Instant::now();
        worker.network(false);
        worker.sync();
        worker.rest(7, Box::new(|api| api.me_full()));
        assert!(
            started.elapsed() < std::time::Duration::from_millis(500),
            "no attempt"
        );
        let mut statuses = vec![];
        let mut rest = None;
        while let Ok(event) = received.try_recv() {
            match event {
                Event::Status(status) => statuses.push(status),
                Event::Rest { id, result } => rest = Some((id, result.is_err())),
                _ => {}
            }
        }
        assert_eq!(statuses, [Status::Offline, Status::Offline]);
        assert_eq!(rest, Some((7, true)));
    }

    #[test]
    fn a_refused_request_says_why() {
        let refused = |status: u16, error: &str| ApiError::Refused {
            status,
            error: error.into(),
            body: Value::Null,
        };
        assert_eq!(
            request_message(&refused(429, "too_many_attempts")),
            "Too many requests. Try again in an hour."
        );
        assert_eq!(
            request_message(&refused(404, "not_found")),
            "This server does not take requests for an invitation."
        );
        assert_eq!(
            request_message(&refused(502, "mail_failed")),
            "The request could not be sent. Try again later."
        );
        assert_eq!(
            request_message(&refused(400, "invalid_body")),
            "Check the email address."
        );
        assert_eq!(
            request_message(&ApiError::Unreachable("down".into())),
            "The server could not be reached."
        );
    }

    #[test]
    fn an_invitation_from_a_link_or_as_it_is() {
        assert_eq!(
            invite_secret("https://tasks.example.org/?invite=fo7hE_eLn5c&x=1").as_deref(),
            Some("fo7hE_eLn5c")
        );
        assert_eq!(invite_secret(" fo7hE_eLn5c ").as_deref(), Some("fo7hE_eLn5c"));
        assert_eq!(invite_secret("  "), None);
    }
}
