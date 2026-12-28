//! The command line for other programs, such as the Omarchy bar plugin
//! (`docs/cli.md`): `dingen today --json`, `dingen complete <id>`,
//! `dingen reopen <id>`, `dingen open [today | task <id>]`,
//! `dingen add [--when …] [--notes …] [--] <title>`, `dingen add --stdin`,
//! `dingen capture`.
//!
//! The app is one GApplication per application id. When it runs (also in
//! the background) a command goes to THAT process over D-Bus and is answered
//! from its replica, its session and its sync; when it does not run, the
//! command's own process is the only instance, opens the replica itself and
//! syncs for at most a few seconds. The replica is never opened twice.

use crate::edit::{self, Op};
use dingen_core::actions::Action;
use dingen_core::model::{Account, When};
use dingen_core::today::{self, Event, Span};
use dingen_core::{misc, views};
use gtk::glib;
use serde_json::{json, Value};

/// The version of the JSON format; raised when a field changes meaning or
/// goes away (new fields may come without it).
pub const FORMAT_VERSION: u32 = 1;

/// Exit codes.
pub const EXIT_OK: i32 = 0;
pub const EXIT_FAILED: i32 = 1;
pub const EXIT_USAGE: i32 = 2;
pub const EXIT_SIGNED_OUT: i32 = 3;
pub const EXIT_NOT_FOUND: i32 = 4;
/// The keyring did not answer within its limit (`session::KEYRING`).
pub const EXIT_KEYRING: i32 = 5;

#[derive(Debug, Clone, PartialEq)]
pub enum Command {
    Today,
    Complete(String),
    Reopen(String),
    /// Bring up the window: on Today, or on a task.
    Open(Option<String>),
    /// A new task, as quick capture makes it.
    Add(NewTask),
    /// `add --stdin`: the same, with the title read from stdin, so that it is
    /// not in the arguments of any process.
    AddStdin {
        notes: Option<String>,
        when: AddWhen,
    },
    /// The quick-entry drawer.
    Capture,
    /// The quick-entry shortcut, as the button in Settings sets it (`None`:
    /// off).
    Shortcut(Option<String>),
}

/// The commands this build knows, for `today --json` (`commands`).
/// `add-stdin` is `dingen add --stdin`.
pub const COMMANDS: [&str; 8] = [
    "today",
    "complete",
    "reopen",
    "open",
    "add",
    "add-stdin",
    "capture",
    "shortcut",
];

/// The longest title `add --stdin` takes, in characters.
pub const STDIN_TITLE_MAX: usize = 500;

/// How much of stdin `add --stdin` reads at most, in bytes: a title of
/// `STDIN_TITLE_MAX` characters of four bytes each, its line break and
/// room to spare.
const STDIN_READ_MAX: usize = 4096;

/// What `dingen add` makes.
#[derive(Debug, Clone, PartialEq)]
pub struct NewTask {
    /// One line, trimmed, never empty.
    pub title: String,
    pub notes: Option<String>,
    pub when: AddWhen,
}

/// Where `--when` puts a new task.
#[derive(Debug, Clone, PartialEq)]
pub enum AddWhen {
    Inbox,
    Today,
    Evening,
    Anytime,
    Someday,
    Date(String),
}

impl AddWhen {
    pub fn parse(word: &str) -> Option<AddWhen> {
        Some(match word {
            "inbox" => AddWhen::Inbox,
            "today" => AddWhen::Today,
            "evening" => AddWhen::Evening,
            "anytime" => AddWhen::Anytime,
            "someday" => AddWhen::Someday,
            date if dingen_core::dates::is_date(date) => AddWhen::Date(date.to_string()),
            _ => return None,
        })
    }

    /// The `when` and the daypart it writes.
    fn fields(&self, today: &str) -> (When, Option<&'static str>) {
        match self {
            AddWhen::Inbox => (When::Inbox, None),
            AddWhen::Today => (When::Date(today.to_string()), None),
            AddWhen::Evening => (When::Date(today.to_string()), Some("evening")),
            AddWhen::Anytime => (When::Anytime, None),
            AddWhen::Someday => (When::Someday, None),
            AddWhen::Date(date) => (When::Date(date.clone()), None),
        }
    }
}

/// A title as one line, the way the title field keeps it: line breaks and
/// tabs become spaces, the ends are trimmed. `None` when nothing is left.
pub fn one_line(title: &str) -> Option<String> {
    let line: String = title
        .chars()
        .map(|c| {
            if c == '\n' || c == '\r' || c == '\t' {
                ' '
            } else {
                c
            }
        })
        .collect();
    let line = line.trim();
    (!line.is_empty()).then(|| line.to_string())
}

pub const USAGE: &str =
    "usage: dingen today --json | dingen complete <id> | dingen reopen <id> | dingen open [today | task <id>]
       dingen add [--when today|evening|anytime|someday|YYYY-MM-DD] [--notes <text>] [--] <title>
       dingen add --stdin [--when …] [--notes <text>]   (the title is the first line on stdin)
       dingen capture | dingen shortcut \"SUPER + CTRL + ALT + SPACE\" | dingen shortcut off";

