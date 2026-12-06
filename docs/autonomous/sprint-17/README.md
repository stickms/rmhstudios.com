# Sprint 17 — Every week, together: game nights, sessions, series and standings that repeat

Twenty features, chosen to the owner's rule for this sprint: each is something a member notices and uses every week,
and each specification says in one sentence who uses it, how often and what they could not do before. Most are about
the week as members actually live it on the site — the same friends, the same night, the same cup. Members can host
their own weekly game night with a rotation of games, live lobby codes and invites to a private night, which nothing
allowed before (game nights were admin-only and a private event had no way to invite anyone) (10); an RMHCharacters
party gets its next session on every player's calendar (14) and a journal the GM writes after it (02); a finished
tournament can run again as next week's edition, with its past champions shown and last week's players told (05); an
RMHTube watch party can repeat weekly, keeping its RSVPs and reminding again (11); the daily desk gets a weekly
standing among friends (07) and the arcade's daily run gets a friends board (18); and every Monday a member gets one
look at their week across events, game nights, sessions, watch parties and tournaments (19). Several give under-served
games and apps what their players reach for next: Cursor Curling, the next RMHBox stub, a physics round with sweeping
(01); a board for every Slice It chart, which sprints 13 and 14 deferred as "a design of its own" (03); a nonogram on the
daily desk, generated from the day and checked by a line solver so every puzzle has one logical solution (04); a history
of Gabriel's Horn tables and the people you play (06); Cursed Logic and Signal Forge in the arcade's daily run and
shared seeds, without changing any past day's run (09); RMHBox and Dream Rift co-op from a party in one click (13); and
community packs for Fact or Friction and Undercover Agent (15). A tournament series gets season standings, so every
week's finish counts (08); a weekly watch party can work through a playlist, opening each week with the next episodes
queued (12); two friends who both solve the daily desk keep a shared streak (17); and RMHStudy gets study circles, a
small group who see each other's focus minutes against their weekly goals (20). One gives events and their updates the
report path every other member-made thing has, with takedowns every calendar reader honours (16). (The independent
validation replaced four first-draft features — two developer-API reads, a recap addition and a follow-up closer — with
08, 12, 17 and 20; see the corrections below.) Each was checked against `origin/main` at `71d304d2e1` so it repeats nothing that exists. Specifications are in
[`features/`](features/), the build order in [`plan.md`](plan.md), implementer briefs in [`briefs/`](briefs/).

