# features/deadlock: RMH Deadlock

> Scope: the Deadlock tracker at `/deadlock`. Repo-wide context: [`/CLAUDE.md`](../../CLAUDE.md); feature layout:
> [`features/CLAUDE.md`](../CLAUDE.md).

A full-screen app that tracks the **RMH Stack** (the members an admin adds) in Valve's Deadlock, lets anyone look up any
other account, and writes a daily AI briefing on the stack's games. Its game-wide tabs (heroes, items, builds,
leaderboard, patches) read the whole game, not just the stack.

## Where things are

| Part            | Files                                                                                                                                                                   |
| --------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Tables          | `lib/db/schema/deadlock.ts`: stack members, players, one row per player per match, one briefing per day                                                                 |
| Upstream reads  | `engine/upstream.server.ts`: the community API at `api.deadlock-api.com` (open, no key); Steam ids, custom URLs and profiles via `lib/steam`                            |
| Sync job        | `engine/sync.server.ts`: pg-boss cron `deadlock.sync` in the `jobs` worker, every 15 minutes (`7-59/15`), registered in `server/jobs/index.ts`                          |
| Derived figures | `engine/stats.ts` and `engine/impact.ts` (pure, tested in `engine/__tests__/`)                                                                                          |
| Page data       | `engine/read.server.ts`: the stack overview (cached 60 s, tag `deadlock`), player reports, match boards                                                                 |
| Briefing        | `engine/briefing.server.ts`: facts computed from stored games, then `aiChat` (DeepSeek Flash) writes the text                                                           |
| Admin           | `engine/admin.server.ts`, the `deadlock.members*`, `deadlock.stack.order` and `deadlock.settings` endpoints (`auth: 'admin'`), `/deadlock/stack`                        |
| Game-wide pages | `engine/meta.ts` (pure shaping, tested), `engine/meta.server.ts` (cached reads); `/deadlock/heroes`, `/heroes/$heroId`, `/items`, `/builds`, `/leaderboard`, `/patches` |
| Members' builds | `engine/build.ts` (pure: cleanup, share code, import parsing, text export), `engine/builds.server.ts` (store), `/deadlock/b/$slug`, `/editor`, `/my-builds`             |
| Build advisor   | `engine/advisor.ts` (pure: heroes named, reply parsing), `engine/advisor.server.ts` (facts, prompt, `aiChat`), `/deadlock/ask`                                          |
| Endpoints       | `engine/deadlock.contract.ts`, `api/*.server.ts` (run `pnpm api:routes` after adding one)                                                                               |
| UI              | `ui/`, routes `app/routes/deadlock.tsx` and `app/routes/deadlock/` (`/deadlock` stats, `/deadlock/stack` members and editing)                                           |

## In Rust

`/deadlock/stack`, `/heroes`, `/heroes/$heroId`, `/items`, `/builds`, `/leaderboard`, `/patches` and `/match/$matchId`
are drawn by the Rust server (`web-rs/crates/pages/play/src/deadlock/`, presses in `browser/deadlock.rs`), from the same
endpoints and with the React pages' classes, so `deadlock.css` styles both. A change to one of these pages or to the
frame goes into both. The other pages, an admin's `/stack`, and a game-build list with no language named for a reader
whose language has builds of its own are React's. A match page whose read fails is React's too, which says why. Numbers
are written from a table the build takes from `Intl` (`scripts/web-rs/deadlock.ts`); `calc/deadlock.rs` holds its test.

## Rules the code depends on

- **Stored vs live.** Only stack members' matches are stored. Any other account is read live and cached for 10 minutes
  (`liveSource`), never written. Removing a member keeps their stored games, so adding them back resumes.
- **A win** is `match_result === player_team`; the upstream `player_match_outcome` is 0 for many old matches.
- **Which games count.** Figures are over matchmade games: game mode 1 (6v6) and match mode unranked, ranked or
  placement (`isMatchmade`). Private lobbies, bots and Street Brawl are listed in the history but not counted, except
  that impact also weighs matchmade Street Brawl games (below).
- **The stack page.** `/deadlock/stack` (`ui/StackRoster.tsx`, `ui/StackAdmin.tsx`) lists the members in the order an
  admin set (`sortOrder`) with their callsign and bio, for everyone. An admin edits there, not on the stats page: each
  member's display name, callsign (`nickname`) and bio, the order, sync and remove, the add form, and the impact
  weights. The player page links an admin to the member's card (`#member-<accountId>`).
- **Impact by kind of game** (`engine/impact.ts`). Ranked (with placement), unranked and Street Brawl games
  (`impactMode`) are scored apart, each player against the others who played that kind, then blended by games played
  times the kind's weight. The weights live in the one `DeadlockSettings` row (defaults 1, 0.7, 0.3; 0 leaves a kind
  out) and ride on the stack overview, so the page, the OG card and the briefing rank alike. The other figures on the
  page stay 6v6 matchmade.
- **Rank.** A badge is `tier * 10 + subrank`. `ranked_delta` is rank points, not subranks.
- **Scoreboard detail** (damage, healing, accuracy, MVP, items) comes from `/v1/matches/{id}/metadata`, about 750 KB a
  match, so each sync fetches at most 24, for the last 21 days only. Per-minute damage figures are over those games.
- **Pictures** are never hot-linked. Hero, rank and item art is committed under `public/sprites/deadlock/` (record
  there, list in `engine/art.ts`). `/sprites` is not in the Docker image: it is published to the CDN, so every path goes
  through `ART_BASE` (`asset()` from `@/lib/storage/asset`), and the portrait frame masks in `ui/deadlock.css` read
  `--dl-frame-backer` and `--dl-frame-border`, which `ui/DeadlockApp.tsx` sets from it. A bare `/sprites/...` path works
  in dev and 404s in production. `engine/assets.server.ts` serves those files and sends anything newer, and Steam
  avatars, through `/api/deadlock/img`, which only fetches the hosts in `engine/img.ts` (`CREDITS.md`).