fn parse_add(words: &[&str]) -> Result<Command, &'static str> {
    let mut when = AddWhen::Inbox;
    let mut notes = None;
    let mut title = None;
    let mut stdin = false;
    let mut rest = words.iter();
    while let Some(word) = rest.next() {
        let (flag, inline) = match word.split_once('=') {
            Some((flag, value)) if flag.starts_with("--") => (flag, Some(value.to_string())),
            _ => (*word, None),
        };
        match flag {
            "--when" | "--notes" => {
                let value = match inline {
                    Some(value) => value,
                    None => rest.next().ok_or(USAGE)?.to_string(),
                };
                if flag == "--when" {
                    when = AddWhen::parse(&value).ok_or(USAGE)?;
                } else {
                    notes = Some(value).filter(|n| !n.is_empty());
                }
            }
            "--stdin" if inline.is_none() => stdin = true,
            "--" => {
                let words: Vec<&&str> = rest.by_ref().collect();
                if title.is_some() || words.len() != 1 {
                    return Err(USAGE);
                }
                title = Some(words[0].to_string());
            }
            word if word.starts_with('-') && word.len() > 1 => return Err(USAGE),
            word if title.is_none() => title = Some(word.to_string()),
            _ => return Err(USAGE),
        }
    }
    if stdin {
        return match title {
            None => Ok(Command::AddStdin { notes, when }),
            Some(_) => Err(USAGE),
        };
    }
    let title = title.as_deref().and_then(one_line).ok_or(USAGE)?;
    Ok(Command::Add(NewTask { title, notes, when }))
}

/// Why `add --stdin` has no title. The messages are fixed: they never
/// repeat what was read.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum StdinTitle {
    Empty,
    TooLong,
    NotUtf8,
}

impl StdinTitle {
    pub fn message(self) -> &'static str {
        match self {
            StdinTitle::Empty => "dingen: the title on stdin is empty",
            StdinTitle::TooLong => "dingen: the title on stdin is longer than 500 characters",
            StdinTitle::NotUtf8 => "dingen: the title on stdin is not UTF-8",
        }
    }
}

/// The title of `add --stdin` from what was read: the first line (up to a
/// line break or the end), as one line the way the title field keeps it,
/// at most `STDIN_TITLE_MAX` characters. `complete` says whether the end
/// of stdin was reached (else reading stopped at `STDIN_READ_MAX`).
pub fn stdin_title(read: &[u8], complete: bool) -> Result<String, StdinTitle> {
    let line = match read.iter().position(|&b| b == b'\n') {
        Some(end) => &read[..end],
        None if complete => read,
        None => return Err(StdinTitle::TooLong),
    };
    let line = std::str::from_utf8(line).map_err(|_| StdinTitle::NotUtf8)?;
    let title = one_line(line).ok_or(StdinTitle::Empty)?;
    if title.chars().count() > STDIN_TITLE_MAX {
        return Err(StdinTitle::TooLong);
    }
    Ok(title)
}

/// Reads stdin up to the first line break, the end, or `STDIN_READ_MAX`
/// bytes; `true` with it when the end was reached.
async fn read_first_line(stdin: &gio::InputStream) -> Result<(Vec<u8>, bool), glib::Error> {
    use gio::prelude::InputStreamExtManual;
    let mut read = Vec::new();
    loop {
        let (buffer, n) = stdin
            .read_future(vec![0u8; 1024], glib::Priority::DEFAULT)
            .await
            .map_err(|(_, error)| error)?;
        if n == 0 {
            return Ok((read, true));
        }
        read.extend_from_slice(&buffer[..n]);
        if read.contains(&b'\n') || read.len() >= STDIN_READ_MAX {
            return Ok((read, false));
        }
    }
}

thread_local! {
    /// The exit code of a command that ended after its handler returned,
    /// for `main` (GLib exits 0 on its own then).
    static LATE_EXIT: std::cell::Cell<Option<i32>> = const { std::cell::Cell::new(None) };
}

/// The exit code a local `add --stdin` ended with, if one did.
pub fn late_exit() -> Option<i32> {
    LATE_EXIT.with(|late| late.get())
}

/// `dingen add --stdin`: reads the title from the stdin of the process that
/// was started (also over D-Bus, from the running app) without blocking the
/// app, then adds the task as `add` does. The answer and the exit code go to
/// that process when the task is made.
pub fn add_stdin(
    app: &adw::Application,
    line: &gio::ApplicationCommandLine,
    notes: Option<String>,
    when: AddWhen,
) {
    use gio::prelude::{ApplicationCommandLineExt, ApplicationCommandLineExtManual, ApplicationExtManual};
    let hold = app.hold();
    let app = app.clone();
    let line = line.clone();
    glib::spawn_future_local(async move {
        let code = match line.stdin() {
            None => {
                line.printerr_literal("dingen: stdin could not be read\n");
                EXIT_FAILED
            }
            Some(stdin) => match read_first_line(&stdin).await {
                Err(_) => {
                    line.printerr_literal("dingen: stdin could not be read\n");
                    EXIT_FAILED
                }
                Ok((read, complete)) => match stdin_title(&read, complete) {
                    Err(why) => {
                        line.printerr_literal(&format!("{}\n", why.message()));
                        EXIT_USAGE
                    }
                    Ok(title) => {
                        let task = NewTask { title, notes, when };
                        run(&app, Command::Add(task), &|text: &str| line.print_literal(text))
                    }
                },
            },
        };
        line.set_exit_code(glib::ExitCode::from(code as u8));
        if !line.is_remote() {
            LATE_EXIT.with(|late| late.set(Some(code)));
        }
        drop(line);
        drop(hold);
    });
}

