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
community packs for Fact or Friction and Undercover Agent (15). The weekly recap learns games and apps (12). Two give
member bots the desk (08) and RMHBox (17) in the developer API. One gives events and their updates the report path every
other member-made thing has, with takedowns every calendar reader honours (16). One is hardening from sprint 15's
follow-up list: The House's offline clear of another member's run (S15-02) and the chart-review report path (20). Each
was checked against `origin/main` at `71d304d2e1` so it repeats nothing that exists. Specifications are in
[`features/`](features/), the build order in [`plan.md`](plan.md), implementer briefs in [`briefs/`](briefs/).

Every feature follows the Steel design language (`design.md`, `docs/plans/2026-11-11-steel-design-implementation.md`)
on the site tier (05's tournament page, 07's and 18's boards where they sit on site pages, 10 and 16 on events and the
calendar, 12's recap, 13's party bar, 15's packs page, 19's calendar and settings row) and the app tier's own look (L8)
in RMHBox (01, 13, 15's lobby), RMHCharacters (02, 14), Slice It (03, 20), the daily desk (04, 07), Gabriel's Horn
(06), Cursed Logic and Signal Forge (09), RMHTube (11) and The House Always Wins (20). None touches the areas the owner
is redesigning (Flyover, Editions, the World/Explore view, the site shell frame, RMH PMC) or the open sprint 16
decisions (phone formulas, model lane capacity, zoom threshold). None resolves a section-18 open decision (D1, D3, D6,
D7, D8, D10, D12) or an open owner decision; where a feature meets one, its specification keeps the default: 17 returns
only the key owner's own RMHBox matches and names no other player, so RMHBox per-minigame history privacy stays open;
10 refuses invitations across a block in either direction, and leaves "blocked members RSVPing to a blocker's events"
as it is.

The erasure registry is at four `todo` entries, each needing a product call; `TODO_CEILING` stays 4. Every new table is
classified by the feature that adds it (02, 05, 06, 10).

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
- **App figures never reach the recap's narrative model** (12), following Wrapped's own rule for play time.
- **RMHBox is reached over an internal HTTP call with the shared internal secret** (13), with a 5 s timeout and
  idempotent reaping.
- **Trivia pack questions are private to their author** (15) on the public packs page and in the API (17).
- **Platform events cannot be reported** (16); community moderators keep their own delete.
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
| 08  | [The daily desk in the developer API](features/08-api-desk.md) | `/api/v1/daily-puzzles*`, `/api/v1/me/daily-puzzles/*` | 5 | no |
| 09  | [Cursed Logic and Signal Forge join the daily run and shared seeds](features/09-seeded-roguelikes.md) | Arcade, both games | 3 | no |
| 10  | [Host your own game night, with invites](features/10-game-nights.md) | Events, community events, `/calendar` | 1 | yes |
| 11  | [Weekly watch parties in RMHTube](features/11-tube-weekly.md) | RMHTube parties, calendars | 2 | yes |
| 12  | [Games and apps in the weekly recap and Wrapped](features/12-recap-apps.md) | `/progress` | 6 | no |
| 13  | [Parties can queue RMHBox and Dream Rift co-op](features/13-party-rmhbox.md) | The party bar | 3 | no |
| 14  | [Schedule the party's next session](features/14-party-sessions.md) | Party view, `/calendar` | 4 | yes |
| 15  | [Community packs for Fact or Friction and Undercover Agent](features/15-trivia-packs.md) | `/rmhbox-packs`, RMHBox lobby | 5 | no |
| 16  | [Report an event or an event update](features/16-event-reports.md) | Events, the queue | 3 | yes |
| 17  | [RMHBox in the developer API](features/17-api-rmhbox.md) | `/api/v1/me/rmhbox/*`, `/api/v1/rmhbox/packs*` | 7 | no |
| 18  | [Friends boards for the arcade's daily run and shared seeds](features/18-arcade-friends.md) | Arcade run panel | 6 | no |
| 19  | [Your week ahead](features/19-week-ahead.md) | Monday notice, `/calendar`, notification settings | 7 | yes |
| 20  | [Sprint 15's open follow-ups: the House offline clear and chart review reports](features/20-s15-gaps.md) | The House, Slice It reviews | 5 | yes |

### Why each one

- **01** — the next RMHBox stub (one a sprint); the design was written in `docs/rmhbox/design-spec/minigames-3.md` and
  every minigame so far is words, drawing or trivia.
- **02, 14** — a party had a roster, initiative and rolls but no date and no memory; a weekly campaign needs both.
- **03** — the song board mixes every community chart of a song; players play charts.
- **04** — an eighth daily puzzle that is pure logic, honest by construction (the server checks the grid).
- **05** — weekly cups are re-entered by hand today; a series also gives every edition its history.
- **06** — Gabriel's Horn forgot every table the moment it ended.
- **07, 18** — the desk and the arcade are daily habits with no friends view over a week or outside the top 25.
- **08, 17** — member bots for friend groups are a real use of the API; the two most daily things had no endpoint.
- **09** — both roguelikes already run from a seed; the arcade only rotated two games.
- **10** — members could not host a game night or invite anyone to a private event.
- **11** — weekly watch parties were rescheduled by hand every week.
- **12** — the weekly recap described only posting.
- **13** — the biggest party game was the one a party could not queue.
- **15** — two RMHBox games with fixed content; the pack path is built and moderated.
- **16** — events and their updates were the last member text in the calendar with no report path.
- **19** — a week's plans lived in four apps; the only summary was an email for inactive members.
- **20** — the sprint 15 follow-ups that need no product call.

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
| Automatic weekly tournaments | An unattended cron would open cups nobody runs; 05's host-pressed "Run again" is the weekly action. |

### Corrections from the design pass's own validation (2026-12-05)

- 07: `friendsAudience` is the viewer and **mutual** follows, already without hidden and blocked members; the spec first
  said "followed members, capped at 200". Banned members are removed by the board's existing `listedWhere` rule.
- 08: v1 route files nest as folders (`app/routes/api/v1/slice-it/charts/$id.ts`), not dotted names; the paths were
  corrected.
- 11: the calendar feed writes no `RRULE` (it expands series into dated entries in `lib/calendar/feed-entries.ts`); the
  weekly party follows that instead of the RRULE first written.
- 12: there is no `components/progress/`; the recap renders in `components/feed/RecapColumn.tsx` and Wrapped in
  `WrappedColumn.tsx`.
- 15: Fact or Friction and Undercover Agent have no `settings.ts`; 15 creates them from Identity Crisis's.
- 10: game nights already exist as platform events with `GameNightMeta` and lobby codes; 10 opens them to members
  rather than adding a second model.
- plan: `scripts/check-migration-safety.ts` has no foreign-key rule; the plan's claim about a `NOT VALID` pattern was
  removed.

## Follow-ups this design records for the owner

- **"Who to follow"** (`lib/explore.server.ts`) lists banned members and the deleted-user sentinel (sprint 15's
  integration); left for the Explore redesign.
- **S15-04** (HUD files served immutable for a year) and **S15-11** (Hit Dice on a long rest) remain owner calls.
- **Gabriel's Horn table retention** (06): rows are small and not pruned this sprint.
- **A per-week skip for weekly watch parties** (11) and **standings across a tournament series** (05) are natural next
  steps, left out to keep each feature finished.
- **Versecraft's endings** progress screen still counts endings no generated story can reach.

## Totals (filled in at integration)

Code and documentation line counts per feature are reported in `summary.md` at the end of the sprint, measured as
`plan.md` §Reporting describes, together with the ratchets' values (none may rise) and the follow-ups 20 closed.
