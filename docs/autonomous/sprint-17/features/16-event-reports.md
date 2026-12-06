# 16 — Report an event or an event update

Surface: every event card and event page (`components/events/EventCard.tsx`, the community events tab, profile events,
`/calendar`) and each event update (`components/events/EventUpdates.tsx`) gain "Report"; a moderator's takedown hides
the event or update from every reader and can be reversed through a removal review. Wave 3. Namespace
`event-reports`. Site tier.

**Who, how often, what before:** every member who browses community and member events can report a scam, a spam event
or an abusive update, and moderators can take it down; before, events and their updates had no report type and no
takedown, so the only remedy was banning the host.

## User story

As a member who sees a spam "free coins" event in a community, I want to report it, and see in my reports what happened.
As a moderator, I want to take down an event (or one abusive update) without deleting the community's other events.

## Requirements elicitation

- **What exists (verified):**
  - `Event` and `EventUpdate` (`prisma/schema/events.prisma`); neither has `moderatedAt`. `EventUpdate` has
    `deletedAt` (the host's own delete).
  - The report path (`lib/moderation/report-constants.ts` lists, `lib/moderation/api/moderation.report.server.ts`,
    `lib/moderation/triage.server.ts` takedowns and previews, `lib/moderation/my-reports.server.ts`,
    `components/moderation/MyReportsPanel.tsx`, `components/feed/report-kind-label.ts`,
    `components/moderation/ReportDialog.tsx`), `MEMBER_ITEM_REPORT_TYPES`, reversible removals
    (`REVERSIBLE_REMOVAL_TYPES` in `lib/moderation/removal-reviews.ts`, `lib/moderation/removal-restore.server.ts`,
    `removal-restore-coverage.test.ts`).
  - Event readers: `lib/events.server.ts` (`getEvent`, `listEvents`, `listCommunityPastEvents`,
    `listMemberCommunityEvents`, `canViewEvent`, `rsvp`), `lib/events/updates.server.ts` (`latestUpdatesFor`),
    `lib/calendar/my-events.server.ts`, `lib/calendar/feed.server.ts`, `lib/schedule/grid.server.ts`,
    `lib/competitive/game-night.server.ts`, `lib/digest/assemble.server.ts`; the OG card path for events if any
    (`lib/og/`); `/api/v1/me/events` (`app/routes/api/v1/me/events.ts`).
  - 10 (wave 1) adds `PRIVATE_EVENT_READ_PATHS` (`lib/events/private-readers.ts`) — the list of readers to reuse.
- **Decisions:**
  - **Two report types:** `event` and `event-update`, both member-item types, both removable. Who may report: anyone who
    can view the event (`canViewEvent`); platform events (owner PLATFORM) cannot be reported (they are the site's own).
  - **Takedown** stamps `moderatedAt` on the row. A taken-down event is treated as not found by every reader except its
    host (who sees "Removed by a moderator" on their own event page) and admins; RSVPs stay (a restore brings it back
    whole); reminders and update notices skip it. A taken-down update is hidden the same way.
  - **Every reader** listed in `EVENT_TAKEDOWN_READ_PATHS` (`lib/events/takedown.ts`), which is 10's derived reader set
    (`PRIVATE_EVENT_READ_PATHS`, found by 10's source scan of every event-table read, so a new reader fails both tests)
    plus every reader of `eventUpdate` (the same scan pattern for the update table: `lib/events/updates.server.ts`, the
    update notices, `EventUpdates.tsx`'s endpoint); held by a source-scan test requiring `moderatedAt: null` (or the
    shared `eventVisibleWhere`) in each, with `PRIVATE_EVENT_EXEMPT`'s admin paths exempt here too (admins see removed
    rows, marked).
  - **Reversible:** `event` and `event-update` join `REVERSIBLE_REMOVAL_TYPES` with restore branches.
  - **Community moderators** keep their own tools (they can already delete community events); the platform takedown is
    for site moderators through the reports queue.

## Functional requirements

1. FR-1 Schema `Event.moderatedAt DateTime?`, `EventUpdate.moderatedAt DateTime?`. Migration
   `20270125030100_s17_event_takedowns`.
2. FR-2 `lib/events/takedown.ts` (`eventVisibleWhere`, `EVENT_TAKEDOWN_READ_PATHS`) and the filters in every listed
   reader.
3. FR-3 The report path lines (entity types, report handler target checks, triage takedown and preview branches, my
   reports, the panel maps, the kind labels) under the Wave 0 anchors.
4. FR-4 `REVERSIBLE_REMOVAL_TYPES` entries and their restore branches in `lib/moderation/removal-restore.server.ts`.
5. FR-5 UI: "Report" in the event card's and event page's menu and on each update; the host's "Removed by a moderator"
   line.

## Non-functional requirements

- **No leak:** a taken-down event is absent from the calendar feed, the digest email, the grid and the developer API;
  the registry test plus one test per reader hold it.
- **Query shapes:** `moderatedAt` is optional (null comparisons allowed).

## Testing requirements

- Main suite `lib/events/__tests__/takedown.test.ts` (`shapeChecked`, `assertJsonSafe`): each reader hides a taken-down
  event and update; the host sees the removed line; reminders skip it.
- Main suite `lib/events/__tests__/takedown-readers.test.ts` (the registry scan).
- Main suite `lib/moderation/__tests__/event-reports.test.ts`: report rules (a viewer only, platform events refused),
  takedown, restore.
- `lib/moderation/__tests__/music-reports.test.ts`, `removal-restore-coverage.test.ts`, `my-reports` tests.

## Acceptance criteria

- [ ] A member reports a community event; a moderator takes it down; it disappears from the community tab, `/calendar`,
  the calendar feed and the digest.
- [ ] The reporter sees the outcome in their reports.
- [ ] A removal review restores the event with its RSVPs.

## Out of scope

Reporting a whole community's events at once, automated spam detection for events.
