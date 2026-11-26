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
5. **Deleting a tag.** It comes off every task and project that has it, the
   tags directly under it move to the top level, then the tag is deleted
   (web app `tagTree.ts`). These are plain changes: a repeat template does
   not follow.
6. **Renaming a tag to a name another tag has** is refused in the client
   (web app `nameIssue`); the server's own rule for tag titles (§9.2) only
   normalises.
7. **Moving a project to another area** writes `areaId` and an `order` at the
   end of that area, without `spaceId` (web app `ProjectPage.tsx`); in a
   shared space this may need the move rules of §6.4.

## Search and reminders

8. **Search** follows the web app (`search.ts`): areas, open projects and
   open tasks whose title (or a task's notes) holds every word, ignoring case
   and accents; title matches first, at most 30. The spec has no rule.
9. **Missed reminders.** The spec pins the moment (conformance `reminders`),
   not what a device does with moments it missed while it was not running.
   This client shows those of the last ten minutes after a start and lets
   older ones go.
