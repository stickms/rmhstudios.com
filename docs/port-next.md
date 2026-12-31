# The move to Rust: where it stands and what is next

Written on 2026-12-31, when the work was paused. How it is built: [web-rs.md](web-rs.md), [rust-api.md](rust-api.md),
[rust-games.md](rust-games.md), [rust-source.md](rust-source.md). Known gaps of each part: [port-left/](port-left/).

Two commands say what is left, and are more exact than this page:

- `node scripts/web-rs/react-left.mjs`: addresses React still draws ([react-left.md](react-left.md)).
- `node scripts/web-rs/api-left.mjs`: endpoints Node still answers.

## 1. Before this is relied on

1. Let CI run on the pull request and mend what it finds. These parts were joined without a local run of every test.
2. Open in Chromium and Firefox, signed in and out: `/med`, `/blog/<slug>` as a member, `/join`, `/games/<id>` and its
   guides, market, trades and inventory, Deadlock's pages, and one TF2 match.
3. Read these endpoints' code once more before members use them: coins, wagers, grants, predictions and redemptions;
   bans, strikes, appeals and moderation; deletes; private files. One that is wrong goes back to Node with
   `WEB_RS_API_OFF=/api/x`, all of them with `WEB_RS_API=0`.
4. After signing in answers in Rust: try one real Discord, GitHub and Steam sign-in, a passkey and one mail.

## 2. Branches that are not joined

Each is on GitHub. Merge it into the newest line, resolve by hand, then regenerate: `pnpm gen`, `pnpm api:routes`,
`node scripts/web-rs/icons.mjs`, `cargo fmt`. Take the line's `Cargo.lock` and let cargo complete it.

| Branch                             | What it brings                                               | Why it is not in                                                                      |
| ---------------------------------- | ------------------------------------------------------------ | ------------------------------------------------------------------------------------- |
| `claude/port-rest`                 | the coin endpoints                                           | nine files changed on both sides                                                      |
| `claude/port-a-notify`             | notifications, quests, feeds, settings                       | eight files changed on both sides                                                     |
| `claude/port-q-api-developer-rest` | the developer API, rideshare                                 | seven files; its jobs are already here                                                |
| `claude/port-q-api-study`          | study's endpoints                                            | six files                                                                             |
| `claude/port-q-api-arcade`         | the arcade's endpoints                                       | `restrictions.rs` exists on both sides                                                |
| `claude/port-g-characters`         | `/games/hub/<id>`, its threads, five Node endpoints          | its `/games/<id>` and guides are a second version of the ones here: take only the hub |
| `claude/port-g-balatro`            | the lobby and the page reader of Balatro                     | seven files                                                                           |
| `claude/port-g-ladder`             | the build without Vite (`crates/pack`), eight leftover pages | about twelve files                                                                    |
| `claude/port-g-rebar`              | party, matchmaking and rooms on the Rust hub                 | it turns RMHbox's hub on by default: decide that first                                |
| `claude/port-g-tube`               | RMHTube over TLS, the watch room                             | twelve files                                                                          |
| `claude/port-q-tf2-b`              | the TF2 HUD editor and loadouts                              | six files                                                                             |

Later work may stand on `claude/port-game`, `claude/port-api` and on any branch above: look for commits newer than this
page. `node scripts/web-rs/api-left.mjs` shows which endpoints are in `UNPROVEN`, written but not compared with Node.

Left out on purpose: `claude/port-g-altair` and `claude/port-g-rmhbox` (their work is already here in a newer form).

## 3. Still to be written

- **Pages.** `/deadlock` itself, a player's record, `/ask`, `/editor`, `/my-builds`, `/b/:slug`; the rows of
  `/adaptive-intelligence` (its files are in `pages/adaptive`, not in the tree yet); `/homes`; `/discord*`, which needs
  the Discord Activity's handshake and one real try; Slice It's guide editor and the store pages of downloadable games.
- **Games.** Those whose `page.json` says `waits` or `unfinished`, or which have none: Velum 2099, Kowloon Knockout,
  Neon Driftway, Hearthworks, the TF2 HUD editor, RMHTube's watch room, mjify. TF2: rooms, console, chat, scope, cloak,
  buildings, taunts, cosmetics, and a look at eight more maps.
- **Endpoints.** What asks other sites (Deadlock's data, research, elections, homes, news sources, Steam), awards and
  joining the creator programme (their coins differed from Node's), the rest of the admin's and the developer API's.
- **Jobs.** The scheduler and most queues can run in Rust. Still Node's: the exchange's and prediction engines, model
  and scrape jobs, Stripe, Discord, the bot worker, the ladder worker.

## 4. Switches that are off

| Setting           | What it turns on                                                                                                      |
| ----------------- | --------------------------------------------------------------------------------------------------------------------- |
| `LIVE_HUB_RS=1`   | calls and live rooms from `rmh-live`                                                                                  |
| `RMHBOX_RS=1`     | RMHbox's hub from `rmh-box`                                                                                           |
| `RMHTUBE_COMMAND` | RMHTube's hub from `rmh-tube`                                                                                         |
| `JOBS_RUST`       | the queues it names; `scheduler` for the schedule too. Restart the jobs, ladder, medschools and Rust workers together |

Turn on one at a time, watch it for a day, then the next.

## 5. The end: no React, no Node

When both lists above are empty: a build without Vite and TanStack Start (`crates/pack` on `claude/port-g-ladder` makes
the same files as the Node scripts), then the Docker stages and services without Node, first behind a setting. Only then
is the React and Node code deleted.