- **Profiles** (name, avatar, profile link, country) come from the Steam Web API's `GetPlayerSummaries` when
  `STEAM_API_KEY` is set, and from the community API for any account Steam gives no avatar. Steam ids in every form,
  custom profile links and bare custom names are read by the shared `lib/steam` (`ids.ts` client-safe,
  `web-api.server.ts` for `ResolveVanityURL` and summaries); a new Steam feature uses it too. The key is in every
  request URL: never log a Steam URL or put one in an error.
- **Game-wide pages.** Hero, item, matchup and ability-order figures come from the community API's `/v1/analytics/*`
  over matchmade 6v6 games (ranked and unranked) in a rank bracket (by the match's average badge) and a window (since
  the last big patch, 7 or 30 days); builds from `/v1/builds`, leaderboards from `/v1/leaderboard/*`, patch notes from
  Steam's news feed through `lib/steam/news.server.ts`. Nothing is stored: each read is cached an hour or so, keyed only
  by those fixed choices. The API sheds load when uncached queries pile up, so a hero's page asks for its sections one
  after another and a failed section is left empty, not cached. Rates are over player-games (`meta.ts` header); a row
  under 1,000 games is marked. Builds follow the reader's language (`buildLanguageFor`), with every language one chip
  away. A leaderboard entry is matched to the stack when one of its possible accounts is a member, and says "maybe".
- **Type.** Valve's own faces, from the game (`app/fonts/deadlock.css`, files in `app/fonts/valve/`, recorded in
  `app/fonts/CREDITS.md`): VALVE Oracle (`--dl-display`) for the wordmark, titles, names and headings, VALVE Pulp's
  small caps (`--dl-figure`) for figures, labels and buttons, and the site's body face (PP Neue Montreal unless the
  reader chose another) for long text. Both are preloaded and `swap` behind metric-matched fallbacks. Pulp's digits are
  proportional, so table numbers (`.dl-num`) stay in the body face. Pages carry no kicker line above the title.
- **Motion.** Everything that animates is CSS on transform and opacity and runs once, except the souls rising behind
  today's leader: `engine/souls.ts` (pure, tested) drawn by `ui/souls.worker.ts` on an OffscreenCanvas at 30 Hz, started
  and stopped by `ui/useSouls.ts` (off screen, hidden or unfocused tab, Still, reduced motion). The main thread requests
  no frames; keep it that way, or the loop needs an entry in `lib/__tests__/raf-loop-allowlist.test.ts`.
- **The briefing** carries no "written by AI" label (owner's request, 2026-12-15). It is written in the house voice of
  the blog's Department of Propaganda posts: a directive line, "The bottom line" bullets, two or three short headed
  sections and a sign-off to the warriors. The prompt keeps it to the games (no real politics, no real violence, never
  claiming to be or quoting a real person) and to the numbers it is given; `cleanBriefing` flattens what the model adds
  and `engine/briefing-format.ts` turns the body into heads, lists and paragraphs, drawn as text, never HTML. It is
  rewritten through the day when new games arrive, at most once an hour; without `DEEPSEEK_API_KEY` nothing is written
  and the panel says so.
- **Members' builds.** A signed-in member makes builds (hero, name, notes, up to eight phases of items with notes, an
  ability order) and keeps up to 200. Each is private, unlisted (anyone with the link) or public (listed on the builds
  tab's "From members" view and on the owner's profile under Made here). Others save a build or copy it into their own
  (a fork, counted on the source). Item and ability ids are unsigned 32-bit numbers, so their columns are `BIGINT[]`;
  convert at the store's edge and nowhere else. Reports, takedowns and restores go through the workshop moderation path
  (`deadlock-build`, `lib/moderation/workshop-moderation.ts`): a takedown stamps `moderatedAt` and makes it private.
- **Import and export.** Valve has no API that writes a build into the game, so nothing here pushes one there. Import
  reads an in-game build id (the community API's `/v1/builds?build_id=`), a `DLB1.` share code or a link to a build here
  (`parseImportInput`); with a Steam sign-in linked to the RMH account, the member's own published in-game builds are
  listed (`author_id`) and import in one press. Export is the link, the share code, plain text to rebuild it in the
  game's editor, and the in-game id of an imported build. In-game builds are cached 10 minutes; nothing else is kept.
- **The build advisor** (`/deadlock/ask`, members only). The server finds the heroes a question names (`readQuestion`),
  reads their game-wide figures (matchups, items, items against the named enemies, ability order) and hands those to
  `aiChat` as the only facts the answer may use; the member's words go in as data. A build in the reply is kept only
  with items the game has, then may be saved (private) or opened in the editor. Limits: 6 a minute per member, 120 a
  minute and `DEADLOCK_ADVISOR_DAILY_CAP` a day across the site, and the site-wide AI budget.

## Settings

| Variable                     | Default                        | Meaning                                                      |
| ---------------------------- | ------------------------------ | ------------------------------------------------------------ |
| `DEADLOCK_TIMEZONE`          | `America/New_York`             | the tracker's day: "today", the activity calendar, briefings |
| `DEADLOCK_API_BASE_URL`      | `https://api.deadlock-api.com` | the community API                                            |
| `DEEPSEEK_API_KEY`           | unset                          | needed for the daily briefing and the build advisor          |
| `STEAM_API_KEY`              | unset                          | Steam Web API profiles and vanity names (falls back without) |
| `DEADLOCK_ADVISOR_DAILY_CAP` | `4000`                         | build advisor questions a day, across the site               |
