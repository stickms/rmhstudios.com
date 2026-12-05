# 17 — RMHBox in the developer API

Surface: the public developer API (`/api/v1/**`, `/developer`): the key owner's RMHBox matches and stats under a new
scope, and the public community packs. Wave 7. Namespace: none (the API's English docs). Site tier (developer docs).

**Who, how often, what before:** members who run bots for their group post the week's RMHBox results and share packs
from a bot command; before, RMHBox — the most-played party game — had no API at all, so bots could not see a member's
matches even with the member's own key.

## User story

As a member who runs a bot for my friends, I want the bot (with my key) to read my RMHBox matches and stats, and to list
and fetch public packs by code, so that "!rmhbox" can show my last games and suggest a pack.

## Requirements elicitation

- **What exists (verified):**
  - `RMHboxMatch` (`minigameId`, `startedAt`, `endedAt`, `durationMs`, `playerCount`, `winnerUserId`, `results` Json) and
    `RMHboxMatchPlayer` (`userId`, `userName`, `rank`, `score`, `wasWinner`, `createdAt`; `@@index([userId])`),
    `RmhboxPack` (`prisma/schema/games/rmhbox.prisma`).
  - Site reads: `lib/rmhbox/rmhbox-reads.contract.ts` (`/api/rmhbox/history`, `/api/rmhbox/stats`,
    `/api/rmhbox/leaderboard`), `lib/rmhbox/player-stats.server.ts` (`resolveStatsAccess`, `getPlayerStats`),
    `lib/party/packs.server.ts` (`listPacks`), `lib/party/pack-games.ts`.
  - The developer API's anchors and registries as in 08 (`lib/api/registry.ts`, `lib/api/scopes.ts`,
    `scripts/generate-sdk.ts`, `docs/developer-api/changelog.md`, `DOCUMENTED_GROUPS`).
  - **Open owner decision:** RMHBox per-minigame history privacy (listed in every brief since sprint 13). This feature
    does not decide it: it returns only the key owner's own matches, and other players appear by rank and score with
    no names.
- **Decisions:**
  - **Endpoints:**
    - `GET /api/v1/me/rmhbox/matches?cursor` — the owner's matches, newest first, 20 a page: minigame, dates, players,
      own rank, own score, won. Other players are counted, never named. Scope `read:rmhbox`.
    - `GET /api/v1/me/rmhbox/stats` — totals per minigame (played, won, best score) from the existing stats function
      with the owner as viewer (`full` access). Same scope.
    - `GET /api/v1/rmhbox/packs?game` — shown public packs (code, game, title, line count, author handle); hidden,
      auto-hidden and taken-down packs never listed. Any key; short public cache.
    - `GET /api/v1/rmhbox/packs/{code}` — one shown pack's lines, except trivia packs (15 keeps their questions private:
      the line count only).
  - **The scope** `read:rmhbox` is a normal read scope.
  - **Additive only;** SDK and API docs regenerated; `NULLABLE` checked across the SDK.

## Functional requirements

1. FR-1 `lib/api/v1/rmhbox.server.ts` (the four reads, through the site's functions).
2. FR-2 Route files `app/routes/api/v1/me/rmhbox/matches.ts`, `app/routes/api/v1/me/rmhbox/stats.ts`,
   `app/routes/api/v1/rmhbox/packs.ts`, `app/routes/api/v1/rmhbox/packs/$code.ts`.
3. FR-3 `ENDPOINTS`, `read:rmhbox`, `NULLABLE`, changelog, the `rmhbox` group in `DOCUMENTED_GROUPS`, under the anchors.

## Non-functional requirements

- **No other member's identity** in match payloads (no ids, no names).
- **Bounded:** 20 matches a page with a keyset cursor on `(createdAt, id)`; packs 50 a page.
- **Query shapes:** `endedAt`, `durationMs`, `winnerUserId` are optional; `results` is not returned raw.

## Testing requirements

- Main suite `lib/api/v1/__tests__/rmhbox.test.ts` (`shapeChecked`, `assertJsonSafe`): scope required; only the owner's
  matches; other players unnamed; hidden packs excluded; trivia lines withheld; paging without duplicates.
- Explorer, registry and scope tests; the SDK diff.

## Acceptance criteria

- [ ] A key with `read:rmhbox` reads its owner's last 20 matches and totals.
- [ ] Any key lists public packs and fetches a word or prompt pack's lines by code.
- [ ] No response names another player.

## Out of scope

Other members' matches, creating packs through the API, live lobby data.
