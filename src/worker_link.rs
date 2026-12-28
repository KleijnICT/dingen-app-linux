//! Linking a local profile to a server, on the worker (spec/standalone.md
//! §5, §6): sign in as usual, look at the account, write the safety copy,
//! import the link file, switch. The steps are dingen-core's (`link`); this
//! keeps the state file next to the local replica, the token in the keyring
//! and the window informed. Until the switch the local replica is the data.

use crate::i18n::tr;
use crate::session::Session;
use crate::worker::{Event, LinkChoice, Worker};
use dingen_core::api::{Api, ApiError, User};
use dingen_core::link::{self, Link, Phase};
use dingen_core::replica::Replica;
use std::path::{Path, PathBuf};

/// A link that waits for the answer to "This account already has data".
pub(crate) struct Pending {
    api: Api,
    account: Replica,
    link: Link,
    session: Session,
}

/// The link state of a local profile: `link-<local user id>.json` next to
/// its replica.
fn state_file(local: &Session) -> PathBuf {
    let replica = local.replica_file();
    replica.with_file_name(format!("link-{}.json", local.user_id))
}

/// The link state at start-up: a link of this profile that did not finish.
pub(crate) fn unfinished(local: &Session) -> Option<Link> {
    Link::found(&state_file(local))
}

/// Where safety copies go: `$XDG_DATA_HOME/dingen/backups/`, a new name
/// each time (`dingen-export-<day>.json`, then `-2`, `-3`, …).
fn safety_file(day: &str) -> PathBuf {
    let dir = crate::session::home_dir("XDG_DATA_HOME", ".local/share").join("backups");
    let _ = std::fs::create_dir_all(&dir);
    let mut candidate = dir.join(dingen_core::backup::file_name(day));
    let mut n = 2;
    while candidate.exists() {
        candidate = dir.join(format!("dingen-export-{day}-{n}.json"));
        n += 1;
    }
    candidate
}

/// A replica's files, and the calendar answers kept next to it.
fn remove_replica(file: &Path) {
    for suffix in ["", "-wal", "-shm"] {
        let _ = std::fs::remove_file(format!("{}{suffix}", file.display()));
    }
    let _ = std::fs::remove_file(file.with_extension("calendar.json"));
}

fn now() -> String {
    dingen_core::dates::instant_from_ms(dingen_core::hlc::wall_now())
}

/// The reason of 12.3 for a failed step.
fn reason(error: &link::LinkError) -> String {
    match error {
        link::LinkError::Api(ApiError::Unreachable(_)) => tr("no connection to the server").to_string(),
        link::LinkError::Api(ApiError::Unauthorized) => tr("you are no longer signed in").to_string(),
        link::LinkError::Api(ApiError::Refused { error: code, .. }) if code == "too_large" => {
            tr("your data is too large for one import (at most 50 MB)").to_string()
        }
        link::LinkError::Api(ApiError::Refused {
            error: code, body, ..
        }) => {
            let issue = body["issues"]
                .as_array()
                .and_then(|i| i.first())
                .and_then(|i| i.as_str())
                .unwrap_or(code);
            tr("the server did not accept the data ({issue})").replace("{issue}", issue)
        }
        other => other.to_string(),
    }
}

impl Worker {
    fn local_session(&self) -> Option<Session> {
        self.session.clone().filter(|s| s.local)
    }

    /// Step 1 done (signed in, or an account created): write `signed-in`,
    /// then look at the account (step 2).
    pub(crate) fn link_signed_in(&mut self, api: Api, user: User, token: String) {
        let Some(local) = self.local_session() else {
            return;
        };
        let session = Session {
            server: api.server().to_string(),
            email: user.email,
            user_id: user.id,
            local: false,
        };
        // Kept for a restart while importing; removed again if the link stops.
        session.store_token(&token);
        let link = match Link::start(&state_file(&local), &session.server, &session.user_id) {
            Ok(link) => link,
            Err(e) => return self.link_failed(None, &session, reason(&e)),
        };
        dev_stop("signed-in", &local);
        self.send(Event::Linking);
        // One replica per user: a new, empty one for this account.
        let file = session.replica_file();
        remove_replica(&file);
        let mut account = match Replica::open(&file) {
            Ok(replica) => replica,
            Err(e) => return self.link_failed(Some(link), &session, e.to_string()),
        };
        // An account with data asks, unless all of it is this device's own
        // (an import of an earlier attempt that reached the server, §6).
        let ask = link::look(&mut account, &api).and_then(|has_data| match self.replica.as_ref() {
            Some(local) if has_data => link::must_ask(&account, local, &link),
            _ => Ok(has_data),
        });
        match ask {
            Ok(true) => {
                let email = session.email.clone();
                self.link_pending = Some(Pending {
                    api,
                    account,
                    link,
                    session,
                });
                self.send(Event::LinkHasData { account: email });
            }
            Ok(false) => self.link_go(api, account, link, session, LinkChoice::Merge),
            Err(e) => self.link_failed(Some(link), &session, reason(&e)),
        }
    }

