# 17 — Streaks with friends on the daily desk

Surface: the daily desk (`/daily`): a "Streaks with friends" list beside the friends board — for each mutual follow,
the number of days in a row you have both solved the desk, the best you ever reached together, and whether today's
day is still open ("Ana solved today — your turn"). Wave 7. Namespace `desk-streaks`. The desk's own tier (as the
other modes).

**Who, how often, what before:** members who solve the daily desk every morning alongside friends; before, a streak was
only ever your own (`stats.ts` `streaks`), and the friends board (`followingBoard`) and 07's weekly standing compare
scores, so two friends who both kept the habit had nothing that was *shared* — the thing that makes a daily habit stick
between two people.

This replaces the design pass's "RMHBox in the developer API" (validation, 2026-12-06): a bot-facing read of a member's
own matches was judged plumbing with a narrow audience, and it met the open RMHBox history-privacy decision.

## User story

As a desk player, I want to see "You and Ana: 23 days" and "Sam solved today — keep your 9-day streak", so that solving
the desk is something my friends and I keep going together.

## Requirements elicitation

- **What exists (verified at `28fdca9515`):**
  - `DailyPuzzleScore` (`prisma/schema/games.prisma`: `userId`, `gameMode`, `dateKey`, `dnf`; unique
    `userId_gameMode_dateKey`), written only by `lib/daily-puzzles/api/daily-puzzles.score.server.ts` (three `create`
    paths; future day keys refused against `puzzleDayOf(Date.now())`).
  - What a solve is: `lib/daily-puzzles/stats.ts` (a finished run; a Lights Out or Globeset `dnf` is played, not
    solved), day keys in `America/New_York` (`puzzleDayOf`), consecutive days by key arithmetic (`addDays`,
    `lib/calendar/tz.ts`).
  - Friends: `friendsAudience(viewerId)` (`lib/daily-puzzles/following.server.ts` at validation; 18 moves it to
    `lib/game/friends-audience.server.ts` in wave 6 and keeps a re-export): the viewer and their mutual follows, minus
    board-hidden members and blocks either way; `listedWhere` removes banned members.
  - The desk UI: `components/daily-puzzles/DailyPuzzlesHub.tsx`, `FollowingBoard.tsx` (07 adds its week view in wave
    4), `ModeStreakNote.tsx`.
