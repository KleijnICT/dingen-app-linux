//! Everything that waits: the network and the disk. It runs on its own thread,
//! takes commands from the window and answers with events.

use crate::edit::{self, Op};
use crate::session::Session;
use dingen_core::api::{Api, ApiError, Login, User};
use dingen_core::model::Account;
use dingen_core::replica::{Replica, ReplicaError};
use dingen_core::{dates, hlc, ids};
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};

/// How long after a local edit the changes go out: a burst of edits makes one sync.
const SYNC_AFTER_EDIT: Duration = Duration::from_millis(300);

pub enum Command {
    /// Open the stored session, if there is one.
    Start,
    SignIn {
        server: String,
        email: String,
        password: String,
    },
    TwoStep {
        code: String,
    },
    Sync,
    /// Local edits: each operation is written against the account as the
    /// ones before it left it. `today` is the user's local date.
    Write {
        ops: Vec<Op>,
        today: String,
    },
    SignOut,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Status {
    Syncing,
    Synced,
    Offline,
    /// The server no longer accepts this version of the app.
    Outdated(String),
}

pub enum Event {
    /// Show the sign-in form, with what is known and a message.
    NeedSignIn {
        server: String,
        email: String,
        message: Option<&'static str>,
    },
    /// The account has two-step verification: ask for a code.
    NeedCode {
        message: Option<&'static str>,
    },
    SignedIn {
        session: Session,
        notice: Option<&'static str>,
    },
    Account(Box<Account>),
    Status(Status),
}

struct Worker {
    events: async_channel::Sender<Event>,
    session: Option<Session>,
    api: Option<Api>,
    replica: Option<Replica>,
    /// A sign-in that waits for its second step.
    pending: Option<(Api, String, String)>,
    /// When the next sync is due after local edits.
    sync_due: Option<Instant>,
}

fn sign_in_message(error: &ApiError) -> &'static str {
    match error {
        ApiError::Refused { error, .. } => match error.as_str() {
            "invalid_credentials" | "invalid_body" => "Wrong email address or password.",
            "account_blocked" => "This account is blocked.",
            "too_many_attempts" => "Too many attempts. Try again in a while.",
            "invalid_code" => "Wrong code.",
            "challenge_expired" => "The code took too long. Sign in again.",
            _ => "Signing in failed.",
        },
        ApiError::Unreachable(_) => "The server could not be reached.",
        _ => "Signing in failed.",
    }
}

impl Worker {
    fn send(&self, event: Event) {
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

    fn show_account(&self) {
        if let Some(Ok(account)) = self.replica.as_ref().map(Replica::account) {
            self.send(Event::Account(Box::new(account)));
        }
    }

    fn start(&mut self) {
        self.session = Session::load();
        let Some(session) = self.session.clone() else {
            return self.ask_sign_in(None);
        };
        let Some(token) = session.token() else {
            return self.ask_sign_in(None);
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

    /// Shows what is in the replica at once, then syncs.
    fn open(&mut self, session: Session, api: Api, notice: Option<&'static str>) {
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
            Ok(Login::SignedIn { user, token }) => self.signed_in(api, user, token),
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
            Ok(Login::SignedIn { user, token }) => self.signed_in(api, user, token),
            // A wrong code may be tried again on the same challenge.
            Err(error @ ApiError::Refused { .. }) if sign_in_message(&error) == "Wrong code." => {
                self.pending = Some((api, challenge, email));
                self.send(Event::NeedCode {
                    message: Some("Wrong code."),
                });
            }
            Err(error) => self.failed_sign_in(api.server(), &email, sign_in_message(&error)),
            Ok(Login::TwoStep { .. }) => self.failed_sign_in(api.server(), &email, "Signing in failed."),
        }
    }

    fn signed_in(&mut self, api: Api, user: User, token: String) {
        let session = Session {
            server: api.server().to_string(),
            email: user.email,
            user_id: user.id,
        };
        session.save();
        let stored = session.store_token(&token);
        let notice = (!stored).then_some(
            "The system keyring is not available, so you will be asked to sign in again next time.",
        );
        self.open(session, api, notice);
    }

    fn sync(&mut self) {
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
    fn write(&mut self, ops: Vec<Op>, today: String) {
        let Some(replica) = self.replica.as_mut() else {
            return;
        };
        let now = dates::instant_from_ms(hlc::wall_now());
        for op in &ops {
            let Ok(account) = replica.account() else { break };
            let writes = edit::writes(&account, &today, &now, op, &mut ids::ulid);
            if let Err(error) = replica.write(&writes) {
                eprintln!("writing failed: {error:?}");
            }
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
            pending: None,
            sync_due: None,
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
                Command::SignIn {
                    server,
                    email,
                    password,
                } => worker.sign_in(server, email, password),
                Command::TwoStep { code } => worker.two_step(code),
                Command::Sync => {
                    worker.sync_due = None;
                    worker.sync();
                }
                Command::Write { ops, today } => worker.write(ops, today),
                Command::SignOut => worker.sign_out(),
            }
        }
    });
}