/// The command in the arguments after the program's name; `None` when they
/// are not a command (a plain start, `--background`, a `dingen://` link).
pub fn parse(args: &[String]) -> Option<Result<Command, &'static str>> {
    let words: Vec<&str> = args.iter().map(String::as_str).collect();
    let id = |word: Option<&&str>| word.filter(|w| !w.is_empty()).map(|w| w.to_string());
    Some(match words.as_slice() {
        ["today", "--json"] => Ok(Command::Today),
        ["today", ..] => Err(USAGE),
        ["complete", rest @ ..] => id(rest.first())
            .filter(|_| rest.len() == 1)
            .map(Command::Complete)
            .ok_or(USAGE),
        ["reopen", rest @ ..] => id(rest.first())
            .filter(|_| rest.len() == 1)
            .map(Command::Reopen)
            .ok_or(USAGE),
        ["open"] | ["open", "today"] => Ok(Command::Open(None)),
        ["open", "task", task] if !task.is_empty() => Ok(Command::Open(Some(task.to_string()))),
        ["open", ..] => Err(USAGE),
        ["add", rest @ ..] => parse_add(rest),
        ["capture"] => Ok(Command::Capture),
        ["capture", ..] => Err(USAGE),
        ["shortcut", "off"] => Ok(Command::Shortcut(None)),
        ["shortcut", keys] if crate::shortcut::parse(keys).is_some() => {
            Ok(Command::Shortcut(Some(keys.to_string())))
        }
        ["shortcut", ..] => Err(USAGE),
        _ => return None,
    })
}

/// A one-line error answer.
pub fn error(code: &str) -> Value {
    json!({ "version": FORMAT_VERSION, "error": code })
}

/// What is known about syncing.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SyncState {
    /// The answer came from the running app (or from this command alone).
    pub running: bool,
    /// The last sync that reached the server failed.
    pub offline: bool,
    /// When the last sync that reached the server finished (an instant).
    pub last_synced: Option<String>,
    /// A local profile: no server, so never offline and never synced.
    pub local: bool,
}

/// A calendar as the app keeps it: `(id, name, color, area)`.
pub type Calendar = (String, String, Option<String>, Option<String>);

/// Today as JSON, as the app shows it (spec/entities.md §6.2): the events of
/// the day together on top, the projects of the day, then the tasks of the
/// day and of This Evening in their Today order. `area` is the Today area
/// filter of this device (the tag and duration filters of the window are
/// not applied).
#[allow(clippy::too_many_arguments)]
pub fn today_json(
    account: &Account,
    today: &str,
    events: &[Event],
    calendars: &[Calendar],
    area: Option<&str>,
    account_name: &str,
    sync: &SyncState,
) -> Value {
    let lists = views::task_lists(account, today);
    let projects = views::project_lists(account, today);
    let containers = views::containers(account);
    let base: Vec<_> = lists.today.iter().filter_map(|id| account.task(id)).collect();
    let shown = crate::lists::filtered(account, base, area, None, None);
    let sections = today::today_sections(shown.iter().map(|t| {
        (
            t.id.as_str(),
            t.daypart.as_deref().filter(|_| t.when.date().is_some()),
        )
    }));
    let name_of_project = |id: &Option<String>| {
        id.as_deref()
            .and_then(|p| account.project(p))
            .map(|p| p.title.clone())
    };
    let name_of_area = |id: Option<&str>| id.and_then(|a| account.area(a)).map(|a| a.title.clone());
    let task_item = |id: &String, evening: bool| {
        let t = account.task(id)?;
        let area_id = t.area_id.clone().or_else(|| {
            t.project_id
                .as_deref()
                .and_then(|p| account.project(p))
                .and_then(|p| p.area_id.clone())
        });
        let checklist = containers
            .checklist_by_task
            .get(&t.id)
            .filter(|c| c.total > 0)
            .map(|c| json!({ "done": c.done, "total": c.total }));
        let tags: Vec<String> = t
            .tag_ids
            .iter()
            .filter_map(|id| account.tag(id))
            .filter(|tag| !tag.deleted)
            .map(|tag| tag.title.clone())
            .collect();
        Some(json!({
            "id": t.id,
            "title": t.title,
            "evening": evening,
            "overdue": t.deadline.as_deref().is_some_and(|d| d < today),
            "deadline": t.deadline,
            "project": name_of_project(&t.project_id),
            "area": name_of_area(area_id.as_deref()),
            "checklist": checklist,
            "tags": tags,
            "reminder": misc::reminder_moment(t).filter(|(date, _)| date == today).map(|(_, time)| time),
            "repeats": t.template_id.is_some(),
        }))
    };
    let tasks: Vec<Value> = sections
        .day
        .iter()
        .filter_map(|id| task_item(id, false))
        .chain(sections.evening.iter().filter_map(|id| task_item(id, true)))
        .collect();
    let day_projects: Vec<Value> = projects
        .today
        .iter()
        .filter_map(|id| account.project(id))
        .filter(|p| area.is_none() || p.area_id.as_deref() == area)
        .map(|p| {
            json!({
                "id": p.id,
                "title": p.title,
                "area": name_of_area(p.area_id.as_deref()),
                "deadline": p.raw.get("deadline").and_then(Value::as_str),
            })
        })
        .collect();
    let palette = crate::theme::Palette::dingen(false);
    let day_events: Vec<Value> = today::events_on_day(events, today)
        .iter()
        .filter(|e| area.is_none() || event_in_area(e, calendars, account, area))
        .map(|e| {
            let calendar = calendars.iter().find(|c| c.0 == e.calendar_id);
            let span = today::event_span(e, today);
            let all_day = matches!(span, Span::AllDay | Span::Middle);
            let at = |date: &str, time: &Option<String>| time.as_ref().map(|t| format!("{date}T{t}"));
            let color_name = calendar
                .and_then(|c| c.2.clone())
                .unwrap_or_else(|| "gray".into());
            json!({
                "id": e.id,
                "title": e.title,
                "allDay": all_day,
                "start": if all_day { None } else { at(&e.start_date, &e.start_time) },
                "end": if all_day { None } else { at(&e.end_date, &e.end_time) },
                "calendar": calendar.map(|c| c.1.clone()),
                "color": palette.area(Some(&color_name)),
                "colorName": color_name,
                "location": e.location,
            })
        })
        .collect();
    json!({
        "version": FORMAT_VERSION,
        "app": env!("CARGO_PKG_VERSION"),
        "date": today,
        "account": account_name,
        "running": sync.running,
        "offline": sync.offline,
        "lastSynced": sync.last_synced,
        "local": sync.local,
        "area": name_of_area(area),
        "events": day_events,
        "projects": day_projects,
        "tasks": tasks,
        "commands": COMMANDS,
    })
}

