# 18 — Friends boards for the arcade's daily run and shared seeds

Surface: the arcade's run panel (`/arcade`, `components/arcade/RunPanel.tsx`, `DailyMutatorSection.tsx`) gains an
"Everyone / Friends" switch on the daily board and on a seed's board. Wave 6. Namespace `arcade-friends`. Site tier.

**Who, how often, what before:** members who play the arcade's daily run each day see how they did against their
friends, not only against the top 25 strangers; before, `getDailyBoard` and `getSeedBoard` were global only, so a
member outside the top 25 never saw a friend's score.

## User story

As a member who plays the daily run with friends, I want a friends view of today's board — all my mutual follows who
played, ranked — so that I can see who beat whom.

## Requirements elicitation

- **What exists (verified):**
  - `lib/arcade/runs.server.ts`: `board(kind, gameId, key, limit)`, `getDailyBoard(day, gameId)` (25 rows),
    `getSeedBoard(gameId, seedKey)` (10 rows), `getMyDaily`; `ArcadeSeedRun` with
    `@@index([kind, gameId, seedKey, score(sort: Desc)])`; endpoints `lib/arcade/api/arcade.daily.server.ts`,
    `arcade.runs.server.ts`; the arcade contract `lib/arcade/arcade.contract.ts`, client queries
    `lib/arcade/daily.queries.ts`.
  - The desk's friends audience: `friendsAudience(viewerId)` (`lib/daily-puzzles/following.server.ts`: the viewer and
    mutual follows, board-hidden and blocked members removed) — the same definition of "friends" the desk uses.
  - Arcade rivals (`ArcadeRival`, `lib/arcade/rivals.server.ts`) notify a member when passed; unchanged.
  - 09 (wave 3) adds Cursed Logic and Signal Forge to the seeded games; the friends board covers them through the lists.
- **Decisions:**
  - **Friends** are `friendsAudience(viewerId)` (moved to `lib/game/friends-audience.server.ts` and re-exported from its
    old place, so both features use one definition; banned members removed as the desk's `listedWhere` does).
  - **The friends board** lists every friend with a finished run for that key (at most 100), ranked like the global
    board, with the viewer included; one query on the existing index plus `userId: { in: audience }`.
  - **Private and uncached** (member-specific); the global board keeps its cache.
  - **Empty state:** "None of your friends has played this yet." with the seed link to share.

## Functional requirements

1. FR-1 `lib/game/friends-audience.server.ts` (moved `friendsAudience`; `lib/daily-puzzles/following.server.ts`
   re-exports it with a plain `export { friendsAudience } from …` of a value, no inline type re-export).
2. FR-2 `lib/arcade/runs.server.ts`: `getFriendsBoard(viewerId, kind, gameId, key)`.
3. FR-3 The daily and seed endpoints take `scope=friends` (zod enum `everyone|friends`, default `everyone`); friends
   requires a session.
4. FR-4 UI: the switch (`components/ui/tabs.tsx`) in `RunPanel.tsx` and `DailyMutatorSection.tsx`, signed-out members
   see only Everyone.
5. FR-5 `BOARD_PRIVACY_READ_PATHS` gains `lib/arcade/runs.server.ts`'s friends path under the anchor (the module may
   already be listed; then the test's evidence line is updated).

## Non-functional requirements

- **Client build:** this feature moves an export between `*.server.ts` modules; run the client build
  (`lib/__tests__/server-stub-exports.test.ts` and the build).
- **Query shapes:** `score` and `finishedAt` are optional on `ArcadeSeedRun`; the board filters `finishedAt: { not: null }`
  (allowed on an optional column) and orders `score desc` with the existing index.
- **Phones at 390 px:** names truncate; scores are `t-meta` at the row's end.

## Testing requirements

- Main suite `lib/arcade/__tests__/friends-board.test.ts` (`shapeChecked`, `assertJsonSafe`): friends only, the viewer
  included, hidden, blocked and banned removed, unfinished runs excluded, the 100 cap.
- The desk's following tests still pass after the move (`lib/daily-puzzles/__tests__/`).
- `lib/__tests__/server-stub-exports.test.ts`, `api-cache-policy.test.ts`, the board-privacy test.

## Acceptance criteria

- [ ] A member switches the daily board to Friends and sees every friend who played today, ranked.
- [ ] A shared seed's board in Friends shows the friend who sent it.
- [ ] Signed out, only Everyone is offered.

## Out of scope

Friends boards for other games' leaderboards, notifications about friends' scores.
