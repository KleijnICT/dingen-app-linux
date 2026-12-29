# Changelog

Versions follow the rules in the README ("Versioning"): until 1.0.0 they
follow the Dingen app; from 1.0.0 the minor is the shared feature set and the
last number counts this app's own fixes.

## 1.0.0-rc.5

The rules of Dingen 1.0.0-rc.5: Dingen works without a server, and a local
profile can be linked to an account later (the core `core-v1.0.0-rc.5`,
conformance set 9). Also: every page title shows its list's icon, and the
parts of the screen are told apart by colour, not by lines.

- **No lines between the parts of the screen:** the sidebar, the list and the task panel are told apart by their own background colours, with no line between them, under their heads or in Settings. The review queue has the task panel's colour. The grips that resize the sidebar and the task panel show a line only while the pointer is over them, while dragging or with keyboard focus (spec/entities.md §10.3).
- **Page titles:** every fixed list (Inbox, Today, Upcoming, Anytime, Someday, Review, Logbook) shows its sidebar icon in its colour before the page title, a little larger than the text (spec/entities.md §10.2).

**Use Dingen without a server** (spec/standalone.md, decided 28 December
2026):

- **Starting:** the first screen offers *Use without a server*. It makes a local profile on this device, tells you once that Dingen makes no back-up outside the device, and opens on an empty Inbox.
- **What's missing:** a local profile has no account, sync, calendars, agents, members, activity or administration. Everything else works: the lists, review, search, tags, repeats, undo and reminders. "New in Today" remembers its day on the device.
- **Back-up:** Settings > Data exports and imports the export file (format 3) without a server. Files go both ways between the app and a server.
- **Linking:** Settings > *Link to a server…* moves the local data to an account.
  - You sign in or create an account. An account that already has data asks Merge, Use the account only or Cancel.
  - A back-up file is written first.
  - An interrupted link restarts safely.
  - A link that reached the server without an answer is not doubled by the next one: an account that holds only this device's data is merged without asking.
- **Signing out** now asks: remove the data from this device, or continue without a server with a copy.
- **`dingen add`** and the other commands work on a local profile without syncing. On a fresh install `dingen add` makes one. `today --json` says `"local": true`.

**Upgrading**

- If you sign in to a server, nothing changes. Your session, keyring entry and replica stay as they are.
- Only signing out asks one question more.

## 1.0.0-rc.4

The rules of Dingen 1.0.0-rc.4: a project planned for a later date holds
its tasks back from Anytime (the core `core-v1.0.0-rc.4`, conformance set
8). Also everything for Linux since rc.3: restarting after an update,
group headings with icons, long titles, the task panel, the scroll
position and scrolling while dragging, and time limits on other programs.

**Upgrading**

- The sync protocol is unchanged (4). Nothing to do. From this version a
  running Dingen notices the next update itself; this time, quit the old
  one (`Ctrl+Q`) and start Dingen again after installing.

### Added

- A new version installed while Dingen runs is noticed (the program on
  disk is another file than the one running): the window shows "A new
  version of Dingen is installed." with Restart, which saves what is open,
  starts the new version and ends the old one. Running only in the
  background, Dingen restarts itself quietly, again in the background,
  when nothing typed is unsaved; reminders neither repeat nor go missing.
  `install.sh` says so when an old Dingen still runs; it stops nothing
  itself.

### Changed

- A project planned for a later date holds its tasks back, as in Things
  (spec §4.2, conformance set 8): until the project's date its tasks
  without their own date are not in Anytime (as was already so for a
  project on Someday), and the project is one row in Upcoming on that
  date. From its date on the project is in Today and its tasks are in
  Anytime again. The project's date is never copied to its tasks; a task
  with its own date or deadline stays in Today or Upcoming.
- In a list grouped by project (Today "By project", Anytime, Someday), an
  area's heading shows its own icon in its own colour and a project's its
  progress ring in its area's colour (dotted for Someday), as in the
  sidebar; the heading still opens the place.
- A new task made in the panel (New task, not the quick entry) shows Notes,
  When and List open, to fill in at once; the other fields stay in the Add
  row (as on the web).

### Fixed

- A project or area scrolled down stays where it is when a task is moved
  to another heading (or anything else draws the list again). The title
  and notes knew their height only a moment after drawing, and the list
  was put back nearer the top in the meantime.
- Dragging a task near the top or bottom edge of the list scrolls it, up
  or down, faster closer to the edge, so a long project can be reordered
  past what fits in the window.
