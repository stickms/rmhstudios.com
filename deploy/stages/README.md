# The stages of a deploy

`deploy.sh` holds the settings and the order. Each file here holds functions, and `deploy.sh` loads all of them before it
starts.

| File | What it does |
| --- | --- |
| `lock.sh` | the deploy lock, the queue behind it, and the requests that end without deploying |
| `fetch.sh` | checks out the commit, and restarts with that commit's deploy code |
| `pull.sh` | makes room on the disk, pulls the images and tags them |
| `migrate.sh` | applies pending database migrations |
| `pool-plan.sh` | database pool sizes that fit the server |
| `services.sh` | starts everything except web, then the exchange and the crossing |
| `web-swap.sh` | prepares the new web container, flips traffic to it, follows the bake |
| `health.sh` | checks the hubs and workers, and rolls the non-web services back |
| `best-effort.sh` | the wiki, the Demucs model and the exchange's health, beside the bake |
| `apache-vhost.sh` | installs the release's Apache vhost through root's path unit |
| `finish.sh` | records the success, starts the guard, sends the notifications |
| `after-validated.sh` | patch notes, a wiki rebuild, the prunes, host warnings |
| `notify.sh`, `progress.sh` | Discord, on-call and graph markers; timed steps and the live checklist |
| `compose.sh`, `disk.sh`, `host-memory.sh`, `exit.sh` | shared helpers, and the exit trap |

## Rules

- **Load everything first.** The checkout moves to another commit in the middle of a deploy. A file read after that could be
  from another version, or missing from an older one. A new file goes in the list in `deploy.sh`.
- **Call a stage plainly.** In an `if`, `&&` or `||` list, bash turns `set -e` off inside the function.
- **A stage function must not end on a test that can be false**, such as `[ -n "$x" ] && y`: the deploy would exit there.
- **Close fd 200 in every background job** (`exec 200>&-` or `200>&-`). It is the deploy lock, and a child that keeps it
  open holds the lock after the deploy has ended.
- A variable set in a stage is global unless it is declared `local`. Later stages read many of them.

`lib/__tests__/deploy-orchestration/` runs the real script on a host made of stand-ins.

## Memory of the host

`host-memory.sh` records the host's memory and, for each container, its limit, what it uses and the most it has used since
it started. The numbers are in the deploy log, in the release journal (`memory`) and on the workflow run's page, so the
limits in `docker-compose.yml` can be set from them.

Reading them is a step of its own (`host-memory`), and so is each disk reclaim before or during the pull
(`reclaim-gentle`, `reclaim-hard`). On 2027-01-02 `disk-check` took 96 s, against 0 to 1 s in the six releases before, and
the journal could not say which of the three it was. A reclaim's time is also part of the step it runs in.

The rest of this file is the longer reasoning behind the code, and the incidents that led to it.

## progress.sh

### Timing the steps

step_start \<label> [key]: the key names the step in the release journal (deploy/release-state.mjs `steps`, the
release's `steps` list), so a slow stage can be attributed from the journal alone: the migrate stage is the
migration check plus the pool sizing, the health stage the join, the second look and the tail. Without a key the
label is slugged. Every step, timed in this shell or in a background job, is appended to STEP_DEFER_FILE as
`<name> <seconds> <at ms>`, and flush_deferred_steps journals the file with ONE node start (one read-modify-write)
just before the result is recorded: before `validated`, or before the failure update_deploy_status or cleanup
records. A node start with two fsyncs per step used to sit on the path to `validated`, 12-15 times per deploy.
Without the file (mktemp failed) this shell journals each step at once, as before, and background jobs' are lost.
Nothing is journaled once the release has reported its result (the journal refuses writes after `success`).

## disk.sh

### Rollback images

Each deploy tags its images with the commit, for instant rollback. They are several GB each, and `docker image prune`
never touches them because they are tagged. After a release the newest two stay (the current one and one rollback
target). Under disk pressure only one stays.

### Prefetch tags

A prefetch tags each image it pulls \<GHCR repository>:prefetch-\<CI run id>-\<epoch>-\<digest 12 hex>: pulled by digest
alone, the image would be dangling on the classic image store, and the `image prune -f` in reclaim_disk would delete
it before its release used it. A prefetch tag is dropped here (`rmi` on a tag: an untag while the image has other
tags, the image itself when it was the last one) when

- `consumed` is passed and the tag is on one of this release's images (its digest, or the image :latest now
  names): call it so only once the release's own tags point at them;
