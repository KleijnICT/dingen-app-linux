# Spec gaps

Where `spec/` (protocol, entities, conformance) in the main repository is
silent and this client had to choose. Sync behaviour itself comes only from
the spec and the core; these are choices about what the client writes.
Each says what the client does now and where that came from.

## Writing

1. **Where a new entity goes (order).** The spec says which space a new
   entity lands in (§6.3), not its `order`. The client puts a new task after
   the last one of its place (Inbox; or the project's tasks without a heading;
   or the area's tasks), a new project after the last in its area, a new
   area, heading or tag after the last one — as the web app does
   (`taskActions.ts`, `Sidebar.tsx`, `ProjectPage.tsx`, `tags.ts`).
2. **Moving several tasks at once.** Moved one by one with the core's
   `moveTask`; each lands after the one before it, so their order stays
   (web app `batchFields`). The spec does not say how a batch is ordered.
3. **Reordering by drag and drop.** Today is ordered by `todayOrder`, every
   other list by `order`; a drop writes the key between its neighbours
   (renumbering the row when no key fits, core `order::place`). Landing in
   another group also moves the task there (its project, heading, area, date
   or daypart). The spec defines the keys (§5) but not which field a list
   uses or what a drop writes (web app `dnd.ts`).
4. **Deleting a heading.** Its tasks stay in the project without a heading,
   then the heading is deleted (web app `ProjectPage.tsx`). The spec does not
   say.
5. **Moving a project to another area** writes `areaId` and an `order` at the
   end of that area, without `spaceId` (web app `ProjectPage.tsx`); in a
   shared space this may need the move rules of §6.4.

## Reminders

6. **Missed reminders.** The spec pins the moment (conformance `reminders`),
   not what a device does with moments it missed while it was not running.
   This client shows those of the last ten minutes after a start and lets
   older ones go.

Settled by conformance version 2 and no longer gaps: deleting a tag and the
names a tag may have (`tag-tree`), search (`search`), Today's dayparts and
"Next week" (`today`), reading a typed duration (`duration`, `parse`).

## Stand-alone

1. **Order of the buttons in a question** (standalone.md §12: "Buttons come
   in the order given"). libadwaita's `AlertDialog` stacks them with Cancel
   at the top and the main button at the bottom when they do not fit side
   by side. The main button (Merge in §6) is highlighted and is the one
   Enter chooses; signing out (§7) highlights nothing but Remove in red.
   Kept as the platform's convention (t28, 28 December 2026); see PARITY.md.
2. **Where the safety copy goes** (§5.3, step 3: "the device's back-up
   place"). `$XDG_DATA_HOME/dingen/backups/dingen-export-<day>.json`, with
   `-2`, `-3` … when a file of that day exists. Nothing removes them.
3. **Which spaces a copy keeps without `owner`** follows §7, step 2; a
   replica that has not pulled since this version knows no spaces yet and
   keeps every record (nothing is lost).
