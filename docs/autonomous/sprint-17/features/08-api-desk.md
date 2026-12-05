# 08 — The daily desk in the developer API

Surface: the public developer API (`/api/v1/**`, `/developer`): today's desk, a day's board per mode, and the
member's own results and streaks under a new scope. Wave 5. Namespace: none (the API's English docs). Site tier
(developer docs only).

**Who, how often, what before:** members who build Discord bots and dashboards for their friends post the day's desk
results every day; before, the API covered Slice It, notifications, homes and more but not the daily puzzles, so bots
scraped pages or asked members to paste share text.

## User story

As a member who runs a bot for my friends' server, I want to read today's modes, a day's top results for a mode, and —
with my friends' consent through a token — their own results and streaks, so the bot can post the morning standings.

## Requirements elicitation

- **What exists (verified):**
  - The registry `lib/api/registry.ts` (`ENDPOINTS`), scopes `lib/api/scopes.ts` (`READ_SCOPES`, explicit scopes),
    `scripts/generate-sdk.ts` (`NULLABLE`), `docs/developer-api/changelog.md`, the explorer's `DOCUMENTED_GROUPS`
    (`lib/developer/explorer.ts`), route files under `app/routes/api/v1/` wrapped in `withDeveloperApi`, logic in
    `lib/api/v1/*.server.ts`; sprint 15 03 (Slice It) and 10 (notifications) are the latest additions to copy.
  - The desk's reads: `lib/daily-puzzles/stats.server.ts` (streaks), `daily-puzzles.leaderboard.server.ts` (a day's
    board, with board privacy), `DESK_MODES`, `puzzleDayOf` / `getTodayEST`.
- **Decisions:**
  - **Endpoints:**
    - `GET /api/v1/daily-puzzles` — today's day key and the modes (id, title), no puzzle content (puzzles are not
      served: a bot that posts answers would spoil them). Public, any key.
    - `GET /api/v1/daily-puzzles/{mode}/{date}/leaderboard` — top 25 for a past or current day, board privacy and
      blocks of the key's owner applied, names as handles. Public, any key; cached briefly.
    - `GET /api/v1/me/daily-puzzles/results?from&to` — the key owner's own results (mode, day, score, time, moves,
      dnf), at most 62 days a call. Scope `read:daily-puzzles`.
    - `GET /api/v1/me/daily-puzzles/stats` — current and best streak per mode, solves this week. Same scope.
  - **The scope** `read:daily-puzzles` is a normal read scope (part of `READ_SCOPES`), not explicit: a member's own
    puzzle results are no more sensitive than the other `me` reads.
  - **Additive only;** `pnpm sdk:generate` and `pnpm docs:api` output committed; new nullable fields (`timeSeconds`,
    `moves`) checked against `NULLABLE`'s whole-SDK effect.

## Functional requirements

1. FR-1 `lib/api/v1/daily-puzzles.server.ts` (the four reads, reusing the desk's functions, never their HTTP routes).
2. FR-2 Route files `app/routes/api/v1/daily-puzzles.ts`, `app/routes/api/v1/daily-puzzles/$mode/$date/leaderboard.ts`,
   `app/routes/api/v1/me/daily-puzzles/results.ts`, `app/routes/api/v1/me/daily-puzzles/stats.ts` (copy the layout of
   `app/routes/api/v1/slice-it/charts.ts`, `slice-it/charts/$id.ts` and `me/slice-it/runs.ts`).
3. FR-3 `ENDPOINTS`, `read:daily-puzzles` in `lib/api/scopes.ts`, `NULLABLE` entries, the changelog line, and the
   `daily-puzzles` group in `DOCUMENTED_GROUPS`, under the Wave 0 anchors (the explorer is not anchored; 08 is its only
   editor in wave 5).
4. FR-4 `BOARD_PRIVACY_READ_PATHS` gains `lib/api/v1/daily-puzzles.server.ts` under the anchor.

## Non-functional requirements

- **No spoilers:** no field carries puzzle data, solutions or `resultJson`.
- **Bounded:** results span ≤ 62 days; the board is 25 rows.
- **Errors** use the v1 envelope (`withDeveloperApi`), never `refusalBody`.

## Testing requirements

- Main suite `lib/api/v1/__tests__/daily-puzzles.test.ts` (`shapeChecked`, `assertJsonSafe`): scope required for `me`
  reads; future days refused; hidden and blocked members left out of the board; the 62-day cap; no puzzle fields.
- `lib/developer/__tests__/explorer.product.test.ts`, the registry and scope tests under `lib/api/__tests__/`, the SDK
  generation (`git diff` shows no existing field changed type).

## Acceptance criteria

- [ ] A key with `read:daily-puzzles` reads its owner's results and streaks.
- [ ] Any key reads today's modes and a day's top 25 without puzzle content.
- [ ] The explorer lists the new group; the SDK has typed methods for all four.

## Out of scope

Writing scores through the API, friends' results, webhooks.
