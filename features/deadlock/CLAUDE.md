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
  there, list in `engine/art.ts`); `engine/assets.server.ts` serves those files and sends anything newer, and Steam
  avatars, through `/api/deadlock/img`, which only fetches the hosts in `engine/img.ts` (`CREDITS.md`).
- **Motion.** Everything that animates is CSS on transform and opacity and runs once, except the souls rising behind
  today's leader: `engine/souls.ts` (pure, tested) drawn by `ui/souls.worker.ts` on an OffscreenCanvas at 30 Hz, started
  and stopped by `ui/useSouls.ts` (off screen, hidden or unfocused tab, Still, reduced motion). The main thread requests
  no frames; keep it that way, or the loop needs an entry in `lib/__tests__/raf-loop-allowlist.test.ts`.
- **The briefing** is labelled as AI-written in a parody briefing voice wherever it shows. Its prompt keeps it to the
  games (no real politics) and to the numbers it is given. It is rewritten through the day when new games arrive, at
  most once an hour; without `DEEPSEEK_API_KEY` nothing is written and the panel says so.

## Settings

| Variable                | Default                        | Meaning                                                      |
| ----------------------- | ------------------------------ | ------------------------------------------------------------ |
| `DEADLOCK_TIMEZONE`     | `America/New_York`             | the tracker's day: "today", the activity calendar, briefings |
| `DEADLOCK_API_BASE_URL` | `https://api.deadlock-api.com` | the community API                                            |
| `DEEPSEEK_API_KEY`      | unset                          | needed for the daily briefing only                           |
