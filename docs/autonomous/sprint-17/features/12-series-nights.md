# 12 — Series nights: a weekly watch party works through a playlist

Surface: RMHTube's schedule dialog (11's "Repeat weekly") gains "Watch a playlist in order": the host picks one of their
playlists and how many items a week; each week's occurrence opens with the next items queued, and the party page and
the upcoming list show "Episodes 4–5 of 12", what was watched and what comes next. Wave 6. Namespace `tube-series`.
App tier (L8) in RMHTube.

**Who, how often, what before:** hosts who run a weekly film club or a show night and the members who come every week;
before, a weekly party (11) repeated the date but not the content, so the host rebuilt the queue by hand each week,
remembered where the group had got to, and a member who missed a week could not see what was watched. The hub could
already add a whole playlist at once (`rmhtube:queue:add_playlist`), which suits one night, not a season.

This replaces the design pass's "Games and apps in the weekly recap and Wrapped" (validation, 2026-12-06): five
aggregate counts in a pull-only section of `/progress` were judged too slight for the sprint's rule.

## User story

As a host, I want to set "Sunday film club, weekly, two films a week from my 'Ghibli' playlist" once, and have each
Sunday open with the next two queued. As a member, I want the party page to say "Next: films 5–6 of 22" and to see what
we watched while I was away.

## Requirements elicitation

- **What exists (verified at `28fdca9515`, plus 11 in wave 2):**
  - `RmhTubeRoom` (`prisma/schema/rmhtube.prisma`: `hostId`, `scheduledFor`, `closedAt`, `moderatedAt`, the queue
    relation), `RmhTubeQueueItem` (`position`, `playedAt`, `addedById`, `addedByName`), `Playlist` (`userId`, `name`,
    `itemCount`), `PlaylistItem` (`position`, `title`, `url`, `externalId`, `durationMs`; `@@index([playlistId,
    position])`), `PlaylistCollaborator`.
  - The hub's playlist add: `server/rmhtube/media-queue.ts` `addPlaylistToQueue` (host check, `parseMedia` without a
    probe, capacity) built on the pure `lib/rmhtube/playlist-queue.ts` (`planPlaylistQueue`, `playlistFetchLimit`,
    `remainingCapacity`, `MAX_QUEUE_SIZE`); `persistQueueItems` writes the rows; `room-manager.ts` `loadRoomFromDb`
    restores a room and its queue when the first member opens it.
  - 11 adds `repeatWeekly`, `repeatUntil`, `repeatTz`, `lib/rmhtube/weekly.ts` and `weekly.server.ts`
    (`advanceWeeklyParties(now)`: a compare-and-set on the old `scheduledFor`, RSVP stamps reset), the hourly job, and
    the "Weekly · until …" line in `UpcomingParties.tsx` and `PartyPage.tsx`; `ScheduleDialog.tsx` gains its fields.