- it was prefetched for an OLDER CI run than this release: that run's release is superseded, since deploy.sh never
  deploys an ancestor of the live release (run 0, a prefetch with no run id, is left to the age rule);
- it is older than PREFETCH_TAG_TTL_SECONDS (default 7200), a prefetch whose release never came.

A pull request's prefetch tag (\<repository>:prefetch-pr\<n>-\<epoch>-\<digest 12 hex>, sent before its merge) carries no
run id, so only `consumed` and the age rule drop it here: other open pull requests' prefetches stay for their own
releases. deploy/prefetch-images.sh keeps at most a few of them and drops a closed pull request's.
A tag on this release's digests is never dropped before `consumed`, and one from a NEWER run (CI pushed the next
release while this one deployed) is kept for that release.

### Reclaiming disk in tiers

Images are pulled from GHCR, so the next deploy needs nothing here except the running containers and one rollback image.

- `gentle`: stopped containers, dangling images, and BuildKit cache older than `DEPLOY_BUILD_CACHE_KEEP_HOURS` (72).
- `hard [target_gb]`: one tier at a time, stopping as soon as `target_gb` is free, and logging the free space after each:
  1. all BuildKit cache;
  2. host cleanup as root (core dumps, journald, apt cache, stale deploy files, then old SHA release images);
  3. rollback images trimmed to one;
  4. every unused image. This also removes the `:rollback` image the non-web rollback depends on, so it is the last
     resort. It takes prefetched images too, and their release then pulls them itself.

Tier 2 exists because the script runs in the webhook's sandbox (`ProtectSystem=strict`) and cannot touch host files. It
writes a request into `.deploy-run`, which `rmh-disk-cleanup-urgent.path` turns into a root run of
`deploy/disk-cleanup.sh`. Without that unit one log line says how to install it, and the Docker tiers run alone. The
retry of a pull that ran out of space comes through here too. The BuildKit cache was left by the time when the host
built the images, and once sat at 11.6 GB on a 45 GB disk.

## lock.sh

### Pulling images while queued

While this release waits for the lock, pull its images by their approved digests through
deploy/prefetch-images.sh, so its pull stage finds them on disk. A running release holds the
lock through its 120 s bake, and the waiting one used to sleep through it. Only the pull runs
early: this release's tags, every prune and every container change still wait for the lock.
PREFETCH_LOCK_WAIT_SECONDS=0: when another merge prefetch is running it is most likely CI's for
this same release (sent when the images were pushed), so this one just skips; a pull request's
speculative prefetch steps aside for it instead (the script waits for that). Fd 200 is closed in
the child, or it would hold the deploy lock once this shell takes it (see the log tee below).
DEPLOY_PREFETCH_WHILE_QUEUED=0 turns it off; a release without digests (a manual run) skips it.

### The queue file

The queue file names the request that runs next: the newest one to find the lock held. Every such
request writes it on arrival, replacing the one before, and once a request holds the lock it
deploys only if the queue file still names it. Nothing removes it: a request that runs
leaves its own entry, so one still waiting behind it reads that PID and is superseded, and a
newer request that wrote it meanwhile keeps its place (removing it after the read used to drop
such an entry, and that newer request then exited as superseded, with nothing newer to run).
Four lines, so the running deploy's bake can tell what is waiting (bake_newer_release_waiting in
deploy/bake-policy.sh, which cuts the bake short only for a push of a commit that descends from
the one this deploy shipped, with enough lock wait left to deploy after it):

1. the waiting deploy.sh's PID (the only line older readers look at);
2. its DEPLOY_TARGET_SHA, empty for a branch-tip run;
3. its kind: `rollback` when DEPLOY_EXPECT_LIVE_ID or ALLOW_OLDER_DEPLOY=1 is set (the webhook's rollback
   action and the post-deploy guard set them), else `push`;
4. the epoch second its lock wait runs out (arrival + DEPLOY_LOCK_WAIT_SECONDS; it starts waiting a
   moment later, so the real deadline is no earlier).

Written to a temp file in the same directory and renamed over it, so a reader never sees half of it.

## pull.sh

### The disk check before the pull

The heavy build now runs in GitHub Actions, so the old BuildKit-cache headroom
math is gone. We just need room for the incoming image layers: confirm there's
enough free space to pull, and reclaim only when there is not. Thresholds are
env-overridable.

