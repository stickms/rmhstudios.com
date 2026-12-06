# 20 — Study circles in RMHStudy

Surface: RMHStudy (`/rmhstudy`), the landing and the focus history gain "Circles": a small group of friends (2–8) who see
each other's focus minutes this week against their own weekly goals, the circle's week ("4 of 6 met their goal"), the
last eight weeks, and a nudge when the week closes. Wave 5. Namespace `study-circles`. App tier (L8) in RMHStudy.

**Who, how often, what before:** members who study with friends — a class, a revision group, a writing group — and set a
weekly focus goal; before, a weekly goal (`RmhStudyProfile.weeklyGoalMinutes`, `components/rmhstudy/FocusGoal.tsx`) was
private to its owner and the only shared study was a live room or a one-off study-buddy match (`StudyBuddyMatch`), so a
group had no way to hold each other to a week.

This replaces the design pass's "Sprint 15's open follow-ups" (validation, 2026-12-06): a data-loss fix in The House and
a report path for chart reviews are real but are hardening, not a feature a member notices and uses weekly. Both are
kept as owner follow-ups in the README.

## User story

As a student, I want a circle with my three revision friends where each of us sees "Ana 340 / 300 min, Sam 120 / 240 min"
this week and whether we all made it, so that we keep each other studying. As a member of the circle, I want a short
note on Monday saying how last week went.

## Requirements elicitation

- **What exists (verified at `28fdca9515`):**
  - `RmhStudyProfile` (`prisma/schema/rmhstudy.prisma`: `userId`, `weeklyGoalMinutes` 30–3,000 or null, `timeZone`)
    and `RmhStudySession` (`userId`, `focusTimeMs`, `startedAt`, `endedAt`; `@@index([userId, startedAt desc])`).
  - The focus history: `lib/rmhstudy/history.server.ts` (`getFocusHistory`: a raw per-day query on `rmhstudy_session`
    with the zone as a bound value, `setWeeklyGoal`), `lib/rmhstudy/history.ts` (`weekBounds`, `weekFrom`,
    `weekTotal`, `GOAL_MIN_MINUTES`, `GOAL_MAX_MINUTES`); endpoints `lib/rmhstudy/api/rmhstudy.goal.server.ts`,
    `rmhstudy.history.server.ts`; UI `components/rmhstudy/RmhStudyLanding.tsx`, `FocusHistory.tsx`, `FocusGoal.tsx`;
    routes `app/routes/rmhstudy/index.tsx` and `history.tsx` (full-screen app tier).
  - Mutual-follow eligibility and block and ban refusals: 10 (wave 1) adds them for event invites in
    `lib/events/invites.ts` and `invites.server.ts`; this feature calls the same functions rather than restating them.
  - No group, circle or shared-goal model exists for RMHStudy.
