# Ready for 1.0.0-rc.1? (Linux)

What has been seen by a person, and what still needs one, for Dingen for
Linux 1.0.0-rc.1, as of 4 December 2026 (develop). Each line says how to check it by hand, on your
own desktop, with your own server (not doe.dingen.app for tests you do not
want in your real data).

"Seen" in `PARITY.md` means seen on screen in the script-driven round of
27 November on a Hyprland monitor nobody looked at (`dev/screen/`). Work
after that was seen only on a Broadway display (GTK drawing for a page
nobody opens, `dev/headless.sh`), or only in tests. No person has used any
of it with a real pointer and keyboard until Martien's hand round of
3 December (below).

## Hand round by Martien, 3 December 2026

Martien used the installed build (`app.dingen.client`, develop 0abb772) on
his own desktop with his own account, beside the web app.

| What | Result |
| --- | --- |
| The completion sound; music keeps playing | **Seen and heard** |
| Two clients in sync within about 15 s, also with the window not focused | **Seen** |
| A reminder's notification and Mark as done from it (silent) | **Seen** |
| Export through the file dialog | **Seen** |
| Old morning/afternoon tasks (they read as none) | **Seen** |
| The When picker, also Evening for a selection | **Seen** |
| Quick entry: the drawer at the top, on every workspace, also with the window closed; the setting in Settings → General | **Seen** |
| The Omarchy panel (type, add, check off, linger, open) | **Seen** |
| Dragging: nothing stays dimmed or marked afterwards | **Seen** |
| L1: offline, titles stayed "New task" and Offline came only after ~30 s | **Fixed** (ebd6ab5): edits show at once, Offline at once |
| L2: a drop only landed in This Evening on its heading | **Fixed** (884b6a4): also between and below its tasks |
| L3: a short delay after dragging back from This Evening | **Fixed** (884b6a4): the move shows at once |
| L4: the row under the pointer lit up instead of a line where the task lands | **Fixed** (884b6a4): a line above or below the row, in every list that can be reordered |
| L5: a sidebar project did not light up as a place to drop | **Fixed** (884b6a4): fill and ring |
| L6: an empty new task stayed until a hanging server timed out | **Fixed** (884b6a4) |
| D1: dropping in another project's group asks first; D2: changing the password can sign out the other devices | **Done** (884b6a4), as the web app |

The fixes were checked on Broadway (`dev/headless.sh`, a server of
develop) and installed on Martien's desktop on 3 December. Still to see by
hand with that build: the line and the ring while dragging with a real
pointer, the question when dropping in another project's group, and the
password screen's "Also sign out on your other devices".

## Hand round on the real desktop, 2 December 2026

The test build (`app.dingen.client.test`, own folders and stand-in
keyring, own server on 8183) ran on Martien's Hyprland desktop through
hypruse, on agent workspace 99, twice: first with the session locked (only
the accessibility tree could be read), then unlocked. hypruse does not type
into a window with a password field without a person, so the test app was
signed in by writing its own session file. On a workspace nobody sees GTK
stops drawing: dialogs and popovers do not open there, and showing the
window would need a workspace switch or Martien's workspace.

