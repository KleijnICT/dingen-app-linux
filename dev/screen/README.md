# Screen tests

Scripts that run the debug build on a headless Hyprland monitor nobody
looks at, drive it with a `DINGEN_DO` script (`src/ui/dev.rs`) and take
screenshots, against a Dingen server of your own. They are a test aid for
this machine's desktop: run them only when the person at the desktop has
said it is fine.

## Guards

- **Own monitor.** `testenv.sh up` makes the headless monitor `DINGENTEST`,
  gives the focus straight back to the monitor that had it, and refuses
  unless the test workspace is 20 or higher and empty. `down` removes the
  monitor and the window rule.
- **Own application.** Test runs use the id
  `app.dingen.client.test` (`DINGEN_APP_ID`, debug builds only), so
  they never reach an installed Dingen that is running, and the window rule
  matches only them.
- **Alone on it.** `guard.sh` stops the app at once unless its window is on
  the test workspace with no other window. `shot:` takes a screenshot only
  when every window on the test monitor is the app's own; `sheetshot:` draws
  an open menu or panel with GTK itself, without the compositor.
- **Own server, own keyring.** `server.sh` runs a server on port 8183 with a
  fresh data directory in the work directory. `launch.sh` gives the app its
  own XDG directories, a stand-in `secret-tool` (`bin/`) that keeps tokens in
  a file there, and prefs that start on `http://localhost:8183`. A debug
  build with `DINGEN_APP_ID` set never talks to Dingen's own server, and
  `do.sh` refuses a sign-in script that does not `check:Self-hosted`.
- **Themes from a copy.** `theme.sh` copies a theme's `colors.toml` into the
  work directory; `DINGEN_STATE_HOME` points the app at the copy. The real
  theme state is only read.
- Only processes started here are stopped. Build with `cargo build -j2`.

## A round

```sh
export DINGEN_SCREEN_DIR=/some/scratch/dir      # required; nothing outside it
cargo build -j2
dev/screen/server.sh up && python3 -I dev/screen/seed.py
dev/screen/testenv.sh up
dev/screen/do.sh dev/screen/runs/00-signin.txt
dev/screen/do.sh dev/screen/runs/wp3-logbook.txt DINGEN_PAGE=Logbook
# … the other runs below …
dev/screen/testenv.sh down; dev/screen/server.sh down   # also after a failure
```

Screenshots land in `$DINGEN_SCREEN_DIR/shots`; never commit them.

| Run | With | Shows |
| --- | --- | --- |
| `00-signin.txt` | | Sign-in on the own server, Today |
| `wp3-agents.txt` | | Settings → Agents: list, editor, token shown once, row menu |
| `wp3-logbook.txt` | `DINGEN_PAGE=Logbook` | Activity, who/period filters, filtered-empty, Completed |
| `wp3-logbook-error.txt` | server stopped, `DINGEN_PAGE=Logbook` | Error state with Try again |
| `wp3-members.txt` | `DINGEN_PAGE=Garden` | Avatars by the title, project menu, Members panel |
| `wp3-assign.txt` | `DINGEN_TASK=Buy compost` | Assign field, agent avatar |
| `wp4-admin.txt` | | Users, user menu, reset link, invitations, back-ups, mail |
| `wp4-admin-block.txt` | a second account | Block question, blocked, delete form, deleted |
| `wp4-admin-restore.txt` | `BACKUP` replaced by a back-up's name | Restore form, restoring, back |
| `wp4-data.txt` | `DINGEN_EXPORT_FILE`, `DINGEN_IMPORT_FILE` | Export, import question, counts |
| `wp4-data-bad.txt` | `DINGEN_IMPORT_FILE` of a non-JSON file | The import error |
| `demo-signin.txt` | `server.sh up demo`, a fresh run directory | Demo accounts; the empty Logbook |
| `tour.txt` | `TAG` replaced; `ADW_DEBUG_COLOR_SCHEME` or `DINGEN_STATE_HOME` | Main screens per theme |
| `theme-switch.txt` | a theme copy, replaced while it runs | The theme following live |
| `a11y.txt` | | Every screen and sheet: controls without a name for screen readers (`dev: a11y` lines) |

## Without the desktop