- Quit (`Ctrl+Q`) saves what is typed in the task panel first, and waits
  until it is written to this device's copy.
- A long project or area name in the sidebar shows whole on hover; the
  row keeps one line with an ellipsis, and the sidebar its width. An area's
  fold button no longer covers the end of its name.
- OK and Close in the task panel close it at the first click, also right
  after typing a title. The press took the focus from the title, which
  saved it and drew the panel again before the click landed, so the panel
  stayed open with the title in it. The Add row's buttons had the same
  problem.
- A long project or area title is no longer cut off. It wraps onto more
  lines, in a narrow window too, and the members' badges have a line of
  their own under it: three, then "+N" for the rest (as on the web).
- Dingen no longer waits for good on another program. Looking up the
  sign-in in the keyring gives up after 5 seconds: the window then says
  that the keyring does not answer, with Try again, instead of staying
  empty, and `dingen add`, `complete`, `reopen` and `today --json` (without
  the app) exit with code 5 and `{"version":1,"error":"keyring"}`. Storing
  the sign-in may take a minute (a new keyring asks for its password).
  `hyprctl`, `omarchy-theme-color` and `update-desktop-database` get 2 to 3
  seconds; past that Dingen goes on without them (the theme file read
  directly, the shortcut not checked or reloaded) and says so on stderr.
  A program that is too slow is ended, with what it started.

## 1.0.0-rc.3

A fix release for Linux only: checking off a task could freeze Dingen when
the sound output was broken. The rules are still those of Dingen 1.0.0-rc.2
(the core `core-v1.0.0-rc.2`, conformance set 7); the server, web and
Android stay at 1.0.0-rc.2.

**Upgrading**

- The sync protocol is unchanged (4). Nothing to do.

### Fixed

- Checking off a task could freeze Dingen for good, and the check-off was
  lost: the completion sound was played on the window's thread, before the
  change was written, and libcanberra can block there for good when the
  sound output is broken (seen after Bluetooth headphones went away and the
  output fell back to a faulty HDMI sink). The change is now written first,
  and the sound plays on a thread of its own: a hanging output costs the
  sound, never the window or the change. With a PulseAudio or PipeWire
  server, the sound no longer falls back to ALSA, where it hung.
- `dingen complete` no longer waits for the sound: it answers after the
  sync, and waits at most one second for the sound to finish.

## 1.0.0-rc.2 - 2026-12-13

The second release candidate for 1.0.0: a new app icon, a sound for checklist
items, a series that moves along with its open instance, and an archive for
aarch64. A pre-release for x86_64 and aarch64 Linux, with the rules of Dingen
1.0.0-rc.2 (the core `core-v1.0.0-rc.2`, conformance set 7).

**Upgrading**

- The sync protocol is unchanged (4): this version works with every server
  from 1.0.0-beta.1. Nothing to do; the install scripts and the AUR package
  put the new icons in place.

### Added

- `dingen add --stdin` reads the new task's title from stdin (one line, at
  most 500 characters), so it is in no process's arguments. `today --json`
  lists it as `add-stdin` in `commands`. The Omarchy plugin uses it.
- An archive for aarch64 (64-bit ARM, such as Omarchy on an Apple Silicon
  MacBook with Asahi Linux), built on GitHub's arm64 runner, next to the
  x86_64 one: `dingen-<version>-aarch64-linux.tar.gz`. `install.sh` refuses
  an archive for another processor.
- Ticking a checklist item plays the completion sound, two semitones higher
  (playback rate 1.122, so also about 11% shorter), as the web and Android
  apps do. Only when you tick it yourself, open to done, and only when the
  sound is on; unticking, and an item ticked elsewhere, stay silent. Two
  sounds within 150 ms play once, whichever they are.
- The app icon stands next to the name "Dingen" at the top of the sidebar
  (20 px) and on the sign-in screen (32 px), as in the web app. The app's
  colours stay as they are.
- **Undo after an action on a selection.** Completing, deleting, moving or
  rescheduling two or more selected tasks shows "9 tasks completed · Undo"
  at the bottom of the list for 8 seconds (paused while the pointer or the
  focus is on it, or the window is in the background; Ctrl+Z does the same
  outside a text field). Undo puts back every field the action wrote, also
  on a repeating task's template and on renumbered neighbours, deletes the
  next instance a completion made, and brings deleted tasks back. Only the
  latest action can be undone.
