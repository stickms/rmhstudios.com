# 03 — A board for every Slice It chart

Surface: Slice It (`/slice-it`), the song details panel's chart rows open a chart's board: the best run per player on
that chart, the viewer's own place, and a link to each run's replay. Wave 1. Namespace `chart-boards`. App tier (L8).

**Who, how often, what before:** Slice It players who come back to a song every week to beat a friend's score see who
holds each chart; before, the only board was per song and difficulty (`SongLeaderboard`), so community charts of one
song shared one board and a player could not see who was best on the chart they actually played.

## User story

As a Slice It player, I want to open a chart and see the top runs on exactly that chart — and where I stand — so that I
know what to beat and can watch the best run's replay.

## Requirements elicitation

- **What exists (verified):**
  - `prisma/schema/games/slice-it.prisma`: `SliceRun` (`id BigInt`, `userId`, `songId`, `chartId String? @db.Uuid`,
    `chartHash Char(64)?`, `score`, `accuracy`, `maxCombo`, `difficulty`, `modPool`, `modifiers`, `multiplayer`,
    `cleared`, `suspicion`, `createdAt`; indexes include `[chartId, createdAt desc]`), `Chart` (`id Uuid`, `chartHash`,
    `difficulty`, `authorId`), `SongLeaderboard` (the song board, by `chartHash`, `difficulty` and `modPool`),
    `GameReplay` (replays, linked from runs).
  - `features/slice-it/engine/pools.ts` (which `modPool` values are ranked), `verify.server.ts` and
    `ranking.server.ts` (what the song board excludes: unverified and suspicious runs), `library.server.ts`,
    `features/slice-it/ui/SongDetailsPanel.tsx`, `Leaderboard.tsx`, `ReplayViewer.tsx`;
    `features/slice-it/api/slice-it.leaderboard.server.ts` (the song board's endpoint and its cache policy).
  - Sprints 13 and 14 rejected a per-chart board as "a design of its own"; this is that design.
  - Board privacy: `leaderboardHiddenUserIds()` (`lib/game/leaderboard-privacy.server.ts`) and
    `BOARD_PRIVACY_READ_PATHS` (`lib/game/leaderboard-privacy.ts`).
- **Decisions:**
  - **Which runs count:** runs on the chart's **current** `chartHash` only (an edited chart is a new board; the panel says
    how many runs were on earlier revisions), cleared, single-player, in a ranked `modPool` by the same rule the song
    board uses, and not excluded by the song board's suspicion rule. One row per player: their best score (ties broken
    by accuracy, then the earlier run).
  - **Shape:** top 50 plus the viewer's own best and place if they are outside it. Names through the existing name
    batch; banned and board-hidden players are left out of the shared answer (their place is not counted), as the song
    board does.
  - **Blocks without breaking the cache (validation fix):** the cached public answer cannot know the viewer, so it
    carries each row's `handle` and the private "me" answer also returns `hiddenHandles`: the handles among the 50 the
    viewer has blocked or is blocked by (one `UserBlock` read over at most 50 ids). The client drops those rows and
    renumbers the places it shows; the viewer's own place is computed on the server over the same exclusions. A test
    pins that a blocked player is absent from what the viewer sees and that no viewer data enters the cached answer.
  - **Endpoints:** a public GET for the top 50 (`cache:` a short public preset, `liveList`) and a private GET for the
    viewer's own row and `hiddenHandles` (`private`, uncached), so the public answer is cacheable.
  - **Query:** a `DISTINCT ON ("userId")` raw query over `slice_run` for one `chartId` and hash, ordered by score; it is
    backed by a new index `slice_run_chartId_score_idx` on `("chartId", "score" DESC)`, built `CONCURRENTLY` in its own
    migration with an `_ensure_valid` follow-up (`20270125010300_s17_slice_run_chart_score_index`,
    `20270125010301_s17_slice_run_chart_score_index_ensure_valid`).
  - **Replays:** a row links to its run's replay when one exists and the replay is visible under the replay's own
    rules (`slice-it.replay.$id.server.ts`).

## Functional requirements

1. FR-1 `features/slice-it/engine/chart-board.server.ts` (`chartBoard(chartId)`, `myChartRow(chartId, userId)`) and
   `chart-board.ts` (pure: tie-breaking, place counting after exclusions).
2. FR-2 Registered endpoints `features/slice-it/api/slice-it.charts.$id.board.server.ts` (public, cached) and
   `slice-it.charts.$id.board.me.server.ts` (private); contracts in `features/slice-it/engine/chart-board.contract.ts`.
3. FR-3 UI `features/slice-it/ui/ChartBoard.tsx`, opened from each chart row in `SongDetailsPanel.tsx`; rows show place,
   name, score, accuracy and a replay button; the viewer's own row is pinned below the list when outside it.
4. FR-4 The schema's `@@index([chartId, score(sort: Desc)])` and the two migrations.
5. FR-5 `BOARD_PRIVACY_READ_PATHS` gains both modules under the Wave 0 anchor.

## Non-functional requirements

- **Raw SQL names:** `slice_run`, `"chartId"`, `"chartHash"`, `"userId"`, `"score"`, `"accuracy"`, `"cleared"`,
  `"multiplayer"`, `"modPool"`, `"createdAt"`; `id` is `bigint` and is sent as a string; a test asserts the SQL text.
- **Bounded:** one chart, 50 rows; the exclusion set comes from the cached hidden-user set and the viewer's blocks.
- **Island:** Slice It is an island (`features/slice-it/feature.ts`); `api()` from handlers, no React Query.
- **Phones at 390 px:** names truncate; the replay button stays on the row's right edge.

## Testing requirements

- Main suite `features/slice-it/engine/__tests__/chart-board.test.ts` (`shapeChecked`, `assertJsonSafe`): runs on an
  older hash excluded; one row per player; unranked pools, multiplayer, uncleared and suspicious runs excluded; hidden,
  blocked and banned players left out; the viewer's row outside the top 50; `BigInt` ids as strings; the SQL text.
- Product suite `chart-board.product.test.ts`: tie-breaking.
- `lib/__tests__/migration-safety.test.ts` (the concurrent index alone in its migration), `api-cache-policy.test.ts`,
  the board-privacy registry test (`lib/game/__tests__/leaderboard-privacy.test.ts`).

## Acceptance criteria

- [ ] Opening a chart lists the best run per player on that chart, and a player sees their own place.
- [ ] A chart edited after runs were played starts a new board and says how many runs were on earlier versions.
- [ ] A player who hid themselves from boards is not listed for anyone; a player blocked either way is not shown to
  the viewer, and the public cached answer is the same for every viewer.

## Out of scope

Per-modifier boards, a friends filter on chart boards, chart boards in the developer API.