    pub(crate) fn link_choice(&mut self, choice: LinkChoice) {
        if let Some(p) = self.link_pending.take() {
            self.link_go(p.api, p.account, p.link, p.session, choice);
        }
    }

    /// Steps 3 to 5 after the answer (or without a question).
    fn link_go(&mut self, mut api: Api, account: Replica, link: Link, session: Session, choice: LinkChoice) {
        if choice == LinkChoice::Cancel {
            // Stays stand-alone and signs out of the server (§6).
            let _ = api.logout();
            drop(account);
            remove_replica(&session.replica_file());
            session.clear_token();
            let _ = link.end();
            return self.back_to_local(None);
        }
        // Step 3: the safety copy, before anything is sent.
        let Some(replica) = self.replica.as_ref() else {
            return;
        };
        let copy = safety_file(&crate::ui::local_today());
        let written = replica
            .export_local(env!("CARGO_PKG_VERSION"), &now())
            .map_err(|e| e.to_string())
            .and_then(|file| std::fs::write(&copy, file.to_text()).map_err(|e| e.to_string()));
        if let Err(e) = written {
            return self.link_failed(Some(link), &session, e);
        }
        let shown = copy.display().to_string();
        let kept = if choice == LinkChoice::AccountOnly {
            tr("The data on this device is kept in a back-up file: {file}").replace("{file}", &shown)
        } else {
            tr("A back-up of this device was saved: {file}").replace("{file}", &shown)
        };
        self.link_import(api, account, link, session, choice == LinkChoice::Merge, kept);
    }

    /// Step 4 (when merging) and step 5.
    fn link_import(
        &mut self,
        api: Api,
        mut account: Replica,
        mut link: Link,
        session: Session,
        merge: bool,
        kept: String,
    ) {
        if merge {
            let Some(replica) = self.replica.as_ref() else {
                return;
            };
            // A copy linked to another account on the same server gets new
            // ids in the file only, from its map for that account (§5.4).
            let file = match link::link_file_for(
                replica,
                &link,
                env!("CARGO_PKG_VERSION"),
                &now(),
                &mut dingen_core::ids::ulid,
            ) {
                Ok(file) => file,
                Err(e) => return self.link_failed(Some(link), &session, reason(&e)),
            };
            dev_pause();
            if let Err(e) = link::import(&mut link, &api, &file) {
                return self.link_failed(Some(link), &session, reason(&e));
            }
            if let Some(local) = self.local_session() {
                dev_stop("importing", &local);
            }
        }
        self.link_switch(api, &mut account, link, session, kept);
        drop(account);
    }

    /// Step 5: today-seen, a sync round, then the app is the account's.
    fn link_switch(
        &mut self,
        api: Api,
        account: &mut Replica,
        mut link: Link,
        session: Session,
        kept: String,
    ) {
        let today_seen = crate::prefs::get_str(crate::prefs::LOCAL_TODAY_SEEN);
        if let Err(e) = link::switch(&mut link, account, &api, today_seen.as_deref()) {
            // The import happened: a restart goes on with this step (§5.3).
            return self.send(Event::LinkFailed {
                message: tr("Linking did not work: {reason}. Your data is still on this device.")
                    .replace("{reason}", &reason(&e)),
            });
        }
        let Some(local) = self.local_session() else {
            return;
        };
        dev_stop("switching", &local);
        // The account replica is reopened as the app's own.
        let opened = Replica::open(&session.replica_file());
        let Ok(opened) = opened else {
            return;
        };
        session.save();
        self.replica = None;
        remove_replica(&local.replica_file());
        let _ = link.end();
        let done = tr("Linked to {server}. Your data is now in {account}.")
            .replace("{server}", &session.server)
            .replace("{account}", &session.email);
        self.replica = Some(opened);
        self.api = Some(api);
        self.session = Some(session.clone());
        self.send(Event::SignedIn {
            session,
            notice: Some(format!("{done}\n{kept}")),
        });
        self.show_account();
        self.sync();
    }