Every feature follows the Steel design language (`design.md`, `docs/plans/2026-11-11-steel-design-implementation.md`)
on the site tier (05's and 08's tournament page, 07's and 18's boards where they sit on site pages, 10 and 16 on events
and the calendar, 13's party bar, 15's packs page, 19's calendar and settings row) and the app tier's own look (L8)
in RMHBox (01, 13, 15's lobby), RMHCharacters (02, 14), Slice It (03), the daily desk (04, 07, 17), Gabriel's Horn
(06), Cursed Logic and Signal Forge (09), RMHTube (11, 12) and RMHStudy (20). None touches the areas the owner
is redesigning (Flyover, Editions, the World/Explore view, the site shell frame, RMH PMC) or the open sprint 16
decisions (phone formulas, model lane capacity, zoom threshold). None resolves a section-18 open decision (D1, D3, D6,
D7, D8, D10, D12) or an open owner decision; where a feature meets one, its specification keeps the default: no
feature reads another member's RMHBox history, so RMHBox per-minigame history privacy stays open; 10 refuses invitations across a block in either direction, and leaves "blocked members RSVPing to a blocker's events"
as it is.

The erasure registry is at four `todo` entries, each needing a product call; `TODO_CEILING` stays 4. Every new table is
classified by the feature that adds it (02, 05, 06, 10, 17, 20; 08 and 12 only add columns).

### Decisions taken by default (design pass, 2026-12-05)

The owner's standing rule is to take the most reasonable decision and record it. The design pass took these:

- **Member game nights are `Event` rows** (10), not a new model: `kind: 'game-night'` with the existing
  `GameNightMeta`, created through `createEvent`, so cohosts, reminders, updates, the calendar and the feed apply.
  Invites need a mutual follow or a shared community, so they cannot be used to reach strangers.
- **A private event is visible to its host, cohosts, RSVPs and invitees** (10); every reader is listed in
  `PRIVATE_EVENT_READ_PATHS` with a source-scan test.
- **Party sessions are private events with invites that follow the roster** (14); a party has one session series.
- **The party journal is GM-written only** (02), plain text, one pinned entry, 500 entries a party.
- **Chart boards count the current revision only** (03): an edited chart starts a new board and says how many runs were
  on earlier versions.
- **The nonogram is generated, not stored or model-written** (04): 10 × 10 on weekdays, 15 × 15 at weekends, accepted
  only when a line solver solves it without guessing; a score carries the grid and the server checks it.
- **"Run again" is host-pressed** (05), never automatic; it copies settings but never a seed pool (coins move only
  through `createTournament`); the next-edition notice skips self-excluded members when there is an entry fee.
- **Gabriel's Horn tables are stored only when a signed-in member sat** (06); seats are de-identified at erasure.
- **The desk week is Monday to Sunday in the desk's own day keys** (07), one point a solve and one for first among
  friends; nothing is stored.
- **The daily rotation is versioned** (09) so appending games never reassigns a past day.
- **Weekly watch parties keep their RSVPs** (11); there is no per-week skip this sprint.
- **Season points are a fixed table** (08: 10/7/5/4/2/1/0 by finish); a host starts a new season only from the next
  edition, so a running season is never cut; hidden players stay ranked as "A player".
- **A series night queues in the hub when the week's room opens** (12), never from the job, and advances only after a
  week that was opened, so a missed week skips nothing.
- **RMHBox is reached over an internal HTTP call with the shared internal secret** (13), with a 5 s timeout and
  idempotent reaping.
- **Trivia pack questions are private to their author** (15) on the public packs page and in every pack listing.
- **Platform events cannot be reported** (16); community moderators keep their own delete.
- **A shared desk day needs both solves on that day** (17), so streaks cannot be backfilled; one row a pair, updated
  in one statement after the score commits.
- **Study circles are 2–8 mutual follows** (20) who accepted an invite; minutes are seen only by accepted members, and
  the Monday line is computed on read (no job, no notice beyond the invite).
- **The week-ahead notice is on by default, Monday 08:00–09:59 local, only when the week has something** (19), with its
  own switch and the `events` category's channels.

## Features

| #   | Feature | Surface | Wave | Schema |
| --- | ------- | ------- | ---- | ------ |
| 01  | [Cursor Curling in RMHBox](features/01-cursor-curling.md) | RMHBox picker, rounds, history | 1 | no |
| 02  | [A session journal for RMHCharacters parties](features/02-party-journal.md) | Party view, the queue | 2 | yes |
| 03  | [A board for every Slice It chart](features/03-chart-boards.md) | Song details, chart board | 1 | index |
| 04  | [Nonogram on the daily desk](features/04-nonogram.md) | `/daily/nonogram`, the desk | 2 | no |
| 05  | [Run a tournament again: tournament series](features/05-tournament-series.md) | `/tournaments/$id` | 4 | yes |
| 06  | [Your tables in Gabriel's Horn](features/06-horn-tables.md) | Gabriel's Horn menu | 6 | yes |
| 07  | [This week on the desk: weekly standings with friends](features/07-desk-week.md) | The desk's friends board | 4 | no |
| 08  | [Season standings for tournament series](features/08-series-standings.md) | `/tournaments/$id` series section | 5 | column |
| 09  | [Cursed Logic and Signal Forge join the daily run and shared seeds](features/09-seeded-roguelikes.md) | Arcade, both games | 3 | no |
| 10  | [Host your own game night, with invites](features/10-game-nights.md) | Events, community events, `/calendar` | 1 | yes |
| 11  | [Weekly watch parties in RMHTube](features/11-tube-weekly.md) | RMHTube parties, calendars | 2 | yes |
| 12  | [Series nights: a weekly watch party works through a playlist](features/12-series-nights.md) | RMHTube parties | 6 | columns |
| 13  | [Parties can queue RMHBox and Dream Rift co-op](features/13-party-rmhbox.md) | The party bar | 3 | no |
| 14  | [Schedule the party's next session](features/14-party-sessions.md) | Party view, `/calendar` | 4 | yes |
| 15  | [Community packs for Fact or Friction and Undercover Agent](features/15-trivia-packs.md) | `/rmhbox-packs`, RMHBox lobby | 5 | no |
| 16  | [Report an event or an event update](features/16-event-reports.md) | Events, the queue | 3 | yes |
| 17  | [Streaks with friends on the daily desk](features/17-desk-streaks.md) | `/daily` | 7 | yes |
| 18  | [Friends boards for the arcade's daily run and shared seeds](features/18-arcade-friends.md) | Arcade run panel | 6 | no |
| 19  | [Your week ahead](features/19-week-ahead.md) | Monday notice, `/calendar`, notification settings | 7 | yes |
| 20  | [Study circles in RMHStudy](features/20-study-circles.md) | `/rmhstudy` | 5 | yes |

### Why each one

- **01** — the next RMHBox stub (one a sprint); the design was written in `docs/rmhbox/design-spec/minigames-3.md` and
  every minigame so far is words, drawing or trivia.
- **02, 14** — a party had a roster, initiative and rolls but no date and no memory; a weekly campaign needs both.
- **03** — the song board mixes every community chart of a song; players play charts.
- **04** — an eighth daily puzzle that is pure logic, honest by construction (the server checks the grid).
- **05** — weekly cups are re-entered by hand today; a series also gives every edition its history.
- **06** — Gabriel's Horn forgot every table the moment it ended.
- **07, 18** — the desk and the arcade are daily habits with no friends view over a week or outside the top 25.
- **08** — a series named each week's champion but added nothing up; a runner-up four weeks running had nothing to show.
- **09** — both roguelikes already run from a seed; the arcade only rotated two games.
- **10** — members could not host a game night or invite anyone to a private event.
- **11** — weekly watch parties were rescheduled by hand every week.
- **12** — a weekly party repeated the date but not the content; the host rebuilt the queue by hand each week.
- **13** — the biggest party game was the one a party could not queue.
- **15** — two RMHBox games with fixed content; the pack path is built and moderated.
- **16** — events and their updates were the last member text in the calendar with no report path.
- **17** — a desk streak was only ever your own; two friends keeping the habit had nothing shared.
- **19** — a week's plans lived in four apps; the only summary was an email for inactive members.
- **20** — a weekly focus goal was private; a revision group could not hold each other to a week.

## Rejected ideas

| Idea | Why not |
| ---- | ------- |
| "Who to follow" lists banned members and the deleted-user sentinel (`lib/explore.server.ts`) | Explore is being redesigned by the owner on `main`; recorded as a follow-up instead of touched. |
| A weekly digest of events for active members by email | The digest (`lib/digest/assemble.server.ts`) is deliberately a re-engagement email for inactive members; 19 gives active members an in-app summary instead. |
| Kowloon Knockout fight records | The game is host-authoritative (the host's client simulates and broadcasts); a record would be client-claimed. A design of its own. |
| A daily-desk archive | Past days already play within the desk's past-days window (`daily-puzzles.puzzle.server.ts`). |
| Saved dice macros in RMHCharacters | The roll bar and party roll log already cover named rolls; a third RMHCharacters feature this sprint would crowd one app. |
| Human Tetris, Pixel Pushers, Scroll Soul (RMHBox stubs) | One RMHBox stub a sprint (01); they wait. |
| Slice It practice loops, setlists, packs | Exist (`drill.ts`, `setlist.server.ts`, `packs.server.ts`). |
| Build release notices, build issues | Exist (`build-release`, `build-issues-*` notices). |
| Availability polls for a party session | `AvailabilityPoll` already exists and can be used beside 14; folding it in would double the feature. |
| RMHMusic, the library reader, Homes, Med Schools, RMH Exchange | Heavy owner activity on `main` since 2026-11-28; avoided. |
| Reading-spacing settings | Would grow the site CSS, which B5 only lets shrink. |
| The daily desk in the developer API (first-draft 08) | Validation: a read API for member bots has a narrow audience and is plumbing, not a feature a member notices weekly; replaced by 08 season standings. |
| RMHBox in the developer API (first-draft 17) | Validation: as above, and it met the open RMHBox history-privacy decision; replaced by 17 desk streaks. |
| Games and apps in the weekly recap and Wrapped (first-draft 12) | Validation: five aggregate counts in a pull-only `/progress` section were too slight; replaced by 12 series nights. |
| Sprint 15's open follow-ups (first-draft 20: The House offline clear, chart-review reports) | Validation: real hardening, but not a member-visible weekly feature; kept as owner follow-ups below, replaced by 20 study circles. |
| Automatic weekly tournaments | An unattended cron would open cups nobody runs; 05's host-pressed "Run again" is the weekly action. |

### Corrections from the design pass's own validation (2026-12-05)

- 07: `friendsAudience` is the viewer and **mutual** follows, already without hidden and blocked members; the spec first
  said "followed members, capped at 200". Banned members are removed by the board's existing `listedWhere` rule.
- 11: the calendar feed writes no `RRULE` (it expands series into dated entries in `lib/calendar/feed-entries.ts`); the
  weekly party follows that instead of the RRULE first written.
- 15: Fact or Friction and Undercover Agent have no `settings.ts`; 15 creates them from Identity Crisis's.
- 10: game nights already exist as platform events with `GameNightMeta` and lobby codes; 10 opens them to members
  rather than adding a second model.
- plan: `scripts/check-migration-safety.ts` has no foreign-key rule; the plan's claim about a `NOT VALID` pattern was
  removed.

### Corrections from the independent validation (2026-12-06)

The validation re-read every specification and brief against the worktree at `28fdca9515`, judged each on the owner's
rule (a member notices it and uses it regularly; not plumbing), and fixed what follows in place.

**Replaced (renumbering kept):** 08 the daily desk in the developer API → **08 season standings for tournament
series**; 12 games and apps in the weekly recap → **12 series nights in RMHTube**; 17 RMHBox in the developer API →
**17 streaks with friends on the daily desk**; 20 sprint 15's follow-ups → **20 study circles in RMHStudy**. Each
replacement's gap was checked in code (no standings or season on tournaments, no playlist-following party, no shared
desk streak, no group or shared goal in RMHStudy). New specs, briefs, anchors, migrations
(`20270125050100_s17_study_circles`, `20270125050300_s17_series_seasons`, `20270125060300_s17_tube_series`,
`20270125070100_s17_desk_friend_streaks`) and plan rows were written; no sprint 17 feature touches `/api/v1`, the SDK
or the developer docs any more, and the report path is 02 and 16 only.

**Fixed per feature:**

- **01:** RMHBox has 13 live minigames (the count was wrong); the departures from `minigames-3.md` §3 (a single aim
  phase, seat order reversed each end, 15 Hz broadcasts, ±30° aim) are now stated as deliberate; a new R5 NFR: the
  server interval and the client `requestAnimationFrame` run only while a stone moves, nothing at rest.
- **03:** a block cannot be applied inside a publicly cached board; blocks now come through the private "me" answer
  (`hiddenHandles`) and the client drops and renumbers, so the cached answer holds no viewer data.
- **05:** "Run again" copied fields `createTournament` does not take (`visibility`, `minPlayers`, `swissRounds`,
  `rakeBps`); it now copies only real inputs. `createTournament` opens its own transaction, so the open-edition check
  could race it: the brief now extracts `createTournamentTx(tx, opts)` so lock, check and create share one transaction
  on `tournament-series:<root id>`. The next start's zone comes from the browser; the series GET is uncached.
- **06:** blocked and banned members are excluded from "People you play"; a "bounded recording" NFR; erasure deletes a
  table left with no member seat.
- **09:** the modifier presets named pacts and modes that do not exist; they now use the real ids (Cursed Logic
  `glassCannon` and `PACT_IDS`; Signal Forge `steady` and ascensions 3 and 6 under `MAX_ASCENSION` 10).
- **10:** the private-read list missed readers; FR-4 is now a source-derived scan with the full reader set
  (`lib/events.server.ts`, `lib/events/{cohosts,occurrences,updates,waitlist}.server.ts`,
  `lib/calendar/{my-events,feed,polls,office-hours}.server.ts`, both game-night modules, `lib/schedule/grid.server.ts`,
  `lib/api/v1/events.server.ts`, the ICS route, `lib/communities/modlog.server.ts`, `lib/digest/assemble.server.ts`)
  and a named exempt list (the admin lookup and the schedule admin). The availability-poll invitee is already a reader
  under `canViewPrivateEvent`. New FR-4a: `memberEventWhere` pinned `kind: 'event'` and would have hidden member game
  nights; it now admits `'game-night'`.
- **13:** the ticket rides router state, never a URL; `ticketSecretConfigured()` refuses when the shared secret is
  unset (the per-process random fallback would never verify across processes); the RMHBox process keeps its own
  used-ticket set; the internal routes stay under `/internal/…`, which Apache does not expose (it proxies only
  `/rmhbox-ws/`), with a test; replay and ban cases added.
- **15:** the spoiler NFR now matches the code (no editor path, no category leak, `listPacks` and `PackView` never
  return prompts; only the hub's `loadPackPrompts` reads them) and the answer is never sent before the reveal.
- **16:** `EVENT_TAKEDOWN_READ_PATHS` is 10's derived set plus the `EventUpdate` readers, not a hand list.
- **19:** one send window (08:00–09:59 local; two texts disagreed); the zone falls back
  `NotificationPreference.tz` → `ProfilePlus.timezone` → `America/New_York`; recurring series started long ago are
  candidates; DST tests for New York, London and Adelaide; 11's weekly parties are listed as occurrences.
- **Briefs:** paths, gotchas and "merged before" lines updated to match; every brief states `/api/v1` is unchanged.
- **Plan:** precondition anchors, namespaces (20), erasure/export/notice/refusal/restriction/board-privacy anchors for
  the new features; the wave table (wave 5: 20, 15, 08; wave 6: 06, 18, 12; wave 7: 17, 19), one erasure feature a
  wave, schema files split so no two features in a wave share one; dependency chains for tournaments, RMHTube and the
  desk; the SDK step and API risk removed; integration smoke and read-path checks rewritten for the new features.

## Follow-ups this design records for the owner

- **"Who to follow"** (`lib/explore.server.ts`) lists banned members and the deleted-user sentinel (sprint 15's
  integration); left for the Explore redesign.
- **S15-04** (HUD files served immutable for a year) and **S15-11** (Hit Dice on a long rest) remain owner calls.
- **Gabriel's Horn table retention** (06): rows are small and not pruned this sprint.
- **A per-week skip for weekly watch parties** (11) is a natural next step, left out to keep the feature finished
  (standings across a series, once recorded here, are now 08).
- **S15-02, The House's offline clear** of another member's run, and **reports for Slice It chart reviews** (no
  `moderatedAt` or report type on `ChartReview`): first drafted as feature 20, replaced at validation; still open.
- **A developer-API read of the daily desk and of RMHBox** for member bots: dropped at validation; worth a design
  once RMHBox history privacy is decided.
- **Versecraft's endings** progress screen still counts endings no generated story can reach.

## Totals (filled in at integration)

Code and documentation line counts per feature are reported in `summary.md` at the end of the sprint, measured as
`plan.md` §Reporting describes, together with the ratchets' values (none may rise).
