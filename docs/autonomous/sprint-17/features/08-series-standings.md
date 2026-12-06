# 08 — Season standings for tournament series

Surface: every edition of a tournament series (`/tournaments/$id`, the series section 05 adds) gains a "Standings" view:
points for each edition's finish, totalled over the current season, the viewer's own line, past seasons and their
champions; the host can start a new season. Wave 5. Namespace `series-standings`. Site tier.

**Who, how often, what before:** the players of a weekly or monthly cup, every week they enter it, and its host; before,
05 links editions into a series and names each edition's champion, but nothing adds the editions up, so a player who
finished second four weeks running had nothing to show for it and a host could not run a season. (05 recorded
"standings across a tournament series" as its natural next step; this is it.)

This replaces the design pass's "The daily desk in the developer API" (validation, 2026-12-06): a bot-facing read API
for a small audience was judged plumbing rather than a member-visible weekly feature.

## User story

As a player in a Friday cup, I want a season table — who has the most points over the last ten Fridays, and where I am —
so that every week counts, not only the week I win. As the host, I want to close the season and start a new one, with
last season's champion kept on the page.

## Requirements elicitation

- **What exists (verified at `28fdca9515`, plus 05 in wave 4):**
  - `TournamentEntrant` (`prisma/schema/competitive.prisma`: `placement Int?` with 1 = champion, `wins`, `losses`,
    `eliminatedAt`, `@@unique([tournamentId, userId])`, `@@index([userId])`), `Tournament` (`status`, `completedAt`,
    `createdById`, `startsAt`, `visibility`).
  - 05 adds `TournamentSeries` (`id`, `name`, `gameId`, `createdById`, `createdAt`), `Tournament.seriesId` and
    `edition`, the index `tournament_seriesId_edition_idx` on `("seriesId", "edition")`, `lib/tournaments/series.server.ts`
    (`seriesPanel`), `series.ts`, `series.contract.ts`, `components/tournaments/SeriesPanel.tsx`, and the series section
    on `app/routes/_site/tournaments.$id.tsx`.
  - Names: `resolveUser` / `userDisplaySelect` (`lib/user-display`), blocks (`getBlockedAuthorIds` and the reverse
    direction as 05's panel reads them), bans (`bannedUntil`), board privacy (`leaderboardHiddenUserIds()`,
    `lib/game/leaderboard-privacy.server.ts`).
