# 09 — Cursed Logic and Signal Forge join the daily run and shared seeds

Surface: the arcade's daily run and shared seed links (`/arcade`, the run panel), and the two games' own menus, which
can start a daily or a shared-seed run and report it to the arcade boards. Wave 3. Namespace `seeded-runs`. App tier for
the games (L8); the arcade panel's strings are in the same namespace.

**Who, how often, what before:** roguelike players who come back every day get the same Cursed Logic or Signal Forge
run as everyone else and a board for it, and can send a friend a seed; before, the daily run and seed links rotated only
Laundry Sort and Dream Rift, although both roguelikes already run from a seed.

## User story

As a Cursed Logic or Signal Forge player, I want today's seeded run — the same deal as everyone else — with a board, and
a link that gives a friend my exact run, so that "I got to floor 9 on today's seed" means something.

## Requirements elicitation

- **What exists (verified):**
  - `lib/arcade/seeded.ts`: `SEEDED_GAME_IDS = ['laundry-sort', 'dream-rift']`, `SEEDED_GAMES` (label, path, `maxScore`,
    `minDurationMs`, `modifiers` with forced options), `dailyMutator(day)` (picks the day's game and modifier by
    `index % SEEDED_GAME_IDS.length`), `seedKeyOf`, `parseSeedKey`, `seedLink`; `lib/arcade/run-client.ts`
    (`useArcadeRun`, `planRun`, `freeSeed`); `lib/arcade/runs.server.ts` (`getDailyBoard`, `getSeedBoard`, `submitRun`);
    `lib/arcade/validate.ts`; `components/arcade/RunPanel.tsx`, `DailyMutatorSection.tsx`.
  - The consumers to copy: `features/laundry-sort/ui/hud/ResultsPanel.tsx` and `features/dream-rift/ui/Results.tsx`,
    `DreamRiftGate.tsx` (read the planned run, start with its seed and options, submit at the end).
  - Both roguelikes are seeded: `features/cursed-logic/engine/rng.ts` (`createRng(seed)`, `freshSeed()`) and `run.ts`
    (`newRun(seed, pacts, rng)`); `features/signal-forge/engine/rng.ts` and `run.ts` (`newRun({ seed, ascension, mode })`).
    Both have score adapters (`lib/game/adapters.server.ts`, `features/cursed-logic/api/score-adapter.server.ts`).
- **Decisions:**
  - **Modifiers** (forced options; the ids are the engines' own, corrected at validation — Cursed Logic has no "Glass",
    "Hunger" or "Iron mind" pact): Cursed Logic — "No pacts" (`[]`), "Glass Cannon" (`['glassCannon']`), "Every pact"
    (`['chaosRun', 'glassCannon', 'doubleDown', 'blackout']`, the whole `PACT_IDS` of
    `features/cursed-logic/engine/score-schema.ts`); Signal Forge — "Steady" (`mode: 'steady'`, ascension 0),
    "Ascension 3" and "Ascension 6" (`mode: 'steady'`, `ascension` 3 or 6; `MAX_ASCENSION` is 10 in
    `features/signal-forge/engine/balance.ts`). A test reads the ids from the engines so a renamed pact fails it. Labels are translated in the panel (the existing labels in `seeded.ts` are English; the new
    ones follow the same shape and are listed in the namespace).
  - **The rotation must not change past days.** Appending to `SEEDED_GAME_IDS` changes `index % length` for every day.
    `dailyMutator` keeps the two-game rotation for day keys before a constant `ROTATION_V2_FROM` (the first day after
    this feature merges, set by the implementer to the wave's merge day plus one and checked by integration) and uses
    the four-game list from it on. A test pins a sample of past days to their old game and modifier.
  - **Scores:** `maxScore` and `minDurationMs` from each game's real ranges (Cursed Logic's floor-based score;
    Signal Forge's run score), checked by `validate.ts`; a run reports only through `submitRun` (the arcade's existing
    claim and attempt rules).
  - **Starting a seeded run** from the arcade opens the game's own route with the planned run in `useArcadeRun`; the
    game starts a run with that seed and the forced options, shows "Daily run" or "Shared seed" in its HUD, and disables
    the options the modifier forces.
  - **Saves:** Signal Forge saves runs; a seeded run is saved like any run but marked so that a resume still reports to
    the arcade with the original seed (or not at all if the attempt window, `MAX_ATTEMPT_MS`, passed).

## Functional requirements

1. FR-1 `lib/arcade/seeded.ts`: the two entries, `ROTATION_V2_FROM`, the versioned rotation.
2. FR-2 Cursed Logic: `features/cursed-logic/ui/` start path reads the planned run, starts `newRun(seed, forcedPacts, …)`,
   submits through the arcade at the run's end; `features/cursed-logic/feature.ts` lists the namespace.
3. FR-3 Signal Forge: the same through `newRun({ seed, ascension, mode })`, including the save marker;
   `features/signal-forge/feature.ts` lists the namespace.
4. FR-4 `components/arcade/RunPanel.tsx` and `DailyMutatorSection.tsx` show the new games (from the lists; no per-game
   branches).

## Non-functional requirements

- **Islands:** both games are islands; the arcade store is plain Zustand (allowed), no React Query or router imports.
- **Determinism:** the same seed and options produce the same first floor or first encounter (tested on the engines).
- **No new schema:** `ArcadeSeedRun.gameId` is a string; the boards read by `[kind, gameId, seedKey, score desc]`.

## Testing requirements

- Product suite `lib/arcade/__tests__/seeded-rotation.product.test.ts`: past days unchanged before `ROTATION_V2_FROM`;
  all four games appear after it; modifiers resolve.
- Product suites in `features/cursed-logic/engine/__tests__/` and `features/signal-forge/engine/__tests__/`: the same seed
  gives the same opening.
- Main suite `lib/arcade/__tests__/runs-seeded-roguelikes.test.ts` (`shapeChecked`): a score above `maxScore` or faster
  than `minDurationMs` refused for each new game.
- `lib/__tests__/islands.test.ts`, `feature-manifests.test.ts`.

## Acceptance criteria

- [ ] On a day the rotation picks Cursed Logic, "Play today's run" starts the same run for every member and the score
  lands on the daily board.
- [ ] A shared Signal Forge seed link starts the same run for a friend and both appear on that seed's board.
- [ ] A past day's daily run still shows the game and board it had before this change.

## Out of scope

Friends boards (18 adds them), new roguelike content, ranked seasons for the arcade.