- **Complete** for a selection, last in the selection bar.

### Fixed

- Moving an open instance of a repeating task to the Inbox or to a day now
  moves its series too, as moving it to a project or area already did; moving
  it to the Inbox, Anytime or Someday keeps the series' evening and reminder
  (the core `core-v1.0.0-rc.2`, conformance set 7).
- Long checklist items ran past the right edge of the task panel. They now
  wrap onto more lines within it, also while you edit them, and long words
  and addresses break too.

### Changed

- The selection bar has one order on every platform: When, Move, Tags,
  Assign, Delete, then after a gap Complete. In a narrow window Assign, Tags,
  Move and Delete go into a More menu, in that order, until the rest fits.
- A failed write to the replica says so on stderr in a fixed line, without
  the error's details.
- A new app icon, "the inbox": a checked-off note dropping into a tray. It
  comes as a 512×512 PNG, a scalable SVG and a symbolic SVG for panels; the
  install scripts, the release archives and the AUR package install all
  three, and `install.sh --remove` removes them.
- Every build of develop is kept for 14 days as a CI artifact
  (`dingen-develop`, `dingen-develop-aarch64`), to try before a release
  (README, "Trying develop").

## 1.0.0-rc.1

The release candidate for 1.0.0: quick entry from anywhere on the desktop,
offline first, and a new application id. A pre-release for x86_64 Linux,
with the rules of Dingen 1.0.0-rc.1.

**Upgrading**

- The sync protocol is unchanged (4): this version works with every server
  from 1.0.0-beta.1. Signing out your other devices when you change your
  password needs a server of 1.0.0-rc.1; an older one saves the password
  and leaves the other devices signed in.
- The application id is now `app.dingen.client` (was
  `io.github.kleijnict.Dingen`). Nothing to do: on the first start you stay
  signed in with your data, the old launcher entry, icon and autostart entry
  go away (a new autostart entry is written when "Start when you sign in"
  is on), and a quick-entry shortcut is written again with the same keys.
- Quick entry's shortcut is a Hyprland bind (Omarchy): Settings → General
  writes it to `~/.config/hypr/dingen.lua` (or `dingen.conf`) and one line
  that loads it. On other desktops, bind `dingen capture` to a key yourself.

### Added

- **Quick entry.** `dingen capture`, or a shortcut you set in Settings →
  General, opens a small drawer at the top of the screen, on every
  workspace and also when the window is closed. Type a title (and notes),
  pick Inbox, Today, This Evening or a date, and Enter saves it and keeps
  the drawer open for the next one; Escape or an empty Enter closes it.
- **A command line for other programs** (`docs/cli.md`): `dingen today
  --json`, `complete`, `reopen`, `open`, `add`, `capture` and `shortcut`;
  `today --json` lists the `commands` the build has.
- **A soft sound when you check something off**, a task or a project, once
  per action. It never pauses other audio, is silent on Do Not Disturb,
  and can be turned off in Settings → General.
- **A line where a dragged task lands**, between two tasks or above the
  first or below the last, in every list that can be reordered; a project,
  area or list in the sidebar lights up when a drop lands there.
- **Changing your password** offers "Also sign out on your other devices",
  on by default. This device stays signed in; agents and Claude connections
  keep working.

### Changed

- **Offline first.** What you type, move, complete or delete shows at
  once, also without a network or with a server that does not answer; it
  syncs when the server is back, and the status says Offline at once when
  the network goes.
- **Syncing** as the spec says: every 15 seconds while the window can be
  seen (also beside another window, without the focus), at once when it
  becomes visible again or the network comes back; hidden, every minute.
- **Dragging between groups asks first.** Dropping a task in the group of
  another project or area (Today by project, Anytime, Someday), or in the
  group without one, asks "Move … to …?"; Cancel leaves it where it was.
  Within its own project a drop only reorders.
- **This Evening takes a drop** between or below its tasks too, not only
  on its heading.
- **Mark as done in a reminder's notification** is silent: the sound is
  for the app's own controls.
- **The application id** is `app.dingen.client` (see Upgrading).

### Fixed

- Dates are written in the app's language whatever locales the system has
  (Dutch dates on a system with only an English locale).
- The Evening switch of the When picker works for a selection of tasks.
- Titles of new tasks no longer stay "New task" while a sync waits for a
  server that does not answer.
- Dragging a task back from This Evening to the day moves it at once.
- An empty new task closed with Enter goes away at once.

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
