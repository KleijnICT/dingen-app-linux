# Parity with the web app

The checklist the native clients are built against to reach parity with the
Dingen web app **1.0.0-beta.2**. It is client-neutral: the Linux client
(Rust, GTK4) and the Android client (Kotlin, Compose) both work from it.
Where the two differ, the feature says so.

Mapped from these sources (read-only):

| Source                                                     | At                       |
| ---------------------------------------------------------- | ------------------------ |
| `dingen-app` (web app, server, `spec/`, DESIGN, ROADMAP)   | `d456eb2` (beta.2 + spec); `7f66683` (beta.3: A2.2, A3.3); `656a322` (beta.4: A3.3) |
| `dingen-app-docs` (plans 00–33)                            | working tree             |
| `dingen-app-tui/crates/dingen-core` (shared Rust core)     | `develop`                |
| `dingen-app-linux`                                         | `1.0.0-beta.4`           |
| `dingen-app-android`                                       | `develop` (1.0.0-beta.2) |

Web files are relative to `apps/web/src/`, server files to `apps/server/src/`.

## How to read this

Each feature has an id (`A2.7`) that work packages, commits and issues can
point to. Columns:

- **User can**: what the user can do, in one line.
- **Web**: where it lives in the web app.
- **Keys**: the web app's keys. Desktop clients take them over where they fit;
  phones have no keys (the column then says nothing for Android).
- **Endpoints**: what it needs from the server. *Sync* means the sync
  protocol only (pull, push), with no other endpoint.
- **Spec**: whether `spec/` documents what the feature needs.
  ✅ documented · ⚠️ named but "outside the scope of this file" · ❌ not
  documented · *conf* there is a conformance suite for the logic.
- **L / A**: status on Linux and Android. `[x]` done · `[~]` partly (mostly
  read-only) · `[ ]` not started · `n/a` does not apply.
  On Linux, every `[x]` was seen on screen (`dev/screen/`, 2026-11-27).
  `[x] ‡` was driven by script through the same handlers,
  but not with a real pointer (drag) or on the real desktop (notifications
  were logged instead of shown).

Status reflects the committed state of both repositories at the commits
above. Work in progress that is not committed yet (Linux step 4 is being
built at the time of writing) is not counted; update the boxes as features
land.

### Desktop and phone conventions

The same feature takes a different shape per platform. These apply
everywhere below unless a row says otherwise.