`dev/headless.sh <run file> <work dir> [plain|demo|mail|mail-refuse] [light|dark] [requests]`
runs a script with nothing of the desktop: in a namespace without network,
on a Broadway display of its own, against a server it starts on 8183 (with
`mail`, outgoing mail goes to `smtp-sink.py`, which keeps each mail as a file
in `<work dir>/mail` and delivers nothing; `mail-refuse` refuses every mail).
Use `windowshot:` there instead of `shot:`. `server.sh up mail` does the same
for a server on the desktop's loopback (the sink listens on 127.0.0.1:2526).
`DINGEN_THEN=<run file>` starts the app a second time on the same test
HOME (as the first run left it, signed in) with that script;
`DINGEN_KEYRING=locked` makes the stand-in keyring's first lookup in that
start hang, as a locked keyring waiting for its prompt does.

| Run | With | Shows |
| --- | --- | --- |
| `request.txt` | `mail light requests` | Request an invitation: link, form, confirmation, back |
| `request-refused.txt` | `mail-refuse light requests` | The mail server refused: its message |
| `checklist-long.txt` | `plain` | Long checklist items and an address wrap in the panel; editing, a narrower window, a done item |
| `app-mark.txt` | `plain` | The app icon next to "Dingen" on the sign-in screen (32 px) and in the sidebar's head (20 px), light or dark |
| `bulk-undo.txt` | `plain` | Select three tasks: the selection bar (wide, and narrow with ⋮), Complete, the notice "3 tasks completed · Undo", and Undo brings them back |
| `sound-hang.txt` | `plain`, with `DINGEN_DO_SOUND=hang` | The sound output hangs at the first check-off: every check-off is still written (all four "You completed" in the Logbook), the window goes on, one `dev: sound asked` line (the later sounds are dropped), and the app quits |
| `keyring-signin.txt`, then `keyring-locked.txt` | `plain`, with `DINGEN_THEN=dev/screen/runs/keyring-locked.txt DINGEN_KEYRING=locked` | The second start finds the keyring locked (its lookup hangs): after 5 seconds the page "The keyring does not answer", not an empty window; Try again opens the account with the task of the first start |
| `title-long-signin.txt`, then `title-long.txt` | `demo`, with `DINGEN_PAGE="Q4 VAT return" DINGEN_THEN=dev/screen/runs/title-long.txt` | The first start adds two agents with access to everything; the second gives Sam's project a title of some 120 characters: it wraps over three lines (four at 560px wide), the five members' badges sit under it as three avatars and "+2" |
| `new-task-panel.txt` | `plain` | New task from the toolbar: Notes, When and List open, the rest in the Add row; OK closes the panel and leaves one task in the Inbox (the driver's click emits `clicked`, so it does not press the button the way a pointer does) |
| `title-long-signin.txt`, then `sidebar-long.txt` | `demo`, with `DINGEN_PAGE=Clients DINGEN_THEN=dev/screen/runs/sidebar-long.txt` | An area renamed to some 110 characters: in the sidebar one line ending in "…" before the fold button, the sidebar as wide as before; `tips:nav-item` prints the rows' tooltips (the whole names of projects and areas) |
| `group-headings.txt` | `demo` | Today "By project" and Anytime: area headings with their icon in their colour, project headings with their progress ring (spec/entities.md §10.1) |
| `scroll-move.txt` | `demo` | "Crumb & Co. website" scrolled to the end, a task dragged to another heading: `scrollpos:` prints the position before and after (Broadway may keep a wrong height until the next frame; the jump itself showed in a real window) |
| `scroll-drag.txt` | `demo` | `dragedge:<y>` holds a drag near the list's bottom edge (scrolls down), in the middle (stays), let go (stops), near the top edge (scrolls up) |
| `project-planned.txt` | `demo` | "Portfolio refresh" planned for 2027-01-15 from its menu: `labels:task-title` in Anytime before and after (its three tasks leave), and the project as one row in Upcoming on that date |
| `update-window.txt`, `update-background.txt` | through `dev/update-test.sh <work> window\|background` | A new program installed while Dingen runs (from a copy in `<work>/bin`): the banner with Restart, which saves the title typed in the panel and starts the new program with its window; with the window closed, the quiet restart with `--background`. `<work>/successor.log` shows how the new program was started |
| `request-off.txt` | `mail light` | No link when the server takes no requests |
| `request-admin.txt` | `mail light requests` | Administration: the address, an invalid one, turned off |

The portal's file dialogs cannot be driven by a script; `DINGEN_EXPORT_FILE`
and `DINGEN_IMPORT_FILE` (debug builds) stand in for their answer. Dragging
with a real pointer and a real desktop notification still need a person.
