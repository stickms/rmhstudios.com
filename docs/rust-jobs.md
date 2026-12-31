# Jobs in Rust

`web-rs/crates/jobs` (`rmh-jobs`, the compose service `rust-jobs`) takes pg-boss jobs that the `jobs` worker would
otherwise take: the same tables, a queue moved by its name, on the pool of the [`site-api` crate](rust-api.md).

## The switch

`JOBS_RUST` in the env file both services read: queue names with commas between them. Unset, the default, every job is
Node's and `rmh-jobs` asks the database nothing.

For a named queue the `jobs` worker creates it, fires its schedule, and supervises it as before, but attaches no handler
(`server/jobs/rust-jobs.ts`); `rmh-jobs` takes it. A name Rust cannot run stays Node's whatever is written. A job is
claimed by one `UPDATE … FOR UPDATE SKIP LOCKED`, so while containers are being replaced and two still read different
values, a job is run once by one of them, and both do the same to the database.

Restart both `jobs` and `rust-jobs` after changing it. To go back, take the name out and restart both. If `rmh-jobs`
cannot reach the database (it speaks no TLS), its moved jobs wait in the queue: its log says why.

## What can move

| Queue                           | What it does                                     |
| ------------------------------- | ------------------------------------------------ |
| `achievements.rarity`           | recounts how rare each achievement is            |
| `security-log.prune`            | security events older than a year                |
| `moderation.mutes.expire`       | mutes that have ended                            |
| `account.handle-changes.erase`  | deleted accounts' old handles, past 30 days      |
| `sync.tombstones.prune`         | deletion tombstones older than 90 days           |
| `messages.edit-prune`           | edit history past 30 days, unless reported       |
| `rmhtube.chat-prune`            | old room chat beyond the newest 200              |
| `slice-it.revision-prune`       | old chart autosaves                              |
| `dream-rift.coop-prune`         | unfinished co-op runs                            |
| `profile.visit-sweep`           | the visitor counter's old rows                   |
| `chat.expire-messages`          | disappearing messages, and their pins            |
| `ops.data-cleanup`              | sessions, verifications, notifications and more  |

All are statements on Postgres and nothing else. A change to one of these in TypeScript is a change to
`crates/jobs/src/tasks.rs` too.

## What stays Node's, and why

- Anything that moves coins or items (the economy, gifting, exchange bots, `platform.maintenance` with its pool
  refunds, Altair's verified runs): the rules are TypeScript's and have no Rust twin.
- Anything that notifies, mails, pushes or calls another site (reminders, digests, campaigns, webhooks, the outbox, the
  fan-outs, Discord, news, RMHark's bot worker, the AI jobs): `site-api` has none of those yet.
- Anything that runs TypeScript's own engine or reads object storage (replays, charts, thumbnails, media sweeps).
- The ladder pipeline and the Med Schools ingest, which are scrapers of thousands of lines in their own containers.

## Proof

`scripts/web-rs/__tests__/rust-jobs.test.ts` seeds a database, runs the handler the `jobs` worker registers, seeds it
again, runs Rust, and compares every row; then it runs `rmh-jobs` against a real pg-boss queue. It needs a database
(its header says how) and is skipped without one, so CI does not run it. `server/__tests__/jobs-rust.test.ts` holds
the two lists of names equal.

A new job: its statements in `tasks.rs`, its name in `JOBS` and `run` (`lib.rs`) and in `RUST_JOB_NAMES`, and rows in
the test's seed that give it something to do.