- **Decisions:**
  - **A circle** has a name (2–40 characters, member text), an owner, a week start day (Monday by default, the owner's
    choice of Monday or Sunday as `FocusHistory` already offers) and a zone (the owner's `RmhStudyProfile.timeZone`,
    else UTC, fixed at creation so the circle's week is the same week for everyone).
  - **Members:** 2–8 including the owner; a member is in at most 10 circles. The owner invites mutual follows (10's
    eligibility: blocks either way and banned members refused); an invitee accepts or declines; pending invites count
    toward the 8. Any member can leave; the owner can remove a member; when the owner leaves, the longest-standing
    member becomes owner, and a circle left with one member is deleted. Caps run under
    `lockKey(tx, 'study-circle:<circleId>')`; the refusal is the new code `STUDY_CIRCLE_FULL` ("This circle is
    full.", param `max`).
  - **The week view:** each member's focus minutes in the circle's current week (sessions bucketed on `startedAt` in the
    circle's zone, the history's own rule) beside their weekly goal; a member with no goal shows minutes only and is not
    counted for "met". The circle line: how many of the members with a goal met it. Members are ordered by progress
    toward their goal, then minutes.
  - **History:** the last 8 weeks: per week, how many met their goal and the circle's total minutes; one raw aggregate
    over at most 8 members × 8 weeks.
  - **Monday note:** on the first open of RMHStudy in a new week, a member sees last week's line for each circle
    ("Revision group: 3 of 4 met their goal") in the landing, computed on read — no job and no notice, so nothing
    is sent to a member who did not open the app.
  - **Notices:** `study-circle-invite` (`{{name}} invited you to the study circle {{circle}}`) to the invitee, once per
    invite, through `createNotification`.
  - **Privacy:** a member's minutes are shown only to the members of circles they joined (accepting an invite is the
    consent); invitees see the circle's name and members' names only, not minutes, until they accept. Leaving removes
    the member from every view at once.
  - **Restrictions:** the circle name is member text others read: creating or renaming a circle is a registered
    restriction writer (`RESTRICTION_WRITERS`, `MEMBER_TEXT_MODELS`) refused under a `comment` timeout
    (`FEATURE_RESTRICTED_UNTIL`). Names render with `dir="auto"`.
  - **Erasure:** the erased member's memberships and invites are deleted, circles they own pass to the longest-standing
    member (or are deleted when no other member is left). **Export:** the circles the member belongs to (name, joined
    date, owner or member) and their pending invites.

## Functional requirements

1. FR-1 Schema `StudyCircle` (`id`, `name` VarChar(40), `ownerId` → `User` `@relation("StudyCircleOwner")`,
   `weekStart Int` (1 Monday, 0 Sunday), `timeZone` VarChar(40), `createdAt`; `@@index([ownerId])`; table
   `study_circle`) and `StudyCircleMember` (`circleId` → `StudyCircle` Cascade, `userId` → `User`
   `@relation("StudyCircleMembership")` Cascade, `status` VarChar(8) `invited|member`, `invitedById String?`,
   `joinedAt DateTime?`, `createdAt`; `@@id([circleId, userId])`, `@@index([userId, status])`; table
   `study_circle_member`). Migration `20270125050100_s17_study_circles` (two new tables with their indexes).
2. FR-2 `lib/rmhstudy/circles.ts` (pure: caps, ownership hand-over, week bucketing reuse of `weekBounds`, "met" counting,
   ordering), `circles.server.ts` (`createCircle`, `renameCircle`, `inviteToCircle`, `answerInvite`, `leaveCircle`,
   `removeMember`, `circleWeek`, `circleHistory`, `myCircles`, erasure and export), `circles-schema.ts`,
   `circles.contract.ts`.
3. FR-3 Registered endpoints `lib/rmhstudy/api/rmhstudy.circles.server.ts` (GET mine with pending invites, POST create),
   `rmhstudy.circles.$id.server.ts` (GET the week and history for members; PATCH rename, owner; DELETE leave),
   `rmhstudy.circles.$id.members.server.ts` (POST invite, owner; DELETE remove, owner),
   `rmhstudy.circles.invites.$id.server.ts` (POST accept or decline); all `implement()`, private, uncached,
   `rateLimit: 'write'` on writes.
4. FR-4 UI `components/rmhstudy/StudyCircles.tsx` (lazy) on `RmhStudyLanding.tsx` ("Circles": the Monday lines, each
   circle's week, pending invites) and `components/rmhstudy/CircleDialog.tsx` (create, rename, invite with
   `components/calendar/PersonPicker.tsx`, leave), in RMHStudy's own look (`rmhstudy.css`, L8).
5. FR-5 The notice, refusal code, restriction writer, erasure, export, the two `User` back-relations and the user-text
   line, each under its Wave 0 anchor; `lib/account/erasure-registry.ts` gains both models.

## Non-functional requirements

- **Raw SQL names:** `rmhstudy_session`, `"userId"`, `"focusTimeMs"`, `"startedAt"`; the zone passed as a bound value,
  never SQL text (the history's rule); a test asserts the statement.
- **Bounded:** at most 8 members a circle and 10 circles a member; the week read is one aggregate for ≤ 8 user ids; the
  history one aggregate over 8 weeks.
- **Query shapes:** `invitedById`, `joinedAt` and `weeklyGoalMinutes` are optional (null comparisons allowed).
- **Phones at 390 px:** a member row is name (truncating) and "minutes / goal"; the bar sits under it.
- **Dates** formatted in UTC until mount.

## Testing requirements

- Product suite `lib/rmhstudy/__tests__/circles.product.test.ts`: week bucketing across a DST change in the circle's
  zone, "met" counting with and without goals, ordering, the ownership hand-over.
- Main suite `lib/rmhstudy/__tests__/circles.test.ts` (`shapeChecked`, `assertJsonSafe`): only mutual follows invited;
  blocks and bans refused; the 8 cap under the lock with two concurrent invites; the 10-circle cap; an invitee cannot
  see minutes; a member who left sees nothing; the timeout refusal; the SQL text.
- `lib/account/__tests__/study-circles-erasure.test.ts` (copy `study-erasure.test.ts`): ownership passes on, a lone
  circle is deleted.
- The notice and refusal catalogue tests, `restriction-paths.test.ts`, `erasure-coverage.test.ts`.

## Acceptance criteria

- [ ] A member creates a circle and invites three mutual follows; each gets a notice, accepts, and sees everyone's
      minutes against their goals for this week.
- [ ] The circle line counts who met their goal; the last eight weeks are listed.
- [ ] A member who leaves disappears from the circle at once; an owner who leaves hands the circle on.
- [ ] Erasing an account removes its memberships and hands its circles on.

## Out of scope

Circle chat, shared decks inside a circle, a circle-wide goal separate from members' own, notices other than the invite.
