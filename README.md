# Dingen for Linux

A native Linux app for [Dingen](https://dingen.app), a calm GTD task
manager: Inbox, Today, Upcoming, projects, areas, tags and a weekly review,
in GTK4 and libadwaita. It keeps a local copy of your tasks, so it works
offline, and syncs when it can.

> **You need a Dingen server.** This app is a client: your tasks live on a
> Dingen server (version 1.0.0-beta.1 or newer) that you, or someone you
> know, run. Run one with
> [Docker](https://dingen.app/docs/docker/) or as a
> [Home Assistant app](https://dingen.app/docs/home-assistant/), then sign
> in here with its address. There is no public hosted service yet; Dingen's
> own server is by invitation only.

Install it from the [releases page](#installing) (x86_64 and aarch64), on Arch and
Omarchy [as a pacman package](#arch-and-omarchy-a-pacman-package), or
[build it](#building).

Status: version 1.0.0-rc.4, a release candidate (`CHANGELOG.md`). It does everything of the
web app 1.0.0-beta.4 that applies to a desktop client (`PARITY.md`, Linux column):
signing in (with two-step verification, registration, invitations, demo
accounts), offline work with a local replica, every list and view, writing
tasks with every field, projects, areas, headings and tags, Review,
calendars, settings, agents, members and assignees, the activity Logbook,
administration, and export and import. Two rows are open: notices when an
agent assigns you a task (the sync protocol does not say who changed a
field, gap 3 in `api.md`) and quick capture from other apps (after version
1). Every screen was checked on screen in Dingen's light and dark palettes
and in Omarchy themes (`dev/screen/`); dragging with a real pointer and real
desktop notifications are marked ‡ in `PARITY.md` for a person to try.

Every change is written to the local replica at once and synced 300 ms later
(a burst of edits makes one sync).

## Technology

Rust with GTK4 and libadwaita.

The core (storage, sync and logic) is the `dingen-core` crate from
[dingen-app-tui](https://github.com/KleijnICT/dingen-app-tui), used as a git
dependency pinned to a tag (`core-v<version>`), so every build of a version
uses the same core. Core changes go there, not here. To move to a newer core:

1. In `dingen-app-tui`, on the commit to use (tests and conformance green):
   `git tag -a core-v1.0.0-beta.5 -m "…" && git push origin core-v1.0.0-beta.5`
   (the name says which Dingen version's rules it holds; add `.1`, `.2` for
   later fixes of the same one).
2. Here: set that tag in `Cargo.toml` (`tag = "core-v…"`), run
   `cargo update -p dingen-core`, then the tests, and commit both files.

The core passes **version 8** of the conformance test set (sync protocol 4):
all 669 cases in 17 suites. Its tests run in that repository. The shared
logic of the set (views, actions, repeats, review, Today, the tag tree,
search, durations, reminders) comes from the core; the app adds none of its
own.

## Installing

Each release on the
[releases page](https://github.com/KleijnICT/dingen-app-linux/releases) has
an archive for Linux with GTK 4.12 and libadwaita 1.5 or newer (Arch and
Omarchy, Fedora 40, Ubuntu 24.04, Debian 13 and later) for each processor,
with its SHA-256. `uname -m` tells which one you need:

| `uname -m` | Archive | For example |
| --- | --- | --- |
| `x86_64` | `dingen-<version>-x86_64-linux.tar.gz` | Intel and AMD PCs and laptops |
| `aarch64` | `dingen-<version>-aarch64-linux.tar.gz` | Apple Silicon Macs with Asahi Linux (Omarchy on a MacBook M1/M2), other 64-bit ARM |

The aarch64 archive is built from 1.0.0-rc.2 on.
You also need `secret-tool` to keep the session in the system keyring (on
Arch and Omarchy: `sudo pacman -S --needed gtk4 libadwaita libsecret`; on
Debian and Ubuntu: `sudo apt install libgtk-4-1 libadwaita-1-0
libsecret-tools`).

```sh
v=1.0.0-rc.4 arch=$(uname -m)
gh release download v$v -R KleijnICT/dingen-app-linux -p "dingen-$v-$arch-linux.tar.gz*"   # or download both files from the page
sha256sum -c dingen-$v-$arch-linux.tar.gz.sha256
tar xzf dingen-$v-$arch-linux.tar.gz
dingen-$v-$arch-linux/install.sh   # into ~/.local, with a launcher entry
```

To update, do the same with the newer archive; `install.sh --remove` takes
Dingen away again (your data stays). `install.sh` refuses an archive for
another processor. On other processors, build it yourself.

### Arch and Omarchy: a pacman package

The package `dingen-bin` installs the same release archive through pacman
(x86_64 for now; on aarch64 use the archive above),
so it is updated and removed like any other package. It is not on the AUR
yet (the AUR does not take new accounts at the moment); until it is, build
it from this repository:

```sh
git clone https://github.com/KleijnICT/dingen-app-linux.git
cd dingen-app-linux/packaging/aur/dingen-bin
makepkg -si      # downloads the release, checks its SHA-256, installs with pacman
```

To update, `git pull` in the clone and run `makepkg -si` again; remove it
with `sudo pacman -R dingen-bin` (your data stays). The `PKGBUILD` always
names the latest release. Use either this package or `install.sh`, not
both.

### Trying develop

Every push to `develop` that passes CI leaves the same archives as
artifacts, kept for 14 days: `dingen-develop` (x86_64) and
`dingen-develop-aarch64`. It carries the version of
the last release, so `dingen --version` does not tell it apart. Downloading
it needs a GitHub login (`gh auth login`):

```sh
name=dingen-develop; [ "$(uname -m)" = aarch64 ] && name=dingen-develop-aarch64
gh run download -R KleijnICT/dingen-app-linux -n "$name" \
  "$(gh run list -R KleijnICT/dingen-app-linux -b develop -w CI -s success -L 1 --json databaseId -q '.[0].databaseId')"
sha256sum -c dingen-*-x86_64-linux.tar.gz.sha256
tar xzf dingen-*-x86_64-linux.tar.gz
dingen-*-x86_64-linux/install.sh
```

A Dingen that is running sees the new program and offers to restart (see
"In the background"). Installing a release archive or `dingen-bin` later
replaces it.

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

Every push to `main` is a release (`.github/workflows/release.yml`): the
version comes from `Cargo.toml`, `CHANGELOG.md` must have an entry for it,
and the run fails when that version was already released. It tests, builds
and packs the archive with `scripts/package.sh` on an x86_64 and on an
arm64 runner of GitHub (each builds for its own processor), tags
`v<version>` and publishes both (a pre-release when the version has a `-`).

## Versioning

From 1.0.0 every Dingen product (the server with the web app, this app, the
Android app) is versioned `<major>.<minor>.<bugfix>`; the rules are in
`CONTRIBUTING.md` of [dingen-app](https://github.com/KleijnICT/dingen-app).
In short:

- `major.minor` is the feature set and the same number everywhere: Dingen
  for Linux 1.1.x does everything that 1.1 means in every other product.
  New functions or changed behaviour go into a new minor, shared by all.
- The last number is this app's own: a release with fixes only (no new
  function, no changed behaviour) raises it, whatever the other products
  are at. Linux 1.0.5 next to a server 1.0.3 is normal.
- Until this app has every function of a new minor, it stays on the
  previous one. Products of different minors keep working together: the
  sync protocol only grows.
- Pre-releases are `<version>-rc.N` (or `-beta.N`), per product.
- The conformance set and the sync protocol have their own numbers.

Until 1.0.0 the version follows the Dingen app (rc.2 is released together).
The core is pinned to a tag of dingen-app-tui. From 1.0.0 its tags follow the
feature set (decided 2 Dec 2026): `core-v<major>.<minor>.<bugfix>`, the minor
the same as Dingen's, the last number the core's own fixes (`core-v1.0.0`,
`core-v1.0.1`, `core-v1.1.0`), independent of this app's last number.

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

Like Bitwarden: first the server, then email address and password.
"Self-hosted" is the first choice: give the address of the Dingen server you
use (the screen links to [how to run one](https://dingen.app/docs/)). The
second, "Dingen's own server, by invitation", is `https://doe.dingen.app`.
The app remembers the choice and the address.

On a server that is by invitation and takes requests, "Request an
invitation" under the sign-in asks its administrator for one (email
address, and optionally a name and a message); the administrator chooses
where requests are mailed in Settings → Administration → Registration.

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
`Ctrl+Q` quits, after saving what is open in the task panel.

A new version installed while Dingen runs (with `install.sh`, `makepkg -si`
or pacman) is not yet the one that runs. Dingen notices it within a minute,
or when its window shows: the window gets a bar "A new version of Dingen is
installed." with Restart, which saves what is open and starts the new
version. Running only in the background, Dingen restarts itself quietly,
again in the background, unless something typed in the task panel is not
saved yet. Reminders carry on from where the old one stopped, so none comes
twice or goes missing. Versions before 1.0.0 do not do this yet: quit them
with `Ctrl+Q` and start Dingen again; `install.sh` says so when one still
runs.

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
Calendars) show together on top of Today and of each day in Upcoming. The app asks for today and the next 14 days every 15 minutes and
keeps the last answer to show offline. Days and times are in the server's
time zone (api.md, open point 3).

## Reminders

A task's reminder becomes a desktop notification at its moment, on this
computer's clock, with Open and Mark as done. The app sends them while it
runs, also in the background (see above); reminders missed in the last ten
minutes still come after a start, older ones are let go. Settings has a
switch for this device and a test notification.

## The sound when you check something off

Completing a task or a project in the app plays one soft tone (the sound of
every Dingen client, `data/sounds/complete.wav`), once for a selection,
never for reopening, deleting, a checklist item, Mark as done in a reminder's
notification, or a change that arrives by sync. It
is an event sound through libcanberra (role `event`), so music keeps
playing at its own level, and it stays silent while Omarchy's or GNOME's
notifications are on Do Not Disturb or GNOME's event sounds are off.
Settings → General → Sound turns it off for this device and has a button to
hear it. Without libcanberra the app simply makes no sound.

## Agents and activity

Settings → Agents makes agents (assistants such as Claude that work through
the MCP server or the API): a name, an icon and a colour, what each may reach
(everything, the Inbox, an area or a project; read, edit or manage), a token
shown once, a new token, and revoking. Avatars beside a project's or area's
title show who reaches it; its Members panel changes an agent's level there.
A task can be assigned to yourself or to an agent that reaches it.

The Logbook shows what you and your agents did, per day, filtered by kind,
by who and by period; "Completed" shows the completed tasks and projects.

## Administration and data

Administrators get Settings → Administration: the accounts (make or remove
an administrator, block or unblock, a reset link to pass on, two-step
verification off, delete a blocked account), who may register (nobody, with
an invitation, anyone) with the invitation links, the server's back-ups
(make one, download, restore), and the mail status with a test mail.

Settings → Data exports everything as one JSON file and reads such a file
back in (merging, the newest change wins). Importing from TickTick, Todoist
or CSV is the `dingen-import` command-line tool of the main repository, not
a part of this app.

## Command line

For other programs, such as the Omarchy bar plugin: `dingen today --json`
(Today as JSON), `dingen complete <id>` and `dingen reopen <id>` (as the
checkbox does, with the completion sound when it is on), `dingen open
[today | task <id>]`, `dingen add [--when …] [--notes …] -- <title>` (a new
task, as quick capture makes it) and `dingen capture` (the quick-entry
drawer). They use the app's session and replica: a running app
answers over D-Bus, otherwise the command does it alone. The format, the exit
codes and how it works are in [`docs/cli.md`](docs/cli.md);
`dev/cli-test.sh` tries it all against a server of its own.

## Quick entry

`dingen capture` opens a small drawer at the top of the screen, like Things'
Quick Entry and Omarchy's Quake console. You type a title and press Enter:
the task goes to the Inbox (or to Today, This Evening or a date you pick)
and the drawer stays open for the next one. Escape, or Enter on an empty
title, closes it. It opens in the running app, also when its window is
closed. When Dingen does not run, Dingen starts in the background for it.
It writes to the replica, so it works offline.

On Hyprland the app gives the drawer a named window rule (`hyprctl eval`,
`dingen-quick-entry`) just before it opens: floating, on every workspace,
centred at the top, sliding down. No layer-shell library is needed. On other
desktops it is a small centred window.

The shortcut is set in Settings > General ("Quick entry"). Dingen then
writes `~/.config/hypr/dingen.lua` (or `dingen.conf` for a classic config).
It adds one marked line at the end of `hyprland.lua` (`hyprland.conf`) that
loads that file, and reloads Hyprland. It refuses keys that another bind
already uses. Turning the shortcut off removes the file and the line. The
suggested keys are Super+Ctrl+Alt+Space, which are free on a stock Omarchy.
On other desktops, bind `dingen capture` in the desktop's own keyboard
settings.

## Where things are kept

- The replica: `~/.local/share/dingen/<server>-<user>.db`, one file per user
  per server. Signing out removes it.
- Which server and account: `~/.config/dingen/session.json`.
- Small choices remembered between runs (the sign-in server, the sidebar's
  width and fold, folded areas, the panel's width):
  `~/.config/dingen/prefs.json`.
- The session token: the system keyring, never a file. Without a keyring the
  app works, and asks you to sign in again the next time.

## Application id

The app is `app.dingen.client` (the test build `app.dingen.client.test`).
That name is used for the D-Bus name, the launcher entry, the icon, the
AppStream metainfo, the autostart entry and the window class. Until 1.0.0-rc.1 it was
`io.github.kleijnict.Dingen`. None of the places above depend on the id, so
nothing moves. On its first start, a build with the new id removes the old
autostart entry and the old launcher entry, icon and metainfo from
`~/.local/share`. It also writes the quick-entry shortcut again with the same
keys (`src/migrate.rs`). `scripts/install.sh` removes the old files too.

## Developing

Debug builds can be driven without a pointer, for screenshots on a monitor
nobody watches: `DINGEN_PAGE` opens a list, project or area by name,
`DINGEN_TASK` a task by title, and `DINGEN_DO` runs a script of steps
(`click:`, `fill:`, `key:`, `drag:`, `shot:`, `sheetshot:`, …; see
`src/ui/dev.rs`). `dev/screen/` runs them on a headless Hyprland monitor
against a server of your own, with the guards that keep a test run away
from your desktop, your keyring and Dingen's own server (its README).

Every control carries a name for screen readers (`src/ui/a11y.rs`).
`dev/gtk-test.sh` checks the screens that can be built without signing in
with GTK on a Broadway display of its own (CI runs it too); the `a11y:` step
(`dev/screen/runs/a11y.txt`) checks the others in a screen round.

`dev/screenshots.sh` makes the store screenshots (`store/`) without the
desktop: the debug build in a namespace without network, on a Broadway
display of its own, signed in to a demo server it starts itself.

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

## Scope of version 1

Parity with the web app 1.0.0-beta.4 where it applies to a desktop client;
`PARITY.md` lists every feature and its state on Linux.

In: sign-in (two-step verification, registration, invitations, forgotten
passwords, demo accounts), offline use with a local replica and sync, all
lists and views (Today with This Evening, filters, focus mode, grouping, Logbook as
activity), writing everything, search, local reminders (also in the
background), Review, calendar appointments, settings, agents, members and
assignees, administration, export and import, light and dark with the
Omarchy theme.

Not in version 1: notices when an agent assigns you a task (needs a spec
change), push through a relay, quick capture from other apps, location
reminders. Web push and the Home Assistant ingress do not apply to a
desktop client.

## Steps

1. Skeleton: project, CI, an empty app that starts
2. Core: storage, sync and logic; the conformance test set passes
3. Reading: sign-in, all lists, areas and projects
4. Writing: create, edit, complete and reorder tasks
5. Finishing: search, local reminders, light and dark, first test build
6. Parity (Phase B): Review and calendars, account and settings, running in
   the background, agents and activity, administration and data

All six are done.

## License

GPL-3.0, see [LICENSE](LICENSE).
