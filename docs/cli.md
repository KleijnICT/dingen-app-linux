# The command line of Dingen for Linux

For other programs on the same desktop, such as the Omarchy bar plugin
(KleijnICT/dingen-app-omarchy-plugin). They use the app's own session and
local replica: no second sign-in, no token, and it works offline.

```sh
dingen today --json          # Today as JSON on stdout
dingen complete <task id>    # check a task off, as its checkbox does
dingen reopen <task id>      # open it again, as its checkbox does
dingen open                  # bring up the window on Today (start it if needed)
dingen open today            # the same
dingen open task <task id>   # bring up the window on that task
dingen add [--when …] [--notes …] [--] <title>   # a new task, as quick capture
echo "<title>" | dingen add --stdin [--when …] [--notes …]   # the same, title on stdin
dingen capture               # the quick-entry drawer
dingen shortcut "SUPER + CTRL + ALT + SPACE"   # its Hyprland shortcut (or: off)
```

## How it works

Dingen is one GApplication per application id. When the app runs (with its
window or in the background), a command goes to that process over D-Bus and
is answered from its replica, its session and its sync state; the answer is
printed on the stdout of the command that was started, with its exit code.
When the app does not run, the command's own process is the only instance:
it opens the replica itself, syncs for at most 3 seconds and answers. The
replica is never opened by two processes. A command needs the graphical
session (GTK starts in the process that runs the app).

A test setup works the same way: a debug build with `DINGEN_APP_ID` (for
example `app.dingen.client.test`) and its own `XDG_*` folders and
keyring is a separate application with its own data (`dev/cli-test.sh`).

An older Dingen (before this command line) does not know `today --json`;
check for a JSON answer with `"version": 1` before using the other commands.
`commands` in that answer lists the commands of the build; a build without
it has no `add` or `capture`. Do not call a command that is not listed: an
older build takes an unknown word as a plain start (it brings up the window
and exits 0 with nothing on stdout).

## Exit codes and errors

| Code | Meaning | stdout |
| --- | --- | --- |
| 0 | done | the answer |
| 1 | failed (the replica could not be read or written) | `{"version":1,"error":"replica"}` |
| 2 | usage | nothing; the usage (or, for `add --stdin`, a fixed line) on stderr |
| 3 | not signed in | `{"version":1,"error":"signed-out"}` |
| 4 | no such task | `{"version":1,"error":"not-found"}` |
| 5 | the keyring did not answer within 5 seconds (locked and waiting for its prompt, or stuck); only when the app does not run | `{"version":1,"error":"keyring"}` |

What a command writes to stderr is fixed text: the usage, a fixed line, or
a note from the first start with the new application id (paths of files it
moved). It never holds a task's title or notes, or the email address the
app is signed in with. Those are only on stdout, in the answer (`account` in
`today --json` is the email address).

## `dingen today --json`

One JSON object on one line. `version` is the version of this format: it
goes up when a field changes meaning or disappears; new fields may appear
without it, so ignore what you do not know.

```json
{
  "version": 1,
  "app": "1.0.0-rc.3",
  "date": "2026-12-02",
  "account": "you@example.com",
  "running": true,
  "offline": false,
  "lastSynced": "2026-12-02T19:25:16.614Z",
  "area": null,
  "events": [
    {
      "id": "…",
      "title": "Stand-up",
      "allDay": false,
      "start": "2026-12-02T09:30",
      "end": "2026-12-02T09:45",
      "calendar": "Work",
      "color": "#2f7de1",
      "colorName": "blue",
      "location": null
    }
  ],
  "projects": [
    { "id": "…", "title": "Garden makeover", "area": "Home", "deadline": null }
  ],
  "tasks": [
    {
      "id": "01M8W3FMPWRETJNVXCTEPAM3DN",
      "title": "Buy compost",
      "evening": false,
      "overdue": true,
      "deadline": "2026-12-01",
      "project": "Garden",
      "area": "Home",
      "checklist": { "done": 1, "total": 3 },
      "tags": ["errands"],
      "reminder": "09:00",
      "repeats": false
    }
  ]
}
```

| Field | Meaning |
| --- | --- |
| `date` | Today on this device's clock (`YYYY-MM-DD`). |
| `account` | The email address the app is signed in with. |
| `running` | `true`: answered by the running app; `false`: the app did not run and this command answered alone. |
| `offline` | The last sync did not reach the server (the app's own state when running; this command's sync of at most 3 s when not). |
| `lastSynced` | When a sync last reached the server (an instant), or `null` when not known. |
| `area` | The name of Today's area filter on this device, or `null`. The window's tag and duration filters are not applied. |
| `events` | The calendar events of the day, together, in the order Today shows them: all-day events (and middle days of longer ones) first, then by time. `allDay` is true for those, and `start`/`end` are then `null`; otherwise they are local times without a zone (`YYYY-MM-DDTHH:MM`), the date being another day for an event that starts or ends on another day. `color` is the calendar's colour in Dingen's light palette, `colorName` its name. From the app's last calendar answer (kept offline). |
| `projects` | The projects planned for today, as Today shows them above the tasks. |
| `tasks` | The tasks of the day, then those of This Evening, each in Today's order (spec/entities.md §6.2): exactly the order of the window. |
| `tasks[].evening` | In This Evening. A stored morning or afternoon reads as none. |
| `tasks[].overdue` | The deadline has passed (`deadline` < `date`). |
| `tasks[].project`, `area` | Names, or `null`; `area` is the task's own or its project's. |
| `tasks[].checklist` | `{done, total}`, or `null` without a checklist. |
| `tasks[].reminder` | The time (`HH:MM`) of a reminder today, or `null`. |
| `tasks[].repeats` | An instance of a repeating task. |
| `commands` | The commands this build knows: `today`, `complete`, `reopen`, `open`, `add`, `add-stdin` (`dingen add --stdin`), `capture`, `shortcut`. Missing in builds before `add`; `add-stdin` is missing before 1.0.0-rc.2. |