/// Is the event shown with Today's area filter? Only calendars of another
/// (existing) area hide.
fn event_in_area(event: &Event, calendars: &[Calendar], account: &Account, area: Option<&str>) -> bool {
    let Some(area) = area else { return true };
    !calendars.iter().any(|(id, _, _, a)| {
        id == &event.calendar_id
            && a.as_deref()
                .is_some_and(|a| a != area && account.area(a).is_some())
    })
}

/// The edit for `complete` or `reopen`, or why there is none: `Ok(None)`
/// when the task is already as asked.
pub fn toggle_for(account: &Account, id: &str, complete: bool) -> Result<Option<Vec<Op>>, &'static str> {
    let task = account
        .task(id)
        .filter(|t| !t.deleted && !t.is_template())
        .ok_or("not-found")?;
    if task.is_open() != complete {
        return Ok(None);
    }
    Ok(Some(vec![Op::Act(Action::ToggleTask {
        task_id: id.to_string(),
    })]))
}

/// The one-line answer of `complete` and `reopen`.
pub fn toggle_answer(id: &str, account: &Account, changed: bool, pushed: Option<bool>) -> Value {
    let status = account.task(id).map(|t| t.status.clone());
    json!({
        "version": FORMAT_VERSION,
        "ok": true,
        "id": id,
        "status": status,
        "changed": changed,
        "pushed": pushed,
    })
}

/// The new task of `dingen add`: in the Inbox after its last task, as quick
/// capture makes it, with its title, notes and When (a When other than the
/// Inbox is what the When picker would then write; the order key stays the
/// Inbox one, and Today uses it as long as there is no `todayOrder`).
pub fn add_op(account: &Account, today: &str, id: &str, task: &NewTask) -> Op {
    let mut op = edit::new_task(account, today, id, &edit::Place::Inbox, None);
    if let Op::Create { fields, .. } = &mut op {
        fields.insert("title".into(), json!(task.title));
        if let Some(notes) = &task.notes {
            fields.insert("notes".into(), json!(notes));
        }
        let (when, daypart) = task.when.fields(today);
        if let Value::Object(more) = edit::when_fields(&when, daypart) {
            fields.extend(more);
        }
    }
    op
}

/// The one-line answer of `add`.
pub fn add_answer(id: &str, title: &str, pushed: Option<bool>) -> Value {
    json!({ "version": FORMAT_VERSION, "ok": true, "id": id, "title": title, "pushed": pushed })
}

/// How long a command without the app waits for the server.
const SYNC_WAIT: std::time::Duration = std::time::Duration::from_secs(3);

/// The app's session, its replica and an API with its token: for a command
/// while the app does not run (this process is then the only instance, so
/// the replica is not opened twice).
///
/// A local profile (spec/standalone.md §8) has no token: it never asks the
/// keyring and never syncs.
struct Local {
    session: crate::session::Session,
    replica: dingen_core::replica::Replica,
    token: Option<String>,
}

fn local() -> Result<Local, &'static str> {
    let session = crate::session::Session::load().ok_or("signed-out")?;
    open_local(session)
}

fn open_local(session: crate::session::Session) -> Result<Local, &'static str> {
    if session.local {
        let replica = dingen_core::replica::Replica::open(&session.replica_file()).map_err(|_| "replica")?;
        // A local session names a local replica; anything else is not made up.
        if replica.local_profile().is_none() {
            return Err("replica");
        }
        return Ok(Local {
            session,
            replica,
            token: None,
        });
    }
    // A keyring that does not answer is a fixed error after a few seconds,
    // not a command that waits for good.
    let token = session.token().map_err(|_| "keyring")?.ok_or("signed-out")?;
    let replica = dingen_core::replica::Replica::open(&session.replica_file()).map_err(|_| "replica")?;
    Ok(Local {
        session,
        replica,
        token: Some(token),
    })
}

