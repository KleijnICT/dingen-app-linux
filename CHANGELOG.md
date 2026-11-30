# Changelog

The version of Dingen for Linux follows the Dingen app it matches.

## 1.0.0-beta.5

Ready for anyone who runs a Dingen server. A pre-release for x86_64 Linux.

- Signing in starts with your own server: "Self-hosted" is the first choice,
  with the server address, a line saying that Dingen needs a server you or
  someone you know run, and a link to how to run one
  (https://dingen.app/docs/). Dingen's own server, by invitation, is the
  second choice. A returning user keeps the remembered choice.
- An AppStream file (`io.github.kleijnict.Dingen.metainfo.xml`), installed
  with the app, for software centres.
- A package for the AUR (`dingen-bin`), prepared in `packaging/aur`.
- The core is pinned to a tag of dingen-app-tui, so a version always builds
  the same.
- The README says first that the app needs a Dingen server; issue forms and
  a security policy for reporting problems privately.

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
