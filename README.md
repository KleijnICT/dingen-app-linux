# Dingen for Linux

A native Linux client for [Dingen](https://github.com/KleijnICT/dingen-app), a
self-hosted GTD task manager. It works with any Dingen server through the
sync protocol and keeps a local replica, so it works offline.

Status: early development. It reads: sign in to a server, sync, work offline
and look at every list, area and project. Changing tasks comes next (step 4).

## Technology

Rust with GTK4 and libadwaita.

The core (storage, sync and logic) is the `dingen-core` crate from
[dingen-app-tui](https://github.com/KleijnICT/dingen-app-tui), used as a git
dependency. Core changes go there, not here.

The core passes **version 1** of the conformance test set (sync protocol 4);
its tests run in that repository.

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

| Key              | Does                 |
| ---------------- | -------------------- |
| `Ctrl+R` or `F5` | Sync now             |
| `Esc`            | Close the task panel |
| `Ctrl+Q`         | Quit                 |

## Where things are kept

- The replica: `~/.local/share/dingen/<server>-<user>.db`, one file per user
  per server. Signing out removes it.
- Which server and account: `~/.config/dingen/session.json`.
- Small choices remembered between runs (the sign-in server, the sidebar):
  `~/.config/dingen/prefs.json`.
- The session token: the system keyring, never a file. Without a keyring the
  app works, and asks you to sign in again the next time.

## Icons

The list icons are Dingen's own; the area icons are from
[Lucide](https://lucide.dev) (ISC license). `scripts/icons.mjs` generates
`src/icons_data.rs` from the main repository.

## Rules

- The client talks to the server only through the sync protocol (version 4)
  and signs in with a token. There is no separate REST API.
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