- **Decisions:**
  - **Points per edition** (only `COMPLETED` editions count): champion 10, runner-up 7, 3rd 5, 4th 4, 5th–8th 2, any
    other entrant who played at least one match 1, an entrant with no match played 0. A shared placement (the bracket's
    tied 3rd) scores the same for each. The table is pure (`lib/tournaments/standings.ts`) and shown on the page as a
    one-line key.
  - **Order:** points, then titles (champion finishes), then best finish, then editions played, then the earlier first
    entry; equal on all of those shares a place.
  - **Seasons:** a series starts in season 1 at edition 1. The host (or an admin) can "Start a new season" on any
    edition page of the series: the next edition created by "Run again" opens the new season (stored as
    `TournamentSeries.seasonStarts Int[]`, the first edition number of each season, default `{1}`). Only an edition
    that does not exist yet can start a season, so a running season is never cut in half; pressing again before the
    next edition exists is a no-op. A season is closed when the next one starts; its champion (the top of its table) is
    shown under "Past seasons" (newest first, 10 shown).
  - **Shape:** the current season's top 50 plus the viewer's own line when outside it; each line: place, name,
    points, editions played, titles, best finish. Past seasons: number, editions, champion name, champion points.
  - **Names and privacy:** members blocked in either direction, banned members and board-hidden members are shown as
    "A player" (their row and points stay, so nobody else's place moves; a standings table is a ranking, so board
    privacy applies). Because the answer depends on the viewer, the endpoint declares **no** `cache` policy (the
    default: uncached, never shared) for every caller; the reads are bounded so this costs one aggregate per view.
  - **Visibility:** the standings exist where the series section exists: a series whose editions are not `public` is
    readable only by those who can read the edition page (05's rule, reused, not restated).
  - **Bounded:** a season counts at most 100 editions (a weekly cup for two years); the read is one `groupBy` over
    `TournamentEntrant` joined to the season's tournament ids (at most 100 ids), never a row list per edition.

## Functional requirements

1. FR-1 Schema `TournamentSeries.seasonStarts Int[] @default([1])`. Migration
   `20270125050300_s17_series_seasons` (one column with a constant default on a table 05 created; no index).
2. FR-2 `lib/tournaments/standings.ts` (pure: points table, ordering and shared places, season ranges from
   `seasonStarts`, the "A player" rule) and `lib/tournaments/standings.server.ts` (`seasonStandings(seriesId, season,
   viewerId)`, `pastSeasons(seriesId, viewerId)`, `startNewSeason(seriesId, actorId)`).
3. FR-3 Contracts in `lib/tournaments/standings.contract.ts`; registered endpoints
   `lib/tournaments/api/tournaments.$id.standings.server.ts` (GET, `auth: 'optional'`, `rateLimit: 'read'`,
   no `cache` policy (viewer-dependent); `?season=` defaults to the current one) and `lib/tournaments/api/tournaments.$id.season.server.ts`
   (POST, host or admin, `rateLimit: 'write'`; under `lockKey(tx, 'tournament-series:<root id>')`, the same lock 05's
   "Run again" holds, so a new season and a new edition never interleave).
4. FR-4 UI `components/tournaments/SeriesStandings.tsx` (new, lazy): a "Standings" view beside 05's editions list in
   the series section (the site's `components/ui/tabs.tsx`), a season picker, the points key, rows on rules (R3) with
   `t-meta` figures, the viewer's line pinned below when outside the top 50, "Past seasons", and the host's
   "Start a new season" (one confirm dialog from `components/ui/`).
5. FR-5 A season change is shown on the next edition's page ("Season 3 starts with this edition").

## Non-functional requirements

- **Query shapes:** `placement`, `seriesId`, `edition` are optional columns (null comparisons allowed); `seasonStarts`
  is a required array; nothing orders `nulls` on a required column.
- **Bounded:** at most 100 tournament ids a season, one `groupBy` with `take` (or a `// bounded:` note), names batched
  for at most 51 users.
- **Phones at 390 px:** a standings row is place, name (truncating), points; editions and titles move under the name.
- **Dates** (past seasons' spans) formatted in UTC until mount.
- **Style tiers:** `components/tournaments/` is site tier; existing utilities only (B5).

## Testing requirements

- Product suite `lib/tournaments/__tests__/standings.product.test.ts`: the points table, shared placements, ordering and
  shared places, season ranges, "A player" naming.
- Main suite `lib/tournaments/__tests__/standings.test.ts` (`shapeChecked`, `assertJsonSafe`): only completed editions
  count; the season window; blocked (either way), banned and board-hidden players shown as "A player" with their points
  kept; the viewer's own line outside the top 50; the 100-edition bound; only the host or an admin starts a season; a
  second press before the next edition is a no-op; the season and "Run again" serialise on one lock.
- `lib/__tests__/api-cache-policy.test.ts` (no public policy on a viewer-dependent answer), `migration-safety.test.ts`, the route table.

## Acceptance criteria

- [ ] After three editions of a cup, every edition's page shows a season table whose points match the key, and a
      player outside the top 50 sees their own line.
- [ ] The host starts a new season; the next "Run again" edition shows "Season 2 starts with this edition" and an
      empty table that fills as it finishes; season 1's champion is listed under "Past seasons".
- [ ] A player the viewer blocked appears as "A player" with their points, and nobody's place changes.

## Out of scope

Custom points tables, prizes for a season, season standings outside a series, notices about standings.