/// For `dingen add`: the profile there is, or, when there is none at all (no
/// session file), a new local profile (spec/standalone.md §8). A session of
/// a server without its token stays signed out: it never becomes local.
fn local_or_new() -> Result<Local, &'static str> {
    if let Some(session) = crate::session::Session::load() {
        return open_local(session);
    }
    let profile = dingen_core::replica::LocalProfile::new();
    let session = crate::session::Session::local(&profile.user_id);
    let mut replica = dingen_core::replica::Replica::open(&session.replica_file()).map_err(|_| "replica")?;
    replica.make_local_with(profile).map_err(|_| "replica")?;
    session.save();
    Ok(Local {
        session,
        replica,
        token: None,
    })
}

/// One sync round, waited for at most `SYNC_WAIT`: `Some(account)` after a
/// round that reached the server, `None` when it failed or did not finish in
/// time (the caller then answers from what the replica held before; a slow
/// round goes on in its thread until this process ends, and SQLite keeps the
/// replica whole either way).
fn sync_briefly(local: Local) -> Option<Account> {
    let token = local.token.clone()?;
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let mut local = local;
        let api = dingen_core::api::Api::new(&local.session.server, Some(token));
        let synced = local.replica.sync(&api).is_ok();
        let _ = tx.send(synced.then(|| local.replica.account().ok()).flatten());
    });
    rx.recv_timeout(SYNC_WAIT).ok().flatten()
}

fn now() -> String {
    dingen_core::dates::instant_from_ms(dingen_core::hlc::wall_now())
}

/// Runs a command; the answer goes to `out`, the exit code is returned.
/// With a window in this process the running app answers, else this
/// process does it alone.
pub fn run(app: &adw::Application, command: Command, out: &dyn Fn(&str)) -> i32 {
    let print = |value: &Value| out(&format!("{value}\n"));
    match command {
        Command::Open(task) => {
            crate::ui::cli_open(app, task.as_deref());
            print(&json!({ "version": FORMAT_VERSION, "ok": true }));
            EXIT_OK
        }
        Command::Today => match crate::ui::cli_today() {
            Some(Ok(json)) => {
                print(&json);
                EXIT_OK
            }
            Some(Err(code)) => fail(code, &print),
            None => today_alone(&print),
        },
        Command::Complete(id) => toggle(&id, true, &print),
        Command::Reopen(id) => toggle(&id, false, &print),
        Command::Add(task) => add(&task, &print),
        // Read from stdin first, by `add_stdin` (main.rs).
        Command::AddStdin { .. } => EXIT_USAGE,
        Command::Shortcut(keys) => {
            let app_id = gio::prelude::ApplicationExt::application_id(app)
                .map(|id| id.to_string())
                .unwrap_or_default();
            shortcut(crate::shortcut::apply(keys.as_deref(), &app_id), &print)
        }
        Command::Capture => {
            crate::ui::capture::show(app);
            print(&json!({ "version": FORMAT_VERSION, "ok": true }));
            EXIT_OK
        }
    }
}

/// The answer of `dingen shortcut`: what was written where, or why not.
fn shortcut(
    result: Result<crate::shortcut::Applied, crate::shortcut::Refused>,
    print: &dyn Fn(&Value),
) -> i32 {
    use crate::shortcut::{Applied, Refused};
    let path = |p: &std::path::Path| p.to_string_lossy().into_owned();
    let (answer, code) = match result {
        Ok(Applied::Set { file, config }) => (
            json!({ "version": FORMAT_VERSION, "ok": true, "shortcut": crate::shortcut::current(),
                    "file": path(&file), "config": path(&config) }),
            EXIT_OK,
        ),
        Ok(Applied::Removed { config }) => (
            json!({ "version": FORMAT_VERSION, "ok": true, "shortcut": null,
                    "config": config.as_deref().map(path) }),
            EXIT_OK,
        ),
        Err(refused) => {
            let (error, detail) = match refused {
                Refused::NoHyprland => ("no-hyprland", None),
                Refused::Taken(by) => ("taken", Some(by)),
                Refused::Invalid => ("invalid", None),
                Refused::Rejected(e) => ("rejected", Some(e)),
                Refused::Io(e) => ("io", Some(e)),
            };
            (
                json!({ "version": FORMAT_VERSION, "error": error, "detail": detail }),
                EXIT_FAILED,
            )
        }
    };
    print(&answer);
    code
}

fn add(task: &NewTask, print: &dyn Fn(&Value)) -> i32 {
    if let Some(answer) = crate::ui::cli_add(task) {
        print(&answer);
        return exit_of(&answer);
    }
    let mut local = match local_or_new() {
        Ok(local) => local,
        Err(code) => return fail(code, print),
    };
    let Ok(account) = local.replica.account() else {
        return fail("replica", print);
    };
    let today = crate::ui::local_today();
    let id = dingen_core::ids::ulid();
    let op = add_op(&account, &today, &id, task);
    if edit::write_all(
        &mut local.replica,
        &[op],
        &today,
        &now(),
        &mut dingen_core::ids::ulid,
    )
    .is_err()
    {
        return fail("replica", print);
    }
    // Without a server there is nothing to push: `pushed` is null.
    let pushed = local.token.is_some().then(|| sync_briefly(local).is_some());
    print(&add_answer(&id, &task.title, pushed));
    EXIT_OK
}