- **Decisions:**
  - **A shared day** is a desk day key on which both members solved at least one mode **on that day** (a score whose
    `dateKey` is the current desk day when it is submitted). Past days played later, inside the desk's past-days
    window, keep counting for the member's own stats but never for a shared streak, so a streak cannot be backfilled.
  - **Stored, incrementally** (a read-time computation over every friend's year of scores is too heavy): one row per
    pair, `DeskFriendStreak` (`userLowId`, `userHighId` — the two ids in sorted order — `current`, `best`, `lastDay`,
    `startedDay`, `updatedAt`). When a member's first solve of the current day commits, the score endpoint (after its
    own write, outside its transaction) calls `recordSharedDay(userId, day)`: it reads which of the member's
    `friendsAudience` solved `day` (one bounded `findMany` with `distinct`), then upserts each pair in **one** SQL
    statement (`INSERT … ON CONFLICT ("userLowId", "userHighId") DO UPDATE`) whose update is: unchanged when `lastDay`
    is already `day`; `current + 1` when `lastDay` is the day before; otherwise 1 — with `best = GREATEST(best,
    current)`. It is idempotent, and because each member runs it after their own commit, the later of two members
    always sees the earlier one's solve, so a shared day is never missed.
  - **A streak is alive** when `lastDay` is today or yesterday; a dead pair shows only its best (in "Best together",
    collapsed). Today's state per friend: "Both solved", "Ana solved — your turn", "You solved — waiting on Ana",
    "Neither yet" (from today's solves of the audience, the same read).
  - **Who is listed:** only the viewer's current `friendsAudience` with banned members removed (so an unfollow, a block
    or a board hide removes the pair from view at once; the row stays and simply stops growing). Top 30 by current
    streak, then best.
  - **Milestones:** reaching 7, 30, 100 and 365 shared days sends each member one notice `desk-streak-milestone`
    (`You and {{name}}: {{days}} days in a row on the desk`), in the `social` category, sent from `recordSharedDay`
    after the upsert when `current` lands exactly on a milestone (the statement returns the new `current`), deduplicated
    by the notice key (`desk-streak:<low>:<high>:<days>`).
  - **Erasure:** every pair row with the erased member on either side is deleted. **Export:** the member's pairs
    (the other member's handle at export time, current, best, last day).

## Functional requirements

1. FR-1 Schema `DeskFriendStreak` (`userLowId` → `User` `@relation("DeskFriendStreakLow")` Cascade, `userHighId` →
   `User` `@relation("DeskFriendStreakHigh")` Cascade, `current Int`, `best Int`, `lastDay String @db.VarChar(10)`,
   `startedDay String @db.VarChar(10)`, `updatedAt DateTime @updatedAt`; `@@id([userLowId, userHighId])`,
   `@@index([userHighId])`; table `desk_friend_streak`). Migration `20270125070100_s17_desk_friend_streaks`.
2. FR-2 `lib/daily-puzzles/friend-streaks.ts` (pure: pair key ordering, the update rule mirrored for tests, alive and
   today states, milestones, list order) and `friend-streaks.server.ts` (`recordSharedDay`, `friendStreaks(viewerId)`,
   erasure and export functions).
3. FR-3 `lib/daily-puzzles/api/daily-puzzles.score.server.ts` calls `recordSharedDay` after a first solve of the
   current day commits (never for a past day, a `dnf` that is not a solve, or a guest), best-effort: a failure is
   logged and never fails the score.
4. FR-4 Registered endpoint `lib/daily-puzzles/api/daily-puzzles.friend-streaks.server.ts` (GET, `auth: 'required'`,
   `rateLimit: 'read'`, no cache policy: viewer-specific) with its contract in
   `lib/daily-puzzles/friend-streaks.contract.ts`.
5. FR-5 UI `components/daily-puzzles/FriendStreaks.tsx` (lazy) on the desk hub beside the friends board: rows of name
   (truncating), current days, today's state; "Best together" collapsed below; empty state "Solve the desk on the same
   day as a friend to start a streak." Signed-out visitors do not see it.
6. FR-6 The notice, erasure, export, the two `User` back-relations, `BOARD_PRIVACY_READ_PATHS` and the user-text line,
   each under its Wave 0 anchor.

## Non-functional requirements

- **Cost:** the write path is one bounded `findMany` (audience ≤ the follow cap, with a `// bounded:` note) and one
  statement per first solve of a day; the read is one `findMany` over the viewer's pairs (`take: 200`) and today's
  solves of the audience.
- **Raw SQL names:** `desk_friend_streak`, `"userLowId"`, `"userHighId"`, `"current"`, `"best"`, `"lastDay"`,
  `"startedDay"`, `"updatedAt"`; a test asserts the statement text.
- **Query shapes:** `dnf` is optional on `DailyPuzzleScore`; the pair columns are required.
- **Phones at 390 px:** a row is name (truncating) and days; the today state moves under the name.

## Testing requirements

- Product suite `lib/daily-puzzles/__tests__/friend-streaks.product.test.ts`: the update rule (same day, next day, a
  gap, best kept), alive and today states, milestones exactly once, ordering.
- Main suite `lib/daily-puzzles/__tests__/friend-streaks.test.ts` (`shapeChecked`, `assertJsonSafe`): only same-day
  solves count (a past day never does); a `dnf` Lights Out is not a solve; the pair key is ordered; the SQL text; the
  listed pairs follow the current audience (an unfollowed, blocked, hidden or banned friend is not listed); the
  milestone notice once; the score endpoint survives a failure of `recordSharedDay`.
- `lib/account/__tests__/desk-streaks-erasure.test.ts`; the notice catalogue and label tests; the board-privacy
  registry test.

## Acceptance criteria

- [ ] Two mutual follows who both solve the desk three days running each see "3 days" with the other.
- [ ] A friend who solved today shows "your turn" until the viewer solves.
- [ ] Missing a day resets the streak to the next shared day; the best stays.
- [ ] Erasing an account removes every pair it was in.

## Out of scope

Streak freezes, streaks for one mode, group streaks of more than two, streak notices other than the four milestones.
