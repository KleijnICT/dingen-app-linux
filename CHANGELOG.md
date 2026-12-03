# Changelog

Versions follow the rules in the README ("Versioning"): until 1.0.0 they
follow the Dingen app; from 1.0.0 the minor is the shared feature set and the
last number counts this app's own fixes.

## Unreleased

- **A new application id: `app.dingen.client`** (was
  `io.github.kleijnict.Dingen`), under the domain dingen.app. You stay
  signed in and keep your data. On the first start the old launcher entry
  and autostart entry go away, and the quick-entry shortcut is written again.
- **Quick entry.** `dingen capture` and a shortcut set in Settings > General
  open a small drawer at the top of the screen. Enter puts the task in the
  Inbox (or Today, This Evening, a date) and keeps it open.
- **Command line:** `dingen add`, `dingen capture`, `dingen shortcut`;
  `today --json` lists the `commands` of the build.
- **Offline first.** What you type, move, complete or delete shows at once,
  also with no network or a server that does not answer; it syncs when the
  server is back.
- **Dragging.** A line shows where a task lands, between two tasks or above
  the first or below the last, in every list that can be reordered.
  Dropping between or below the tasks of This Evening plans it for the
  evening too, and a project, area or list in the sidebar lights up when a
  drop lands there.
- **Moving by dragging asks first.** Dropping a task in the group of another
  project or area (Today by project, Anytime, Someday) asks "Move … to …?";
  Cancel leaves it where it was. Within its own group a drop only reorders.
- **Changing your password** also signs out your other devices, unless you
  untick it; this device stays signed in, and agents and Claude connections
  keep working.

## 1.0.0-beta.5

Today as in Things, and ready for anyone who runs a Dingen server. A
pre-release for x86_64 Linux, with the rules of Dingen 1.0.0-beta.5. The
sync protocol is unchanged (4), so it works with every server from
1.0.0-beta.1; requesting an invitation needs a server of 1.0.0-beta.5.

- **Today as in Things.** The appointments of the day stand together on
  top, then the projects and the tasks of the day in their Today order, then
  one section This Evening (with a moon and its estimated time). This
  Evening only shows when a task is in it, and while you drag, as a place to
  drop; dragging between the list of the day and This Evening plans a task
  for the evening or takes it off.
- **Only the evening.** Morning and afternoon are gone: from Today, the When
  picker and the task panel. A task that still has one stored reads as
  having none and keeps its place and its reminder; nothing is changed until
  you change the task, and the app only ever writes evening or nothing.
- **The When picker** has Today and This Evening side by side. A later date
  keeps a task's evening, and under it one switch, Evening, plans the task
  for that evening; it then carries a small moon in Upcoming and lands in
  This Evening when its day comes. A new reminder is suggested at 19:00 for
  an evening task, else 09:00.
- **Upcoming** shows per day the appointments first, then projects and
  tasks.
- **Signing in starts with your own server.** "Self-hosted" is the first
  choice, with the server address, a line saying Dingen needs a server you
  or someone you know run, and a link to how to run one
  (https://dingen.app/docs/). Dingen's own server, by invitation, is the
  second. A returning user keeps the remembered choice.
- **Request an invitation.** On a server that is by invitation and takes
  requests, the sign-in screen offers "Request an invitation": your email
  address, and if you like a name and a message, go to its administrator.
  Administrators choose where requests are mailed in Settings →
  Administration → Registration.
- **For software centres and the AUR.** An AppStream file
  (`io.github.kleijnict.Dingen.metainfo.xml`) is installed with the app, and
  a package `dingen-bin` for the AUR is prepared in `packaging/aur`.
- **Reproducible builds.** The shared core is pinned to a tag of
  dingen-app-tui (`core-v1.0.0-beta.5`, conformance set version 5, 655
  cases).
- The README says first that the app needs a Dingen server; there are issue
  forms, a security policy for reporting problems privately, and new store
  screenshots.

## 1.0.0-beta.4

Undo for repeating tasks, with the rules of Dingen 1.0.0-beta.4. A
pre-release for x86_64 Linux. The sync protocol is unchanged (4).

- Reopening an instance of a repeating task (in its list within the 4
  seconds, or later from the Logbook) takes back the next instance its
  completion made, as long as nobody changed that one: no title, date, tag,
  checklist tick or anything else written since. A changed next instance
  stays, and no third one appears.
- Deleting a selection that holds every open instance of a repeating task
  keeps the series going: the tasks are handled one after another in the
  order of the list, and the last of them makes the next instance.
- The core passes conformance set version 4 (647 cases), with the new
  actions for canceling and for selections.

## 1.0.0-beta.3

The first release of Dingen for Linux, with the fixes of Dingen
1.0.0-beta.3. A pre-release, for x86_64 Linux with GTK 4.12 and libadwaita
1.5 or newer (see the README for installing it). It works with any Dingen
server that speaks sync protocol 4 (Dingen 1.0.0-beta.1 and later).

- A task you check off stays in its list for 4 seconds (it was 1.2), in
  Inbox, Today, Upcoming, Anytime, Someday, projects and areas. Click its
  box again within that time and it is open again, in the same place. Every
  task gets its own 4 seconds.
- In the Logbook a completed or canceled task reopens with its box and goes
  back to its list or project; it stays where it stood in the Logbook for
  those 4 seconds, and a second click completes it again.
- Repeating tasks: checking off an instance, undoing that and checking it
  off again no longer makes a second next instance (conformance set
  version 3).
- Review in the sidebar shows how many areas and projects are due for
  review, like the counts of Inbox and Today; nothing when none is due.
- Every control has a name for screen readers.
- After a drag that ends without a drop, nothing stays dimmed.
- `dingen --version` prints the version.

## 1.0.0-beta.2

Not released as a download. Everything of the Dingen web app 1.0.0-beta.2
that applies to a desktop client (`PARITY.md`, Linux column).