    /// A step failed: the app goes on stand-alone with its data (§5.3).
    fn link_failed(&mut self, link: Option<Link>, session: &Session, why: String) {
        remove_replica(&session.replica_file());
        session.clear_token();
        if let Some(link) = link {
            let _ = link.end();
        }
        self.back_to_local(Some(
            tr("Linking did not work: {reason}. Your data is still on this device.")
                .replace("{reason}", &why),
        ));
    }

    fn back_to_local(&mut self, message: Option<String>) {
        if let Some(message) = message {
            self.send(Event::LinkFailed { message });
        } else if let Some(local) = self.local_session() {
            self.open_local(local, None);
        }
    }

    /// Signing out with a copy (§7): a new local profile with the records of
    /// the spaces the user owns, tombstones included, that remembers where it
    /// came from; then sign out and remove the account's replica and session.
    pub(crate) fn sign_out_with_copy(&mut self) {
        let (Some(session), Some(replica)) = (self.session.clone(), self.replica.as_ref()) else {
            return;
        };
        if session.local {
            return;
        }
        let profile = dingen_core::replica::LocalProfile::new();
        let local = Session::local(&profile.user_id);
        let from = dingen_core::replica::LinkedBefore {
            server: session.server.clone(),
            user_id: session.user_id.clone(),
        };
        let made = Replica::open(&local.replica_file()).and_then(|mut copy| {
            let report = replica.copy_to_local_with(&mut copy, profile, &from)?;
            Ok((copy, report))
        });
        let (copy, report) = match made {
            Ok(made) => made,
            Err(e) => {
                // Nothing changed: still signed in, the copy is not kept.
                remove_replica(&local.replica_file());
                return self.send(Event::LinkFailed {
                    message: e.to_string(),
                });
            }
        };
        if let Some(mut api) = self.api.take() {
            let _ = api.logout();
        }
        session.clear_token();
        self.replica = None;
        remove_replica(&session.replica_file());
        local.save();
        self.replica = Some(copy);
        let notice = report.unsent.then(|| {
            tr("Some changes had not reached the server yet. They are in the copy on this device, not on the server.")
                .to_string()
        });
        self.open_local(local, notice);
    }

    /// A link state at start-up (§5.3): `signed-in` goes back to
    /// stand-alone, `importing` sends the link file again, `switching` goes
    /// on with step 5.
    pub(crate) fn resume_link(&mut self, local: Session, link: Link) {
        let server = Session {
            server: link.state.server.clone(),
            email: String::new(),
            user_id: link.state.user_id.clone(),
            local: false,
        };
        self.open_local(local, None);
        if link.state.phase == Phase::SignedIn {
            remove_replica(&server.replica_file());
            server.clear_token();
            let _ = link.end();
            return;
        }
        let token = match server.token() {
            Ok(Some(token)) => token,
            _ => {
                return self.link_failed(Some(link), &server, tr("you are no longer signed in").to_string());
            }
        };
        let api = Api::new(&server.server, Some(token));
        let session = match api.me() {
            Ok(user) => Session {
                email: user.email,
                ..server
            },
            Err(e) => return self.link_failed(Some(link), &server, reason(&link::LinkError::Api(e))),
        };
        let account = match Replica::open(&session.replica_file()) {
            Ok(replica) => replica,
            Err(e) => return self.link_failed(Some(link), &session, e.to_string()),
        };
        self.send(Event::Linking);
        let kept = String::new();
        match link.state.phase {
            Phase::Importing => self.link_import(api, account, link, session, true, kept),
            _ => {
                let mut account = account;
                self.link_switch(api, &mut account, link, session, kept);
            }
        }
    }
}

/// Debug builds, for the runs of an interrupted link (S15):
/// `DINGEN_LINK_STOP=<phase>` ends the app right after that phase is
/// written, as a crash or a closed laptop would. Once per profile: the next
/// start goes on as the user's would.
fn dev_stop(phase: &str, local: &Session) {
    #[cfg(debug_assertions)]
    if std::env::var("DINGEN_LINK_STOP").as_deref() == Ok(phase) {
        let done = state_file(local).with_extension("stopped");
        if !done.exists() {
            let _ = std::fs::write(&done, phase);
            eprintln!("dev: link stopped in {phase}");
            std::process::exit(0);
        }
    }
    let _ = (phase, local);
}

/// Debug builds: `DINGEN_LINK_PAUSE_MS` waits before step 4, so a run can
/// stop the server while a link is under way (S16).
fn dev_pause() {
    #[cfg(debug_assertions)]
    if let Some(ms) = std::env::var("DINGEN_LINK_PAUSE_MS")
        .ok()
        .and_then(|v| v.parse().ok())
    {
        eprintln!("dev: link pauses before the import");
        std::thread::sleep(std::time::Duration::from_millis(ms));
    }
}
