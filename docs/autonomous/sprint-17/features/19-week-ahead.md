# 19 — Your week ahead

Surface: a Monday-morning notice ("5 things on your calendar this week") and a "This week" agenda at the top of
`/calendar`: the events, game nights, party sessions, watch parties and tournaments the member is going to in the next
seven days. Wave 7. Namespace `week-ahead`. Site tier.

**Who, how often, what before:** every member who RSVPs to events, joins tournaments or goes to watch parties gets one
look at their week each Monday; before, those lived in four places (events, RMHTube parties, tournaments, the calendar
grid), and the only weekly summary was the digest email, which is sent only to members away for 48 hours.

## User story

As a member with a busy week, I want a Monday notice and a short agenda — Tuesday's game night, Thursday's session,
Saturday's cup, Sunday's film club — so that I see my week in one place without opening each app.

## Requirements elicitation

- **What exists (verified):**
  - `lib/calendar/my-events.server.ts` (every Event a member has an Rsvp for, office hours with them, locked-in polls;
    `liveWhere`), `lib/calendar/feed-entries.ts` (`attendanceBetween`, `feedEntries`: series into dated entries,
    overrides applied), `lib/calendar/feed.server.ts`, `lib/schedule/grid.server.ts` ("Yours" on `/calendar`),
    `app/routes/_site/calendar.tsx`.
  - Watch parties: `RmhTubeRoomRsvp`, `partyForCalendar` (`lib/rmhtube/parties.server.ts`); 11 (wave 2) makes them
    weekly. Tournaments: `TournamentEntrant`, `Tournament.startsAt`, `checkInMinutes` (`lib/tournaments/`). 10 (wave 1)
    adds invites to private events and game nights; 14 (wave 4) party sessions — both are Events, so the event reader
    covers them.
  - Notification preferences: `NotificationPreference` (`prisma/schema/profile.prisma`: `tz`, the channel `matrix` by
    category, `lib/notify/categories.ts` `NOTIFY_CATEGORIES` includes `events`), settings UI
    `components/settings/NotificationSettings.tsx`. The digest email (`lib/digest/assemble.server.ts`) lists upcoming
    RSVPed events for inactive members only.
- **Decisions:**
  - **The agenda** `weekAhead(userId, from)` merges, for `[from, from + 7 days)`: event occurrences the member is going
    to or invited to (from the calendar reader, so overrides, cancellations, takedowns (16) and private-event rules
    apply), watch parties they RSVPed to (11's weekly parties as their occurrence in the window), and tournaments they
    entered that start in the window (with check-in time if any). Sorted by start; at most 30 items.
  - **On `/calendar`:** a "This week" list above the grid (rows on rules, day headings, times in the viewer's zone,
    formatted in UTC until mount); empty state "Nothing on your calendar this week."
  - **The notice** `week-ahead` (`{{count}} things on your calendar this week`, linking to `/calendar`), sent Monday
    between 08:00 and 09:59 in the member's zone (one rule everywhere; the validation pass removed the 08:59 variant),
    the zone being `NotificationPreference.tz`, else the opt-in `ProfilePlus.timezone`, else `America/New_York` (the
    desk's zone, the site's default day; UTC would send Sunday night to the Americas), only when the week has at least
    one item, in the `events` category (so its channels apply), once a week: claimed by a compare-and-set on
    `NotificationPreference.weekAheadSentKey` (the Monday's date key).
  - **A switch** "Monday summary of your week" (on by default) in notification settings
    (`NotificationPreference.weekAhead`). A member without a preference row gets the default; the job creates the row
    with the claim (upsert) the first time.
  - **The job** `week-ahead` runs hourly. Candidates are members with something in the coming week: distinct `userId`s
    from `Rsvp` on live events with an occurrence in the window and from `EventInvite` (10), `RmhTubeRoomRsvp` of rooms
    scheduled in it, and `TournamentEntrant` of tournaments starting in it — each read bounded and batched (500), then
    filtered to those whose local time is Monday 08:00–09:59. **Recurring series (validation):** an event series whose
    first `startsAt` is long past still has occurrences this week, so the event candidate read selects live events whose
    `startsAt` is in the window **or** whose `recurrence` is set and `recurUntil` is null or after the window's start,
    and `weekAhead` (through `feedEntries`) decides; a test covers a weekly series started a year ago.

## Functional requirements

1. FR-1 Schema: `NotificationPreference.weekAhead Boolean @default(true)`, `weekAheadSentKey String? @db.VarChar(10)`.
   Migration `20270125070200_s17_week_ahead`.
2. FR-2 `lib/calendar/week-ahead.ts` (pure: merge, sort, cap, the Monday-08 test in a zone, the week key) and
   `week-ahead.server.ts` (`weekAhead`, `runWeekAhead(now)`); the job under the Wave 0 anchor in `server/jobs/index.ts`.
3. FR-3 Registered endpoint `lib/calendar/api/calendar.week-ahead.server.ts` (GET, private) and its contract.
4. FR-4 UI `components/calendar/WeekAhead.tsx` on `app/routes/_site/calendar.tsx`; the switch in
   `NotificationSettings.tsx` (through the existing preferences endpoint and schema).
5. FR-5 The notice under the anchors.

## Non-functional requirements

- **Exactly once a week:** the claim is one `updateMany` (or `upsert` on a missing row inside a transaction under
  `lockKey`) whose `where` repeats `weekAheadSentKey` not equal to this Monday; the notice is created only after a
  successful claim.
- **Bounded:** candidate reads batched; the job processes at most 5,000 members a run and resumes next hour (the send
  window is 08:00–09:59, two hourly runs per zone, so a large zone finishes over both).
- **DST:** "Monday 08:00 local" and the week key are computed with `lib/calendar/tz.ts` in the member's zone; tests run
  the Monday of each DST change in `America/New_York`, `Europe/London` and `Australia/Adelaide` (half-hour offset).
- **No new route:** `/calendar` exists; the component is lazy below the fold only if the budget asks.

## Testing requirements

- Product suite `lib/calendar/__tests__/week-ahead.product.test.ts`: merge and order, the cap, Monday 08 in zones with
  DST and half-hour offsets, the week key.
- Main suite `lib/calendar/__tests__/week-ahead.test.ts` (`shapeChecked`, `assertJsonSafe`): items from each source,
  a cancelled or taken-down event excluded, a private event the member is not invited to excluded, the switch off, the
  claim once under two concurrent runs, nothing sent for an empty week.
- `lib/__tests__/scheduler-ratchet.test.ts`, the notice catalogue tests, `notification-labels.test.ts`.

## Acceptance criteria

- [ ] A member going to an event Tuesday and a watch party Sunday gets one Monday notice saying 2 things, and
  `/calendar` lists both under "This week".
- [ ] Turning the switch off stops the notice; the agenda stays.
- [ ] A member with an empty week gets nothing.

## Out of scope

Email or push-only weekly summaries beyond the channel matrix, items from apps that are not on the calendar (study due
cards, ladder deadlines).
