# 11 — Weekly watch parties in RMHTube

Surface: RMHTube's schedule dialog gains "Repeat weekly"; a weekly party moves to next week when an occurrence ends,
keeps its RSVPs and reminds again; the upcoming list, the party page and calendars show "Weekly". Wave 2. Namespace
`tube-weekly`. App tier (L8) for RMHTube; the calendar line is site tier.

**Who, how often, what before:** hosts who run the same watch party every week (a show night, a film club) set it once;
before, a party had one `scheduledFor`, so a host rescheduled every week and members RSVPed again each time.

## User story

As a host, I want "Sunday film club, every week at 8 pm" to stay on everyone's calendar with the same RSVPs until I stop
it. As a member who said I'm going, I want a reminder every week without answering again.

## Requirements elicitation

- **What exists (verified):**
  - `prisma/schema/rmhtube.prisma`: `RmhTubeRoom` (`id` is the room code, `hostId`, `isPublic`, `scheduledFor`,
    `description`, `closedAt`, `moderatedAt`; `@@index([isPublic, scheduledFor])`), `RmhTubeRoomRsvp`
    (`@@id([roomId, userId])`, `remindedAt`, `startedNotifiedAt`).
  - `lib/rmhtube/parties.server.ts`: `scheduleParty`, `updateParty`, `cancelParty`, `setGoing`, `listUpcoming`,
    `partyForCalendar`, `runPartyReminders` (stamps `remindedAt` and `startedNotifiedAt` once), `partyErasureOps`,
    `exportWatchPartyRsvps`; `lib/rmhtube/parties.ts` (pure); UI `components/rmhtube/party/ScheduleDialog.tsx`,
    `UpcomingParties.tsx`, `PartyPage.tsx`, `party-format.ts`.
  - The jobs worker (`server/jobs/index.ts`) runs the reminders; time zones through `lib/calendar/tz.ts`
    (`isValidTimeZone`, `wallToUtcMs`).
- **Decisions:**
  - **Weekly only** (no daily or monthly): `repeatWeekly`, an optional `repeatUntil` (a date, at most a year ahead) and
    `repeatTz` (the host's zone, validated) so 8 pm stays 8 pm across daylight saving.
  - **Advancing:** an hourly job (`tube-weekly-advance`) finds weekly rooms whose `scheduledFor` is more than 4 hours
    past, not moderated, not past `repeatUntil`, and moves `scheduledFor` one week on (same wall time in `repeatTz`),
    clears `closedAt` if the last occurrence closed the room, and resets every RSVP's `remindedAt` and
    `startedNotifiedAt` — all in one transaction whose room update is a compare-and-set on the old `scheduledFor`, so two
    workers never advance twice. Past `repeatUntil`, the room stops repeating and is left as a past party.
  - **RSVPs carry over.** Going means going every week; a member can say "Not going" for the series as today. (A
    per-occurrence skip is out of scope.)
  - **Host controls:** "Repeat weekly" and "Until" in the schedule and edit dialog; "Stop repeating" on the party page;
    cancelling cancels the series as today.
  - **Calendars:** `partyForCalendar` gives the occurrences inside the feed's window (the calendar feed expands event
    series into one entry per occurrence, `lib/calendar/feed-entries.ts`, and writes no `RRULE`; a weekly party does the
    same), each with a stable UID (`tube-<roomId>-<ms>`), so a subscribed calendar shows the coming weeks.

## Functional requirements

1. FR-1 Schema: `RmhTubeRoom.repeatWeekly Boolean @default(false)`, `repeatUntil DateTime?`, `repeatTz String?
   @db.VarChar(64)`. Migration `20270125020300_s17_tube_weekly` (columns only).
2. FR-2 `lib/rmhtube/weekly.ts` (pure: next occurrence in a zone, whether to advance) and `weekly.server.ts`
   (`advanceWeeklyParties(now)`), and the job under the Wave 0 anchor in `server/jobs/index.ts` (hourly).
3. FR-3 `scheduleParty` and `updateParty` accept the three fields (zod in the existing party schema); "Stop repeating"
   is an update.
4. FR-4 UI: `ScheduleDialog.tsx` fields; `UpcomingParties.tsx` and `PartyPage.tsx` show "Weekly · until …".
5. FR-5 `partyForCalendar` and the calendar feed (`lib/calendar/feed.server.ts`) list each occurrence in the window, the
   way `feedEntries` expands an event series.

## Non-functional requirements

- **Exactly once:** the advance is a conditional `updateMany` on `{ id, scheduledFor: old }`; the RSVP reset runs in the
  same transaction.
- **Query shapes:** `repeatUntil` and `repeatTz` are optional; the job's query uses the existing
  `[isPublic, scheduledFor]` index for public rooms and is bounded (`take: 200` per run, with a `// bounded:` note) for
  private ones.
- **Dates** render in UTC until mount.

## Testing requirements

- Product suite `lib/rmhtube/__tests__/weekly.product.test.ts`: next occurrence across both DST changes in two zones;
  `repeatUntil` stop.
- Main suite `lib/rmhtube/__tests__/weekly.test.ts` (`shapeChecked`): advance once under two concurrent runs (the CAS),
  RSVP stamps reset, moderated rooms not advanced, `closedAt` cleared.
- The reminder tests (`runPartyReminders`) still pass, and a reminder fires again the week after.
- `lib/__tests__/scheduler-ratchet.test.ts` (the new cron).

## Acceptance criteria

- [ ] A host schedules a weekly party; after it ends it shows next week's date with the same people going.
- [ ] Going members get the reminder again the next week without answering again.
- [ ] A subscribed calendar shows the coming weeks' occurrences.

## Out of scope

Skipping one occurrence, other repeat rules, a series-wide chat history.