- `DEPLOY_HEADROOM_GB`: free space the deploy must always leave (default 2)
- `DEPLOY_PULL_RESERVE_GB`: transient space the incoming image layers need (default 6)

The routine cleanup (`reclaim_disk gentle`: stopped containers, dangling images, old BuildKit cache, rollback images
beyond one) used to run here on every release. Its `rmi` of the older rollback image deleted overlay2 trees on the
disk the pull was extracting onto, at the moment the pull needed it most, while the same work runs again after the
release (post_validated_work, which keeps two). Now it runs here only when free space is below what the pull needs, before the
hard ladder, which is unchanged. Between releases the disk holds the two SHA image sets post_validated_work keeps, so one more set
during the pull is what the free-space check above accounts for.

### Images come from CI

The two images (slim web → runner, full status/assets → runner-full) are
built + pushed by .github/workflows/deploy.yml on GitHub's native ARM64
runners, each tagged with the full commit SHA. We pull THIS deploy's SHA and
retag it to the local names docker-compose.yml expects (${IMAGE_NAME}:latest /
${FULL_IMAGE_NAME}:latest), so the compose file and the blue/green hotswap need
no changes. This replaces the old on-host `vite build` entirely — no BuildKit,
no cache mounts, no build-disk gymnastics.

### The exchange image