fn toggle(id: &str, complete: bool, print: &dyn Fn(&Value)) -> i32 {
    if let Some(answer) = crate::ui::cli_toggle(id, complete) {
        print(&answer);
        return exit_of(&answer);
    }
    let mut local = match local() {
        Ok(local) => local,
        Err(code) => return fail(code, print),
    };
    let Ok(account) = local.replica.account() else {
        return fail("replica", print);
    };
    let ops = match toggle_for(&account, id, complete) {
        Err(code) => return fail(code, print),
        Ok(None) => {
            print(&toggle_answer(id, &account, false, None));
            return EXIT_OK;
        }
        Ok(Some(ops)) => ops,
    };
    let Ok((written, sound)) = toggle_in(&mut local.replica, &ops, complete) else {
        return fail("replica", print);
    };
    let has_server = local.token.is_some();
    let synced = sync_briefly(local);
    let pushed = has_server.then(|| synced.is_some());
    print(&toggle_answer(
        id,
        synced.as_ref().unwrap_or(&written),
        true,
        pushed,
    ));
    if let Some(sound) = sound {
        // The sound plays from libcanberra's side: let it finish, counted
        // from when it was asked for (the sync usually took that long), and
        // never longer, even when the sound hangs.
        crate::sound::linger(sound, std::time::Duration::from_millis(1000));
    }
    EXIT_OK
}

/// Writes a check-off to the replica, then asks for the sound, as the
/// checkbox does (§11): the write never waits for the sound, and the sound
/// never for anything (src/sound.rs). The account as written.
fn toggle_in(
    replica: &mut dingen_core::replica::Replica,
    ops: &[Op],
    complete: bool,
) -> Result<(Account, Option<crate::sound::Asked>), String> {
    let today = crate::ui::local_today();
    edit::write_all(replica, ops, &today, &now(), &mut dingen_core::ids::ulid)?;
    let written = replica.account().unwrap_or_default();
    Ok((written, complete.then(crate::sound::completed).flatten()))
}

fn today_alone(print: &dyn Fn(&Value)) -> i32 {
    let local = match local() {
        Ok(local) => local,
        Err(code) => return fail(code, print),
    };
    let Ok(before) = local.replica.account() else {
        return fail("replica", print);
    };
    let session = local.session.clone();
    let has_server = local.token.is_some();
    let synced = sync_briefly(local);
    // A local profile is not offline: it has no server to reach.
    let offline = has_server && synced.is_none();
    let reached = synced.is_some();
    let account = synced.unwrap_or(before);
    let today = crate::ui::local_today();
    let area = crate::prefs::get_str("todayArea").filter(|id| account.area(id).is_some_and(|a| !a.deleted));
    let calendar = crate::ui::calendar::kept(&session);
    let sync = SyncState {
        running: false,
        offline,
        last_synced: reached.then(now),
        local: !has_server,
    };
    print(&today_json(
        &account,
        &today,
        &calendar.events,
        &calendar.calendars,
        area.as_deref(),
        &session.email,
        &sync,
    ));
    EXIT_OK
}

fn fail(code: &'static str, print: &dyn Fn(&Value)) -> i32 {
    print(&error(code));
    match code {
        "signed-out" => EXIT_SIGNED_OUT,
        "not-found" => EXIT_NOT_FOUND,
        "keyring" => EXIT_KEYRING,
        _ => EXIT_FAILED,
    }
}