- **Decisions:**
  - **Only a weekly party** (11's `repeatWeekly`) can follow a playlist; the playlist must be the host's own or one
    they collaborate on (`PlaylistCollaborator`) when it is chosen. Items a week: 1–5.
  - **State on the room** (no new table): `seriesPlaylistId` (plain column, no foreign key — a deleted playlist ends
    the series at the next occurrence instead of locking the room table), `seriesNext` (the playlist position of the
    next unwatched item, starting at 0), `seriesPerWeek`, and `seriesQueuedFor` (the `scheduledFor` whose items were
    queued).
  - **Queueing happens in the hub when the occurrence opens**, not in the job: when `loadRoomFromDb` (or the first
    join of an already-loaded room) finds a series whose `seriesQueuedFor` is not the current `scheduledFor`, it claims
    it with a compare-and-set (`updateMany` where `seriesQueuedFor` is still the old value), reads the next
    `seriesPerWeek` items from `seriesNext` through the same `planPlaylistQueue` rules the manual add uses (skipping
    unplayable items, respecting `MAX_QUEUE_SIZE`), appends them added by the host, and broadcasts the queue as a manual
    add does. Two hub processes or two first joins queue once.
  - **Advancing the series** rides 11's advance: inside 11's compare-and-set transaction, when the room's
    `seriesQueuedFor` equals the occurrence being left (the group opened it, so the items were queued), `seriesNext`
    moves on by the number queued; when nobody opened the room that week, nothing is skipped. When `seriesNext` reaches
    the playlist's end, the room stops repeating (`repeatWeekly` false) and the page says "Series finished".
  - **What members see:** the party page's series block: "Playlist name · items 4–5 of 12 this week", "Watched" (the
    items before `seriesNext`, titles only, newest first, 20 shown) and "Next week" (the following `seriesPerWeek`
    titles); the upcoming list shows "Episodes 4–5 of 12" under "Weekly". Titles are the playlist's (the host chose to
    show them by picking the playlist); `dir="auto"`.
  - **Host controls:** pick or change the playlist and items a week in the schedule and edit dialog; "Skip back one"
    and "Skip ahead one" (adjust `seriesNext`, bounded to the playlist) on the party page; "Stop the series" (clears the
    four columns; the weekly party continues).
  - **Moderation:** a moderated room (`moderatedAt`) is never queued or advanced (11's rule). Playlist titles are the
    host's member text already shown wherever the playlist is; no new writer.

## Functional requirements

1. FR-1 Schema on `RmhTubeRoom`: `seriesPlaylistId String? @db.VarChar(30)`, `seriesNext Int?`, `seriesPerWeek Int?`,
   `seriesQueuedFor DateTime?`. Migration `20270125060300_s17_tube_series` (four nullable columns, no index).
2. FR-2 `lib/rmhtube/series.ts` (pure: the items for an occurrence, the advance rule, the end rule, the labels'
   numbers) and `lib/rmhtube/series.server.ts` (`seriesView(roomId, viewerId)`, `setSeries`, `skipSeries`,
   `stopSeries`, `claimSeriesQueue(roomId, scheduledFor)`).
3. FR-3 Hub: `server/rmhtube/room-manager.ts` calls the claim and `server/rmhtube/media-queue.ts` gains
   `queueSeriesItems(room)` (the manual add's path without a socket: host as the adder, the same parse and capacity
   rules, `persistQueueItems`).
4. FR-4 11's `lib/rmhtube/weekly.server.ts` `advanceWeeklyParties` advances `seriesNext` inside its existing
   transaction and ends a finished series; 11's tests stay green.
5. FR-5 Endpoints through the existing party contract (`lib/rmhtube/parties.contract.ts`) and registered modules:
   `setSeries`, `skipSeries` and `stopSeries` are host-only writes (`rateLimit: 'write'`), the series view is part of
   the party read the page already makes (no new public GET).
6. FR-6 UI: `components/rmhtube/party/ScheduleDialog.tsx` (playlist picker from `components/rmhtube/PlaylistPicker.tsx`,
   items a week), `PartyPage.tsx` (the series block and host controls), `UpcomingParties.tsx` (the episode line).

## Non-functional requirements

- **Exactly once:** the queue claim and the advance are compare-and-sets; a test races each against itself.
- **Bounded:** at most `seriesPerWeek` + the skip allowance items read per occurrence (`playlistFetchLimit`), at most
  20 watched titles shown; no read of the whole playlist.
- **Query shapes:** the four columns are optional (null comparisons allowed).
- **Hub safety:** a failed claim or a deleted playlist logs through the hub's logger and leaves the room as a normal
  party; it never blocks a join.
- **Dates** render in UTC until mount.

## Testing requirements

- Product suite `lib/rmhtube/__tests__/series.product.test.ts`: items for an occurrence, the advance only after a queued
  week, the end of the playlist, skips bounded.
- Main suite `lib/rmhtube/__tests__/series.test.ts` (`shapeChecked`, `assertJsonSafe`): host-only writes, a
  collaborator's playlist allowed and a stranger's refused, the claim once under two concurrent opens, a moderated room
  never queued, a deleted playlist ending the series.
- Main suite `server/rmhtube/__tests__/series-queue.test.ts`: the hub queues the occurrence's items once, as the host,
  with the manual add's parse and capacity rules.
- 11's `lib/rmhtube/__tests__/weekly.test.ts` with a series room (advance moves `seriesNext` only after a queued week).

## Acceptance criteria

- [ ] A host sets a weekly party to follow a 12-item playlist, two a week; the first Sunday opens with items 1–2 queued
      and the next Sunday with 3–4.
- [ ] A week nobody opened does not skip items.
- [ ] Members see what was watched and what comes next on the party page; the series ends itself after the last item.

## Out of scope

Shuffled order, more than one playlist a party, per-member progress, items from outside a saved playlist.
