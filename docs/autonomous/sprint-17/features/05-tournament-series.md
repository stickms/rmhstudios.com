# 05 — Run a tournament again: tournament series

Surface: a finished tournament's page (`/tournaments/$id`) gains "Run again", which opens the next edition with the same
settings; every edition shows the series — past editions and their champions — and the last edition's players are told
the next one is open. Wave 4. Namespace `tournament-series`. Site tier.

**Who, how often, what before:** members who host a weekly or monthly cup for their friends or community, and the
players who come back to it; before, each tournament stood alone, so a host re-entered every setting by hand each week
and nobody could see last week's champion from this week's bracket.

## User story

As a host, when my Friday cup ends I want one button that opens next Friday's edition with the same game, format and
limits, and tells last week's players it is open. As a player, I want to see who won each past edition.

## Requirements elicitation

- **What exists (verified):**
  - `prisma/schema/competitive.prisma`: `Tournament` (`name`, `gameId`, `format`, `status`, `entryFeeCoins`,
    `prizePoolCoins`, `seedPoolCoins`, `rakeBps`, `maxPlayers`, `minPlayers`, `visibility`, `createdById`, `swissRounds`,
    `startsAt`, `checkInMinutes`, `seeding`, `matchDeadlineHours`, `completedAt`; indexes `[status, startsAt]`,
    `[createdById, createdAt]`, …), `TournamentEntrant` (`placement` 1 = champion), `TournamentPayout`. No series,
    recurrence or link between tournaments.
  - `lib/tournaments/tournament.server.ts` (`createTournament`, `cancelTournament`), `tournament-schema.ts`,
    `tournaments.contract.ts`, `mine.server.ts` (sprint 15 14's "Yours"), `checkin-jobs.server.ts`;
    `app/routes/_site/tournaments.$id.tsx`; `components/tournaments/CreateTournamentDialog.tsx`.
  - Self-exclusion hides coin games: `isSelfExcluded` (`lib/economy/play-limits.server.ts`), `useRiskSurfacesHidden`.
- **Decisions:**
  - **A series** is created the first time a host presses "Run again" on a tournament they created that is `COMPLETED`
    (the first tournament becomes edition 1). It has a name (the tournament's, editable 2–80) and the host.
  - **The next edition** copies exactly `createTournament`'s inputs: `name`, `gameId`, `format`, `entryFeeCoins`,
    `maxPlayers`, `checkInMinutes`, `seeding` and `matchDeadlineHours` (but **not** a seed pool: a host who adds coins
    adds them again in the dialog, through the existing create path that escrows them). `minPlayers`, `rakeBps`,
    `swissRounds` and `visibility` are not inputs of `createTournament` (it derives `minPlayers` from the format, sets
    the rake, fixes Swiss rounds at start and leaves `visibility` at its default), so they are not copied; the
    validation pass corrected the list. `startsAt` defaults to the last edition's plus 7 days at the same wall time in
    the zone the host's browser sends (`tz`, an IANA name validated with `isValidTimeZone`); the host can change it in
    the dialog (`CreateTournamentDialog`, prefilled). The dialog submits to the run-again endpoint, never to the plain
    create endpoint.
  - **Atomic open-edition check (validation fix):** `createTournament` opens its own `$transaction`, so a check made
    outside it races. Its body moves into an exported `createTournamentTx(tx, opts)` that `createTournament` calls
    unchanged; `runAgain` runs one transaction: `lockKey(tx, 'tournament-series:<root id>')` (edition 1's tournament id),
    the open-edition check, the series upsert, `createTournamentTx`, then `seriesId` and `edition` on the new row. Two
    concurrent presses leave one new edition.
  - **One open edition at a time:** "Run again" is refused while an edition of the series is `REGISTRATION` or running,
    with the new code `TOURNAMENT_SERIES_OPEN` ("This series already has an edition open.").
  - **The notice** `tournament-series-next` (`{{series}} #{{edition}} is open for entries`) goes to the last edition's
    entrants, except the host, members who block the host or are blocked by them, banned members, and — when the entry
    fee is above 0 — self-excluded members. Sent once, at creation, outside the transaction.
  - **The series panel** on each edition: edition number, date, champion (`placement` 1), entrant count; newest first,
    20 shown, champions named through the usual name rules (blocked either way or banned: "A player").
  - **Host only:** only the series creator can run it again (an admin can through the same button). No automatic
    scheduling — a host-pressed button is the whole trigger (an unattended weekly cron would open cups nobody runs).
  - **Erasure:** a series created by the erased member is deleted and its editions' `seriesId` set to null (the
    tournaments themselves follow their existing classification). **Export:** the series the member created.

## Functional requirements

1. FR-1 Schema `TournamentSeries` (`id`, `name` VarChar(80), `gameId`, `createdById` → `User`
   `@relation("TournamentSeriesCreator")`, `createdAt`; `@@index([createdById])`; table `tournament_series`) and
   `Tournament.seriesId String?` + `edition Int?` with the relation (SetNull). Migrations
   `20270125040300_s17_tournament_series` (table and columns), `20270125040301_s17_tournament_series_index`
   (`CREATE INDEX CONCURRENTLY "tournament_seriesId_edition_idx" ON "tournament" ("seriesId", "edition")`, alone) and
   `20270125040302_s17_tournament_series_index_ensure_valid`.
2. FR-2 `lib/tournaments/series.server.ts` (`runAgain`, `seriesPanel`, erasure and export functions) and `series.ts`
   (pure: the copied settings, the next start, the notice audience filter), `series-schema.ts`, `series.contract.ts`.
3. FR-3 Registered endpoints `lib/tournaments/api/tournaments.$id.run-again.server.ts` (POST, host or admin,
   `rateLimit: 'write'`) and `tournaments.$id.series.server.ts` (GET, `auth: 'optional'`, readable
   when the edition page is; **no public cache**: champion names depend on the viewer's blocks, so a shared cached
   answer would leak a blocked name or hide it from everyone — validation fix; one bounded read of 20 rows).
4. FR-4 UI: a "Run again" button on a completed tournament the viewer created, opening the create dialog prefilled
   (lazy); a "Series" section (rows on rules, `t-meta` dates) on every edition's page.
5. FR-5 Notice, refusal code, restriction writer (the series name is member text others read), erasure, export and the
   `prisma/schema/auth.prisma` back-relation, under their Wave 0 anchors.

## Non-functional requirements

- **Money:** no coins move outside `createTournamentTx`; a test proves "Run again" with an entry fee escrows nothing
  itself, and the existing create tests still pass unchanged after the extraction.
- **Dates:** server-rendered dates in the panel are formatted in UTC until mount.
- **Query shapes:** `seriesId` and `edition` are optional; `placement` is optional; the panel is `take: 20`.
- **Phones at 390 px:** a series row's champion name truncates before the date.

## Testing requirements

- Main suite `lib/tournaments/__tests__/series.test.ts` (`checkedDb` or `shapeChecked`, `assertJsonSafe`): only the
  creator runs again; the open-edition refusal under a lock (`lockKey(tx, 'tournament-series:<root id>')`, the root being edition 1's
  tournament id); copied settings;
  no seed pool copied; the notice audience (blocks, bans, self-exclusion with a fee, the host); the panel's champion.
- Product suite `series.product.test.ts`: next start across a DST change (wall time kept in the host's zone).
- `lib/account/__tests__/tournament-series-erasure.test.ts`; `migration-safety.test.ts`; the notice and refusal
  catalogue tests; `restriction-paths.test.ts`.

## Acceptance criteria

- [ ] A host presses "Run again" on last Friday's finished cup and gets this Friday's edition with the same settings.
- [ ] Last edition's players get one notice each; a self-excluded player does not when the cup has an entry fee.
- [ ] Every edition's page lists the past editions and their champions.
- [ ] A second "Run again" while an edition is open is refused with the series sentence.

## Out of scope

Automatic recurrence, series standings across editions, transferring a series to another host.