## `dingen complete <id>` and `dingen reopen <id>`

The same as the task's checkbox: the core's rules (a repeating task makes
its next instance; reopening takes back an untouched next one), written to
the replica and pushed. When the app runs, it is the checkbox itself (the
task lingers 4 s in the window, and the worker pushes 300 ms later). When it
does not run, this command writes and syncs for at most 3 seconds.

The completion sound plays when the setting is on (and the desktop is not
on Do Not Disturb): it is the user's own check-off in this client
(spec/entities.md §11). Reopening never sounds.

```json
{"version":1,"ok":true,"id":"01M8…","status":"completed","changed":true,"pushed":true}
```

`changed` is `false` (and the exit code 0) when the task was already as
asked. `pushed` is `true` when this command's own sync reached the server,
`false` when it did not (the change waits in the replica and goes with the
next sync), and `null` when the running app does it.

## `dingen open`

Brings up the window (and starts the app when it does not run), on Today or
on one task. Answers `{"version":1,"ok":true}`.

## `dingen add`

```sh
dingen add [--when today|evening|anytime|someday|inbox|YYYY-MM-DD] [--notes <text>] [--] <title>
```

A new task, made as quick capture makes it: in the Inbox after its last
task (the same order key). With `--when` it gets that When as the When
picker would write it: `today`, `evening` (today, This Evening), `anytime`,
`someday`, or a date. `--when=…` and `--notes=…` work too. Put `--` before
a title that may start with `-`.

The title is one line: line breaks and tabs become spaces and the ends are
trimmed, as the title field does. Dingen sets no length limit. Notes are
kept as given, line breaks included.

When the app runs, the app writes the task and its worker pushes it.
Otherwise this command writes it to the replica and syncs for at most
3 seconds. Offline it stays in the replica and goes with the next sync.

```json
{"version":1,"ok":true,"id":"01M8…","title":"Buy milk","pushed":true}
```

`title` is the title as saved. `pushed` works as for `complete`.
Exit 2 (usage) covers an unknown `--when`, a missing title and a title that
is empty after trimming. Exit 3 means not signed in. Exit 1 means the
replica could not be written.

### The title on stdin: `dingen add --stdin`

```sh
printf '%s\n' "$title" | dingen add --stdin [--when …] [--notes <text>]
```

The arguments of a process can be read by every user of the machine (`ps`,
`/proc/<pid>/cmdline`), stdin cannot. With `--stdin` the title is read from
stdin and is in no process's arguments: not in this command's, and not in
the app's (a running app reads the stdin of the command over D-Bus). Use it
when a title should stay private, as the Omarchy plugin does. Check that
`commands` in `today --json` lists `add-stdin` first; an older build does
not know `--stdin` and exits 2.

- The title is the first line on stdin, as UTF-8: it ends at the first line
  break or at the end of stdin. What follows the line break is not read,
  and the command does not wait for stdin to close.
- It becomes one line as with a title argument (tabs and a `\r` become
  spaces, the ends are trimmed) and may then have at most 500 characters.
- `--when` and `--notes` work as above. A title argument (or `--`) next to
  `--stdin` is a usage error.
- The answer and exit codes are those of `dingen add`. An empty title (no
  input, or a blank first line), a title over 500 characters and a first
  line that is not UTF-8 exit 2 with one fixed line on stderr
  (`dingen: the title on stdin is empty`, `… is longer than 500
  characters`, `… is not UTF-8`); it never repeats what was read. Exit 1
  with `dingen: stdin could not be read` when stdin cannot be read.

## `dingen capture`

Opens the quick-entry drawer and answers `{"version":1,"ok":true}`.

- When the app does not run, it starts in the background for it.
- Enter saves the task and keeps the drawer open. Escape, or Enter on an
  empty title, closes it.
- The setting "Quick entry" in Settings > General binds it to keys on
  Hyprland.

## `dingen shortcut`

```sh
dingen shortcut "SUPER + CTRL + ALT + SPACE"
dingen shortcut off
```

Does what the "Quick entry" button in Settings > General does, with the same
code (README, "Quick entry"). It writes `hypr/dingen.lua` and the one
marked line that loads it, or removes both. It answers
`{"version":1,"ok":true,"shortcut":"…","file":"…","config":"…"}`. When it
cannot, it answers `{"version":1,"error":"taken|no-hyprland|invalid|rejected|io","detail":…}`
with exit 1. `taken` names the bind that already has the keys.
