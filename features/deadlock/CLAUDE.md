# features/deadlock: RMH Deadlock

> Scope: the Deadlock tracker at `/deadlock`. Repo-wide context: [`/CLAUDE.md`](../../CLAUDE.md); feature layout:
> [`features/CLAUDE.md`](../CLAUDE.md).

A full-screen app that tracks the **RMH Stack** (the members an admin adds) in Valve's Deadlock, lets anyone look up any
other account, and writes a daily AI briefing on the stack's games.

## Where things are

| Part            | Files                                                                                                                                          |
| --------------- | ---------------------------------------------------------------------------------------------------------------------------------------------- |
| Tables          | `prisma/schema/deadlock.prisma`: stack members, players, one row per player per match, one briefing per day                                    |
| Upstream reads  | `engine/upstream.server.ts`: the community API at `api.deadlock-api.com` (open, no key) and Steam's profile XML for vanity URLs                |
| Sync job        | `engine/sync.server.ts`: pg-boss cron `deadlock.sync` in the `jobs` worker, every 15 minutes (`7-59/15`), registered in `server/jobs/index.ts` |
| Derived figures | `engine/stats.ts` (pure, tested in `engine/__tests__/`)                                                                                        |
| Page data       | `engine/read.server.ts`: the stack overview (cached 60 s, tag `deadlock`), player reports, match boards                                        |
| Briefing        | `engine/briefing.server.ts`: facts computed from stored games, then `aiChat` (DeepSeek Flash) writes the text                                  |
| Admin           | `engine/admin.server.ts` and the `deadlock.members*` endpoints (`auth: 'admin'`)                                                               |
| Endpoints       | `engine/deadlock.contract.ts`, `api/*.server.ts` (run `pnpm api:routes` after adding one)                                                      |
| UI              | `ui/`, routes `app/routes/deadlock.tsx` and `app/routes/deadlock/`                                                                             |

## Rules the code depends on

- **Stored vs live.** Only stack members' matches are stored. Any other account is read live and cached for 10 minutes
  (`liveSource`), never written. Removing a member keeps their stored games, so adding them back resumes.
- **A win** is `match_result === player_team`; the upstream `player_match_outcome` is 0 for many old matches.
- **Which games count.** Figures are over matchmade games: game mode 1 (6v6) and match mode unranked, ranked or
  placement (`isMatchmade`). Private lobbies, bots and Street Brawl are listed in the history but not counted.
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
  `STEAM_API_KEY` is set, and from the community API for any account Steam gives no avatar. Vanity names resolve through
  `ResolveVanityURL` with the key, then the public profile XML. The key is in every request URL: never log a Steam URL
  or put one in an error.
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

## Settings

| Variable                | Default                        | Meaning                                                      |
| ----------------------- | ------------------------------ | ------------------------------------------------------------ |
| `DEADLOCK_TIMEZONE`     | `America/New_York`             | the tracker's day: "today", the activity calendar, briefings |
| `DEADLOCK_API_BASE_URL` | `https://api.deadlock-api.com` | the community API                                            |
| `DEEPSEEK_API_KEY`      | unset                          | needed for the daily briefing only                           |
| `STEAM_API_KEY`         | unset                          | Steam Web API profiles and vanity names (falls back without) |
