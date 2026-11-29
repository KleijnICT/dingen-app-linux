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
  `io.github.kleijnict.Dingen.Test` (`DINGEN_APP_ID`, debug builds only), so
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

The portal's file dialogs cannot be driven by a script; `DINGEN_EXPORT_FILE`
and `DINGEN_IMPORT_FILE` (debug builds) stand in for their answer. Dragging
with a real pointer and a real desktop notification still need a person.
