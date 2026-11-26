# Dingen for Linux

A native Linux client for [Dingen](https://github.com/KleijnICT/dingen-app), a
self-hosted GTD task manager. It works with any Dingen server through the
sync protocol and keeps a local replica, so it works offline.

Status: version 1.0.0-beta.2-dev, on its way to doing everything the web app
1.0.0-beta.2 does (`PARITY.md`). It signs in, syncs, works offline, and reads
and writes: tasks with every field, checklists, repeats, projects, areas,
headings and tags, with drag and drop and several tasks at once.

Every change is written to the local replica at once and synced 300 ms later
(a burst of edits makes one sync).

## Technology

Rust with GTK4 and libadwaita.

The core (storage, sync and logic) is the `dingen-core` crate from
[dingen-app-tui](https://github.com/KleijnICT/dingen-app-tui), used as a git
dependency. Core changes go there, not here.

The core passes **version 2** of the conformance test set (sync protocol 4):
all 616 cases in 17 suites. Its tests run in that repository. The shared
logic of the set (views, actions, repeats, review, Today, the tag tree,
search, durations, reminders) comes from the core; the app adds none of its
own.

## Building

You need Rust, GTK 4.12 or newer and libadwaita 1.5 or newer (on Arch and
Omarchy: `gtk4 libadwaita`; on Debian and Ubuntu: `libgtk-4-dev
libadwaita-1-dev`), and `secret-tool` (libsecret) to keep the session in the
system keyring.

```sh
cargo run                 # build and start
cargo test                # the tests
scripts/install.sh        # install for this user, with a launcher entry
```

## Look and theme

The layout, type sizes, weights, radii and spacing are those of the web app
(`DESIGN.md` in the main repository); they live in `src/style.css` and never
change with the desktop.

The colours do. On [Omarchy](https://omarchy.org) every colour comes from the
active theme (`~/.local/state/omarchy/current/theme/colors.toml`, read through
`omarchy-theme-color`) and follows a theme switch at once, without a restart.
Everywhere else the app uses Dingen's own palette, light or dark with the
system. The mapping from theme colours to Dingen's tokens is in
`src/theme.rs`.

Under Hyprland the window has no buttons of its own, as the compositor manages
windows; on other desktops the usual window buttons are shown.

## Signing in

Like Bitwarden: email address and password sign in to Dingen's own server,
`https://doe.dingen.app`. Tick "Self-hosted" to give the address of another
Dingen server; the app remembers the choice and the address.

## Keys

As in the web app, plus a few for the desktop.

| Key                        | Does                                                  |
| -------------------------- | ----------------------------------------------------- |
| `n`                        | New task where you are (Inbox from a list)            |
| `Enter` in a new title     | Save it and start the next one; on an empty one, stop |
| `↑` / `↓`                  | Move through the list (the open panel follows)        |
| `Shift+↑` / `Shift+↓`      | Select a range                                        |
| `Enter`                    | Open the selected task                                |
| `Esc`                      | Close the panel, then clear the selection             |
| `Backspace` / `Delete`     | Delete the selected task (several: asks first)        |
| Click, `Ctrl`+click, `Shift`+click, double click | Select, add or remove one, select a range, open |
| `/` or `Ctrl+F`            | Search areas, projects and tasks                      |
| `F` on Today               | Focus mode: only today's tasks, without the sidebar (`Esc` leaves) |
| Right click on a task      | Its actions: open, done, when, move, tags, duplicate, copy link, delete |
| `[`                        | Fold the sidebar to a rail of icons, or unfold it     |
| Arrows, `Home`, `End`, `Enter` on a pane's edge | Make the sidebar or panel narrower or wider; back to the default |
| `Ctrl+,`                   | Settings                                              |
| `Ctrl+R` or `F5`           | Sync now                                              |
| `Ctrl+Q`                   | Quit                                                  |

## In the background

Closing the window keeps Dingen running: it syncs every minute and sends
reminders. It also starts when you sign in to the desktop, without its
window (an XDG autostart entry, `dingen --background`). Both can be switched
off in Settings → General. Opening Dingen again brings the window back;
`Ctrl+Q` quits.

## Links

A task's link is `dingen://task/<id>` (its menu copies it). Opened from
anywhere, it shows the task in the app; `scripts/install.sh` registers the
app for these links. Addresses in notes open in the browser with a click
(or Ctrl+click while editing).

## Review and calendars

Review (in the sidebar between Someday and the Logbook) lists the projects
and areas that are due, beside the sidebar, which folds to a rail there;
"Mark reviewed" moves on to the next. "Review every…" in a project's or
area's menu sets how often.

Appointments from calendars (secret iCal addresses, added under Settings →
Calendars) show in Today under the daypart they start in and per day in
Upcoming. The app asks for today and the next 14 days every 15 minutes and
keeps the last answer to show offline. Days and times are in the server's
time zone (api.md, open point 3).

## Reminders

A task's reminder becomes a desktop notification at its moment, on this
computer's clock, with Open and Mark as done. It needs the app to be running:
reminders missed in the last ten minutes still come after a start, older ones
are let go. Settings has a switch for this device and a test notification.

## Where things are kept

- The replica: `~/.local/share/dingen/<server>-<user>.db`, one file per user
  per server. Signing out removes it.
- Which server and account: `~/.config/dingen/session.json`.
- Small choices remembered between runs (the sign-in server, the sidebar's
  width and fold, folded areas, the panel's width):
  `~/.config/dingen/prefs.json`.
- The session token: the system keyring, never a file. Without a keyring the
  app works, and asks you to sign in again the next time.

## Developing

Debug builds can be driven without a pointer, for screenshots on a monitor
nobody watches: `DINGEN_PAGE` opens a list, project or area by name,
`DINGEN_TASK` a task by title, and `DINGEN_DO` runs a script of steps
(`click:`, `fill:`, `key:`, `drag:`, `shot:`, …; see `src/ui/dev.rs`).

## Icons

The list icons are Dingen's own; the area icons are from
[Lucide](https://lucide.dev) (ISC license). `scripts/icons.mjs` generates
`src/icons_data.rs` from the main repository.

## Rules

- Data goes only through the sync protocol. Signing in, account, settings,
  calendars, agents, activity, administration, export and import use the
  endpoints documented in `spec/` (protocol.md §10–11 and api.md), and no
  others.
- Behaviour is defined by the spec and the conformance test set in the main
  repository (`spec/protocol.md`, `spec/entities.md`,
  `spec/conformance/*.json`). Do not translate the TypeScript code by hand:
  build against the spec and make the test set pass. This repository records
  which version of the test set it passes.
- The design follows `DESIGN.md` in the main repository, within what is
  normal on the platform. Native conventions come first.
- Commit messages in English.

## Scope of version 1: daily use

In:

- Server URL and sign-in, including two-factor authentication
- Offline use with a local replica and sync
- Inbox, Today, Upcoming, Someday and Logbook
- Areas, projects and headings
- Creating and editing tasks: date, deadline, daypart, duration, repeat,
  checklist and tags
- Search, light and dark
- Reminders scheduled locally on the device

Not yet: review, calendar events, administration, push through a relay,
quick capture from other apps, location reminders.

## Steps

1. Skeleton: project, CI, an empty app that starts
2. Core: storage, sync and logic; the conformance test set passes
3. Reading: sign-in, all lists, areas and projects
4. Writing: create, edit, complete and reorder tasks
5. Finishing: search, local reminders, light and dark, first test build

Steps 1 to 3 are done. Step 4 is next.

## License

GPL-3.0, see [LICENSE](LICENSE).
