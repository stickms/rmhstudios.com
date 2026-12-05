# 07 — This week on the desk: weekly standings with friends

Surface: the daily desk (`/daily`), the following board gains a "This week" view — points for each day's solves this
week among the member's mutual follows — and Monday shows last week's winner. Wave 4. Namespace `desk-week`. The desk's
own tier.

**Who, how often, what before:** members who solve the daily puzzles with friends every day get a standing that lasts
the week; before, the friends board (`followingBoard`) was one day and one mode at a time, so a week of solving left no
result to compare.

## User story

As a daily desk player, I want a weekly table of my friends and me — who solved most, who finished first most — that
resets on Monday and remembers last week's winner, so that the daily habit adds up to something.

## Requirements elicitation

- **What exists (verified):**
  - `lib/daily-puzzles/following.server.ts`: `friendsAudience(viewerId)` (the viewer and mutual follows, hidden and
    blocked members removed), the mode order helper beside it,
    `followingBoard(…)` and `followingSummary(viewerId, dateKey)` — one day; the endpoints
    `lib/daily-puzzles/api/daily-puzzles.following.server.ts` and `daily-puzzles.following.summary.server.ts`; the UI
    `components/daily-puzzles/FollowingBoard.tsx` in `DailyPuzzlesHub.tsx`.
  - `DailyPuzzleScore` with `[gameMode, dateKey, score desc]`, `[gameMode, dateKey, moves asc]` and
    `[gameMode, dateKey, timeSeconds asc]`; day keys are `America/New_York` (`puzzleDayOf`).
  - Board privacy (`leaderboardHiddenUserIds()`), and each mode's ranking order in `lib/daily-puzzles/stats.ts` and the
    leaderboard route.
- **Decisions:**
  - **The week** is Monday to Sunday in desk day keys (the desk's own zone, so everyone's week is the same week).
  - **Points:** 1 for each mode solved each day (a `dnf` counts as solved only for Lights Out's existing rule: not
    counted), plus 1 for each mode-day the member finished first among the viewer's group by that mode's ranking order
    (ties all get the point). Standings: points, then solves, then name. The viewer is always included.
  - **The group** is `friendsAudience(viewerId)` as the daily friends board already uses it (the viewer and their mutual
    follows, board-hidden members and blocks either way already removed), with banned members removed by the same
    `listedWhere` rule `followingBoard` applies.
  - **Last week:** on any day the view shows last week's top line ("Last week: Ana, 31 points") from the same function
    for the previous week; nothing is stored.
  - **One query per week:** all scores for the group's ids, the week's 7 day keys and every mode, read in one
    `findMany` (bounded by ids × 7 × modes, with a `// bounded:` note), ranked in memory.
  - **Endpoint:** private, `?week=YYYY-MM-DD` (a Monday; default the current week; only the current and previous 8
    weeks), cached per viewer for 60 s through `lib/cached.server.ts`.

## Functional requirements

1. FR-1 `lib/daily-puzzles/week.ts` (pure: week keys from a day key, points, first-place per mode by each mode's order,
   standings) and `week.server.ts` (`weekStandings(viewerId, monday)`).
2. FR-2 Registered endpoint `lib/daily-puzzles/api/daily-puzzles.following.week.server.ts` (private) and its contract in
   `lib/daily-puzzles/following.contract.ts`.
3. FR-3 `FollowingBoard.tsx` gains a Today / This week switch (`components/ui/tabs.tsx` if the desk already uses the
   site primitives, otherwise the desk's existing switch), a standings list and the last-week line.
4. FR-4 `BOARD_PRIVACY_READ_PATHS` gains `week.server.ts` under the anchor.

## Non-functional requirements

- **Modes added later** (04's nonogram merges in wave 2) count automatically: the week reads `DESK_MODES`.
- **Query shapes:** `timeSeconds`, `moves` and `dnf` are optional columns; nothing orders `nulls` on a required column.
- **Phones at 390 px:** a standing row is place, name (truncating), points; solves move under the name.
- **Dates:** the week label is a day key, formatted in UTC until mount.

## Testing requirements

- Product suite `lib/daily-puzzles/__tests__/week.product.test.ts`: week keys across a month and year end, points,
  ties for first, each mode's order (score, moves, time).
- Main suite `lib/daily-puzzles/__tests__/week.test.ts` (`shapeChecked`, `assertJsonSafe`): the group (hidden, banned,
  blocked removed; the viewer kept), the 8-week window, last week's line.
- `components/daily-puzzles/__tests__/` render test of the standings at 390 px markup; `style-tiers.test.ts`.

## Acceptance criteria

- [ ] A member who follows four friends sees a "This week" table that changes as each solves today's puzzles.
- [ ] On Monday the table starts empty and shows last week's winner.
- [ ] A friend who hid themselves from boards does not appear.

## Out of scope

Global weekly boards, notifications about standings, prizes.