fn exit_of(answer: &Value) -> i32 {
    match answer["error"].as_str() {
        None => EXIT_OK,
        Some("signed-out") => EXIT_SIGNED_OUT,
        Some("not-found") => EXIT_NOT_FOUND,
        Some("keyring") => EXIT_KEYRING,
        Some(_) => EXIT_FAILED,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use dingen_core::replica::Replica;

    #[test]
    fn commands_are_recognised() {
        let p = |a: &[&str]| parse(&a.iter().map(|s| s.to_string()).collect::<Vec<_>>());
        assert_eq!(p(&["today", "--json"]), Some(Ok(Command::Today)));
        assert_eq!(p(&["today"]), Some(Err(USAGE)));
        assert_eq!(
            p(&["complete", "01ABC"]),
            Some(Ok(Command::Complete("01ABC".into())))
        );
        assert_eq!(p(&["reopen", "01ABC"]), Some(Ok(Command::Reopen("01ABC".into()))));
        assert_eq!(p(&["complete"]), Some(Err(USAGE)));
        assert_eq!(p(&["open"]), Some(Ok(Command::Open(None))));
        assert_eq!(p(&["open", "today"]), Some(Ok(Command::Open(None))));
        assert_eq!(
            p(&["open", "task", "01ABC"]),
            Some(Ok(Command::Open(Some("01ABC".into()))))
        );
        let add = |title: &str, notes: Option<&str>, when: AddWhen| {
            Some(Ok(Command::Add(NewTask {
                title: title.into(),
                notes: notes.map(str::to_string),
                when,
            })))
        };
        assert_eq!(
            p(&["add", "--", "Buy milk"]),
            add("Buy milk", None, AddWhen::Inbox)
        );
        assert_eq!(p(&["add", "Buy milk"]), add("Buy milk", None, AddWhen::Inbox));
        assert_eq!(
            p(&["add", "--when", "evening", "--notes", "two\nlines", "--", "-5 kg"]),
            add("-5 kg", Some("two\nlines"), AddWhen::Evening)
        );
        assert_eq!(
            p(&["add", "--when=2026-12-24", "--", " Wrap\npresents\t "]),
            add("Wrap presents", None, AddWhen::Date("2026-12-24".into()))
        );
        assert_eq!(p(&["add", "--when", "tomorrow", "--", "x"]), Some(Err(USAGE)));
        assert_eq!(p(&["add", "--when", "2026-02-30", "--", "x"]), Some(Err(USAGE)));
        assert_eq!(p(&["add", "--", "  \n "]), Some(Err(USAGE)), "empty title");
        assert_eq!(p(&["add"]), Some(Err(USAGE)));
        assert_eq!(p(&["add", "a", "b"]), Some(Err(USAGE)));
        assert_eq!(p(&["add", "-x", "a"]), Some(Err(USAGE)));
        assert_eq!(p(&["add", "--", "a", "b"]), Some(Err(USAGE)));
        assert_eq!(
            p(&["add", "--stdin"]),
            Some(Ok(Command::AddStdin {
                notes: None,
                when: AddWhen::Inbox
            }))
        );
        assert_eq!(
            p(&["add", "--when", "evening", "--stdin", "--notes=Oat"]),
            Some(Ok(Command::AddStdin {
                notes: Some("Oat".into()),
                when: AddWhen::Evening
            }))
        );
        assert_eq!(
            p(&["add", "--stdin", "Buy milk"]),
            Some(Err(USAGE)),
            "a title too"
        );
        assert_eq!(p(&["add", "--stdin", "--", "x"]), Some(Err(USAGE)));
        assert_eq!(p(&["add", "--stdin=yes"]), Some(Err(USAGE)));
        assert_eq!(p(&["capture"]), Some(Ok(Command::Capture)));
        assert_eq!(
            p(&["shortcut", "SUPER + CTRL + ALT + SPACE"]),
            Some(Ok(Command::Shortcut(Some("SUPER + CTRL + ALT + SPACE".into()))))
        );
        assert_eq!(p(&["shortcut", "off"]), Some(Ok(Command::Shortcut(None))));
        assert_eq!(p(&["shortcut", "SPACE"]), Some(Err(USAGE)));
        // Not commands: a plain start, the autostart, a link.
        assert_eq!(p(&[]), None);
        assert_eq!(p(&["--background"]), None);
        assert_eq!(p(&["dingen://task/01ABC"]), None);
    }

    const TODAY: &str = "2026-12-02";

    fn account() -> Account {
        let mut replica = Replica::in_memory().unwrap();
        let ops: Vec<Op> = vec![
            Op::Create {
                entity_type: "area",
                id: "A1".into(),
                fields: obj(json!({ "title": "Home", "order": "a0" })),
            },
            Op::Create {
                entity_type: "project",
                id: "P1".into(),
                fields: obj(json!({ "title": "Garden", "areaId": "A1", "order": "a0" })),
            },
            Op::Create {
                entity_type: "task",
                id: "T1".into(),
                fields: obj(json!({
                    "title": "Water the plants", "projectId": "P1",
                    "when": { "kind": "date", "date": TODAY }, "order": "a1",
                    "deadline": "2026-12-01",
                })),
            },
            Op::Create {
                entity_type: "task",
                id: "T2".into(),
                fields: obj(json!({
                    "title": "Call Mum", "areaId": "A1",
                    "when": { "kind": "date", "date": TODAY }, "daypart": "evening", "order": "a2",
                })),
            },
            Op::Create {
                entity_type: "task",
                id: "T3".into(),
                fields: obj(json!({
                    "title": "Old afternoon task", "areaId": "A1",
                    "when": { "kind": "date", "date": TODAY }, "daypart": "afternoon", "order": "a3",
                    "reminder": { "daysBefore": 0, "time": "14:00" },
                })),
            },
        ];
        edit::write_all(
            &mut replica,
            &ops,
            TODAY,
            "2026-12-02T08:00:00.000Z",
            &mut dingen_core::ids::ulid,
        )
        .unwrap();
        replica.account().unwrap()
    }

    fn obj(v: Value) -> dingen_core::model::Obj {
        v.as_object().unwrap().clone()
    }

    #[test]
    fn today_has_the_agreed_shape_and_order() {
        let account = account();
        let event = Event::read(&json!({
            "id": "E1", "calendarId": "C1", "title": "Stand-up", "allDay": false,
            "start": "2026-12-02T09:30:00", "end": "2026-12-02T09:45:00",
            "startDate": TODAY, "endDate": TODAY, "startTime": "09:30", "endTime": "09:45",
        }));
        let events: Vec<Event> = event.into_iter().collect();
        let calendars = vec![(
            "C1".to_string(),
            "Work".to_string(),
            Some("blue".to_string()),
            None,
        )];
        let sync = SyncState {
            running: true,
            offline: false,
            last_synced: Some("2026-12-02T08:00:01.000Z".into()),
            local: false,
        };
        let json = today_json(
            &account,
            TODAY,
            &events,
            &calendars,
            None,
            "test@example.com",
            &sync,
        );
        assert_eq!(json["version"], 1);
        assert_eq!(json["date"], TODAY);
        assert_eq!(json["account"], "test@example.com");
        assert_eq!(json["offline"], false);
        assert_eq!(json["commands"], json!(COMMANDS));
        let titles: Vec<&str> = json["tasks"]
            .as_array()
            .unwrap()
            .iter()
            .map(|t| t["title"].as_str().unwrap())
            .collect();
        // The day first (a stored afternoon reads as none), then This Evening.
        assert_eq!(titles, ["Water the plants", "Old afternoon task", "Call Mum"]);
        let first = &json["tasks"][0];
        assert_eq!(first["evening"], false);
        assert_eq!(first["overdue"], true, "deadline yesterday");
        assert_eq!(first["project"], "Garden");
        assert_eq!(first["area"], "Home");
        assert_eq!(json["tasks"][1]["reminder"], "14:00");
        assert_eq!(json["tasks"][2]["evening"], true);
        for key in ["id", "title", "evening", "overdue", "deadline", "project"] {
            assert!(first.get(key).is_some(), "task field {key}");
        }
        if let Some(e) = json["events"].as_array().unwrap().first() {
            assert_eq!(e["title"], "Stand-up");
            assert_eq!(e["calendar"], "Work");
            assert!(e["color"].as_str().unwrap().starts_with('#'));
        }
    }

    #[test]
    fn complete_writes_first_and_never_waits_for_a_hanging_sound() {
        // In tests every sound hangs, as on the MacBook whose output fell
        // back to a broken HDMI sink (src/sound.rs): three check-offs in a
        // row come back at once, each written, the sounds after the first
        // dropped instead of stacked.
        let account = account();
        let mut replica = Replica::in_memory().unwrap();
        let start = std::time::Instant::now();
        for id in ["C1", "C2", "C3"] {
            let op = edit::new_task(&account, TODAY, id, &edit::Place::Inbox, None);
            edit::write_all(
                &mut replica,
                &[op],
                TODAY,
                "2026-12-02T08:00:00.000Z",
                &mut dingen_core::ids::ulid,
            )
            .unwrap();
            let before = replica.account().unwrap();
            let ops = toggle_for(&before, id, true).unwrap().expect("open, so a write");
            let (written, _) = toggle_in(&mut replica, &ops, true).unwrap();
            assert!(!written.task(id).unwrap().is_open(), "{id} written as done");
            assert!(!replica.account().unwrap().task(id).unwrap().is_open());
        }
        assert!(start.elapsed() < std::time::Duration::from_secs(1));
    }

    #[test]
    fn add_is_quick_capture() {
        let account = account();
        let mut replica = Replica::in_memory().unwrap();
        let mut task = NewTask {
            title: "Buy milk".into(),
            notes: Some("Oat".into()),
            when: AddWhen::Inbox,
        };
        let inbox_op = edit::new_task(&account, TODAY, "N0", &edit::Place::Inbox, None);
        let op = add_op(&account, TODAY, "N1", &task);
        let (Op::Create { fields: a, .. }, Op::Create { fields: b, .. }) = (&inbox_op, &op) else {
            panic!("creates");
        };
        assert_eq!(a["order"], b["order"], "the order key of quick capture");
        assert_eq!(b["title"], "Buy milk");
        assert_eq!(b["notes"], "Oat");
        assert_eq!(b["when"], json!({ "kind": "inbox" }));
        task.when = AddWhen::Evening;
        let op = add_op(&account, TODAY, "N2", &task);
        edit::write_all(
            &mut replica,
            &[op],
            TODAY,
            "2026-12-02T08:00:00.000Z",
            &mut dingen_core::ids::ulid,
        )
        .unwrap();
        let written = replica.account().unwrap();
        let t = written.task("N2").unwrap();
        assert_eq!(t.when.date(), Some(TODAY));
        assert_eq!(t.daypart.as_deref(), Some("evening"));
        let answer = add_answer("N2", "Buy milk", Some(true));
        assert_eq!(
            answer,
            json!({ "version": 1, "ok": true, "id": "N2", "title": "Buy milk", "pushed": true })
        );
    }

    #[test]
    fn the_stdin_title_is_one_bounded_line() {
        assert_eq!(stdin_title(b"Buy milk\n", false), Ok("Buy milk".into()));
        assert_eq!(
            stdin_title(b"Buy milk", true),
            Ok("Buy milk".into()),
            "no line break"
        );
        assert_eq!(
            stdin_title(b" Buy\tmilk \r\nmore\n", false),
            Ok("Buy milk".into())
        );
        assert_eq!(stdin_title(b"", true), Err(StdinTitle::Empty));
        assert_eq!(stdin_title(b"  \n", false), Err(StdinTitle::Empty));
        assert_eq!(
            stdin_title(b"\nBuy milk\n", false),
            Err(StdinTitle::Empty),
            "the first line"
        );
        assert_eq!(stdin_title(b"\xff\xfe\n", false), Err(StdinTitle::NotUtf8));
        let most = "é".repeat(STDIN_TITLE_MAX);
        assert_eq!(stdin_title(most.as_bytes(), true), Ok(most.clone()));
        let more = format!("{most}x\n");
        assert_eq!(stdin_title(more.as_bytes(), false), Err(StdinTitle::TooLong));
        assert_eq!(
            stdin_title(&[b'a'; STDIN_READ_MAX], false),
            Err(StdinTitle::TooLong)
        );
        for why in [StdinTitle::Empty, StdinTitle::TooLong, StdinTitle::NotUtf8] {
            assert!(why.message().starts_with("dingen: "));
        }
    }

    #[test]
    fn complete_and_reopen_are_the_checkbox() {
        let account = account();
        assert!(matches!(toggle_for(&account, "T1", true), Ok(Some(_))));
        assert_eq!(toggle_for(&account, "T1", false), Ok(None), "already open");
        assert_eq!(toggle_for(&account, "nope", true), Err("not-found"));
        assert!(edit::completes(
            &account,
            &toggle_for(&account, "T1", true).unwrap().unwrap()
        ));
    }
}
