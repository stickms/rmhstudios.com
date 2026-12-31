# Jobs in Rust

`web-rs/crates/jobs` (`rmh-jobs`, the compose service `rust-jobs`) takes pg-boss jobs that a Node worker would
otherwise take (`jobs`, `ladder-worker`, `medschools-worker`): the same tables, a queue moved by its name, on the
[`site-api` crate](rust-api.md).

## The switch

`JOBS_RUST` in the env file both services read: queue names with commas between them. Unset, the default, every job is
Node's and `rmh-jobs` asks the database nothing.

For a named queue the `jobs` worker creates it, fires its schedule, and supervises it as before, but attaches no handler
(`server/jobs/rust-jobs.ts`); `rmh-jobs` takes it. A name Rust cannot run stays Node's whatever is written. A job is
claimed by one `UPDATE … FOR UPDATE SKIP LOCKED`, so while containers are being replaced and two still read different
values, a job is run once by one of them, and both do the same to the database.

Restart both `jobs` and `rust-jobs` after changing it. To go back, take the name out and restart both. If `rmh-jobs`
cannot reach the database (it speaks no TLS), its moved jobs wait in the queue: its log says why.

## The scheduler

`scheduler` in `JOBS_RUST` moves what the `jobs` worker's pg-boss does besides handlers: `rmh-jobs` creates the queues,
writes and removes the schedules (those of the ladder and Med Schools workers too), fires the crons and supervises
(expiry, heartbeats, retries, dead letters, deletion, counts, index rebuilds), in `crates/jobs/src/sched.rs`. Node then
starts pg-boss with neither `schedule` nor `supervise` and leaves schedule rows alone (`lib/jobs/boss.server.ts`); it
still creates queues, which changes nothing that exists. Restart `jobs`, `ladder-worker`, `medschools-worker` and
`rust-jobs`. While `rust-jobs` is down nothing is scheduled or supervised.

The statements are the installed pg-boss's own (`sched/sql.json`), so while containers are replaced and both sides run,
the claims that keep two Node instances apart keep Node and Rust apart: a cron fires once. Node still installs and
upgrades the schema, and on any other schema version than the statements' `rmh-jobs` does nothing and says so.

- After a change of pg-boss: `node scripts/web-rs/gen-pgboss-sql.mjs`, and read what changed in its `timekeeper.js` and
  `boss.js`.
- A queue, cron or option changed in TypeScript changes `sched/plan.json` (and `plan.rs` for one that reads the
  environment). `rust-jobs-scheduler.test.ts` holds both to what Node calls.
- Not ported, since nothing here uses them: schedules that are not five-field UTC crons, `missed: once`, flows, queue
  statistics history, pg-boss's warnings.

## What can move

The twelve queues of `crates/jobs/src/base.rs`, all statements on Postgres and nothing else: `achievements.rarity`,
`security-log.prune`, `moderation.mutes.expire`, `account.handle-changes.erase`, `sync.tombstones.prune`,
`messages.edit-prune`, `rmhtube.chat-prune`, `slice-it.revision-prune`, `dream-rift.coop-prune`,
`profile.visit-sweep`, `chat.expire-messages`, `ops.data-cleanup`. A change to one of these in TypeScript is a change
to `crates/jobs/src/tasks.rs` too.

Every other queue is Node's until its group moves it. Each group has a module, with its queues in its header:

| Module       | What                                                    |
| ------------ | ------------------------------------------------------- |
| `notices`    | reminders and fan-outs                                  |
| `economy`    | coins, items, XP and money                              |
| `delivery`   | mail, web push, outgoing webhooks, posts to other sites |
| `content`    | posts, messages, feeds, moderation runs, model texts    |
| `upkeep`     | accounts, stored files, the health of the site          |
| `ladder`     | the job-board pipeline                                  |
| `medschools` | the Med Schools ingest                                  |
| `bots`       | the Discord bot and the RMHark bot worker               |

## Adding a job

In the group's own files:

- `crates/jobs/src/<group>.rs`: a `job(name, poll_seconds)` line in `JOBS` (the poll is `queue-policy.ts`'s: 5 s for a
  cron of 2 minutes or less, 10 s to 15 minutes, else 30 s; 2 s for a queue with no schedule; `.workers(n)` for
  `localConcurrency`), and an arm of exactly one name in `run`. The module may have a folder of its own
  (`src/<group>/`).
- `server/jobs/rust-names/<group>.ts`: the same names in the same order.
- `scripts/web-rs/__tests__/rust-jobs-<group>.test.ts`: the comparison.

`run` gets `ctx` (`db`, `now`, `queue.send`, `stopping`, and `app()` for what `site-api`'s functions need) and the data
the job was sent with. An error is retried as the queue says. What `site-api` began beside a job (a push, a webhook) is
waited for before the process ends. `serve` is for what is no queue: a timer, a gateway connection.

For the `ladder` and `medschools` workers the switch is `leaveToRust` (`lib/jobs/scheduled-consumer.server.ts`): they go
on creating and scheduling a moved queue.

## Proof

`scripts/web-rs/__tests__/jobs-harness.ts` (its header says how to run) seeds a database, runs the handler the Node
worker registers, seeds it again, runs Rust, and compares every row. Each test file works in a copy of the database of
its own. `rust-jobs.test.ts` is `base`'s, and also runs `rmh-jobs` against a real pg-boss queue and compares what
`send` writes. All need a database and are skipped without one, so CI does not run them.
`server/__tests__/jobs-rust.test.ts` holds the two lists of names equal, group by group.
