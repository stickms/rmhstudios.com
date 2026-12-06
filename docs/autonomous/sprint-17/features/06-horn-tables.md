# 06 — Your tables in Gabriel's Horn

Surface: Gabriel's Horn (`/gabriels-horn`), the main menu gains "Your tables": the member's finished tables (who sat
with them, the placings, horns sounded) and "People you play" (the members they share most tables with and their record
against each). Wave 6. Namespace `horn-tables`. App tier (L8).

**Who, how often, what before:** members who play Gabriel's Horn with the same group each week can look back at their
games; before, the game kept only lifetime totals (`GabrielsHornPlayer`) and the table-read statistics, so a finished
table was gone the moment its results panel closed.

## User story

As a Gabriel's Horn player, I want to see the tables I played — when, with whom, where I placed — and my record against
the friends I play most, so that a regular game night has a history.

## Requirements elicitation

- **What exists (verified):**
  - `prisma/schema/games.prisma`: `GabrielsHornPlayer` (`username`, `gamesPlayed`, `wins`, `bestHand`, `hornsSounded`,
    `hornsWon`, `userId?`), `GabrielsHornTableRead` (per-member read statistics). No per-table record.
  - The hub writes the totals at the end of a table in `features/gabriels-horn/server/handlers.ts` (the
    `prisma.gabrielsHornPlayer.update` near line 1642), where every seat's result is known; seats can be members, guests
    or bots.
  - The menu and results UI: `features/gabriels-horn/ui/MainMenu.tsx`, `ResultsPanel.tsx`, `Leaderboard.tsx`; endpoints
    `features/gabriels-horn/api/gabriels-horn.*.server.ts`.
  - The pattern: sprint 15 15's Synapse Storm rivals (`features/synapse-storm/engine/rivals.server.ts`: one raw self-join,
    no account id to the client, a server-resolved key).
- **Decisions:**
  - **What is stored:** one `GabrielsHornTable` row per finished table with at least one signed-in member (start, end,
    rounds, seat count, bot count, whether house rules were on) and one `GabrielsHornTableSeat` per seat (seat number,
    `userId` for members only, a display name snapshot for guests and bots, place, horns sounded, horns won, winner).
    Written by the hub in the same place the totals are, in one transaction, best-effort (a failure is logged and never
    blocks the results).
  - **Names shown:** members by their current name (batched), "Deleted user" after erasure, "A player" for blocks either
    way and bans, the snapshot for guests and bots (marked "Guest"/"Bot").
  - **People you play:** members only, at least 2 shared tables, top 20, with tables together, the viewer's better
    finishes, worse finishes and ties, and the last date; board-hidden members (`leaderboardHiddenUserIds()`), members
    blocked in either direction and banned members are not listed at all (a record against a named person is a
    ranking; validation added blocks and bans, which the first draft only renamed in the table view).
  - **No account id leaves the server:** a person row carries a seat id as `key`; opening it filters "Your tables" by
    that key after checking the viewer sat at that seat's table.
  - **Retention:** none this sprint (rows are small); recorded as a follow-up.
  - **Erasure:** seats are de-identified (`userId` null, name snapshot "Deleted user"); tables stay for the other players,
    and a table left with no member seat is deleted.
    **Export:** the member's seats with their tables' dates and placings.

## Functional requirements

1. FR-1 Schema `GabrielsHornTable` (`id`, `startedAt`, `finishedAt`, `rounds`, `seatCount`, `botCount`, `houseRules`
   Boolean; `@@index([finishedAt])`; `gabriels_horn_table`) and `GabrielsHornTableSeat` (`id`, `tableId` → table Cascade,
   `seat`, `userId?` → `User` SetNull, `name` VarChar(40), `kind` VarChar(6) `member|guest|bot`, `place`,
   `hornsSounded`, `hornsWon`, `won`; `@@index([userId, tableId])`, `@@index([tableId])`; `gabriels_horn_table_seat`).
   Migration `20270125060100_s17_horn_tables`.
2. FR-2 `features/gabriels-horn/engine/tables.server.ts` (`recordTable`, `listMyTables`, `listPeople`, erasure and export)
   and `tables.ts` (pure: tallies, name rules), `tables.contract.ts`.
3. FR-3 Registered endpoints `features/gabriels-horn/api/gabriels-horn.tables.server.ts` and
   `gabriels-horn.tables.people.server.ts` (private, `auth: 'required'`).
4. FR-4 The hub calls `recordTable` beside the totals update in `handlers.ts`.
5. FR-5 UI `features/gabriels-horn/ui/YourTables.tsx` from `MainMenu.tsx` (Tables / People toggle in the game's own
   style), keyset paging of 20.

## Non-functional requirements

- **Raw SQL names:** `gabriels_horn_table_seat`, `"tableId"`, `"userId"`, `"place"`; `COUNT(*)` converted with
  `Number()`; a test asserts the SQL.
- **Hub safety:** `recordTable` runs after results are broadcast and never throws into the game loop.
- **Bounded recording (validation):** one write per finished table, at most the table's seat count (the game's own
  maximum; a call with more seats is refused and logged), one `$transaction` with a 5 s timeout, never retried in a
  loop; the hub never reads these tables. Reads are keyset-paged (20) and `listPeople` is one aggregate with `LIMIT 20`.
  A table is recorded only when at least one seat is a signed-in member; a member's seats are de-identified at erasure
  and a table whose last member seat is de-identified is deleted with its seats (nothing identifiable is left of a
  guest-and-bot remainder).
- **Island:** `api()` from handlers, no React Query.

## Testing requirements

- Main suite `features/gabriels-horn/engine/__tests__/tables.test.ts` (`shapeChecked`, `assertJsonSafe`): a guest-only
  table is not stored; names for deleted, blocked, banned, guest and bot seats; people needs two tables; hidden members
  left out; the key check; the SQL text.
- Product suite `tables.product.test.ts`: tallies with ties.
- Main suite `features/gabriels-horn/server/__tests__/record-table.test.ts` (new; the hub's end-of-table path calls
  `recordTable` once and survives its failure).
- `lib/account/__tests__/horn-tables-erasure.test.ts`.

## Acceptance criteria

- [ ] After a table with two friends, each sees it in "Your tables" with the placings.
- [ ] After five tables together, each friend appears under "People you play" with the record.
- [ ] Erasing a player's account leaves the others' history with "Deleted user" in that seat.

## Out of scope

Hand-by-hand replays, public table history on profiles, retention pruning.
