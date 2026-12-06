# Sprint 17 — implementation plan

How the twenty features are built: seven waves of at most three concurrent implementers, each in its own git worktree
and branch, merged into the sprint branch `claude/autonomous-sprint-17` by one integration owner between waves. The
machine budget, the per-feature checks and the integration steps are sprint 15's, restated so this file stands alone,
with what sprints 15 and 16 learned folded into the briefs (§Implementer rules).

## Precondition: the sprint branch is cut from this design's base

`claude/autonomous-sprint-17` is cut from `origin/main` at `71d304d2e1` (the merge of the RMH PMC redesign, #2053) or
later, or from `autonomous/s17-design` (that commit plus these documents). Sprints 15 and 16 are already on `main`
(sprint 15's anchors are in the shared files; sprint 16 was Flyover and anchored nothing outside `lib/flyover` and
`components/flyover`). Wave 0 is committed on top. Wave 1 does not start before, because:

- the Wave 0 anchors go **after** sprint 15's anchor blocks: in `lib/account/deletion.server.ts` after
  `// s15-20 s14-gaps` and its operations in the transaction block; in `prisma/schema/auth.prisma` after
  `// s15-16 removal-appeals` and its line; at the ends of `NOTICE_TEMPLATES` and `NoticeParamTypes`
  (`lib/notifications/notice-keys.ts`, after `// s15-16 removal-appeals`), `components/feed/notice-previews.ts`,
  `components/feed/notification-labels.ts` and its test; `lib/i18n/user-text.ts` (after `// s15-08 calc-graphs`, the
  last line of sprint 15's block); `lib/errors/codes.ts` and `components/errors/refusal-sentence.ts` (after
  `REMOVAL_REVIEW_ALREADY_ASKED`, sprint 15 16's last code and case); `lib/game/leaderboard-privacy.ts`;
  `lib/moderation/restriction-paths.ts`; `server/jobs/index.ts` (after `// s15-09 dream-rift-coop`); and the six report
  files (after `// s15-06 member-text-reports`);
- features build on sprint 15 code: 02 and 16 on the report path and the reversible removals of s15-16
  (`REVERSIBLE_REMOVAL_TYPES`); 15 on the pack `packCode` settings of s15-17; 03 on Slice It's board code (s15-03);
  every brief on `shapeChecked` and `assertJsonSafe` (s14-19);
- **migration timestamps:** `main`'s newest migration at the design pass is `20270118090000_blog_announcement_emailed`;
  sprint 17's sort after it, at `20270125…`. Integration checks the newest name on `main` at each wave start and, if
  `main` has passed `20270125`, renames the wave's migrations forward before merging (it has added future-dated ones
  every week: `20270114…`, `20270116…`, `20270117…`, `20270118…`);
- **oxlint replaced ESLint** on 2026-11-27 (`4c3091502`): the lint commands in every brief are oxlint's
  (`.oxlintrc.json`, `.oxlintrc.boundaries.json`, `pnpm lint:ratchet`, `pnpm a11y:ratchet`); there is no ESLint
  config.

## Machine budget

4 cores and 15 GB, shared. A cold `tsc -b` of the site project does not fit even single-threaded (integration runs it in
slices), so **implementers never run `pnpm typecheck`, a whole-project `tsc`, `pnpm test`, `pnpm dev` or `vite` dev.**
They run targeted vitest files (`--maxWorkers=3` for anything wider than a few files), oxlint on their changed files,
the lint ratchets, the touched-files type check (about 15–40 s and 2–4 GB), and the commit gate (`--fast`, about 1 GB;
it skips `tsc`). **The client build** (rule 3) runs alone under `flock -o /home/user/wt/.s17-build.lock`, which wraps the
build and the bundle budget only: **no server is ever started inside the lock**, and an implementer who starts a
server for a manual check stops it before reporting. They never run prettier over files that existed before. Each
worktree has its own `node_modules` (`pnpm install --frozen-lockfile --offline`). At most three implementers run at once.
**jsdom is not installed:** component tests render with `react-dom/server` or test the pure logic. **Timing tests** take
the fastest of several runs.

## Implementer rules new this sprint (from sprints 15 and 16)

Each brief carries these in its "Sprint 17 additions" section:

1. **Fakes go through the schema checker, always** (`shapeChecked`, or the economy fake's `checkedDb`), and every
   response body a test reads goes through `assertJsonSafe` (`lib/db/query-shape.ts`).
2. **Touched-files type check, mandatory**, with `lib/tf2-game/vite-env.d.ts` in the list. 0 errors before each
   commit; then `pnpm typecheck:strict` (island files only).
3. **The client build when a server module's exports change**, and **the bundle budget** after it: a brief whose feature
   adds a `*.server.ts` module a client file could reach, or adds or re-exports names from an existing `*.server.ts`,
   runs `flock -o /home/user/wt/.s17-build.lock sh -c 'pnpm build:frontend && pnpm -s exec tsx
   scripts/check-bundle-budget.ts'` once before its last commit. Every brief in this sprint says whether it must.
4. **The critical path has almost no headroom.** Route modules never import a library at the top level; new UI is a
   lazy chunk. A brief that adds a route (04's `/daily/nonogram`) says so and expects the OPT-01 rule of
   `scripts/check-bundle-budget.ts`.
5. **Name the cross-feature gates the files touch:** `lib/__tests__/style-tiers.test.ts`,
   `components/shell/__tests__/shell.test.tsx` (it renders under a `QueryClientProvider`), the quiet-counts `EXEMPT`
   list (no sprint 17 feature is expected to need an entry; one that does stops and reports), characterization
   snapshots, and the three ratchets new since sprint 15: `lib/__tests__/ui-handrolled-ratchet.test.ts` (no raw
   `<button>`, `<input>`, `<select>`, `<textarea>` or hand-boxed surface on the site tier: the `components/ui` `Button`,
   `IconButton`, `Input`, `Textarea`, `Select`, `Checkbox`, `ListRow` primitives), `unbounded-findmany-ratchet.test.ts`
   (every `findMany` has a `take` or a `// bounded:` note; baseline 732, only falls) and `swallowed-catch-ratchet.test.ts`
   (no empty or comment-only `catch`; use `orFallback` from `lib/errors/settle.ts`; baseline 628, only falls).
6. **Dates rendered on the server are formatted in UTC until mount**, then in the viewer's zone; a test pins the
   server render's zone.
7. **Phones at 390 px:** a row's controls never overlap or push out a name; each brief names the rows to check.
8. **Existing Tailwind utilities only** on the site tier (B5): no new arbitrary values and no new responsive variants.
9. **Typed contracts + `implement()` + registered endpoints** for every new endpoint; no raw `fetch('/api/…')`, no new
   file under `app/routes/api` (no sprint 17 feature changes `/api/v1` after the validation pass).
10. **A new public GET declares a cache policy; audio uses the shared context** (`getAudioContext()` in
    `lib/shared/platform.ts`).
11. **Self-hosted primitives:** Radix was replaced by self-hosted primitives (#1964); import dialogs, menus, tabs and
    selects from `components/ui/`, never from a Radix package.

## Wave 0 — scaffolding (integration commits it before Wave 1)

1. The precondition above. Add a sprint 17 row to `docs/autonomous/README.md`'s table and `docs/autonomous/sprint-17/`
   to `.prettierignore` if sprint 15's line pattern is there.
2. **Namespaces.** Add to `NAMESPACES` in `lib/i18n/config.ts`, each **in sorted place**: `arcade-friends`,
   `chart-boards`, `cursor-curling`, `desk-streaks`, `desk-week`, `event-reports`, `game-nights`, `horn-tables`,
   `nonogram`, `party-journal`, `party-rmhbox`, `party-sessions`, `seeded-runs`, `series-standings`, `study-circles`,
   `tournament-series`, `trivia-packs`, `tube-series`, `tube-weekly`, `week-ahead` (20 namespaces, one a feature). The design pass checked that none is taken at
   `71d304d2e1`; check again (`grep -n "'<name>'" lib/i18n/config.ts`) and suffix a taken one with `-s17`, correcting
   its brief. Create each `locales/en/<ns>.json` containing `{}` and a newline. Features under `features/<id>/` add
   their namespace to that folder's `feature.ts` themselves (02 and 14 in `features/rmhcharacters/`, in different
   waves; 03 in `features/slice-it/`; 06 in `features/gabriels-horn/`; 09 in `features/cursed-logic/` and
   `features/signal-forge/`). Run `pnpm -s exec vitest run lib/__tests__/i18n-catalogs.test.ts`.
3. **Anchors** — so that two features of one wave never edit the same lines of a shared file. Each anchor is a comment
   line followed by one blank line; a feature keeps **its own anchor line** and adds its code directly below it.
   - `lib/account/deletion.server.ts`, **in the transaction**, after `// s15-20 s14-gaps` and its operations:
     `// Sprint 17 erasures (docs/autonomous/sprint-17/plan.md §Anchors): each feature adds its operations under its
     own line.` then `// s17-02 party-journal`, `// s17-05 tournament-series`, `// s17-06 horn-tables`,
     `// s17-10 game-nights`, `// s17-17 desk-streaks`, `// s17-20 study-circles`. (No sprint 17 feature needs a pre-step or an after-transaction step: 05's `seriesId`
     reset is a Prisma `updateMany` inside the array, ordered before the series delete.)
   - `prisma/schema/auth.prisma`, at the end of `model User`'s relation fields after sprint 15's block:
     `// Sprint 17 back-relations (one block per feature, docs/autonomous/sprint-17/plan.md)` then
     `// s17-02 party-journal`, `// s17-05 tournament-series`, `// s17-06 horn-tables`, `// s17-10 game-nights`,
     `// s17-17 desk-streaks`, `// s17-20 study-circles`. Run `pnpm -s exec prisma validate` (dummy `DATABASE_URL`).
   - **New file `lib/account/export-sprint-17.server.ts`**, the shape of `lib/account/export-sprint-15.server.ts`:
     `async function exportSprint17(userId: string): Promise<Record<string, unknown>>` returning one object literal
     with the header `// Sprint 17 exports (docs/autonomous/sprint-17/plan.md §Anchors)` then `// s17-02 party-journal`,
     `// s17-05 tournament-series`, `// s17-06 horn-tables`, `// s17-10 game-nights`, `// s17-17 desk-streaks`,
     `// s17-20 study-circles`. Each feature adds one property
     under its line (a dynamic `import()` of its own module). Wave 0 calls it **once** from
     `lib/account/api/account.export.server.ts` beside `exportSprint15(userId)` as `sprint17`, with
     `lib/account/__tests__/export-sprint-17.test.ts` (a copy of `export-sprint-15.test.ts`) asserting the key and, per
     anchor, a commented-out expectation the feature enables (`partyJournal`, `tournamentSeries`, `hornTables`,
     `eventInvites`, `deskStreaks`, `studyCircles`). Implementers **never edit `account.export.server.ts`**. 14's sessions are events and RSVPs
     (already exported), 11's columns are on the room (already exported by `exportWatchPartyRsvps` for RSVPs; the host's
     rooms are in the RMHTube export), 19's preference columns are in the notification-preference export.
   - `server/jobs/index.ts`, at the end of the cron list after `// s15-09 dream-rift-coop` and its entry:
     `// Sprint 17 (docs/autonomous/sprint-17/plan.md §Anchors)` then `// s17-11 tube-weekly`, `// s17-19 week-ahead`.
   - **Notices** (02, 05, 10, 14, 17, 19, 20): in `lib/notifications/notice-keys.ts`, at the end of `NOTICE_TEMPLATES`
     and of `interface NoticeParamTypes`, the header `// Sprint 17 notices (docs/autonomous/sprint-17/plan.md §Anchors)`
     then `// s17-02 party-journal`, `// s17-05 tournament-series`, `// s17-10 game-nights`, `// s17-14 party-sessions`,
     `// s17-17 desk-streaks`, `// s17-19 week-ahead`, `// s17-20 study-circles`; the same lines directly before `default:` in `components/feed/notice-previews.ts`, in
     `systemLabels`'s object in `components/feed/notification-labels.ts` (after sprint 15's block, headed
     `// Sprint 17 system labels (…)`), and in `components/feed/__tests__/notification-labels.test.ts`. Add the five
     keys' English to `locales/en/notice-language.json` only if the notice-key test requires a placeholder (otherwise
     each feature adds its own in sorted place).
   - `lib/i18n/user-text.ts`, at the end of `USER_TEXT_RENDERERS`: `// Sprint 17 (docs/autonomous/sprint-17/plan.md
     §Anchors)` then `// s17-01 cursor-curling`, `// s17-02 party-journal`, `// s17-03 chart-boards`,
     `// s17-05 tournament-series`, `// s17-06 horn-tables`, `// s17-07 desk-week`, `// s17-08 series-standings`,
     `// s17-10 game-nights`, `// s17-11 tube-weekly`, `// s17-12 tube-series`, `// s17-14 party-sessions`,
     `// s17-15 trivia-packs`, `// s17-16 event-reports`, `// s17-17 desk-streaks`, `// s17-18 arcade-friends`,
     `// s17-19 week-ahead`, `// s17-20 study-circles`. (A file in a folder `USER_TEXT_EXEMPT` already covers needs no
     entry; the scan says which.)
   - **Refusal codes:** `lib/errors/codes.ts`, at the end of `ERROR_CODES` (after `REMOVAL_REVIEW_ALREADY_ASKED`), and
     `components/errors/refusal-sentence.ts`, inside the `switch` after its last `case`
     (`REMOVAL_REVIEW_ALREADY_ASKED`), before the switch's closing brace: `// Sprint 17
     (docs/autonomous/sprint-17/plan.md §Anchors)` then `// s17-02 party-journal` (`PARTY_JOURNAL_LIMIT`),
     `// s17-05 tournament-series` (`TOURNAMENT_SERIES_OPEN`), `// s17-10 game-nights` (`EVENT_INVITE_LIMIT`),
     `// s17-20 study-circles` (`STUDY_CIRCLE_FULL`).
     `locales/en/errors.json` cannot hold comments: each feature adds its key in sorted place, and integration merges the
     JSON by taking both sides. Params are only those `lib/errors/refusal.ts` reads (`PARAM_NAMES`).
   - **Report path** (02, 16, one per wave: waves 2, 3): the header `// Sprint 17
     (docs/autonomous/sprint-17/plan.md §Anchors)` then `// s17-02 party-journal`, `// s17-16 event-reports` at the end of `REPORT_ENTITY_TYPES`, of `REMOVABLE_REPORT_ENTITY_TYPES` and of
     `MEMBER_ITEM_REPORT_TYPES` (`lib/moderation/report-constants.ts`, after sprint 15's blocks); after the
     `// s15-06 member-text-reports` blocks in `lib/moderation/api/moderation.report.server.ts` (both),
     `lib/moderation/triage.server.ts` (the takedown branch and the preview block), `lib/moderation/my-reports.server.ts`
     (both) and `components/moderation/MyReportsPanel.tsx` (both maps); after sprint 15's block in the `labels` object of
     `components/feed/report-kind-label.ts`; and at the end of `REVERSIBLE_REMOVAL_TYPES`
     (`lib/moderation/removal-reviews.ts`) and of the restore branches in `lib/moderation/removal-restore.server.ts`.
   - `lib/game/leaderboard-privacy.ts`, at the end of `BOARD_PRIVACY_READ_PATHS`: `// Sprint 17` then
     `// s17-03 chart-boards`, `// s17-07 desk-week`, `// s17-17 desk-streaks`, `// s17-18 arcade-friends`.
   - `lib/moderation/restriction-paths.ts`, at the end of `RESTRICTION_ENFORCEMENT_PATHS`, of `MEMBER_TEXT_MODELS` and
     of `RESTRICTION_WRITERS`, after sprint 15's blocks: `// Sprint 17 (docs/autonomous/sprint-17/plan.md §Anchors)` then
     `// s17-02 party-journal`, `// s17-05 tournament-series`, `// s17-20 study-circles`.
   - **Developer API:** no anchors. The validation pass replaced both developer-API features; nothing in sprint 17
     edits `lib/api/registry.ts`, `lib/api/scopes.ts`, `scripts/generate-sdk.ts` or the SDK.
   - `lib/sitemap.ts`: **no anchor**. 04 adds one public page (`/daily/nonogram`); it goes beside the other desk modes
     in the public map with an OG section card (`lib/og/static-cards.ts`), done by 04 alone in wave 2.
   - **Not anchored this sprint** (no feature needs them): `lib/moderation/mute-expiry.ts`, the quiet-counts `EXEMPT`
     list, `lib/communities/discovery.ts`, `lib/feed/content-warning.ts`.
4. Run the Wave 0 checks: `prisma validate`, `pnpm -s exec vitest run lib/__tests__/i18n-catalogs.test.ts
   lib/account/__tests__/export-sprint-17.test.ts lib/errors/__tests__/error-codes-catalogue.test.ts
   components/feed/__tests__/notification-labels.test.ts lib/notifications/__tests__/notice-keys.test.ts
   lib/__tests__/user-text-direction.test.ts lib/moderation/__tests__/restriction-paths.test.ts
   lib/game/__tests__/leaderboard-privacy.test.ts`, the touched-files type check of the anchored files, and commit
   (the gate runs).

## Waves

| Wave | Slot A                 | Slot B                  | Slot C                  |
| ---- | ---------------------- | ----------------------- | ----------------------- |
| 1    | 10 game-nights         | 01 cursor-curling       | 03 chart-boards         |
| 2    | 02 party-journal       | 04 nonogram             | 11 tube-weekly          |
| 3    | 16 event-reports       | 09 seeded-roguelikes    | 13 party-rmhbox         |
| 4    | 14 party-sessions      | 07 desk-week            | 05 tournament-series    |
| 5    | 20 study-circles       | 15 trivia-packs         | 08 series-standings     |
| 6    | 06 horn-tables         | 18 arcade-friends       | 12 tube-series          |
| 7    | 17 desk-streaks        | 19 week-ahead           | —                       |

The rule the waves keep: **no two features of one wave edit the same file unless that file is anchored** (each feature
under its own Wave 0 line) or generated (integration regenerates it). A ratchet's `BASELINE` line is the one exception
that cannot be anchored: no feature is planned to move one (each adds no raw fetch, escape hatch, swallowed catch or
unbounded `findMany`); if two features of a wave do, integration takes either side and sets it to the recount. The
erasure registry (`lib/account/erasure-registry.ts`) is alphabetical, not anchored: 10 adds `EventInvite` (wave 1), 02
`RmhCharacterPartyJournalEntry` (wave 2), 05 `TournamentSeries` (wave 4), 20 `StudyCircle` and `StudyCircleMember`
(wave 5), 06 `GabrielsHornTable` and `GabrielsHornTableSeat` (wave 6), 17 `DeskFriendStreak` (wave 7) — one feature
per wave. `TODO_CEILING` stays 4. The Prisma schema files are split the same way: wave 1 `events.prisma` (10) and
`games/slice-it.prisma` (03); wave 2 `rmhcharacters.prisma` (02) and `rmhtube.prisma` (11); wave 3 `events.prisma`
(16); wave 4 `rmhcharacters.prisma` (14) and `competitive.prisma` (05); wave 5 `rmhstudy.prisma` (20) and
`competitive.prisma` (08); wave 6 `games.prisma` (06) and `rmhtube.prisma` (12); wave 7 `games.prisma` (17) and
`profile.prisma` (19).

Dependencies that fix the order:

- **Events:** 10 (w1) adds `EventInvite`, the private-event rule for invitees and `PRIVATE_EVENT_READ_PATHS` → 16 (w3)
  builds its takedown registry from that list and edits the same readers → 14 (w4) invites party members through 10's
  functions → 20 (w5) reuses 10's invite eligibility → 19 (w7) reads the calendar (with 10's invites, 14's sessions, 16's takedowns and 11's weekly parties).
  `lib/events.server.ts` is edited by 10, 16 and 14 in three different waves.
- **The report path:** 02 (w2) → 16 (w3), one report feature per wave, each under its own anchor, each with a
  `REVERSIBLE_REMOVAL_TYPES` entry; `lib/moderation/__tests__/music-reports.test.ts` and
  `removal-restore-coverage.test.ts` run by each.
- **RMHBox:** 01 (w1) edits the registry, coordinator, renderer, loaders and icons → 13 (w3) edits `server/rmhbox/index.ts`
  and `lobby-manager.ts` → 15 (w5) edits the registry (two `settingsSchema` lines) and two handlers.
- **RMHCharacters:** 02 (w2) and 14 (w4) both add a tab to `PartyView.tsx` and a line to `feature.ts`, two waves apart.
- **Slice It:** 03 (w1) only.
- **Tournaments:** 05 (w4) adds the series, `createTournamentTx` and the series lock → 08 (w5) adds seasons and
  standings on 05's tables, panel and lock.
- **RMHTube:** 11 (w2) adds weekly parties and the advance job → 12 (w6) adds playlist series inside 11's advance
  transaction and the hub's room load.
- **Daily desk:** 04 (w2) adds the mode → 07 (w4) counts it in the week → 17 (w7) adds shared streaks through the
  score endpoint (after 18 moved `friendsAudience`).
- **Arcade:** 09 (w3) adds two seeded games → 18 (w6) adds friends boards over all four and moves `friendsAudience` to
  `lib/game/friends-audience.server.ts` (07, w4, uses it where it is; 18 keeps a re-export).
- **Jobs:** 11 (w2) and 19 (w7) under their anchors.
- **Erasure:** 10 (w1), 02 (w2), 05 (w4), 20 (w5), 06 (w6), 17 (w7), each in the transaction block under its anchor.

## Shared files and who touches them

| File | Kind | Who |
| --- | --- | --- |
| `lib/i18n/config.ts` (`NAMESPACES`) | registry | **Wave 0 only** |
| `locales/en/<ns>.json` | extracted or hand-added | each feature its own; `notice-language.json` and `feed.json` for 02, 05, 10, 14, 17, 19, 20; `errors.json` for 02, 05, 10, 20 |
| `prisma/schema/auth.prisma` (`User`) | source, **anchored** | 02, 05, 06, 10, 17, 20 |
| `prisma/schema/events.prisma` | source | 10 (w1), 16 (w3) |
| `prisma/schema/games/slice-it.prisma` | source | 03 (w1) |
| `prisma/schema/rmhcharacters.prisma` | source | 02 (w2), 14 (w4) |
| `prisma/schema/rmhtube.prisma` | source | 11 (w2), 12 (w6) |
| `prisma/schema/competitive.prisma` | source | 05 (w4), 08 (w5) |
| `prisma/schema/games.prisma` | source | 06 (w6), 17 (w7) |
| `prisma/schema/rmhstudy.prisma` | source | 20 |
| `prisma/schema/profile.prisma` | source | 19 |
| `lib/account/deletion.server.ts` | source, **anchored** | 02, 05, 06, 10, 17, 20 |
| `lib/account/erasure-registry.ts` | source (alphabetical) | 10 (w1), 02 (w2), 05 (w4), 20 (w5), 06 (w6), 17 (w7) |
| `docs/account-deletion.md` | generated (`pnpm docs:deletion`) | 02, 05, 06, 10, 17, 20 |
| `lib/account/export-sprint-17.server.ts` and its test | new in Wave 0, **anchored** | 02, 05, 06, 10, 17, 20 |
| `lib/account/api/account.export.server.ts` | source | **Wave 0 and integration only** |
| `server/jobs/index.ts` | source, **anchored** | 11, 19 |
| `lib/notifications/notice-keys.ts`, `components/feed/notice-previews.ts`, `notification-labels.ts` + test | source, **anchored** | 02, 05, 10, 14, 17, 19, 20 |
| `lib/i18n/user-text.ts` | source, **anchored** | 01, 02, 03, 05, 06, 07, 08, 10, 11, 12, 14, 15, 16, 17, 18, 19, 20 |
| `lib/errors/codes.ts`, `components/errors/refusal-sentence.ts` | source, **anchored** | 02, 05, 10, 20 |
| the six report files, `lib/moderation/removal-reviews.ts`, `removal-restore.server.ts` | source, **anchored** | 02 (w2), 16 (w3) |
| `components/moderation/ReportDialog.tsx` | source | nobody (opened with an entity type) |
| `lib/game/leaderboard-privacy.ts` (`BOARD_PRIVACY_READ_PATHS`) | source, **anchored** | 03, 07, 17, 18 |
| `lib/moderation/restriction-paths.ts` | source, **anchored** | 02, 05, 20 |
| `lib/api/registry.ts`, `lib/api/scopes.ts`, `scripts/generate-sdk.ts`, `packages/sdk/**` | source / generated | nobody (no developer-API feature after validation) |
| `lib/events.server.ts` | source | 10 (w1), 16 (w3), 14 (w4) |
| `lib/calendar/my-events.server.ts`, `lib/calendar/feed.server.ts`, `lib/calendar/feed-entries.ts`, `lib/calendar/event-model.ts` | source | 10 (w1), 16 (w3), 14 (w4), 11 (w2: `feed.server.ts` only, the party occurrences), 19 (w7: reads) |
| `lib/digest/assemble.server.ts`, `lib/schedule/grid.server.ts`, `lib/competitive/game-night.server.ts` | source | 10 (w1, private-event rule), 16 (w3, takedowns) |
| `components/events/EventCard.tsx`, `EventComposer.tsx`, `EventUpdates.tsx` | source | 10 (w1), 16 (w3) |
| `lib/rmhbox/minigame-registry.ts` | source | 01 (w1), 15 (w5) |
| `server/rmhbox/game-coordinator.ts`, `components/rmhbox/minigames/MinigameRenderer.tsx`, `minigame-loaders.ts`, `components/rmhbox/minigame-icons.ts`, `lib/rmhbox/history-display-registrations.ts`, `server/rmhbox/config.ts` | source | 01 |
| `server/rmhbox/index.ts`, `server/rmhbox/lobby-manager.ts`, `server/socket-server/handlers/rmhbox-party.ts` (new), `features/dream-rift/server/handlers.ts`, `lib/game-capabilities.ts`, `components/party/PartyBar.tsx` | source | 13 |
| `lib/party/pack-games.ts`, `lib/party/packs.ts`, `components/party/PacksPage.tsx`, the Fact or Friction and Undercover Agent handlers | source | 15 |
| `features/rmhcharacters/ui/PartyView.tsx`, `features/rmhcharacters/feature.ts`, `features/rmhcharacters/engine/party.server.ts` | source | 02 (w2: `PartyView`, `feature.ts`), 14 (w4: all three) |
| `features/slice-it/ui/SongDetailsPanel.tsx`, `features/slice-it/feature.ts` | source | 03 |
| `lib/daily-puzzles/desk-modes.ts`, `result-shapes.ts`, `share.ts`, `stats.ts`, `local-rows.ts`, `persistence.ts`, score and leaderboard endpoints, `components/daily-puzzles/mode-labels.ts`, `mode-title.ts`, `app/routes/daily/nonogram.tsx` (new) | source | 04 (w2); 17 (w7: the score endpoint's after-commit call only) |
| `components/daily-puzzles/DailyPuzzlesHub.tsx` | source | 04 (w2), 07 (w4), 17 (w7) |
| `lib/daily-puzzles/following.server.ts`, `following.contract.ts`, `components/daily-puzzles/FollowingBoard.tsx` | source | 07 (w4); 18 (w6: one re-export line in `following.server.ts`) |
| `lib/arcade/seeded.ts`, `features/cursed-logic/**`, `features/signal-forge/**` | source | 09 |
| `lib/arcade/runs.server.ts`, `lib/arcade/api/arcade.daily.server.ts`, `arcade.runs.server.ts`, `components/arcade/RunPanel.tsx`, `DailyMutatorSection.tsx` | source | 09 (w3: panel lists only), 18 (w6) |
| `lib/tournaments/**`, `app/routes/_site/tournaments.$id.tsx`, `components/tournaments/CreateTournamentDialog.tsx`, `SeriesPanel.tsx` | source | 05 (w4), 08 (w5: standings files, the panel, `series.server.ts` read only) |
| `features/gabriels-horn/**` | source | 06 |
| `lib/rmhtube/parties.server.ts`, `parties.contract.ts`, `weekly.server.ts`, `components/rmhtube/party/**` | source | 11 (w2), 12 (w6) |
| `server/rmhtube/room-manager.ts`, `server/rmhtube/media-queue.ts` | source | 12 |
| `lib/rmhstudy/**` (new circle files), `components/rmhstudy/RmhStudyLanding.tsx` | source | 20 |
| `app/routes/_site/calendar.tsx`, `components/settings/NotificationSettings.tsx`, the notification-preference schema | source | 19 |
| `app/site-tier.css` | source | any feature whose site page imports from an excluded folder (per-file exclusion) |
| `lib/sitemap.ts`, `lib/og/static-cards.ts` | source | 04 |
| `lib/api/route-table.server.ts` | generated (`pnpm api:routes`) | each feature regenerates it; **integration regenerates on every merge** |
| `app/routeTree.gen.ts` | generated (vite) | **integration only** (04 adds a page) |
| `docs/_generated/facts/` (git-ignored), `docs/site-reference/*` | generated | **integration regenerates** |
| `lib/catalog/**` | source | nobody |

## Migration timestamps

All additive; `.github/scripts/check-migrations-additive.mjs` must pass. Every timestamp sorts after
`20270118090000_blog_announcement_emailed`. The pattern is `20270125<wave><slot>00` (slot A = 1, B = 2, C = 3).

| Feature | Migration |
| ------- | --------- |
| 10 | `20270125010100_s17_event_invites` (a new table with its indexes) |
| 03 | `20270125010300_s17_slice_run_chart_score_index` (`CONCURRENTLY`, alone), `20270125010301_s17_slice_run_chart_score_index_ensure_valid` |
| 02 | `20270125020100_s17_party_journal` (a new table with its indexes) |
| 11 | `20270125020300_s17_tube_weekly` (three nullable or constant-default columns) |
| 16 | `20270125030100_s17_event_takedowns` (two nullable columns) |
| 14 | `20270125040100_s17_party_sessions` (one nullable column) |
| 05 | `20270125040300_s17_tournament_series` (a new table, two nullable columns, the foreign key), `20270125040301_s17_tournament_series_index` (`CONCURRENTLY`, alone), `20270125040302_s17_tournament_series_index_ensure_valid` |
| 20 | `20270125050100_s17_study_circles` (two new tables with their indexes) |
| 08 | `20270125050300_s17_series_seasons` (one constant-default column on 05's new table) |
| 06 | `20270125060100_s17_horn_tables` (two new tables with their indexes) |
| 12 | `20270125060300_s17_tube_series` (four nullable columns, no foreign key) |
| 17 | `20270125070100_s17_desk_friend_streaks` (a new table with its index) |
| 19 | `20270125070200_s17_week_ahead` (a constant-default and a nullable column) |

01, 04, 07, 09, 13, 15 and 18 have no schema change. **Every migration contains real SQL.** New tables get
plain indexes in the migration that creates them; new columns on existing tables are nullable or carry a constant
default. **Two indexes on existing tables are planned**: 03's `slice_run_chartId_score_idx` on
`slice_run ("chartId", "score" DESC)` and 05's `tournament_seriesId_edition_idx` on `tournament ("seriesId", "edition")`,
each `CREATE INDEX CONCURRENTLY` alone in its migration with Prisma's default name, followed by its `_ensure_valid`
migration (copy `20261126060101_s06_flashcard_external_id_index` and
`20261126060102_s06_flashcard_external_id_index_ensure_valid`). Any other index a feature finds it needs is reported,
not added. 05's foreign key from `tournament."seriesId"` is the one Prisma generates (`ON DELETE SET NULL`); the column
is new and all null, so validating it scans nothing it has to wait on. `scripts/check-migration-safety.ts` (run by
`lib/__tests__/migration-safety.test.ts` and CI) checks dropped and renamed columns, `SET NOT NULL` and
non-concurrent indexes on existing tables; each brief with a migration runs it.

## Branches and worktrees

- Sprint branch: `claude/autonomous-sprint-17`, never pushed until the sprint PR.
- Feature branch: `autonomous/s17-<slug>` from the sprint branch **as it is when the wave starts**.
- Worktree: `/home/user/wt/s17-<slug>`. The exact commands are in every brief.
- Implementers commit locally on their feature branch; they never push, merge or rebase the sprint branch.

## Per-feature checks (implementer)

1. Targeted vitest: the feature's main-suite and product files (product files with `-c vitest.product.config.ts`), plus
   the gate tests in the brief (route table, API handler adoption, the raw-fetch, `useEffect`-fetch, escape-hatch,
   native-dialog, `serverError`, ad-hoc cache, audio-context, hand-rolled UI, unbounded `findMany` and swallowed-catch
   ratchets, `zod-off-hot-routes`, `islands`, i18n catalogues and drift, the computed-key ratchet, sitemap and OG
   coverage, test discovery, design consistency, Steel flat, the rAF allowlist, arrival coverage, tsconfig projects,
   server-fn guards, migration safety, iOS edge contract, erasure coverage and plain columns, the device-data registry,
   quiet counts, the shortcut registry, user-text direction, the notice-key catalogue and preview ratchet, the error-code
   catalogue, permissions policy, feature manifests, `server-bundle-copies`, field names, the sweep reference columns,
   the API cache policy, **the server-stub exports, style tiers and the shell harness**), the removable-type takedown
   test for any report type (02, 16), and every read-path registry test the feature names. Wider runs use
   `--maxWorkers=3`.
2. `node node_modules/oxlint/bin/oxlint -c .oxlintrc.json --quiet <changed files>`, then `pnpm -s lint:ratchet &&
   pnpm -s a11y:ratchet` (no new warning, import cycle, boundary crossing or jsx-a11y finding).
3. **The touched-files type check** (0 errors), then `pnpm -s typecheck:strict`.
4. **The client build and bundle budget** (rule 3) when the brief says so, under the lock, with no server inside it.
5. Schema features: `prisma validate`, `prisma generate`, the migration diffed by hand against the schema, the
   additive-migration check.
6. `pnpm i18n:extract`, keeping only the feature's namespace file (and `feed.json` / `notice-language.json` /
   `errors.json` where the feature adds there); if the extractor churns unrelated catalogues, add the keys by hand.
7. `pnpm api:routes` when an endpoint module was added, moved or removed.
8. Registry features: `pnpm docs:deletion` and commit `docs/account-deletion.md` (02, 05, 06, 10, 17, 20).
9. `git commit` — the commit gate runs; a failure is fixed, never bypassed.

## Integration (between waves, one owner, nothing else running)

For each finished feature branch of the wave, in slot order:

1. `git merge --no-ff autonomous/s17-<slug>`. On a conflict in a generated file, take either side and regenerate;
   anchored files should not conflict (if one does, keep both features' blocks under their anchors); `errors.json`, the
   erasure registry and `notice-language.json` take both sides.
2. Regenerate: `pnpm api:routes`; the route tree (start `pnpm exec vite --port 7999 --strictPort`, wait until
   `app/routeTree.gen.ts` changes, **stop it**); `pnpm facts:generate`; `pnpm docs:site`; `pnpm docs:deletion`.
3. `pnpm exec prisma generate`, then the sliced `tsc`, alone.
4. **`pnpm build:frontend` and `scripts/check-bundle-budget.ts` after every wave**, under the lock, then `pnpm test` and
   `pnpm test:product` with `--maxWorkers=3`.
5. **Real-Postgres smoke test of every new query** (the integration suite's throwaway Postgres, `docs/testing.md` §8),
   through its own function: 10's invite cap under the lock (two concurrent 50th invites leave 50) and the private rule
   in each reader; 03's `CONCURRENTLY` index, `_ensure_valid`, the `DISTINCT ON` board (the `BigInt` id as a string);
   02's cap under the lock; 11's advance racing itself (one wins) with the RSVP reset; 16's takedown in each reader
   (calendar feed, digest, grid, v1 events); 09's daily rotation for a past day; 13's internal lobby on a running
   RMHBox process; 14's roster hooks (join, leave, remove, delete); 07's week query for a member with 200 friends;
   05's open-edition refusal racing itself and the `CONCURRENTLY` index; 20's eighth-seat cap racing itself and the week
   aggregate across a DST week; 08's season aggregate and "Start a new season" racing "Run again"; 06's raw self-join
   (table and column names, `bigint` counts) and the hub write; 18's friends board; 12's queue claim racing itself on a
   running RMHTube hub and a week nobody opened; 17's two friends' first solves racing (one advance) and the one-statement
   upsert for 200 friends; 19's claim racing itself and the candidate batches.
6. Review the diff against the brief and the specification's acceptance criteria; fix or send back. Check every read
   path the feature names: 10 and 16 (`PRIVATE_EVENT_READ_PATHS`, `EVENT_TAKEDOWN_READ_PATHS`, derived by scan), 02
   (takedowns for members and the GM's line), 03, 07, 17 and 18 (board privacy; 03's blocks through the private
   answer), 05 and 08 (viewer-dependent names never in a shared cache), 06 (no other member's account id), 15 (trivia
   lines withheld from every pack listing), 20 (minutes only to accepted members).
7. Commit the regenerated files (`pnpm check:consistency` runs as the hook).

After wave 7:

- Confirm `exportSprint17` carries 02, 05, 06, 10, 17 and 20's sections, that the erasure coverage test passes with every
  sprint 17 table classified and `TODO_CEILING = 4`, and that the plain-column registry has no unclassified model.
- `pnpm check:consistency --base main`, the sliced typecheck, `pnpm typecheck:strict`, `pnpm test`, `pnpm test:product`,
  `pnpm build` with `scripts/check-bundle-budget.ts` (the site-tier CSS must not grow, B5: 05, 07, 08, 10, 16, 18 and 19
  add site-tier UI with existing utilities only), and a real-browser pass over every new or changed page in Day and
  Night at 390 px and 1280 px, and once in `ar` with the catalogs pulled (`pnpm i18n:pull`); the app-tier surfaces
  (RMHBox 01, 13 and 15, RMHCharacters 02 and 14, Slice It 03, the daily desk 04, 07 and 17, Cursed Logic and Signal
  Forge 09, RMHTube 11 and 12, Gabriel's Horn 06, RMHStudy 20) in their own look; a series night (12) on a running
  RMHTube hub; Cursor Curling (01) and a party queueing
  RMHBox (13) on running hubs, since the production-build pass runs no realtime hub.

## Reporting

`summary.md` (written at integration) reports, per feature and in total, code lines (TypeScript, TSX, SQL, CSS, JSON
content under `data/`) separately from documentation lines, measured with `git diff --numstat` from the Wave 0 parent
commit to `HEAD`, filtered by extension, excluding generated files (`routeTree.gen.ts`, `route-table.server.ts`,
`docs/_generated/facts/`, `docs/site-reference/**`, `locales/**`, `docs/account-deletion.md`). It also lists the ratchets' values after the sprint (none
may rise), the touched-files type checks' results, whether any wave's client build or bundle budget failed, and the open
owner decisions this sprint met.

## Risks

- **Private events leaking (10, 14, 16, 19).** Invites widen who can see a private event; a reader that skips the rule
  would show a private game night to anyone. 10's `PRIVATE_EVENT_READ_PATHS` with a source scan, a test per reader, and
  16 building its takedown registry from the same list make a forgotten reader a failing test.
- **The daily rotation changing the past (09).** Appending games to `SEEDED_GAME_IDS` would reassign every past day;
  the versioned rotation and a pinned-days test hold it, and integration sets `ROTATION_V2_FROM` to the real merge day.
- **A cross-process call (13).** The party hub now depends on the RMHBox process; a 5 s timeout, a clear error and
  idempotent reaping keep a down RMHBox from leaking rooms or hanging a party.
- **Hub-written rows (06).** Gabriel's Horn's end-of-table write must never block or crash a table; it runs after the
  results broadcast and swallows nothing silently (it logs through the hub's logger).
- **Jobs that must act once (11, 19).** Each claims with a compare-and-set; integration races each against itself.
- **Moving `friendsAudience` (18).** A re-export from a `*.server.ts` module is exactly what broke sprint 14's client
  build; 18 runs the build and `server-stub-exports.test.ts`.
- **Money (05).** "Run again" must not move coins outside `createTournament`; a test pins that no seed pool is copied.
- **The desk's bundle (04).** A new route and an eighth mode on the desk; the game is a lazy chunk and the route module
  imports nothing heavy; the bundle budget decides.
- **Viewer-dependent answers (03, 05, 08, 17, 20).** Names hidden by blocks, bans or board privacy, and circle minutes,
  depend on the viewer; each such endpoint declares no cache policy and a test pins it (`api-cache-policy.test.ts`).
- **Hub-side queueing (12).** RMHTube queues a series week when the room loads; a compare-and-set claim and a
  best-effort path (logged, never blocking a join) keep it once-only and harmless.
- **Migration order against `main`.** `main`'s future-dated migrations can overtake; integration checks at each wave
  start.
- **Owner territory.** Nothing touches Flyover (`lib/flyover`, `components/flyover`), Editions, the World/Explore view,
  the shell frame or RMH PMC; no feature edits "Who to follow" (`lib/explore.server.ts`), which stays with the owner. If a brief
  finds it must edit one of those, it stops and reports.

## Validation

The design pass checked each specification against `origin/main` at `71d304d2e1` in the design worktree
(`/home/user/wt/s17-design`):

- **Paths:** every existing file a specification or brief cites was checked with a script over the backticked paths
  (files to be created are listed as such in each brief's "Create" list and were checked to be absent).
- **Models and registries:** every model (`Event`, `EventUpdate`, `Rsvp`, `RmhCharacterParty`,
  `RmhCharacterPartyMember`, `RmhCharacterPartyRoll`, `SliceRun`, `Chart`, `ChartReview`, `SongLeaderboard`,
  `DailyPuzzleScore`, `Tournament`, `TournamentEntrant`, `GabrielsHornPlayer`, `GabrielsHornTableRead`, `RmhTubeRoom`,
  `RmhTubeRoomRsvp`, `RmhTubeQueueItem`, `Playlist`, `PlaylistItem`, `PlaylistCollaborator`, `RmhStudyProfile`,
  `RmhStudySession`, `ArcadeSeedRun`, `GamePlaytimeDay`, `RMHboxMatch`, `RMHboxMatchPlayer`, `RmhboxPack`,
  `NotificationPreference`) and every registry (`DESK_MODES`, `AI_PUZZLE_MODES`, `SEEDED_GAME_IDS`, `SEEDED_GAMES`,
  `PACK_GAMES`, `PackGame`, `REPORT_ENTITY_TYPES`, `REMOVABLE_REPORT_ENTITY_TYPES`, `MEMBER_ITEM_REPORT_TYPES`,
  `REVERSIBLE_REMOVAL_TYPES`, `BOARD_PRIVACY_READ_PATHS`, `RESTRICTION_WRITERS`, `MEMBER_TEXT_MODELS`,
  `RESTRICTION_ENFORCEMENT_PATHS`, `USER_TEXT_RENDERERS`, `NOTICE_TEMPLATES`, `NoticeParamTypes`, `ERROR_CODES`,
  `PARAM_NAMES`, `ENDPOINTS`, `READ_SCOPES`, `DOCUMENTED_GROUPS`, `NULLABLE`, `NOTIFY_CATEGORIES`, `SOCKET_RATE_LIMITS`,
  `GAME_NIGHT_KIND`, `RECURRENCE_RULES`, `partyGames`, `registerPartyGame`, `TODO_CEILING`) named in a specification
  exists under that name.
- **"Nothing does it" claims** were each checked by grep: no event invite model and a private rule of host and RSVPs
  only; member game nights refused (`auth: 'admin'`); no per-chart board; no nonogram; no tournament series; no
  per-table Gabriel's Horn record; no weekly desk standing; no shared streak between friends on the desk; no season standings for tournaments; no
  circle or shared goal in RMHStudy; no playlist-following weekly party; only two seeded
  arcade games; no friends scope in `lib/arcade/runs.server.ts`; no weekly repeat on `RmhTubeRoom`; no RMHBox or Dream Rift `registerPartyGame`; no party session date; `PackGame` is three
  games; no `event` or `event-update` report type and no `moderatedAt` on either table; no calendar look-ahead outside
  the inactive-member digest; no `RRULE` writer (the calendar feed expands series).
- **Migrations:** every planned name sorts after the newest in `prisma/migrations`
  (`20270118090000_blog_announcement_emailed`).
- **Not repeated:** no feature duplicates sprints 1–16 (the README's rejected list names the near misses); 01 is the
  next RMHBox stub (one a sprint).
- **Owner territory:** `git log origin/main --since=2026-11-28` was read; the directories this sprint edits had only the
  UI-primitive and loading-state sweeps there (`features/rmhcharacters/ui`, `features/slice-it/ui`,
  `components/rmhtube/party`, `components/competitive/GameNightBoard.tsx`, `lib/tournaments/tournament.server.ts`), no
  redesign.