| What | Result |
| --- | --- |
| A6.2: a reminder's notification | **Seen**: a real `Notify` to the desktop's notification service (watched with `dbus-monitor`, Dingen only): "Reminder test", "Reminder · 18:08", the test app's desktop entry, actions default (open) and "Mark as done". |
| A6.3: Mark as done from the notification, without the sound | **Seen**, except the click itself: the very action the button sends (`app.complete-task::<id>`) completed the task on the server and opened no audio stream. The button in the popup was not clicked (the notification deck is not a window; the pointer is refused). |
| The completion sound | **Seen** as a real PipeWire stream when a task is checked off (application Dingen, "Task completed", the file, role Notification = libcanberra's event role); none on reopening (Logbook → Completed); a silent Music stream played on at volume 1.0 beside it (not ducked, not paused). Nobody heard it. |
| Sync, protocol.md §8.8, window on a workspace nobody sees | **Measured**: a server change was in the app after 2, 15, 8 and 8 s. Hyprland does not mark the window as suspended, so the 15 s rate applies there. |
| A2.2 and the screen-reader names | **Seen** in the real accessibility tree ("Review 2"; every control named, also in Dutch). |
| Dark and Dutch | **Seen** on the first screen (Today, sidebar): Martien's dark Omarchy theme (read only) and Dutch. **Fixed**: the date under Vandaag was English on a system with only an English locale; dates are now written in the app's language ("woensdag 2 december"). |
| Export and import through the real file dialog; the When picker (also for a selection) | **Not possible this way**: dialogs and popovers do not open while the window is on a workspace nobody sees. |

## Never seen on a real screen

### Only seen on Broadway (drawn by GTK, driven by a script)

| Row | What | Check by hand |
| --- | --- | --- |
| A1.1 | Sign-in: Self-hosted first, the line and "How to run a server", Dingen's own server second | Sign out; the screen shows Self-hosted ticked with your address; the link opens dingen.app/docs. |
| A1.9 (not in PARITY) | Request an invitation (server in invite mode, mail set up, address in Administration) | On a second account-less device: "Request an invitation", send it; the mail arrives with Reply-To the requester. |
| A2.3 | Today as in Things: events on top, tasks, This Evening | Open Today: events together on top, then tasks, then This Evening with a moon (only when it has a task). |
| B2.1 | Appointments on top of Today and of each day in Upcoming | With a calendar added: Today and Upcoming show the day's appointments first, all-day ones on top. |
| — | Settings → Administration → "Email invitation requests to" | As an administrator in invite mode: save an address, a wrong one (red message), and empty (off). |

### Only in tests (never on any screen)

| Row | What | Check by hand |
| --- | --- | --- |
| A2.2 | The count beside Review (how many are due) | The number beside Review equals the number on top of the Review page; none when nothing is due. |
| A3.3 | A checked-off task stays 4 s, a second click reopens it in place | Check a task off and click it again within 4 s: it is open, in the same place. |
| A3.3 | Repeating: check off, undo, check off again leaves one next instance | Do that on a repeating task: Upcoming shows one next instance, not two. |
| B4.8 | Reopened from the Logbook it stays there 4 s, shown open | Logbook → click a completed task's box: it stays on its day, open, then leaves; it is back in its list. |
| — | Settings → General → Sound, "Hear it" | Turn the sound off: checking off is silent; "Hear it" still plays. |
| — | Screen-reader names on every control (signed-in screens) | With Orca on, Tab through Today, the task panel and Settings: every field and button says its name. |

### Driven by script, never with a real pointer or on the real desktop (‡)

| Row | What | Check by hand |
| --- | --- | --- |
| A3.20 | Drag to reorder with the line where it lands; drop between or below the tasks of This Evening; onto a sidebar list, project or area (lit up); the question when dropping in another project's group (Today by project, Anytime, Someday) | Drag a task between two others: a line shows where it lands. Drop it under the last task of This Evening: it is in This Evening. Drop a Home task in a project's group: "Move … to …?"; Cancel leaves it, Move moves it. |
| — | Change password: "Also sign out on your other devices" (on by default), with a server of 1.0.0-rc.1 | Settings → Account: change it with the box on; the line says how many devices were signed out; a browser signed in elsewhere asks for the new password; this app stays signed in. |
| — | Quick entry's shortcut set with the button in Settings → General (Martien's was set through `dingen shortcut`, the same code) | Settings → General → Quick entry: press the button, press a free combination; it works at once; "Turn off" takes it away. |
| A4.10 | Reorder projects and areas in the sidebar by drag | Drag a project above another one in the sidebar: the order stays after a restart. |
| A6.3 | Open the task from the notification (Mark as done was seen by Martien) | Click the notification: the task opens. |
| B7.2 | Install from the release archive; the AUR package | `install.sh` from the release; on Arch `makepkg -si` in `packaging/aur/dingen-bin`; both start from the launcher. |

## Known faults

| What | Check by hand |
| --- | --- |
| Once, right after the Evening switch, the task panel showed empty space under the title until it was drawn again. Not seen when a task opens. | Switch Evening on a task with the panel open: no gap under the title. |
| B4.6: no notice when an agent assigns a task to you; the sync protocol does not say who changed a field (gap 3 in api.md). | — (open, after 1.0) |
| Calendar times are in the server's time zone (decision D3, kept for 1.0; api.md §8.3). | — (known) |
| Flathub: dropped for 1.0 (decision 2 Dec); the findings are in `packaging/flatpak/README.md`. | — |

## Deviations from the spec and choices where it is silent

| What | Check by hand |
| --- | --- |
| No user action cancels a task, or completes or cancels a selection in one go (the core has them, conformance §9.3); a selection can be deleted at once. | — (the web app has none of these either) |
| The choices in `SPEC-GAPS.md` (order of new items, moving several, what a drop writes, deleting a heading, moving a project, missed reminders). | Read `SPEC-GAPS.md`; each line says what the app does. |