The exchange image is pulled by its approved digest when the release carries one. A release without one (a manual
deploy, a rollback to a release built before rmx-server joined the bake, or a host whose webhook listener predates
RELEASE_EXPECT_EXCHANGE_DIGEST) pulls the per-commit tag the bake pushed instead (immutable per release, like
web/full's default ref) whenever the exchange is on (RMX_INTERNAL_SECRET set). It used to pull only when the host
had no exchange image at all, so after the first image every digest-less deploy kept the stale engine forever
(2026-12-04: #2007's web asked for 1s candles the old rmx-server rejected). That fallback is best-effort:
EXCHANGE_PULL_OPTIONAL=1 makes a failed pull (a commit built before the exchange joined the bake) a warning, and
the host keeps the exchange image it has.

## migrate.sh

### The migration check

The full check: one `scripts/db/migrate.mjs` container, which applies whatever is pending and
is a no-op ("Nothing to apply.") when the database is up to date. A function because a skipped
check can still need it after the pool-sizing step.

Its exit code is non-zero when the container did not start, when the database cannot be reached,
and when a migration failed, now or on record. They are told apart by the output
(migrate_failure_kind in deploy/migrate-policy.sh). The first two are retried, MIGRATION_RETRIES
times, and then fail the release as "migration container did not start" or "database not
reachable". Any sign that a migration started fails it at once as "database migration failed",
never retried, because a failed migration can be partially applied.

Migration lock safety (audit §1.7). Without a lock_timeout, a migration's ALTER/CREATE INDEX takes
an ACCESS EXCLUSIVE lock and — if the table is busy — can queue behind (and then block) ALL
reads/writes on that table for the migration's whole duration: an outage, not a blip, on a large
table. lock_timeout=5s makes a DDL that can't get its lock FAIL FAST (the deploy then reports
"database migration failed" and stops) instead of freezing the table indefinitely;
statement_timeout=0 leaves long-but-unblocked work (a legit big backfill) alone. PGOPTIONS passes
these as session GUCs to the migrate connection; scoped to THIS container via `-e` so it never
affects the running app. (Should the runner stop honouring PGOPTIONS, the equivalent is
`?options=-c%20lock_timeout%3D5s` on the migrate DATABASE_URL.)

### Skipping the migration check

Skip the check when no migration changed since the last successful release
(deploy/migrate-policy.sh says exactly when, and every doubt runs it). It costs a container
start from the 1.2 GB web image: 2-4 s on an idle host, 33-36 s here while the pull is still
extracting (webhook.log). DEPLOY_FORCE_MIGRATE_CHECK=1 always runs it.
The check doubled as the proof that the database is reachable before any service restarts.
When it is skipped, the pool-sizing step just below connects to the same DATABASE_URL and
prints `db-budget: max_connections=` only when it got through; without that line the full
check runs after all (with its retries, failing the release as before if the database stays
unreachable). After that, the hotswap's health gate needs the new web's /api/ready, which
answers 503 when its database checks fail, and the smoke test and bake read the DB-backed
/blog/rss.xml and /sitemap.xml on every round.

## pool-plan.sh

### Sizing the database pools

size_db_pools runs scripts/db-connection-budget.mjs, which reads the server's max_connections. It used to start a throwaway
container from the new web image for it: 2-4 s on an idle host, 33-36 s during a deploy while dockerd extracts the
pull, which was most of the migrate stage. The answer depends only on that server setting, the database settings
the web service is created with (env file, docker-compose.yml) and the script, so while those are the same this
asks the web container that is already serving instead (`docker exec`, about 1-2 s), in the
background from the start of the pull stage, and size_db_pools joins it. The script is this release's copy from the
checkout, piped in on stdin (the container's own is the previous release's); `pg` resolves from /app/node_modules.
The pool variables are passed as compose would set them for a NEW web container (shell environment, then the env
file, then the script's defaults, which are compose's): the live one may run with pools an earlier plan shrank.
Every doubt falls back to the throwaway container, as before: no running live container, an env file,
docker-compose.yml or hotswap-web.sh changed since that container was created, database settings in it that differ
from the env file (live_web_pool_refusal), an exec that fails or times out, or an answer
without a `db-budget:` line or with "could not read max_connections". DEPLOY_POOL_PLAN_LIVE=0 turns it off.

### When the live web container may not answer

Why the live container cannot answer for a new one; nothing when it can. A container's environment, networks and
extra hosts are fixed when it is CREATED (by hotswap-web.sh's `compose run` of docker-compose.yml's web service,
with the env file); a restart (a reboot, dockerd, the hotswap's `docker start` of the old container on a rollback)
keeps them, so the times are compared with `.Created`, never `.State.StartedAt`. The live answer is refused when
the env file, docker-compose.yml or deploy/hotswap-web.sh changed after the container was created (git rewrites a
checked-out file only when its content changes, so this release changing either file, or any release since that
container, refuses it), and when the container's own DATABASE_URL / DATABASE_DIRECT_URL, the two values
db-connection-budget.mjs reads, differ from the env file's. Those values are compared here and never printed.

### Fitting the pools to max_connections

The fleet's pool sizes assume the tuned host (max_connections = 200), but that
tuning is a root action this sandboxed deploy cannot apply (see the host
tuning preflight at the end). On a stock host (100) the fleet's peak — two web
containers during the hotswap — exceeds the limit, and Postgres then refuses
connections to EVERY service at once. scripts/db-connection-budget.mjs reads
the real limit and, only when the configured pools do not fit, prints smaller
sizes; they are exported here so `dc up` and hotswap-web.sh interpolate them
(docker-compose.yml `${…_POOL_SIZE:-default}`). Non-fatal by design: if the
server cannot be read, nothing is exported and pools stay as configured.
The plan normally came from the live web container during the pull (start_pool_plan_in_live_web); a throwaway
container from the new image asks only when that could not answer.

## web-swap.sh

### The web hotswap, in two halves

deploy/hotswap-web.sh `prepare` starts the new web container on the spare port and warms it (the boot, the worker
check, the cold /sitemap.xml and /blog/rss.xml) without touching Apache or the live container; `flip` moves traffic,
then runs the smoke gate and the bake. The prepare used to start only after the services stage. It needs a migrated
schema and the fitted DB pools (a container booted with the configured pools, beside the live web, is the peak the
pool sizing exists to keep under max_connections), so it starts once the pool-sizing step is done (and with it any
late migration check), and runs beside the other services' `compose up`; swap_web waits for it and flips. The
prepared container carries a hash of the pool settings, and `flip` prepares again when they differ, as it does for
a container that is missing, stopped, from another image or another release. A prepare that FAILS fails the release in swap_web exactly as a failed hotswap did (exit 1, old
web live, no traffic moved). A deploy that ends before its flip stops the prepare and removes its container
(discard_web_prepare, from cleanup). DEPLOY_WEB_PREPARE_EARLY=0 turns it off: swap_web then prepares and flips in one go.
run_hotswap [--exec] \<mode>: --exec replaces the calling (sub)shell with hotswap-web.sh, so a background job's PID is
the script itself (start_web_prepare, for discard_web_prepare's TERM).

### Discarding a prepared container

discard_web_prepare \<reason>: stops a prepare still running and removes the container it started for this release
(hotswap-web.sh discard: never the live colour). TERM goes to hotswap-web.sh alone, never to its children: a
`compose run` already under way would otherwise go on to create and start the container after the discard found
nothing to remove. The script lets that command return, removes the container itself (its TERM trap) and exits; this
waits for that, up to DISCARD_PREPARE_WAIT_SECONDS (the longest command in a prepare is a 20 s warm-up request),
and only then discards. A prepare still running after that is killed with its children, and the discard removes
what it had created; one the daemon finishes creating even later is removed by the next deploy's prepare, which
starts by removing the spare colour.

### Reading the hotswap through a file

hotswap-web.sh reports progress as `::deploy-stage::<key>` / `::deploy-note::<text>`
lines on its stdout; pump_hotswap turns them into checklist edits and passes every
other line through to the deploy log. The script runs as a background job that writes
everything to a spool file (HOTSWAP_SPOOL), which this shell reads on its own fd
(HOTSWAP_FD), so the reading loop runs in THIS shell (its stage state survives) and can
stop at the smoke gate and resume later. A file, not a pipe: nothing reads the hotswap's
output for the whole health stage, and a full pipe (64 KiB) would block hotswap-web.sh in
the middle of a rollback, leaving the broken release serving until this script read again.
fd 200 is closed inside for the same flock reason as the log tee above. The exit code
rides out on the last line, `::deploy-rc::<rc>`.

### The bake runs beside validation

Runs the freshly built image as a second web container on the spare port,
waits until it actually serves traffic, then flips Apache to it with a
graceful reload and retires the old one. If the new container never becomes
healthy, traffic is never moved and the old container keeps serving — so a
bad build degrades to "old version stays up", never to an outage. The new
container was started and warmed in the background since the pool-sizing step
(start_web_prepare); this stage waits for that and flips.

After the flip it smoke-tests the real user path and BAKES (default 2 min,
BAKE_SECONDS, longer once the container restarts) with the old container stopped as a rollback target; sustained
failure flips traffic back automatically. Its exit code says which way it went
(see EXIT_* in hotswap-web.sh), so the report below names a rollback as one.
The deploy flock is held through the bake, so a newer push queues behind it; it
is given the queue file, this deploy's PID and the commit it shipped
(DEPLOY_HOLDER_SHA), and once a push of a commit that descends from that one
waits there, with at least BAKE_PREEMPT_WAITER_MIN_LOCK_SECONDS of its lock
wait left (line 4 of the queue file), and the bake has had BAKE_PREEMPT_MIN_SECONDS of clean rounds (70 s
by default) it ends the bake early as a pass (bake_newer_release_waiting and
bake_policy_preempt in deploy/bake-policy.sh, BAKE_PREEMPT=0 to turn off). The
checklist line and the journal (phase bake-cut-short) say so.

The bake no longer stands between the smoke gate and `validated` (DEPLOY_ASYNC_BAKE, on by default): once the
hotswap reports `smoke-gate-passed`, this script goes on to the health checks and records the release validated and
successful while the bake runs on. It still holds the deploy lock until the bake ends (the work after `validated`
waits for it, and the prunes never touch the stopped old container while it is the rollback target), and a bake
rollback after `validated` is still reported: the journal records the post-validated phase `bake-rolledback` (or
`bake-rollback-failed`) and the release is reported rolled back, paging D02 (or D01). A health failure before
`validated` waits for the bake to end first, so the web and non-web outcomes are decided in the order they were
before; and on the passing path a bake that has already rolled back, or is rolling back, by the time the release
would be validated is reported as a rollback before validation (the poll before `validated`), never as a success.
DEPLOY_ASYNC_BAKE=0 restores the bake before `validated`.

## services.sh

### Retiring the Go supervisor

Retire the Go supervisor BEFORE `up` (D3). It ran the Discord bot, and the bot now runs in the
`jobs` worker whenever a token is set, so a supervisor container left running from an earlier
release would hold a second gateway session on the same token: two bots answering every /chat.
Deleting the service from docker-compose.yml does not stop its container. `--remove-orphans`
below would remove it too, but that is compose's ordering to keep, not ours; this makes the
order explicit and fails the deploy if the old container cannot be removed. Found by the compose
labels (and by its container_name, for one started by hand), so it is a no-op once it is gone.
`docker stop -t 90` gives the Go bot the stop_grace_period it had to drain in-flight replies.

### Why compose does not run web

--no-build: the images were pulled, skip the build check.
--scale web=0: the web service is NOT managed by compose anymore — compose
  recreates containers IN PLACE (stop-old-then-start-new), which is exactly
  the multi-second gap that produced the Cloudflare 520. The web container is
  instead deployed blue/green by deploy/hotswap-web.sh below, which keeps the
  old container serving until the new one is healthy and Apache has flipped.
  All the OTHER services (socket, rmhbox, rmhtube, workers, minio, bot) start
  here in parallel as before — a brief blip on a websocket/worker reconnect is
  invisible, the user-facing 520 only ever came from the web port.

## health.sh

### When a worker is healthy

The cron/queue workers have no port. Healthy = running, and the same container on the same start (no restart) across
looks spanning WORKER_SETTLE_SECONDS (30), reached within WORKER_HEALTH_DEADLINE_SECONDS (300: the hubs' 5-minute
budget). How many times a worker restarted on the way there does not count: only whether it settles.
Why: this used to take a baseline about a second after `compose up` and fail a worker that restarted more than once in
the 30 s that followed. The fleet, the new web container and the migrations all open their pools in that minute, so
a worker restarting while it boots is ordinary: the first wave failed in 6 of the 14 releases of 2026-12-09..13, and
twice (2026-12-10, 2026-12-13) the second look caught one still settling and rolled back a good release whose
workers were steady minutes later. A worker that never stays up for the settle window inside the deadline is a crash
loop, and still fails. The deadline costs wall-clock only when a worker is genuinely down.
WORKER_RESTARTS_TOLERATED applies to the 0 s re-probe after the bake: a worker proven steady that restarted at most
that many times since, and is running again, is logged and passes there (a transient kill, 2026-11-09 `jobs`).

### The health wave and its second look

The health wave runs in the background while the web container swaps and bakes, and so does its second look.
Do not roll back on the first failed wave: the release has shipped and is passing its smoke gate and bake, and a
hub that was slow to answer, or a worker that restarted once under load, is far more often a busy host than a bad
release, while rolling the whole non-web fleet back is itself an outage-shaped event. So when the first wave fails,
this job looks again at once: each worker must run steadily for HEALTH_RECHECK_SECONDS (90) within twice that, so a
worker that flapped and then settled passes while one still restarting (a crash loop) or a hub still not answering
does not.
That second look used to start only after the bake, and added its 90 s to every release whose first wave failed;
started here it ends inside the bake, and join_health_checks then only re-probes. Results: the first wave in HEALTH_RESULT_FILE,
the second look in HEALTH_RESULT_FILE.second (only when it ran). HEALTH_RECHECK_SECONDS=0 skips the second look.

### What the health stage checks

NOTE: web is intentionally NOT checked here — the hotswap in swap_web already
proved the new web container serves traffic before flipping Apache to it, and
web now listens on the blue/green port, not the fixed $PORT_WEB.
The cron/queue workers (jobs — which also holds the Discord bot — ladder-worker,
medschools-worker) have no port: check_workers watches them for a crash-loop over the
same window. (The Go supervisor's in-container /health + /metrics gate went
with the supervisor, D3.)

## best-effort.sh

### The best-effort tail

None of these can fail or roll back the release, so none of them stands between the bake and `validated` either.
They used to run one after another after the health checks, and every release waited for them: the exchange's
health, a wiki `build --pull`, a model download. They now run in one background job, niced, from the moment the
bake starts (stage bake), beside the bake and the health wave. join_health_checks joins the job early when it has finished;
otherwise the end of the deploy joins it after `validated`. Its log is printed where it is joined.
The tail never holds up a rollback, a deploy that ends early or one waiting for the lock: before join_health_checks rolls
the non-web fleet back, when a deploy ends early (a failed or rolled-back hotswap, any error), and after `validated` once a
rollback or a newer deploy waits for the lock, the join asks it to stop (join_best_effort_tail \<reason>: a reason
in TAIL_STOP_FILE). It then finishes only a `compose up` already under way, bounded by that step's own timeout (no
two `compose up`s at once), and skips everything else: the health waits end, the Demucs download is killed (its
partial file is discarded; the next deploy downloads again), the steps not yet started are skipped. After
DEPLOY_TAIL_STOP_WAIT_SECONDS (330) it is killed. The Apache vhost sync stays inline after the bake.

The wiki image (docs/wiki.md) is built on the host from deploy/mediawiki/, not pulled from GHCR, and its service
sits behind the `wiki` compose profile so the pulls and the fleet `dc up` skip it. It is rebuilt (`build --pull`,
after `validated`) only when wiki_rebuild_reason says so: deploy/mediawiki changed since the last healthy build
(the tree recorded in .deploy/wiki-built-tree), that build is DEPLOY_WIKI_REBUILD_DAYS (7) days old, so the pinned
base tag is still re-checked weekly, DEPLOY_WIKI_REBUILD=1, or the tree cannot be read. Otherwise the tail only runs
`up -d --no-build` on the image already built (a no-op for a running wiki), and a start that fails is followed by
the rebuild after `validated`. The first deploy installs it into the `mediawiki` schema of the site's database.

## after-validated.sh

### After `validated`

Everything here is best-effort and runs after the release is recorded as a success, so none of it delays the CI
status (release-completion waits for the journal's `success`). A failure here is a warning; it never changes the
result. It runs under the deploy lock, so a newer deploy never pulls beside the prunes, and the prunes never remove
the stopped container a newer deploy's bake keeps as its rollback target. But the post-deploy guard has started,
and its rollback (deploy.sh production <previous>) waits for this lock, as does a newer push: so the work GIVES
WAY the moment either waits (best_effort_stop_reason, BEST_EFFORT_WATCH_QUEUE=1). The tail is asked to stop, a
wiki build under way is stopped, and what has not started (the wiki rebuild, the prunes, the hard reclaim) is left
to the next deploy, which reclaims before its pull when the disk is short and rebuilds the wiki for the same reason.
The longest a waiting rollback then waits is a `compose up` or a prune already under way.

Patch notes (scripts/gen-patch-notes.mjs). The merged pull requests this release landed (first-parent commits since
the previous successful release, at most 5; HEAD alone when there is none) get their member-facing notes, written
by DeepSeek ONCE per commit and stored as published release notes, which Home's "What's new" card and
/site-history#changes read. The host reads the commits from its checkout (the container has no .git) and pipes the
release's copy of the script into the live web container, as the pool-sizing step does: it has `pg`, the database
and DEEPSEEK_API_KEY. The script skips a commit that already has notes, falls back to the pull request's title when
there is no key or the call fails, and always exits 0; this wrapper bounds it with DEPLOY_PATCH_NOTES_TIMEOUT_SECONDS
(60) and never changes the result. DEPLOY_PATCH_NOTES=0 turns it off.

## finish.sh

### The post-deploy guard

Watch the new release for 15 min and roll it back if the page/API 5xx or
latency alarms fire on its traffic (deploy/post-deploy-guard.sh). Detached;
the guard stands down on a newer deploy. Its rollback is a `deploy.sh
production <previous>` that waits for this deploy's lock, which is held
until post_validated_work below ends; that work gives way as soon as anything
waits for the lock (best_effort_stop_reason), so the rollback waits at most
for a step already under way.
Off for the redeploy the guard itself starts (POST_DEPLOY_GUARD=0).
`200>&-` keeps the guard itself from holding the lock: a detached child inherits fd 200,
and the flock lives as long as any holder of that open file does — without it
the guard pinned the lock for its whole 15 minutes and every deploy pushed in
that window queued behind it (the guard only stands down once a newer release
is live, which it could not become while waiting for the lock).
DEPLOY_SHORT_HASH is only set when the Discord announcer ran; GIT_SHA is the same value.

### The success notifications

The success notifications go out now, not after the work below (which can take minutes: a wiki rebuild, the
prunes), so a deploy killed during that work has still reported its success.

- The graph marker and the Discord card (notify_deploy_card) go from a background job, so nothing here waits on
  Discord's retries. It attaches a copy of the log up to this moment (cleanup deletes the log at exit); the work
  after it is in webhook.log. The commit is read now, since the next deploy may reset the checkout while the job
  runs, and STAGE_NOW stops the card's times at the moment of success. The job writes to DEPLOY_NOTIFY_LOG
  (.deploy/notify.log), not to this script's output, which the webhook listener may have closed by then.
- The on-call resolves (D01-D04) are sent inline, while this deploy still holds the lock: from a background job
  they could land after a queued next deploy had taken the lock and fired its own D03, and clear it. They take
  about a second; oncall-send.sh bounds each at about 22 s when the endpoint does not answer.
