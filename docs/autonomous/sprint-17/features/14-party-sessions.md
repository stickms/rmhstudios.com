# 14 — Schedule the party's next session

Surface: RMHCharacters (`/rmhcharacters`), the party view gains "Next session": the GM sets a date (once or weekly), every
member is invited and can answer going or not, and the session appears on their `/calendar` and calendar feed. Wave 4.
Namespace `party-sessions`. App tier (L8) in RMHCharacters; the calendar entry is site tier.

**Who, how often, what before:** a GM and players who meet every week for a campaign see the next session on the party
and on their calendars; before, a party had no date at all, so groups scheduled in chat and the site's own calendar knew
nothing about the game.

## User story

As a GM, I want to set "every Thursday at 7 pm" on my party so my players get it on their calendars and I can see who is
coming. As a player, I want to say "can't make it this week" without leaving the party.

## Requirements elicitation

- **What exists (verified):**
  - `RmhCharacterParty` and `RmhCharacterPartyMember` (`prisma/schema/rmhcharacters.prisma`); `joinParty`,
    `leaveParty`, `removeMember`, `deleteParty`, `getParty` in `features/rmhcharacters/engine/party.server.ts`; the
    party UI `features/rmhcharacters/ui/PartyView.tsx`.
  - Events: `createEvent`, `updateEvent`, `cancelEvent`, `rsvp`, `unrsvp`, `canViewEvent` (`lib/events.server.ts`);
    per-occurrence answers (`Rsvp.occurrenceAt`, `everyTime`), overrides (`EventOccurrenceOverride`,
    `lib/events/occurrences.server.ts`), reminders (`runEventReminder`), the calendar (`lib/calendar/my-events.server.ts`,
    `feed-entries.ts`, the kinds in `lib/calendar/event-model.ts`).
  - 10 `game-nights` (wave 1) adds `EventInvite` and makes a private event visible to invitees
    (`lib/events/invites.server.ts`).
- **Decisions:**
  - **A session is an `Event`:** owner USER, `hostId` the GM, `kind: 'party-session'` (a new kind constant
    `PARTY_SESSION_KIND` beside `GAME_NIGHT_KIND`), `visibility: 'PRIVATE'`, `meta: { partyId }`, `href` the party's page,
    optional weekly recurrence in the GM's zone. The party points at it with `RmhCharacterParty.sessionEventId`. One
    session series a party; changing the time is `updateEvent`, ending it is `cancelEvent`.
  - **Invites follow the roster:** scheduling invites every member (10's `invite`, bypassing the follow rule because the
    party is the relation — a party-session invite is allowed when the invitee is a member of the event's party);
    `joinParty` invites a new member; `leaveParty` and `removeMember` uninvite and remove their RSVPs to future
    occurrences; `deleteParty` cancels the event.
  - **Answers:** "Going" / "Not going" per occurrence or "every time", through the existing `rsvp` (the occurrence model
    already supports both). The party view shows the next occurrence with who answered what.
  - **Notice:** `party-session-scheduled` (`{{party}}: next session {{when}}`) to members when a session is first
    scheduled or its time changes (`{{when}}` is an ISO instant the notice preview formats in the reader's zone, as other
    time notices do). Event reminders work as for any event.
  - **Only the GM schedules;** a GM under an event-writing restriction is refused by `createEvent`'s existing check.
  - **Erasure:** sessions are events hosted by the GM (existing event erasure); `sessionEventId` is nulled with the
    party. **Export:** covered by the existing events and RSVPs export.

## Functional requirements

1. FR-1 Schema `RmhCharacterParty.sessionEventId String? @db.VarChar(40)` (no index: read from the party row).
   Migration `20270125040100_s17_party_sessions`.
2. FR-2 `features/rmhcharacters/engine/sessions.server.ts` (`scheduleSession`, `rescheduleSession`, `endSession`,
   `sessionView`, the roster hooks) and `sessions.ts` (pure), `sessions.contract.ts`; registered endpoint
   `features/rmhcharacters/api/rmhcharacters.parties.$id.session.server.ts` (GET members, PUT/DELETE GM).
3. FR-3 Hooks in `joinParty`, `leaveParty`, `removeMember`, `deleteParty`.
4. FR-4 `lib/calendar/event-model.ts` `PARTY_SESSION_KIND`; `feed-entries.ts` gives it a UID prefix (`party-session-…`);
   `lib/events/invites.ts` allows a party-session invite to a party member.
5. FR-5 UI `features/rmhcharacters/ui/NextSession.tsx` in `PartyView.tsx` (GM: set, change, end; member: answer).

## Non-functional requirements

- **Consistency:** schedule and invites in one transaction; notices after it.
- **Dates:** formatted in UTC until mount, then the viewer's zone; the GM picks a wall time in their zone
  (`lib/calendar/tz.ts`).
- **Phones at 390 px:** the answer buttons wrap below the date.

## Testing requirements

- Main suite `features/rmhcharacters/engine/__tests__/sessions.test.ts` (`shapeChecked`, `assertJsonSafe`): only the
  GM schedules; members invited; a new member invited on join; a leaving member uninvited with future RSVPs removed;
  deleting the party cancels the event; a non-member cannot read the session.
- Product suite `sessions.product.test.ts`: weekly wall time across DST.
- The calendar feed and private-reader tests (10's registry), the notice catalogue test.

## Acceptance criteria

- [ ] A GM sets a weekly session; every player gets a notice and sees it on `/calendar`.
- [ ] A player answers "Not going" for one week and stays going for the rest.
- [ ] A player removed from the party no longer sees the session.

## Out of scope

Finding a time with a poll (the availability polls can be used separately), session notes (02's journal), multiple
session series per party.