| Topic                | Linux (desktop)                                                                                      | Android (phone)                                                            |
| -------------------- | ---------------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------- |
| Navigation           | Sidebar beside the content, resizable, foldable to a rail                                            | Navigation drawer or a list screen; the sidebar's content, no resizing     |
| Task details         | Side panel next to the list (web: `TaskPanel.tsx`, `.task-panel.side`)                              | A full-screen detail page (the web app's phone layout does the same)       |
| Selecting several    | Click, Shift-click, Ctrl-click, Shift+arrows                                                         | Long press starts a selection, taps add (web: `longPress.ts`)              |
| Drag and drop        | Pointer drag (GTK `DragSource`/`DropTarget`)                                                         | Long-press drag in lists; dropping on a list via a Move sheet instead      |
| Actions              | Header buttons, `…` menus, context menu on right click, keys                                         | Bottom toolbar, bottom sheets (web: `Menu.tsx` sheets below 720px)         |
| Sync triggers        | Start, focus, every 15 s while the window is visible, becoming visible, back online, `Ctrl+R`/`F5` (§8.8) | Start, coming to the foreground, pull to refresh                           |
| Session token        | System keyring via `secret-tool` (libsecret)                                                         | Encrypted with an Android Keystore key                                     |
| Notifications        | Desktop notifications (portal or libnotify); the app must be running (see A6)                        | `AlarmManager` exact alarms + `POST_NOTIFICATIONS`; fire with the app closed |
| Files (export, import) | `GtkFileDialog`                                                                                    | Storage Access Framework (`ACTION_CREATE_DOCUMENT` / `OPEN_DOCUMENT`)      |
| Links in notes       | `gtk::UriLauncher`                                                                                   | `ACTION_VIEW` intent / Custom Tabs                                         |
| Language             | System locale; on Omarchy `~/.config/omarchy/language` (already so)                                  | System locale and Android 13 per-app language                             |
| Colours              | Omarchy theme live, else Dingen's palette, light/dark with the system (already so)                   | Dingen's palette, light/dark with the system; Material You is a choice to make |
| Dialog buttons       | libadwaita stacks the buttons of a question with Cancel at the top and the main button at the bottom; the main one is highlighted and chosen with Enter (stand-alone §6 Merge, §7 sign-out). Decided by t28 on 28 Dec 2026: a platform deviation from the order of standalone.md §12 | The order of §12 |

---

## Phase A: being built now

Daily use: everything that works from the local replica and the sync
protocol, plus sign-in and local reminders. Except where marked, Phase A
needs no endpoint outside `spec/`.

### A0. Sync and the replica

| Id   | User can                                                                         | Web                                  | Keys          | Endpoints                                         | Spec  | Desktop                                                       | L     | A     |
| ---- | -------------------------------------------------------------------------------- | ------------------------------------ | ------------- | ------------------------------------------------- | ----- | ------------------------------------------------------------- | ----- | ----- |
| A0.1 | Work offline; changes queue and go out on the next sync                          | `store/engine.ts`, `store/db.ts`     |               | `/api/sync/pull`, `/api/sync/push`                | ✅ conf | yes                                                         | [x]                      | [x] |
| A0.2 | See the sync state: Synced, Syncing, Offline (queued), Signed out, Update needed | `Sidebar.tsx` (status), i18n `sync.*` |              | sync                                              | ✅     | yes; status line in the sidebar                                | [x]   | [x]   |
| A0.3 | Sync now                                                                         | (automatic only)                     | —             | sync                                              | ✅     | `Ctrl+R`, `F5` (Linux addition)                               | [x]   | [x] pull to refresh |
| A0.4 | Be told to update when the server needs a newer protocol (426)                   | `pwa.ts` `reloadForOutdated`, `UpdateNotice.tsx` |   | any sync call → 426 `client_outdated`             | ✅ §7.5 | replaces the PWA reload: "Update Dingen" with where to get it | [x] status | [x] banner |
| A0.5 | Snapshots of a newly reachable space, applied from the pull answer               | `store/engine.ts`                    |               | `/api/sync/pull` (inline), `/api/sync/snapshot`   | ✅ §7.4, §8.7 | yes                                                    | [x]                                     | [x] |
| A0.6 | Check the server before signing in (`app`, `syncProtocol`)                        | `AdminSettings.tsx` (About)          |               | `GET /api/health`                                 | ✅ §11.1 | yes                                                         | [x]   | [x]   |

### A1. Signing in

| Id   | User can                                                                  | Web                                | Keys | Endpoints                                         | Spec        | Desktop                                                                                       | L   | A   |
| ---- | ------------------------------------------------------------------------- | ---------------------------------- | ---- | ------------------------------------------------- | ----------- | --------------------------------------------------------------------------------------------- | --- | --- |
| A1.1 | Choose the server                                                         | (the page's own origin)            |      | `GET /api/health`                                 | ✅           | native only. Linux: default `https://doe.dingen.app` with a "Self-hosted" switch              | [x] | [x] |
| A1.2 | Sign in with email and password                                           | `AuthScreen.tsx`                   | Enter | `POST /api/auth/login`                           | ✅ §10.2     | yes; token from `Set-Cookie`, sent as `Cookie`                                                | [x] | [x] |
| A1.3 | Enter the two-step code, or a recovery code                               | `AuthScreen.tsx` (`twoStep` mode)  | Enter | `POST /api/auth/login/two-step`                  | ✅ §10.3     | yes. Show `recoveryCodesLeft` when a recovery code was used                                    | [x]                                     | [x] incl. notice |
| A1.4 | Stay signed in; be asked again when the session ends (30 days, 401)       | `App.tsx` bootstrap                |      | `GET /api/auth/me`                                | ✅ §10.4–5   | yes; the replica and queue stay for the same user                                            | [x] | [x] |
| A1.5 | Sign out (removes the local replica)                                      | `Settings.tsx` Account             |      | `POST /api/auth/logout`                           | ✅           | yes                                                                                           | [x] | [x] |
| A1.6 | See why signing in failed: wrong password, blocked, too many attempts    | `AuthScreen.tsx`, i18n `auth.error.*` |   | as A1.2                                           | ✅           | yes                                                                                           | [x] | [x] |
| A1.7 | Forgot password: get a reset link by mail                                 | `AuthScreen.tsx` (`forgot`)        |      | `GET /api/auth/status` (`passwordReset`), `POST /api/auth/forgot` | ⚠️ / ❌ `/forgot` | yes, or a link that opens the web app's form. The reset link in the mail opens the web app (`?reset=`), not the native app | [x] | [x] reset in the web app |
| A1.8 | Create an account (first user, open registration, or with an invitation)  | `AuthScreen.tsx` (`register`), `invite.ts` | | `GET /api/auth/status`, `POST /api/auth/register`, `GET /api/auth/invite/:token` | ⚠️ | yes for the first user and open servers; an invitation link (`/?invite=`) would need a `dingen://` or `https://` link handler — moved to B4.9 | [x] | [x] invitation pasted |

Choose a new password from a reset link (`?reset=`) and the demo accounts
(`/api/auth/demo`) stay in the web app; see B6.

### A2. Lists and views

Reading is done on both clients (step 3). What is still missing for parity:

| Id    | User can                                                                                      | Web                                         | Keys              | Endpoints | Spec          | Desktop | L   | A   |
| ----- | --------------------------------------------------------------------------------------------- | ------------------------------------------- | ----------------- | --------- | ------------- | ------- | --- | --- |
| A2.1  | See Inbox, Today, Upcoming, Anytime, Someday and Logbook with the right tasks in the right order | `lists.ts`, `ListPage.tsx`                  |                   | sync      | ✅ conf `views` | yes    | [x] | [x] |
| A2.2  | See counts in the sidebar (Inbox, Today; Review: how many are due, since 30 Nov 2026)          | `lists.ts` `countFor`, `Sidebar.tsx`        |                   | sync      | ❌ which lists count | yes | [x] | [x] |
| A2.3  | Today as in Things (beta.5): the day's events together on top, projects, the tasks of the day, then This Evening (only with a task, or while dragging); duration totals. A stored morning/afternoon reads as none | `TodayBody.tsx`, `dayparts.ts`  |                   | sync      | ✅ conf `today` `todaySections`, `dayparts` `eveningOnly`, `duration` | yes | [x] | [x] |
| A2.4  | Today "My order" or "By project" (per device)                                                 | `ListPage.tsx`, `prefs.ts` `todayView`      |                   | sync      | ❌ (client choice) | yes  | [x] | [x] |
| A2.5  | Focus mode on Today: only today's tasks, full width                                           | `focus.ts`, `ListPage.tsx`                  | `F`, `Esc` leaves | —         | n/a (UI)       | yes; on a phone Today is already full width: skip | [x] | n/a |
| A2.6  | Filter a list by tag                                                                          | `TagFilter.tsx`, `PageHeader.tsx`           |                   | sync      | ❌             | yes      | [x] | [x] |
| A2.7  | Filter Today and Anytime by duration (≤ n minutes), per device and per list                   | `duration.ts`, `PageHeader.tsx`             |                   | sync      | conf `duration` (`fits`) | yes | [x] | [x] |
| A2.8  | Filter Today by area (hides that area's projects, tasks and other areas' calendar events)    | `areaFilter.ts`, `PageHeader.tsx`           |                   | sync      | ❌             | yes      | [x] | [x] |
| A2.9  | Anytime and Someday grouped by project and area, in sidebar order                             | `lists.ts` `containerGroups`                |                   | sync      | conf `views` (`containers`) | yes | [x] | [x] |
| A2.10 | Upcoming per day, with projects planned on that day                                           | `ListPage.tsx`                              |                   | sync      | conf `views`   | yes      | [x] | [x] |
| A2.11 | Completed tasks of a list or project in a fold-out section (open state per device)            | `CompletedSection.tsx`, `prefs.ts`          |                   | sync      | n/a            | yes      | [x] | [x] |
| A2.12 | Empty states with a title and a hint per list                                                 | `EmptyState.tsx`, i18n `list.empty*`        |                   | —         | n/a            | yes      | [x] | [x] |
| A2.13 | Follow the day change at midnight without a restart                                           | `Shell.tsx` (minute timer)                  |                   | —         | n/a            | yes      | [x] | [x] |
| A2.14 | Links in notes open in the browser                                                            | `linkify.ts`, `LinkedText.tsx`              | Enter on the link | —         | ❌ (rules in `linkify.ts`) | yes | [x] | [x] listed under the notes |

### A3. Writing tasks

| Id    | User can                                                                                                | Web                                                | Keys                                                                 | Endpoints | Spec                          | Desktop | L   | A   |
| ----- | ------------------------------------------------------------------------------------------------------- | -------------------------------------------------- | -------------------------------------------------------------------- | --------- | ----------------------------- | ------- | --- | --- |
| A3.1  | Add a task where you are (Inbox from a list; the project, area or heading on its page; with the active tag filter's tag) | `taskActions.ts` `createInboxTask`/`createListTask`, `Toolbar.tsx` | `n` (new task), toolbar `+` | sync | ⚠️ §6.3 says the space, not the order or the filter tag | yes; on Android a FAB | [x] | [x] FAB |
| A3.2  | Quick capture: Enter in a new task's title saves it and starts the next; Enter on an empty title or Esc ends | `TaskPanel.tsx` (beta.2)                      | `Enter`, `Esc`                                                       | sync      | ❌                             | yes     | [x] | [x] |
| A3.3  | Complete and reopen (a repeating task makes its next instance); a completed task stays 4 s in its list, where a second click reopens it (since 30 Nov 2026); reopening an instance takes back its untouched next one (beta.4) | `TaskRow.tsx`, `TaskPanel.tsx`                     | click the box                                                        | sync      | ✅ conf `actions` `toggleTask` | yes     | [x] | [x] |
| A3.4  | Edit title and notes                                                                                    | `TaskPanel.tsx`                                    | `Enter` in the title closes the panel                                | sync      | ✅ conf `changeTask`            | yes     | [x]       | [x] |
| A3.5  | Plan When: Inbox, Today, This Evening, Tomorrow, Next week, Anytime, Someday, a date; under a later date an Evening switch (beta.5) | `WhenPicker.tsx`, `ScheduleField.tsx`, `dayparts.ts` |                                                                    | sync      | conf `actions`, `dayparts`; "Next week" rule ❌ | yes | [x]       | [x] |
| A3.6  | Set a reminder: days before and a time (only with a date)                                               | `TaskPanel.tsx` (`time` field)                     |                                                                      | sync      | ✅ conf `reminders` (`fields`)  | yes     | [x]       | [x] |
| A3.7  | Set or clear a deadline                                                                                 | `DeadlineField.tsx`                                |                                                                      | sync      | ✅ entities                     | yes     | [x]       | [x] |
| A3.8  | Repeat: every n days/weeks/months/years, weekdays, on schedule or after completion, from, until, deadline days after; stop repeating | `RepeatEditor.tsx` | `Esc` closes | sync | ✅ conf `repeat`, `setRepeat`/`stopRepeat` | yes | [x]       | [x] |
| A3.9  | Set an estimated duration: presets or typed (`45m`, `1h30`, `1u30`, `1:30`)                              | `Duration.tsx`, `duration.ts`                      | `Enter`                                                              | sync      | conf `duration` (format, total; parsing ❌) | yes     | [x]       | [x] |
| A3.10 | Move to a project, area or heading ("List")                                                             | `MoveList.tsx`, `TaskPanel.tsx`                    |                                                                      | sync      | ✅ conf `moveTask`              | yes     | [x]       | [x] |
| A3.11 | Add tags (create a new one by typing), remove them                                                      | `TagEditor.tsx`, `tags.ts`                         | `Enter` adds, `Backspace` on empty removes the last, `Esc` clears    | sync      | conf `tags` (create rule ⚠️)    | yes     | [x]       | [x] |
| A3.12 | Checklist: add, check, rename, remove, reorder                                                          | `Checklist.tsx`                                    | `Enter` adds the next, `Backspace` on empty removes, `Esc`            | sync      | ✅ conf `changeChecklist`       | yes; reorder by drag | [x]       | [x] reorder via menu |
| A3.13 | Duplicate                                                                                               | `TaskPanel.tsx` menu                               |                                                                      | sync      | ✅ conf `duplicateTask`         | yes     | [x] | [x] |
| A3.14 | Convert to project (opens it)                                                                           | `TaskPanel.tsx` menu, `taskActions.ts`             |                                                                      | sync      | ✅ conf `convertTaskToProject`  | yes     | [x] | [x] |
| A3.15 | Delete (asks first in the panel)                                                                        | `TaskPanel.tsx`, `useTaskList.ts`                  | `Backspace`/`Delete` on the selected row; `⌫` in the menu           | sync      | ✅ conf `deleteTask`            | yes; Android: swipe or menu | [x] | [x] menu, asks |
| A3.16 | The panel shows only fields with a value, plus an "Add" row for the rest (notes, checklist, when, reminder, deadline, repeat, duration, list, tags, assignee) | `taskPanel.ts` `OPTIONAL_FIELDS`, `TaskPanel.tsx` | | — | n/a (UI) | yes | [x] | [x] |
| A3.17 | Open, close and walk through tasks with the keyboard                                                    | `taskPanel.ts` `listKeyAction`, `useTaskList.ts`   | `↑`/`↓` move (panel follows), `Enter` opens, `Esc` closes then deselects, double-click opens | — | n/a | desktop only | [x]              | n/a |
| A3.18 | Select several: Shift-click, Ctrl-click, Shift+`↑`/`↓`; on touch a long press                          | `selection.ts`, `TaskRow.tsx`                      | as said; `Esc` clears; `Backspace`/`Delete` deletes all (asks)       | —         | n/a                           | yes     | [x] | [x] long press |
| A3.19 | Act on a selection: Done, When, Move, Tags, Reminder, Assign, Delete                                    | `Toolbar.tsx`, `SelectionTools.tsx`, `taskActions.ts` `moveTasks` | | sync | ❌ order of a batch move | yes | [x] | [x] |
| A3.20 | Reorder by drag; drag between Today's list and This Evening, between headings, onto a sidebar list, project or area; a selection drags along | `dnd.ts`, `Shell.tsx` | | sync | conf `order` (keys); `todayOrder` vs `order` ❌ | yes (see conventions) | [x] ‡ | [x] lists via the Move sheet |
| A3.21 | Open a task from a link (`?task=<id>`), and from a reminder notification                                | `router.ts` `taskPath`, `pwa.ts`                   |                                                                      | —         | n/a                           | Linux: `dingen://task/<id>` or a D-Bus activation; Android: an intent with the id | [x] | [x] dingen://task, shared link |

Repeat templates, instances and the "next instance on completion" logic are
in the core of both clients and pass the conformance set.

### A4. Projects, areas, headings and tags

| Id    | User can                                                                         | Web                                                    | Keys | Endpoints | Spec                                   | Desktop | L   | A   |
| ----- | -------------------------------------------------------------------------------- | ------------------------------------------------------ | ---- | --------- | -------------------------------------- | ------- | --- | --- |
| A4.1  | Create a project or area ("New List" in the sidebar; "New project" on an area)   | `Sidebar.tsx`, `AreaPage.tsx`                          |      | sync      | ✅ entities; defaults and order ⚠️      | yes     | [x] | [x] |
| A4.2  | Rename a project; write its notes (desired outcome)                              | `ProjectPage.tsx`                                      |      | sync      | ✅                                      | yes     | [x]       | [x] |
| A4.3  | Plan a project: When (Today, date, Anytime, Someday), deadline, tags             | `ProjectPage.tsx` menu                                 |      | sync      | ✅ entities                             | yes     | [x]       | [x] |
| A4.4  | Move a project to an area or out of it                                           | `ProjectPage.tsx` menu, sidebar drag                   |      | sync      | ✅ §9.3 (moves)                         | yes     | [x] | [x] |
| A4.5  | Complete, reopen, delete a project (its tasks go with it)                        | `ProjectPage.tsx`                                      |      | sync      | ✅ conf `toggleProject`, `deleteProject` | yes    | [x] | [x] |
| A4.6  | See a project's progress (pie) and its Someday and Completed sections            | `ProjectRow.tsx`, `sections.ts`                        |      | sync      | ❌ section rules                         | yes     | [x] | [x] |
| A4.7  | Headings: add, rename, delete; drag tasks between them                           | `ProjectPage.tsx`                                      |      | sync      | ✅ entities; delete behaviour ⚠️        | yes     | [x]       | [x] |
| A4.8  | Rename an area, choose its icon and colour (49 icons, 10 colours)                | `AreaPage.tsx`, `AreaAppearance.tsx`, `AreaIcons.tsx`  |      | sync      | ✅ entities                             | yes     | [x]       | [x] |
| A4.9  | Delete an area with its projects and tasks (asks)                                | `AreaPage.tsx`                                         |      | sync      | ✅ conf `deleteArea`                    | yes     | [x] | [x] |
| A4.10 | Reorder projects and areas in the sidebar by drag                                | `dnd.ts` `dropProject`/`dropArea`                      |      | sync      | conf `order`                            | yes; Android: long-press drag | [x] ‡ | [x] long-press drag |
| A4.11 | Manage tags: create, rename, nest under another tag, delete (children move up), see open-task counts | `TagSettings.tsx`, `tagTree.ts`     | `Enter`, `Esc` | sync | conf `tags` (normalize only); tree and space rules ❌ | yes; lives in Settings → Tags | [x] | [x] Settings → Tags |

Review frequency, members and the review page itself are Phase B (B1, B3).

### A5. Sidebar and layout

| Id   | User can                                                                         | Web                                         | Keys                     | Endpoints | Spec | Desktop                                     | L   | A   |
| ---- | -------------------------------------------------------------------------------- | ------------------------------------------- | ------------------------ | --------- | ---- | ------------------------------------------- | --- | --- |
| A5.1 | Go to every list, area and project from the sidebar                              | `Sidebar.tsx`                               |                          | sync      | ✅    | yes                                         | [x] | [x] drawer |
| A5.2 | Fold an area's projects in the sidebar (per device)                              | `prefs.ts` `collapsedAreas`                 |                          | —         | n/a  | yes                                         | [x] | [x] |
| A5.3 | Fold the sidebar to a rail of icons                                              | `sidebarFold.ts`, `Shell.tsx`               | `[`                      | —         | n/a  | desktop only                                | [x] | n/a |
| A5.4 | Resize the sidebar and the task panel (remembered)                               | `ResizeHandle.tsx`, `resize.ts`, `prefs.ts` | `←`/`→` (Shift: larger steps), `Home`/`End`, `Enter` resets | — | n/a | desktop only (`gtk::Paned`) | [x] | n/a |
| A5.5 | Open Settings and Search from the sidebar                                        | `Sidebar.tsx`                               |                          | —         | n/a  | yes                                         | [x] | [x] |
| A5.6 | Breadcrumb path above a project or area                                          | `Pane.tsx` (`crumb`)                        |                          | —         | n/a  | desktop; on a phone the back arrow          | [x] | n/a back arrow |
| A5.7 | Phone layout: drawer, bottom toolbar                                             | `SidebarDrawer.tsx`, `Toolbar.tsx`          | `Esc` closes the drawer  | —         | n/a  | n/a on Linux                                | n/a | [x] |

### A6. Search and local reminders

| Id   | User can                                                                                       | Web                              | Keys                                   | Endpoints | Spec                               | Desktop | L   | A   |
| ---- | ---------------------------------------------------------------------------------------------- | -------------------------------- | -------------------------------------- | --------- | ---------------------------------- | ------- | --- | --- |
| A6.1 | Search areas, open projects and open tasks (title or notes), every word, ignoring case and accents; title matches first | `search.ts`, `Search.tsx` | `/` opens; `↑`/`↓`, `Enter`, `Esc` | — (replica) | ❌ matching and order rules | yes; Linux could add `Ctrl+F` | [x] | [x] |
| A6.2 | Get a notification at a task's reminder moment, also when the app is closed                    | (server: `push/planner.ts`, web: `push.ts`) | | — (replica) | ✅ conf `reminders` (`moment`, "on the device's clock") | **replaces web push**: scheduled on the device. Linux: needs the app (or a small helper) running — autostart in the background (`--background`, Background portal) or a systemd user timer. Android: exact alarms, rescheduled after boot and after every sync | [x] ‡ | [x] exact alarms, after boot |
| A6.3 | Open the task from the notification; mark it done from the notification                        | `pwa.ts` (notification click)    |                                        | sync      | n/a                                | yes (notification actions) | [x] ‡ | [x] |
| A6.4 | Turn reminders on or off for this device; send a test notification                             | `ReminderSettings.tsx`           |                                        | web: `/api/push/key`, `/api/push/subscriptions`, `/api/push/test` | ❌ | **replaced**: a local switch and a local test; no endpoint. Android: ask for the notification and exact-alarm permissions | [x] | [x] |

---

## Phase B: after A, built in parallel

Almost everything in Phase B uses endpoints **outside the sync protocol**,
and most of them are not in `spec/`. See the spec gaps at the end.

### B1. Review

| Id   | User can                                                                                      | Web                                         | Keys | Endpoints | Spec                                       | Desktop                                                              | L   | A   |
| ---- | --------------------------------------------------------------------------------------------- | ------------------------------------------- | ---- | --------- | ------------------------------------------ | -------------------------------------------------------------------- | --- | --- |
| B1.1 | Open Review: projects and areas due for review, grouped by review date, in sidebar order     | `ReviewPage.tsx`, `reviewList.ts`, core `review.ts` |  | sync      | entities (`reviewedAt`, `reviewEvery`); queue rules ❌, no conformance suite | yes; desktop: list beside the item, sidebar folds to a rail; phone: list, then the item full width | [x] | [x] |
| B1.2 | Work on the selected item in place, as on its own page                                        | `ReviewPage.tsx`                            |      | sync      | as A4                                      | yes                                                                  | [x] | [x] |
| B1.3 | Mark reviewed (sets `reviewedAt`), moving on to the next                                      | `ReviewPage.tsx`, `reviewList.ts` `nextAfter` |    | sync      | ❌ (what "next" is)                         | yes                                                                  | [x] | [x] |
| B1.4 | Set "Review every…" (n days/weeks/months/years, back to every week) on a project or area      | `ReviewEveryField.tsx`, project/area menus  |      | sync      | ✅ entities `ReviewEvery`                   | yes                                                                  | [x] | [x] |
| B1.5 | See "last reviewed …", "never reviewed", open-task count per item; Review in the sidebar      | `reviewList.ts`, `Sidebar.tsx`              |      | sync      | ❌                                          | yes                                                                  | [x] | [x] |

### B2. Calendar events (ICS feeds)

| Id   | User can                                                                                  | Web                                      | Keys          | Endpoints                                             | Spec | Desktop | L   | A   |
| ---- | ----------------------------------------------------------------------------------------- | ---------------------------------------- | ------------- | ----------------------------------------------------- | ---- | ------- | --- | --- |
| B2.1 | See appointments together on top of Today and of each day in Upcoming; all-day and multi-day (first, middle, last day) | `CalendarEvents.tsx`, `TodayBody.tsx`, `dayparts.ts` | | `GET /api/calendars/events?from=&to=` (≤ 62 days) | ❌ | yes | [x] | [x] |
| B2.2 | Still see the last known appointments offline (cache per user), refreshed every 15 min, sooner when a feed failed | `calendar.ts` |    | as B2.1                                              | ❌    | yes; cache next to the replica | [x] | [x] |
| B2.3 | Hide another area's appointments with Today's area filter                                 | `areaFilter.ts` (`filterEvents`)         |               | as B2.1 (`areaId`)                                    | ❌    | yes     | [x] | [x] |
| B2.4 | Add a calendar by secret iCal address (https:// or webcal://), with a name, colour and area | `CalendarSettings.tsx`                 | `Enter`, `Esc` | `POST /api/calendars`                               | ❌    | yes     | [x] | [x] |
| B2.5 | Rename a calendar, change its colour or area; remove it                                   | `CalendarSettings.tsx`                   |               | `GET /api/calendars`, `PATCH /api/calendars/:id`, `DELETE /api/calendars/:id` | ❌ | yes | [x] | [x] |

### B3. Settings

| Id    | User can                                                                                        | Web                                  | Keys  | Endpoints                                                         | Spec        | Desktop                                                       | L   | A   |
| ----- | ----------------------------------------------------------------------------------------------- | ------------------------------------ | ----- | ----------------------------------------------------------------- | ----------- | ------------------------------------------------------------- | --- | --- |
| B3.1  | Open Settings with tabs: General, Account, Agents, Tags, Calendars, Data, Administration (admins), About | `Settings.tsx`               | `Esc` closes | —                                                          | n/a         | Linux: `adw::PreferencesDialog`, `Ctrl+,`; Android: a settings screen | [x] | [x] |
| B3.2  | Language: English or Dutch                                                                      | `Settings.tsx` General, `i18n/`      |       | — (sent along to push and mail as `language`)                     | n/a         | follows the system (Linux already reads Omarchy/locale); an in-app override is optional | [x] system | [x] per-app language |
| B3.3  | Appearance: light and dark                                                                      | `styles.css` (follows the system)    |       | —                                                                 | n/a         | yes; Linux also follows the Omarchy theme                     | [x] | [x] |
| B3.4  | See who is signed in, and the Home Assistant note                                               | `Settings.tsx` Account               |       | `GET /api/auth/me` (`homeAssistant`, `hasPassword`)              | ✅           | yes                                                           | [x]                               | [x] |
| B3.5  | Set or change the password                                                                      | `Settings.tsx` `PasswordForm`        |       | `POST /api/auth/password` (session only)                          | ⚠️           | yes                                                           | [x] | [x] |
| B3.6  | Turn on two-step: QR code and key, confirm with a code, get recovery codes once (copy)          | `TwoStepSettings.tsx`, `QrCode.tsx`  |       | `GET /api/auth/two-step`, `POST /api/auth/two-step/setup` (`{secret, uri}`), `POST …/enable` (`{recoveryCodes}`) | ⚠️ | yes; render the `otpauth://` URI as QR (Linux: `qrcode` crate; Android: ZXing) | [x] | [x] authenticator link + key, no QR |
| B3.7  | Turn two-step off with the password or a code; see recovery codes left                          | `TwoStepSettings.tsx`                |       | `POST /api/auth/two-step/disable`, `GET /api/auth/two-step`       | ⚠️           | yes                                                           | [x] | [x] |
| B3.8  | Reminders on this device                                                                        | `ReminderSettings.tsx`               |       | see A6.4                                                          | —           | local switch                                                  | [x] | [x] |
| B3.9  | Tags                                                                                            | `TagSettings.tsx`                    |       | see A4.11                                                         | —           | —                                                             | [x] | [x] |
| B3.10 | Calendars                                                                                       | `CalendarSettings.tsx`               |       | see B2.4–5                                                        | —           | —                                                             | [x] | [x] |
| B3.11 | About: version and build of the server, source code link                                        | `Settings.tsx` About                 |       | `GET /api/health`                                                 | ✅           | yes, plus the app's own version (`adw::AboutDialog`)          | [x] | [x] |

### B4. Agents, members and activity

| Id   | User can                                                                                                       | Web                                          | Keys | Endpoints                                                        | Spec               | Desktop | L   | A   |
| ---- | -------------------------------------------------------------------------------------------------------------- | -------------------------------------------- | ---- | ---------------------------------------------------------------- | ------------------ | ------- | --- | --- |
| B4.1 | See agents with icon, colour and last use; the MCP address to connect them                                     | `AgentSettings.tsx`, `agents.ts`             |      | `GET /api/agents` (session only)                                 | ❌ (§10.6 names `POST`) | yes | [x]   | [x] |
| B4.2 | Create an agent: name, icon, colour, access (Everything, Inbox, an area, a project) at Read, Edit or Manage; copy its token once | `AgentSettings.tsx`              |      | `POST /api/agents`                                               | ⚠️ §10.6 (grants)   | yes; clipboard | [x]   | [x] |
| B4.3 | Edit an agent, make a new token, revoke it                                                                     | `AgentSettings.tsx`                          |      | `PATCH /api/agents/:id`, `POST /api/agents/:id/token`, `DELETE /api/agents/:id` | ❌ | yes | [x]   | [x] |
| B4.4 | See who can reach a project or area (avatars by the title) and change agents' levels there ("Members")         | `MembersPanel.tsx`, `MemberAvatar.tsx`       |      | `GET /api/access`, `GET /api/members`, `PATCH /api/agents/:id`   | ✅ §11.2–3 (read); ❌ (write) | yes | [x]   | [x] |
| B4.5 | Assign a task to nobody, yourself or an agent that can reach it; see the agent's avatar on the row              | `Assignee.tsx`, `TaskRow.tsx`                |      | sync (`assigneeId`), `GET /api/members`, `GET /api/access`       | ✅ entities, §11.2–3 | yes  | [x]       | [x] |
| B4.6 | Be notified when an agent assigns a task to you                                                                | server `push/assigned.ts` (web push)         |      | web: `/api/push/*`                                               | ❌                  | **no native path**: pull answers carry no author, so the client cannot tell who assigned. Needs a spec change (gap 3) | [ ] | [ ] needs server (gap 3) |
| B4.7 | Logbook as activity: what you and your agents did, per day, filtered by kind, who and period, paged; titles open the item | `LogbookPage.tsx`, `activity.ts`  |      | `GET /api/activity?kinds=&actor=&since=&until=&before=&limit=`  | ❌                  | yes; refresh the top after a sync | [x]   | [x] |
| B4.8 | Logbook "Completed": the completed tasks and projects, reopen from there                                       | `LogbookPage.tsx`, `lists.ts`                |      | sync                                                             | ✅ conf `views`      | yes     | [x]                        | [x] |

### B5. Administration (administrators only)

All of `/api/admin` needs an administrator with a session (a token gets 403);
a native session sent as `Cookie` counts as a session.

| Id    | User can                                                                                       | Web                                   | Keys | Endpoints                                                    | Spec | Desktop                                                 | L   | A   |
| ----- | ---------------------------------------------------------------------------------------------- | ------------------------------------- | ---- | ------------------------------------------------------------ | ---- | ------------------------------------------------------- | --- | --- |
| B5.1  | List users: admin, blocked since, two-step on, joined, last active                             | `AdminSettings.tsx`                   |      | `GET /api/admin/users`                                       | ❌    | yes                                                     | [x]   | [x] |
| B5.2  | Make or remove an administrator; block or unblock                                              | `AdminSettings.tsx`                   |      | `PATCH /api/admin/users/:id` (`isAdmin`, `blocked`)          | ❌    | yes                                                     | [x]   | [x] |
| B5.3  | Create a one-time password reset link for a user                                               | `AdminSettings.tsx`                   |      | `POST /api/admin/users/:id/reset-link`                       | ❌    | yes; copy                                               | [x]   | [x] |
| B5.4  | Turn off a user's two-step verification                                                        | `AdminSettings.tsx`                   |      | `POST /api/admin/users/:id/totp/disable`                     | ❌    | yes                                                     | [x]   | [x] |
| B5.5  | Delete a blocked account permanently (type its email; a backup is made first)                  | `AdminSettings.tsx`                   |      | `DELETE /api/admin/users/:id` (`{confirm}`)                  | ❌    | yes                                                     | [x]   | [x] |
| B5.6  | Choose registration: Nobody, With an invitation, Anyone                                        | `AdminSettings.tsx`                   |      | `GET`/`PUT /api/admin/registration`                          | ❌    | yes                                                     | [x]   | [x] |
| B5.7  | Invitations: create a link (once, 14 days; shown once), list with status, withdraw             | `InvitationSettings.tsx`, `invite.ts` |      | `GET`/`POST /api/invitations`, `DELETE /api/invitations/:id` | ❌    | yes; the link points to the web app                      | [x]   | [x] |
| B5.8  | Backups: list (kind, date), back up now, download, restore (type "restore"; the server restarts) | `AdminSettings.tsx`                 |      | `GET`/`POST /api/admin/backups`, `GET /api/admin/backups/:name`, `POST /api/admin/backups/:name/restore` | ❌ (§9.5 covers what a restore does to sync) | yes; download with a save dialog; after a restore, wait for `/api/health` | [x]   | [x] |
| B5.9  | Mail: is it set up, from which address; send a test mail                                       | `AdminSettings.tsx`                   |      | `GET /api/admin/mail`, `POST /api/admin/mail/test`           | ❌    | yes                                                     | [x]   | [x] |
| B5.10 | Accept an invitation link in the native app                                                    | `AuthScreen.tsx`, `invite.ts`         |      | `GET /api/auth/invite/:token`, `POST /api/auth/register`     | ⚠️   | optional: handle `https://<server>/?invite=` or paste the link | [x] | [x] pasted on Register |

### B6. Data: export, import, importers

| Id   | User can                                                                                     | Web                       | Keys | Endpoints                                          | Spec                    | Desktop                                                     | L   | A   |
| ---- | -------------------------------------------------------------------------------------------- | ------------------------- | ---- | -------------------------------------------------- | ----------------------- | ----------------------------------------------------------- | --- | --- |
| B6.1 | Export everything as one JSON file                                                           | `Settings.tsx` `DataTab`  |      | `GET /api/export`                                  | ❌ (format in README)    | yes; save dialog                                            | [x]   | [x] |
| B6.2 | Import an export file (merge; new, updated, unchanged, skipped per kind)                     | `Settings.tsx` `DataTab`  |      | `POST /api/import?mode=merge\|reject` (≤ 50 MB)    | ❌                       | yes; open dialog, confirm, show counts                      | [x]   | [x] |
| B6.3 | Import from TickTick (CSV, API dump), Todoist (CSV) and a generic CSV                        | not in the web app: `packages/mcp/src/import/cli.ts` (`dingen-import`) | | an agent token, sync | ❌ | **not a client feature**: a CLI with an agent token. No parity work; at most a link to the docs | n/a | n/a |
| B6.4 | Reset a forgotten password from the mailed link                                              | `AuthScreen.tsx` (`reset`), `reset.ts` | | `GET /api/auth/reset/:token`, `POST /api/auth/reset` | ❌ | stays in the web app; the link opens the browser | n/a | n/a |
| B6.5 | Demo server: sign in as a demo account without a password                                   | `AuthScreen.tsx`          |      | `GET /api/auth/demo`, `POST /api/auth/demo/:email` | ⚠️ (`status.demo`)       | optional (nice for screenshots and trying the app)           | [x]   | [x] |

### B7. Everything else

| Id   | User can                                                                         | Web                                       | Keys | Endpoints                                 | Spec | Desktop                                                                                                       | L   | A   |
| ---- | -------------------------------------------------------------------------------- | ----------------------------------------- | ---- | ----------------------------------------- | ---- | ------------------------------------------------------------------------------------------------------------- | --- | --- |
| B7.1 | "New in Today" banner: tasks that arrived by themselves since you last said OK, with a dot on each; OK is shared across devices | `todaySeen.ts`, `ListPage.tsx` | | `POST /api/auth/today-seen` (`{date}`), `GET /api/auth/me` (`todaySeenOn`) | ⚠️ endpoint; rule ❌ (uses the sync timestamp of `when`) | yes | [x] | [x] |
| B7.2 | Install the app, get updates                                                     | `pwa.ts`, `UpdateNotice.tsx`              |      | —                                         | n/a  | **replaced** by packages: Linux `scripts/install.sh`, AUR/Flatpak later; Android Play/F-Droid/APK              | [~] install script | [~] debug APK |
| B7.3 | Web push for reminders and assignments                                           | `push.ts`, server `push/`                 |      | `/api/push/*`                             | ❌   | **does not apply**: reminders are local (A6.2); assignments need gap 3; "push through a relay" is on the roadmap after version 1 | n/a | n/a |
| B7.4 | Use Dingen inside Home Assistant (ingress)                                       | `base.ts`, server `ingress.ts`            |      | —                                         | n/a  | does not apply; a Home Assistant account sets a password (B3.5) and signs in on the direct address             | n/a | n/a |
| B7.5 | Quick capture from other apps                                                    | — (roadmap phase 3, after version 1)      |      | sync                                      | n/a  | Linux: `dingen --new "title"` / a global key bound in the compositor, a small capture window; Android: share target, quick-settings tile, widget | [ ] | [x] share sheet |
| B7.6 | Location reminders                                                               | — (roadmap, after version 1)              |      | needs a new entity field                  | ❌   | phone first; little use on a desktop                                                                          | n/a | [ ] after version 1 |
| B7.7 | Connect Claude through MCP                                                       | server `routes/mcp.ts` (`/mcp`)           |      | `/mcp` with an agent token                | ❌   | not a client feature; Settings → Agents shows the address (B4.1)                                               | n/a | n/a |

---

## Phase B: work packages

Four packages that can run at the same time. Each owns its own files; the
shared touchpoints are listed so they can be prepared once, before the
packages start.

**Prepare first (one small commit, before the packages):**

1. A Settings window with empty tabs (General, Account, Agents, Tags,
   Calendars, Data, Administration, About), each tab a function in its own
   file, so packages only fill their tab. Linux: `src/ui/settings/mod.rs`.
   Android: `ui/settings/SettingsScreen.kt`.
2. A generic JSON request in the core API (`get`, `post`, `patch`, `put`,
   `delete` with the session cookie and the error mapping of `ApiError`), and
   one module per package for its endpoints, so packages do not edit the
   same lines of `api.rs`: `dingen-core/src/api/{calendar,account,agents,admin}.rs`
   (or `impl Api` blocks in separate files). Android: one file per package in
   `core/.../http/`.
3. Change the rule in both READMEs ("only through the sync protocol, no
   separate REST API"): Phase B cannot be built under it. Suggested: "Data
   goes only through the sync protocol; account, settings and administration
   use the documented endpoints in `spec/`."

### WP1. Review and calendar (B1, B2, B3.10)

Owns: `src/ui/review.rs`, `src/calendar.rs` (fetch, cache, refresh timer),
`src/ui/calendar_events.rs`, `src/ui/settings/calendars.rs`. Touches
`src/ui/pages.rs` only at two hooks (events in Today and Upcoming) and
`src/ui/sidebar.rs` for the Review entry.
Android: `ui/review/`, `data/CalendarRepository.kt`, `ui/settings/CalendarsTab.kt`.

Core must gain:

- `GET /api/calendars/events?from=&to=` → events with `calendarId`, `areaId`,
  title, start, end, all-day.
- `GET /api/calendars`, `POST /api/calendars`, `PATCH /api/calendars/:id`,
  `DELETE /api/calendars/:id`.
- Logic, no endpoint: the review queue, `nextReviewOn`, `isReviewable`
  (port of core `review.ts`; there is no conformance suite to test it
  against yet).

### WP2. Account and settings (B3 except calendars, A4.11 if not done in A, B7.1)

Owns: `src/ui/settings/{general,account,two_step,tags,about}.rs`, the
"New in Today" banner (`src/ui/today_seen.rs`).
Android: `ui/settings/{General,Account,TwoStep,Tags,About}Tab.kt`.

Core must gain:

- `POST /api/auth/password`.
- `GET /api/auth/two-step`, `POST /api/auth/two-step/setup`,
  `POST /api/auth/two-step/enable`, `POST /api/auth/two-step/disable`.
- `POST /api/auth/today-seen`; `User` must keep `todaySeenOn`, `isAdmin`,
  `hasPassword`, `homeAssistant`, `twoStep` from `GET /api/auth/me` (it keeps
  only `id` and `email` today).
- `GET /api/health` is already there (About).

### WP3. Agents, members and activity (B4)

Owns: `src/ui/settings/agents.rs`, `src/ui/members.rs`,
`src/ui/assignee.rs`, `src/ui/logbook.rs` (replaces the Logbook page body;
the Completed view stays).
Android: `ui/settings/AgentsTab.kt`, `ui/members/`, `ui/logbook/`.

Core must gain:

- `GET /api/agents`, `POST /api/agents`, `PATCH /api/agents/:id`,
  `POST /api/agents/:id/token`, `DELETE /api/agents/:id`.
- `GET /api/members`, `GET /api/access?type=&id=`.
- `GET /api/activity?kinds=&actor=&since=&until=&before=&limit=`.

### WP4. Administration and data (B5, B6.1–2, A1.7–8)

Owns: `src/ui/settings/{admin,invitations,backups,data}.rs`, and the
register and forgot-password forms in `src/ui/signin.rs` (the one file it
shares with Phase A: start it after A's sign-in work has landed).
Android: `ui/settings/{Admin,Data}Tab.kt`, `ui/SignInScreen.kt`.

Core must gain:

- `GET /api/admin/users`, `PATCH /api/admin/users/:id`,
  `DELETE /api/admin/users/:id`, `POST /api/admin/users/:id/reset-link`,
  `POST /api/admin/users/:id/totp/disable`.
- `GET`/`PUT /api/admin/registration`.
- `GET`/`POST /api/admin/backups`, `GET /api/admin/backups/:name` (streamed
  file), `POST /api/admin/backups/:name/restore`.
- `GET /api/admin/mail`, `POST /api/admin/mail/test`.
- `GET`/`POST /api/invitations`, `DELETE /api/invitations/:id`.
- `GET /api/export`, `POST /api/import?mode=`.
- `GET /api/auth/status`, `POST /api/auth/register`,
  `GET /api/auth/invite/:token`, `POST /api/auth/forgot`.

---

## Endpoints

Every endpoint of the server (`app.ts`, `routes/*.ts`), whether `spec/`
documents it, and which feature uses it.

| Endpoint                                     | Auth                          | Spec   | Features            |
| -------------------------------------------- | ----------------------------- | ------ | ------------------- |
| `GET /api/health`                            | none                          | ✅ 11.1 | A0.6, B3.11         |
| `GET /api/sync/pull`                         | user or token with `all`      | ✅ 7.2  | A0                  |
| `POST /api/sync/push`                        | user or token with `all`      | ✅ 7.3  | A0, all writes      |
| `GET /api/sync/snapshot`                     | user or token with `all`      | ✅ 7.4  | A0.5                |
| `POST /api/auth/login`                       | none                          | ✅ 10.2 | A1.2                |
| `POST /api/auth/login/two-step`              | none                          | ✅ 10.3 | A1.3                |
| `GET /api/auth/me`                           | user                          | ✅ 10.5 | A1.4, B3.4, B7.1    |
| `POST /api/auth/logout`                      | any                           | ✅ 10.5 | A1.5                |
| `GET /api/auth/status`                       | none                          | ✅ 10.5 | A1.7, A1.8          |
| `POST /api/auth/register`                    | none                          | ⚠️      | A1.8, B5.10         |
| `GET /api/auth/invite/:token`                | none                          | ⚠️      | B5.10               |
| `POST /api/auth/forgot`                      | none                          | ⚠️      | A1.7                |
| `GET /api/auth/reset/:token`                 | none                          | ❌      | B6.4 (web)          |
| `POST /api/auth/reset`                       | none                          | ⚠️      | B6.4 (web)          |
| `GET /api/auth/two-step`                     | session                       | ⚠️      | B3.6–7              |
| `POST /api/auth/two-step/setup`              | session                       | ⚠️      | B3.6                |
| `POST /api/auth/two-step/enable`             | session                       | ⚠️      | B3.6                |
| `POST /api/auth/two-step/disable`            | session                       | ⚠️      | B3.7                |
| `POST /api/auth/password`                    | session                       | ⚠️      | B3.5                |
| `POST /api/auth/today-seen`                  | user                          | ⚠️      | B7.1                |
| `GET /api/auth/demo`                         | none (demo server)            | ❌      | B6.5                |
| `POST /api/auth/demo/:email`                 | none (demo server)            | ❌      | B6.5                |
| `GET /api/members`                           | user                          | ✅ 11.2 | B4.4–5              |
| `GET /api/access`                            | user                          | ✅ 11.3 | B4.4–5              |
| `GET /api/agents`                            | session                       | ❌      | B4.1                |
| `POST /api/agents`                           | session                       | ⚠️ 10.6 | B4.2                |
| `PATCH /api/agents/:id`                      | session                       | ❌      | B4.3–4              |
| `POST /api/agents/:id/token`                 | session                       | ❌      | B4.3                |
| `DELETE /api/agents/:id`                     | session                       | ❌      | B4.3                |
| `GET /api/activity`                          | user                          | ❌      | B4.7                |
| `GET /api/calendars`                         | user or token `all` read      | ❌      | B2.5                |
| `POST /api/calendars`                        | user or token `all` manage    | ❌      | B2.4                |
| `PATCH /api/calendars/:id`                   | user or token `all` manage    | ❌      | B2.5                |
| `DELETE /api/calendars/:id`                  | user or token `all` manage    | ❌      | B2.5                |
| `GET /api/calendars/events`                  | user or token `all` read      | ❌      | B2.1–3              |
| `GET /api/push/key`                          | user or token `all`           | ❌      | web only (A6.4)     |
| `POST /api/push/subscriptions`               | user or token `all`           | ❌      | web only            |
| `DELETE /api/push/subscriptions`             | user or token `all`           | ❌      | web only            |
| `POST /api/push/test`                        | user or token `all`           | ❌      | web only            |
| `GET /api/export`                            | user or token `all` read      | ❌      | B6.1                |
| `POST /api/import`                           | user or token `all` manage    | ❌      | B6.2                |
| `GET /api/invitations`                       | admin                         | ❌      | B5.7                |
| `POST /api/invitations`                      | admin, session                | ❌      | B5.7                |
| `DELETE /api/invitations/:id`                | admin, session                | ❌      | B5.7                |
| `GET /api/admin/users`                       | admin, session                | ❌      | B5.1                |
| `PATCH /api/admin/users/:id`                 | admin, session                | ❌      | B5.2                |
| `DELETE /api/admin/users/:id`                | admin, session                | ❌      | B5.5                |
| `POST /api/admin/users/:id/reset-link`       | admin, session                | ❌      | B5.3                |
| `POST /api/admin/users/:id/totp/disable`     | admin, session                | ❌      | B5.4                |
| `GET /api/admin/registration`                | admin, session                | ❌      | B5.6                |
| `PUT /api/admin/registration`                | admin, session                | ❌      | B5.6                |
| `GET /api/admin/backups`                     | admin, session                | ❌      | B5.8                |
| `POST /api/admin/backups`                    | admin, session                | ❌      | B5.8                |
| `GET /api/admin/backups/:name`               | admin, session                | ❌      | B5.8                |
| `POST /api/admin/backups/:name/restore`      | admin, session                | ❌      | B5.8                |
| `GET /api/admin/mail`                        | admin, session                | ❌      | B5.9                |
| `POST /api/admin/mail/test`                  | admin, session                | ❌      | B5.9                |
| `ALL /mcp`                                   | agent token                   | ❌      | B7.7 (not a client) |

What the core crate (`dingen-core/src/api.rs`) has today: `health`,
`login`, `two_step`, `me` (id and email only), `logout`, `pull`, `push`.
No `snapshot` (the Android core has it), no `status`, no `members`.

---

## Spec gaps

What a native client needs that `spec/` does not describe. Per the spec's
own rule ("where they are silent, that is a gap: report it, do not guess
from the web app") each of these blocks a feature until it is written down.

### Endpoints

1. **Everything outside sync and sign-in.** 47 of the 58 endpoints above are
   not documented (❌) or only named (⚠️): registration and invitations,
   forgot and reset password, two-step setup, password change,
   `today-seen`, agents, activity, calendars, export and import, and all of
   administration. For each: request, answer, errors, and which auth it
   takes (session only, user, token with which grant).
2. **Error codes.** No catalogue of the `error` values outside sync and
   login (for example `invalid_grant`, `invite_used`, `last_admin`,
   `confirm_mismatch`, `shared_space`, `feed_unreachable`, `too_large`,
   `account_not_empty`, `mail_not_configured`), so a client cannot map them
   to text.
3. **No author in pull answers.** A change carries no member id, so a
   client cannot notify "an agent assigned this to you" (the server only
   does it by web push) nor show who changed something without
   `/api/activity`.
4. **Calendar events.** The event shape, all-day and multi-day events, and
   in which time zone `from`, `to` and the events are: the server answers
   in its own configured time zone (`DINGEN_TIMEZONE`), not the device's.
   Also the refresh rhythm (15 minutes, a feed that failed retried after a
   minute) and the 62-day limit.
5. **Activity.** The page shape, the kinds (`added`, `completed`,
   `updated`, `deleted`, and the lines for canceled, reopened, restored and
   moved between spaces), the cursor (`before`), and the per-field change
   list a line is written from.
6. **Export file.** The format of `GET /api/export` and what
   `POST /api/import` accepts is described in the README, not in `spec/`.

### Behaviour

7. **Review.** Which projects and areas are due, in which order, what
   "next" is after marking one reviewed, and that a never-reviewed item is
   due at once. Only the fields are in `entities.md`; there is no
   conformance suite (core `review.ts` has the rules).
8. **Search.** Which entities, which fields, word matching ignoring case
   and accents, and the order of results (`search.ts`).
9. **Creating entities.** Where a new task, project, area, heading or tag
   goes in the order, which fields it starts with, and that a task created
   under an active tag filter gets that tag. §6.3 only covers the space.
10. **Moving several tasks at once.** The orders a batch gets
    (`taskActions.ts` `batchFields`), and which of `order` or `todayOrder`
    a drop in Today changes.
11. **Today's layout.** Since conformance set 5, `today` / `todaySections`
    pins the two sections (the day and This Evening) and `dayparts` the
    evening-only rules; the "My order" and "By project" views and the
    duration totals are still the web app's (`TodayBody.tsx`).
12. **Project and area pages.** The sections (no heading, per heading,
    Someday, Completed) and that a just-completed task stays in place
    (`sections.ts`).
13. **Tags as a tree.** Parents, the depth order, which parents a tag may
    get across spaces, and that deleting a tag moves its children to the top
    (`tagTree.ts`). `tags.json` covers only the title.
14. **"New in Today".** Which tasks count as having arrived by themselves
    (their `when` field timestamp is from an earlier day), and how
    `todaySeenOn` is set and read across devices.
15. **"Next week"** in the When picker: the Monday of next week, on a
    Monday a week later, on a Sunday tomorrow (`dayparts.ts`).
16. **Duration input.** Reading a typed `45m`, `1h30`, `1u30`, `1:30` or
    `1,5u` (`duration.ts`): `duration.json` covers formatting, totals and the
    filter, not parsing.
17. **Which lists show a count** in the sidebar (Inbox and Today, not the
    others).
18. **Linkify.** Which text in notes becomes a link (http, https, bare
    `www.`; trailing punctuation).

### Sessions and devices (already in protocol.md §12, still open)

19. The session token only arrives in `Set-Cookie` (§12.1).
20. Sessions end after 30 days with no refresh (§12.2); on a phone that
    means signing in again, with the second step, every month.
21. No named device sessions to list or revoke (§12.3).
22. No change notification: clients poll every 15 seconds (§12.6).
23. No native push: reminders and assignments are Web Push only (§12.7).
    For reminders this is solved locally; for assignments see gap 3.
24. Sign-in rate limit counts all clients as one without a proxy (§12.8).
