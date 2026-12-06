# 10 — Host your own game night, with invites

Surface: members create a weekly game night (a rotation of games, live lobby codes) from their profile's events or a
community's events tab, and invite people to a private one; invitees get a notice and see it on `/calendar`. Wave 1.
Namespace `game-nights`. Site tier.

**Who, how often, what before:** members who play with the same group every week can set up a recurring night with the
games' order and join codes in one place; before, game nights existed only as platform events an admin defines
(`/api/game-night` is admin-only), and a member's private event was visible only to people who had already RSVPed, so
there was no way to invite anyone to one.

## User story

As a member, I want to set up "Thursday games" — Gabriel's Horn, then RMHBox, then Kowloon Knockout — every week, invite
my friends, and post each game's lobby code when we start, so that everyone knows what we are playing and can join with
one click.

## Requirements elicitation

- **What exists (verified):**
  - The one `Event` model (`prisma/schema/events.prisma`: `owner` COMMUNITY/USER/PLATFORM, `kind`, `visibility`
    PUBLIC/PRIVATE/DRAFT, `recurrence` `D|W|M`, `recurUntil`, `recurTz`, `rotatingHostIds`, `meta`, `hostId`,
    `communityId`), `Rsvp`, `EventCohost`, `EventOccurrenceOverride`, `EventUpdate`; `lib/events.server.ts`
    (`createEvent`, `updateEvent`, `canViewEvent`, the private rule in `canViewPrivateEvent`: "only the host and the
    people with an RSVP see it", `listEvents`, `rsvp`); UI `components/events/EventComposer.tsx`, `EventCard.tsx`,
    `RsvpButton.tsx`, `CohostsPanel.tsx`. (Validation: the private rule also admits invitees of the event's
    `AvailabilityPoll`; that stays.) Member listings go through `memberEventWhere`, which pins `kind: 'event'`, so a
    member game night would be invisible on every member listing unless that filter widens.
  - Game nights: `GAME_NIGHT_KIND`, `GameNightMeta` (`games`, `minutesPerGame`, `lobbyCodes`), `gameNightMeta`,
    `gameNightEventData` (`lib/calendar/event-model.ts`); the rotation maths `lib/competitive/game-night.ts`
    (`rotation`, `lastStart`); the admin-only endpoint `lib/competitive/api/game-night.server.ts` (POST and PATCH are
    `auth: 'admin'`); `components/competitive/GameNightBoard.tsx`; `sanitizeLobbyCode` (`lib/lobby-link.ts`).
  - Calendars: `lib/calendar/my-events.server.ts` (a member's events: those they have an Rsvp for) and the ICS feed.
  - No invite model exists anywhere for events.
- **Decisions:**
  - **Who hosts:** any member (owner USER, on their own calendar and profile events) and a community's moderators
    (owner COMMUNITY, the community's events tab) — the same people who can already create those events.
  - **A member game night** is an `Event` with `kind: 'game-night'`, `recurrence: 'W'`, the host's `recurTz`, and
    `GameNightMeta` (2–12 games from the existing `GAME_IDS`, 5–120 minutes each). It is created through `createEvent`
    with the new kind allowed for USER and COMMUNITY owners (today it forces `kind: 'event'`), so capacity, cohosts,
    reminders, updates, the calendar and the feed all apply.
  - **Lobby codes:** the host and cohosts post a code for a game while it is that game's slot ("Open lobby"), stored in
    `meta.lobbyCodes` through a member endpoint with the admin endpoint's sanitising; going and invited members see
    "Join" on the event card and `GameNightBoard`. Codes clear when the occurrence ends.
  - **Invites** (new `EventInvite`): the host or a cohost invites up to 50 people an event (`EVENT_INVITE_LIMIT`,
    "This event has invited as many people as it can.", param `max`, under `lockKey(tx, 'event-invite:<eventId>')`). An
    invitee must be a mutual follow of the inviter or a member of the event's community; blocks either way and banned
    members are refused (`FORBIDDEN`). Invites work for any member event (not only game nights) because a private event
    needs them.
  - **A private event is visible to the host, cohosts, people with an RSVP and invitees.** `canViewPrivateEvent` gains
    the invite check; every reader that lists private events goes through it (the list is held by a registry, below).
  - **Notice:** `event-invite` (`{{name}} invited you to {{event}}`), once per invite, through `createNotification`.
    Declining deletes the invite; RSVPing keeps it (the RSVP is the answer).
  - **Erasure:** invites sent or received by the erased member are deleted. **Export:** invites sent and received.

## Functional requirements

1. FR-1 Schema `EventInvite` (`id`, `eventId` → `Event` Cascade, `inviterId` → `User` `@relation("EventInviter")`,
   `inviteeId` → `User` `@relation("EventInvitee")`, `createdAt`; `@@unique([eventId, inviteeId])`,
   `@@index([inviteeId, createdAt(sort: Desc)])`; table `event_invite`) and `Event.invites`. Migration
   `20270125010100_s17_event_invites`.
2. FR-2 `lib/events/invites.server.ts` (`invite`, `uninvite`, `decline`, `listInvites`, `invitedEventIds`, erasure and
   export), `invites.ts` (pure eligibility), `invites-schema.ts`, `invites.contract.ts`; registered endpoints
   `lib/events/api/events.$id.invites.server.ts` (GET host, POST host/cohost, DELETE) and
   `lib/events/api/events.invites.mine.server.ts` (GET the viewer's pending invites; DELETE to decline).
3. FR-3 `lib/events.server.ts`: `createEvent` accepts `kind: 'game-night'` with its meta for USER and COMMUNITY owners;
   `canViewPrivateEvent` accepts invitees. `lib/events/game-night-lobby.server.ts` and
   `lib/events/api/events.$id.lobby.server.ts` (PATCH, host and cohosts).
4. FR-4 `lib/events/private-readers.ts`: `PRIVATE_EVENT_READ_PATHS` (path → the one-line evidence of how it applies the
   private rule) and `PRIVATE_EVENT_EXEMPT` (path → why it may skip it: admin-only). **The test derives the list, it does
   not trust it:** it scans every non-test `.ts` under `lib/`, `app/`, `server/` and `features/` for a read of the event
   table (`prisma.event.`, `tx.event.`, `db.event.` followed by `find`, `count`, `groupBy` or `aggregate`, a raw
   `"event"` table name, or an `include`/`select` of `event:` from `rsvp`, `eventInvite` or `eventUpdate`) and fails on
   any file in neither list. At validation (`28fdca9515`) that scan finds `lib/events.server.ts`,
   `lib/events/{cohosts,occurrences,updates,waitlist}.server.ts`, `lib/calendar/{my-events,feed,polls,office-hours}.server.ts`,
   `lib/competitive/game-night.server.ts`, `lib/competitive/api/game-night.server.ts`, `lib/schedule/grid.server.ts`,
   `lib/api/v1/events.server.ts`, `app/routes/api/events/$id/ics.ts`, `lib/communities/modlog.server.ts`,
   `lib/digest/assemble.server.ts` (through `rsvp`), and the admin-only `lib/admin/lookup.server.ts` and
   `lib/schedule/api/schedule.admin.server.ts` (exempt). Each listed reader calls `canViewEvent`, or reads only events
   the viewer hosts, co-hosts, RSVPed to or was invited to, or only `PUBLIC` rows; a test per reader holds it.
   (Verified absent, so nothing to filter: no event OG card in `lib/og/`, no events in `lib/search/`, no event pages in
   `lib/sitemap.ts`; the scan makes adding one without the rule a failing test.)
4a. FR-4a `memberEventWhere` (`lib/events.server.ts`) admits `kind in ['event', 'game-night']` for USER and COMMUNITY
   owners, so member game nights appear on profile and community event lists and `/calendar`; platform game nights
   (owner PLATFORM) keep their own board. Every caller of `memberEventWhere` is checked to render a game night (the
   card shows its games; nothing assumes `kind === 'event'`).
5. FR-5 `lib/calendar/my-events.server.ts` lists invited events (marked "Invited") so they reach `/calendar` and the ICS
   feed; `components/events/EventComposer.tsx` gains "Game night" (games and minutes per game); `InvitePanel.tsx` (new,
   person picker from `components/calendar/PersonPicker.tsx`); `EventCard.tsx` shows the current game and "Join".
6. FR-6 Notice, refusal code, erasure, export and the two `User` back-relations under their anchors.

## Non-functional requirements

- **Read paths:** a private event must never appear to someone who is not host, cohost, RSVPed or invited (or an
  invitee of its availability poll, the existing rule); the derived registry test and a test per reader hold it,
  including the ICS endpoint, `/api/v1/me/events` and the calendar feed. Invite and update notices go only to people
  who can view the event at send time.
- **Query shapes:** `@@unique([eventId, inviteeId])` makes a repeat invite a no-op (`upsert` or `createMany` with
  `skipDuplicates`); the invite list is `take: 50`.
- **Dates:** occurrence times render in UTC until mount, then the viewer's zone (`components/events/EventTime.tsx`).
- **Phones at 390 px:** the invite list's remove control wraps below a long name.

## Testing requirements

- Main suite `lib/events/__tests__/invites.test.ts` (`shapeChecked`, `assertJsonSafe`): eligibility (mutual follow,
  community member), blocks and bans refused, the cap under the lock, a private event visible to an invitee and not to
  a stranger, decline removes it, the notice once.
- Main suite `lib/events/__tests__/private-readers.test.ts` (the derived scan: a fixture file that reads
  `prisma.event.findMany` and is in neither list fails it).
- Main suite `lib/events/__tests__/member-game-night.test.ts`: create, lobby code posting only by host or cohost and only
  during the slot, cleared after.
- `lib/account/__tests__/event-invites-erasure.test.ts`; the notice and refusal catalogue tests; the calendar feed tests.

## Acceptance criteria

- [ ] A member creates a private weekly game night, invites three friends; each gets a notice and sees it on
  `/calendar`; a fourth member who was not invited cannot open it.
- [ ] During the night the host opens a lobby; invitees see "Join" with the code for the current game.
- [ ] A community moderator creates a public game night on the community's events tab.

## Out of scope

Automatic lobby creation, invite links, game nights on the platform grid (admin-only stays as it is).
