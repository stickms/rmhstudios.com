# rmhstudios deploy — Docker Compose (VPS)

Production runs as a **Docker Compose** stack on a VPS behind
**Apache** (TLS terminated at **Cloudflare**). The web tier deploys **blue/green**
with a health-gated Apache port flip. This directory holds the Apache vhosts,
the blue/green hotswap script, Postgres/backup helpers, systemd units, and the
Terraform DNS config.

> The earlier **k3s + Helm/Traefik** deploy was **removed in the rewrite** — its
> scripts (`deploy-k8s.sh`, `deploy-go.sh`) and the `deploy/helm/` chart no
> longer exist. Compose (`/deploy.sh` + `/docker-compose.yml`) is the only
> deploy path. Runtime topology & the full pipeline:
> [`../docs/architecture.md`](../docs/architecture.md).

## What's in here

| Path                             | Purpose                                                              |
| -------------------------------- | ------------------------------------------------------------------- |
| `apache/`                        | vhosts (`rmhstudios.conf` — the front door + security headers/CSP) + the active-web-port include the hotswap flips |
| `stages/`                        | the stages `deploy.sh` runs, one file each, and why each works the way it does: [`stages/README.md`](./stages/README.md) |
| `hotswap-web.sh`                 | blue/green web swap: start new container on the spare port (7005 ⇄ 7015), health-gate, flip Apache, smoke-test + bake, auto-rollback on sustained failure, then remove the old one |
| `prefetch-images.sh`             | pulls a release's images by digest before its deploy (CI's `prefetch` request for a merge or an approved pull request, or a deploy waiting for the lock) and tags them `prefetch-*`; never touches containers, and removes only pull requests' own prefetch tags (*Pre-merge prefetch*) |
| `migrate-policy.sh`              | when `deploy.sh` may skip the migration check (no migration changed since the last successful release) |
| `bake-policy.sh`                 | the bake's rollback policy, and when a waiting newer release may cut the bake short |
| `smoke-test.sh`                  | post-deploy smoke test of the real user path through Apache (`/`, `/api/ready`, RSS, sitemap — content-asserted); run by the hotswap, or by hand |
| `post-deploy-guard.sh` | watches a fresh release for 15 minutes and rolls it back when the error or latency alarms fire on its traffic; started by `deploy.sh` (`POST_DEPLOY_GUARD=0` skips it) |
| `release-state.mjs` | the release journal: what is live, what came before it, and each deploy's phases |
| `ci-summary.mjs` | the CI line of the deploy's Discord card |
| `ensure-demucs-model.sh` | keeps the stem-separation model of RMH Music on the host, where Apache serves it |
| `mediawiki/` | the wiki's image, settings and pages (`mediawiki` service, profile `wiki`) |
| `oncall-watchdog/`, `oncall-send.sh` | the pager that runs off this host, and how a script here reaches it: [`oncall-watchdog/README.md`](./oncall-watchdog/README.md) |
| `host-check.sh` | the host's disks, memory and kernel log, sent to the watchdog every minute by `rmh-host-check.timer` |
| `postgres/`                      | Postgres tuning + host setup (DB runs on the host, reached via `host.docker.internal`) |
| `backup/`                        | DB backup scripts (driven by the systemd timer)                    |
| `systemd/` | units: `rmh-apache-sync.{path,service}` (installs the vhost a deploy asks for), `rmh-db-backup.{service,timer}`, `rmh-disk-cleanup.{service,timer}`, `rmh-disk-cleanup-urgent.{path,service}`, `rmh-host-check.{service,timer}`, `rmhstudios-perf-tuning.service` |
| `terraform/`                     | Cloudflare **DNS** as code — see [`terraform/README.md`](./terraform/README.md) |
| `apply-perf-tuning.sh` | idempotent host tuning helper with a `VERIFY_ONLY=1` drift check |
| `apply-cloudflare-cache-rules.sh` | the written reference for the Cloudflare cache rules; not run by the deploy or CI (the rules are managed by hand) |
| `disk-report.sh`, `move-docker-storage.sh` | disk diagnostics + moving Docker's data-root onto a separate volume |
| `disk-cleanup.sh` | host-side cleanup between deploys, run by `rmh-disk-cleanup.timer` every 6h ([Disk usage on the VPS](#disk-usage-on-the-vps)) |
| `disk-cleanup-urgent.sh`, `host-cleanup-request.sh` | the same cleanup when a deploy runs out of disk: the deploy asks, root does it |
| `setup-buildx-cache.sh` | one-time setup of a shared build cache in a registry, for builds on the host |

## The deploy pipeline (push → production)

1. **Push to `main`** → `.github/workflows/deploy.yml` publishes `public/{music,models,sprites}`
   to R2 (the `assets` job, content-addressed under `static/<hash>/`, then checks the CDN serves
   them) and builds the **three images** on a native ARM64 runner
   (`rmhstudios-app` slim and `rmhstudios-app-full` from `Dockerfile`, `rmhstudios-exchange` from
   `exchange/Dockerfile`), pushes them to **GHCR** tagged with the commit SHA, then
   POSTs an **HMAC-signed** request to the VPS webhook listener.
2. The listener (`webhook-server.cjs`, `127.0.0.1:7002`) runs
   `./deploy.sh production <sha>`.
   The listener is **one self-contained file** (no imports beside it): the host runs it from the home directory,
   outside the checkout, and `deploy.sh`'s `git reset --hard` does not update it. After a change to
   `webhook-server.cjs`, copy it over and restart its unit; the `release-status` workflow proves the new one is live.
   **Restart it only between deploys.** The listener spawns `deploy.sh` detached (its own process group) and
   `unref()`s it, so the deploy outlives the node process, but it stays in the listener unit's cgroup: with systemd's
   default `KillMode=control-group`, restarting or stopping the unit kills a running deploy. The unit file lives only on
   the host; `KillMode=process` in its `[Service]` section lets a deploy survive a listener restart. Nothing in
   `deploy.sh` restarts the listener. Since the exchange now starts in the services stage, a deploy cut short after that
   no longer leaves it uncreated.
3. **`deploy.sh production <sha>`** (flock-serialized; reports to Discord): `git reset --hard <sha>` → **pull** the
   GHCR images →
   `scripts/db/migrate.mjs` in a throwaway container → DB pool sizing → the new web container is **prepared** in the
   background (`hotswap-web.sh prepare`) while `docker compose up -d --scale web=0` (everything except web) runs → **blue/green flip** (`hotswap-web.sh flip`) → smoke gate → health checks → Apache vhost sync →
   **validated** → success notifications (the card in the background, the on-call resolves inline) → the rest of the
   **bake** (still under the lock; a rollback in it is reported as one) → the best-effort tail's join, the **patch
   notes** for the merged pull requests the release landed, a wiki rebuild when one is due, prune stale/rollback images
   (each giving way to a rollback or deploy waiting for the lock).

### The swap: prepared early, flipped on Apache's word, validated at the smoke gate

- **Prepare, then flip.** `hotswap-web.sh prepare` starts the new web container on the spare port, waits for
  `/api/ready`, `/` and the worker check, and warms `/sitemap.xml` and `/blog/rss.xml`; it touches neither Apache nor
  the live container. `deploy.sh` starts it once the migration step and the pool sizing are done (it needs a migrated
  schema, and the fitted pools: a container booted with the configured pools beside the live web is the peak the pool
  sizing keeps under `max_connections`) and it runs beside the services stage, where it used to start after it. Step 4b
  waits for it and runs `hotswap-web.sh flip`, which first checks that the prepared container is the one it would
  start now: running, from this image, labelled with this release, with the same pool settings (the container carries a hash of the
  four pool variables the web service interpolates), answering `/api/ready`. When any of that fails it prepares again inline, which costs only the time saved.
  A prepare that fails fails the release as a failed hotswap did (exit 1, the old web live, no traffic moved), and a
  deploy that ends before its flip removes the prepared container (`hotswap-web.sh discard`, only a container labelled
  with its own release, never the live colour). It stops a prepare still running with TERM to `hotswap-web.sh` alone
  and waits for it (up to `DISCARD_PREPARE_WAIT_SECONDS`, 60 s): the script lets a `compose run` under way return,
  removes the container that run started, and exits, so no container is created after the discard looked. The prepared container keeps compose's `restart: no` until the flip, so
  a reboot never brings back an unrouted copy. The new web, the restarting hubs and an extraction compete for the four
  cores meanwhile (web has `cpu_shares` 4096); the peak of two web containers was already in the pool budget.
  `DEPLOY_WEB_PREPARE_EARLY=0` prepares and flips in one go at step 4b, as before.
- **The flip is proven by Apache's answer.** The vhost names its upstream port in `X-RMH-Upstream` for a loopback
  request that carries `X-RMH-Probe` (`deploy/apache/README.md`). The probe asks for `/__rmh-upstream`, which the vhost
  answers itself (a 204, never proxied), so a freshly flipped container that is slow to answer cannot read as a flip
  that did not land; on a vhost from before that path it reaches the app, as `/api/ready` did. When Apache names the live port before the flip, the
  flip polls it until it names the new one (`FLIP_RELOAD_TIMEOUT`, 25 s): no fixed 3 s wait for the reload unit, and no
  stopping the old container to see whether the site still answers. The old container then drains (the swap waits
  until nothing is connected to its port, polled with `ss`, at most `DRAIN_SECONDS`, 8 s, instead of a fixed 8 s) and
  is stopped beside the smoke gate; a rollback waits for that stop first. If Apache never names the new port, the
  include is put back and the old container was never stopped; the new one is removed only once Apache names the old
  port again. If it does not (a reload of the flip that landed late, after the wait gave up), both containers are left
  running and the hotswap exits 4, as a failed rollback: the deploy fails "ROLLBACK FAILED" and pages D01. A flip back is proven by the header too: with the new
  container still running, "Apache answers" alone would pass while it still routes to the new one. A vhost without the
  header (not synced yet), or one naming a port ACTIVE_CONF does not hold, gets the older proof: wait for the reload,
  stop the old container, probe Apache, restart the old one if the site stopped answering. `HOTSWAP_HEADER_PROOF=0`
  always uses that. Without `ss` the drain waits its whole budget, as before.
- **Validated at the smoke gate, baked after.** Once the smoke gate passes, `hotswap-web.sh` prints
  `::deploy-event::smoke-gate-passed` and bakes on; `deploy.sh` stops reading its output there, finishes the health
  checks and the vhost sync, and records the release `validated` and `success`, so CI's `deploy/production` status and
  the success card no longer wait out the two-minute bake. The hotswap writes to a spool file (`/tmp/deploy-hotswap.*`)
  that `deploy.sh` reads, never to a pipe, so its output left unread during the health stage can never block it (a
  rollback that wrote the new container's logs to a full pipe used to wait for the deploy to read again). Just before
  `validated`, `deploy.sh` reads what the bake has written so far: a bake that has already rolled back, or one whose
  rollback is under way (`::deploy-event::rollback-started`, which it waits out), is reported as a web rollback before
  validation (`rolledback`, D02, never a success). Only a rollback that starts after that is a post-validated one. The bake still runs under the deploy lock: nothing after the
  success notifications (the best-effort tail's join, the wiki rebuild, the prunes, which would remove the stopped old
  container) runs until it ends, a waiting release still gets the lock only after it, and preemption (`bake_policy_preempt`)
  works as before. **A validated release can still roll back during its bake.** That is recorded as the post-validated
  journal phase `bake-rolledback` (terminal, and only allowed right after `success`; `last-successful` goes back to the
  release before, so the guard's rollback target and the migration policy never name it), reported rolled back
  (D02, and the Discord card, after the success card has gone out), and the deploy exits 1. A bake whose rollback could
  not complete is `bake-rollback-failed` (D01). A deploy stopped during that bake (a TERM, an error) still waits for it
  in its exit trap and reports its outcome the same way. A health failure before `validated` waits for the bake to end
  first, so the web and non-web outcomes are decided in the same order as before. A success whose bake still runs is
  journaled with `bake: running`; the bake's end sets `bake: passed` (or `cut-short`, `release-state.mjs bake-end`) or
  comes as the post-validated phase. CI's `release-completion` job sets `deploy/production` to `success` at the
  success, described `Validated; web bake running` while the journal says `bake: running` (nothing requires that
  context, so its state matters to no merge), then waits for the bake (`release-webhook.mjs bake`, up to 10 minutes)
  and posts `Deployed` once it ends cleanly, or `failure` ("Rolled back during the bake, after validation") if it rolls
  back; a poll that sees the post-validated phase first reports that directly. A run cancelled by a newer push (or
  whose wait failed) before the bake ends says `Validated; bake outcome unknown`, pointing at the Discord card and the
  `release-status` workflow, until `deploy-outcome.yml` has read how the bake ended. The merged pull request's prefetch drop runs after the bake (it
  is refused while a deploy holds the lock) and on a cancelled run too. `DEPLOY_ASYNC_BAKE=0` restores the bake before
  `validated`.

### Faster releases: prefetch, the migration skip and a shorter bake

Three things keep merge-to-live short without weakening a gate:

- **Prefetch.** As soon as main's images exist in GHCR, CI sends a signed `prefetch` request
  (`node .github/scripts/release-webhook.mjs prefetch`, with `WEB_DIGEST`, `FULL_DIGEST` and optionally
  `EXCHANGE_DIGEST`): from the `changes` job the moment promotion decides to ship the pull request's tested images, or
  from the build job once it has pushed. A pull request's tested images can be prefetched before it merges, too (see
  *Pre-merge prefetch* below). The listener checks the digests (`sha256:` + 64 hex), takes the repository names from its own
  environment (`GHCR_IMAGE`, `GHCR_IMAGE_FULL`, `GHCR_IMAGE_EXCHANGE`, the same names `deploy.sh` pulls; never from the
  request), answers 202 and starts `deploy/prefetch-images.sh` detached under `nice`/`ionice`. The script pulls the
  missing images side by side by digest, tags each `<repo>:prefetch-<run id>-<epoch>-<digest 12 hex>` so the deploy's
  `image prune -f` cannot take it as dangling, and skips (it never cleans up) when free disk is under
  `DEPLOY_HEADROOM_GB + DEPLOY_PULL_RESERVE_GB`. It never touches a container or the `:latest`, `:rollback` or SHA tags.
  A deploy that has to wait for the lock behind a running release, and is queued (below), starts the same script for its
  own digests, so its pull stage finds them on disk instead of pulling cold: an image whose approved digest is already
  local (`docker image inspect <repo>@<digest>`, the test `release_images_on_disk` makes) is not pulled at all, not
  even for a manifest check; one named by a tag (a manual run) always is. `deploy.sh` drops a prefetch tag once a
  release has used it, when it belongs to an older CI run, or after `PREFETCH_TAG_TTL_SECONDS` (2 h); prefetch tags never
  count as rollback images. The request is best effort: it never fails the build, and it records nothing in the release
  journal. `DEPLOY_PREFETCH_WHILE_QUEUED=0` turns off the deploy-side prefetch.

  **Restart the listener once from this checkout to enable it.** A listener started before this change answers the
  `prefetch` request `200 Ignored`, and CI's step then prints a warning saying so; deploys are unaffected either way.
  Copy `webhook-server.cjs` over and restart its unit **between deploys**, as described in step 2 above. The same
  applies to the pull-request prefetch and the drop below. A listener from before them takes a pull request's
  prefetch for a merge's with run id 0 (tagged `prefetch-0-…`, outside the per-pull-request cap, dropped only by a
  release that uses it or after the 2 h expiry; the free-disk skip still applies) and answers a drop 400, which CI
  only logs. Restart it soon after this change lands.
- **The migration check is skipped when no migration changed.** `deploy/migrate-policy.sh` lets `deploy.sh` skip
  `scripts/db/migrate.mjs` (a 1.2 GB container start: 2-4 s idle, 33-36 s during a deploy) only when the last
  release to reach the migrate stage is the last successful one and `git diff <its sha> <target> -- drizzle`
  is empty. Every doubt runs the check as before: no successful release on record, a later release that migrated and
  did not succeed, a commit missing from the clone, a diff error, or `DEPLOY_FORCE_MIGRATE_CHECK=1`. The check also
  proved the database reachable before any service restarted; when it is skipped, the pool-sizing step that follows
  must reach the database (`db-budget: max_connections=` in its output), or the full check runs after all. The
  hotswap's `/api/ready` gate and the smoke test's DB-backed routes still prove it for the new web.
  The pool sizing (`scripts/db-connection-budget.mjs`) no longer starts a container either: from the start of the pull
  stage it runs, in the background, inside the **live** web container (`docker exec`, the one `ACTIVE_CONF` routes to,
  as `hotswap-web.sh` finds it), with this release's script piped in and the pool variables set as compose would set
  them for the new container; the migrate stage joins it. It falls back to the old throwaway container from the new
  image when there is no running live container; when `.env.production`, `docker-compose.yml` or
  `deploy/hotswap-web.sh` is newer than that container's **creation** (`.Created`: a container keeps the environment,
  networks and extra hosts it was created with across a restart, a reboot or the hotswap's `docker start` of the old
  container, so its start time proves nothing; git rewrites a checked-out file only when its content changes, so a
  release that changes the compose file refuses it); when its own `DATABASE_URL` or `DATABASE_DIRECT_URL` differs from
  `.env.production`'s (compared in the script, never logged); when the exec fails or times out
  (`DEPLOY_POOL_PLAN_TIMEOUT_SECONDS`, 60); or when the answer has no `db-budget:` line or could not read
  `max_connections`. The throwaway container uses the new image and the new compose file, so its answer is the
  reachability proof whenever the live one is refused. `DEPLOY_POOL_PLAN_LIVE=0` turns it off.
  When the check runs it is one container of `node scripts/db/migrate.mjs`: it applies what is pending and is a no-op
  when nothing is. A failure is read from its output (`migrate_failure_kind` in `deploy/migrate-policy.sh`). Two kinds
  are retried up to `MIGRATION_RETRIES` (10) times, 5 s apart: a container that never started (nothing from the script,
  e.g. a daemon error while the pull is still extracting), which then fails the release as "migration container did not
  start", and a line `Database not reachable` before any `Applying migration`, which then fails it as "database not
  reachable". Any sign a migration started, or one on record as failed, fails it at once as "database migration failed",
  never retried, because a failed migration can be partly applied. Put the database right by hand, then record it:
  `node scripts/db/migrate.mjs resolve <name> applied` (or `rolled-back` to run it again).
- **Every step is timed in the release journal.** Each step adds `{ name, seconds, at }` to the release's `steps`
  list, next to the phase events, so a slow stage can be attributed without webhook.log: `migration-check` and
  `pool-sizing` make up the migrate stage, `health-join` and friends the health stage. The timings (this script's and
  its background jobs') collect in a file and are journaled in one write (`deploy/release-state.mjs steps`, one node
  start) just before the result: before `validated`, or before the failure. Nothing is written after the result.
  deploy.yml's `release-completion` reads them back through the listener's `status` action and writes them as a table
  to the run's step summary, beside the phases, once the release ends (`.github/scripts/release-webhook.mjs`
  `releaseSummary`); its log prints a line per phase change, not per poll.
- **The best-effort tail runs beside the bake, and the cleanup after `validated`.** The wiki start, the Demucs model
  check and the exchange's health wait cannot fail a release, so they no longer stand before `validated`: one
  background job, under `nice`/`ionice` (dockerd's own work is not niced), starts when the bake starts (or after the
  swap when no bake stage came). Step 5 joins it early if it has finished; otherwise it is joined after the release is
  recorded as a success, and its log is printed there. It never holds up a rollback: before step 5 rolls the non-web
  fleet back, when the deploy exits early (a failed or rolled-back hotswap) and after `validated` once something waits
  for the lock, it is asked to stop. It then finishes only a `compose up` already under way (bounded by that step's
  300 s timeout, so no two `compose up`s overlap), ends its health waits, kills a Demucs download (the partial file is
  discarded; the next deploy downloads again) and skips its other steps; after `DEPLOY_TAIL_STOP_WAIT_SECONDS` (330) it
  is killed. The wiki's
  image is rebuilt (`build --pull`, after `validated`) only when `deploy/mediawiki` changed since the last healthy build
  (the tree hash in `.deploy/wiki-built-tree`), when that build is `DEPLOY_WIKI_REBUILD_DAYS` (7) old, which still
  re-checks the pinned base image weekly, or with `DEPLOY_WIKI_REBUILD=1`; otherwise the tail only runs
  `up -d --no-build` on the image on disk, and a failed start falls back to the rebuild. The prunes (step 6) and the
  CSP and host-tuning nags also run after `validated`.
- **Patch notes, once per merged pull request, after `validated`** (`write_patch_notes`). The host reads the
  first-parent commits since the previous successful release (at most 5) and the catalog files they added from its
  checkout, and pipes the release's `scripts/gen-patch-notes.mjs` into the live web container (`docker exec`, as the
  pool sizing does), which has `pg`, the database and `DEEPSEEK_API_KEY`. For each squash-merged commit (`(#NNNN)`)
  without a note it asks DeepSeek for a title and plain bullets (the commit text is data, under the shared safety
  frame), and stores a published `ReleaseNote` keyed by the commit SHA, so nothing is written twice. No key, a timeout
  or a bad answer falls back to the pull request's title; it always exits 0, and `DEPLOY_PATCH_NOTES_TIMEOUT_SECONDS`
  (60) bounds it. Home's "What's new" card and `/site-history#changes` read the notes. `DEPLOY_PATCH_NOTES=0` turns it
  off. The Apache vhost sync stays before it, after the bake.
  This work still holds the deploy lock (so a newer deploy never pulls beside the prunes, and the prunes never remove
  the stopped container a newer bake keeps for its rollback), but the post-deploy guard has already started, and its
  rollback is a `deploy.sh` run that waits for that lock. So the work **gives way** as soon as any request waits for
  the lock (the queue file names a running `deploy.sh` other than this one): the tail is asked to stop, a wiki
  `build --pull` under way is stopped (it starts nothing; the running wiki stays, and the next deploy rebuilds), and
  the rebuild, the prunes and the hard reclaim that have not started are left to the next deploy, which reclaims before
  its pull when the disk is short. A waiting rollback then waits at most for a `compose up` or a prune under way.
- **The success notifications go out at the success, not after the cleanup.** The moment the release is recorded as
  a success, a detached job sends the graph marker and the Discord card (with a copy of the deploy log up to that
  moment, since the log is deleted at exit; the rest is in webhook.log), so nothing waits on Discord's retries and a
  deploy killed during the work after `validated` has still reported. The job writes to `DEPLOY_NOTIFY_LOG`
  (`.deploy/notify.log`), not webhook.log. The on-call resolves (D01-D04) are sent inline, while the lock is still
  held: from a background job they could land after a queued next deploy had fired its own D03 and clear it.
  Failures and rollbacks still notify inline.
- **A newer release may cut the bake short.** See *Rollback* below.

### Pre-merge prefetch

A promoted merge ships the images its pull request already tested, so the VPS can pull them before the merge. The
final job of `.github/workflows/candidate-image.yml` (`candidate-image`, the required check) sends a signed `prefetch`
request, `release-prefetch-pr<n>-<run>-<attempt>`, with the three tested digests, but only when all of these hold:
the pull request is from this repository, its candidate images were built, pushed and passed their tests, the step
right before has posted their `ci/candidate-*` statuses, and the pull request, read again from the API, is still
open at the tested head and either has auto-merge enabled or an approval as its reviewers' latest verdict. Otherwise
it sends nothing (the merge's own prefetch from `changes` still comes). The step can never fail the check
(`continue-on-error`, a one-minute limit, every error caught), and a missing secret is a silent no-op.

**The trade-off (owner's decision, 2026-12-09).** The request is signed with the same `WEBHOOK_SECRET` the release
trigger uses; the listener keeps its single key. That puts the release key in a `pull_request` job for the first
time. It is contained as follows, and it is still a wider exposure than before:

- only that job's one step gets `DEPLOY_WEBHOOK_URL` and `WEBHOOK_SECRET` (`lib/__tests__/release-webhook.test.ts`
  pins it). The job checks out nothing and runs no repository or dependency code: its script is inline, node
  builtins only. No job that runs dependency code sees either secret;
- forks get no secrets, so a fork's pull request sends nothing; the job also checks the pull request is from this
  repository;
- the step only ever builds an `action: 'prefetch-pr'` body. The listener lets a prefetch name digests only (the
  repositories are its own), pulls and tags, never deploys, never touches a container or a release tag. The action is
  separate from a merge's `prefetch` so that a listener not yet restarted after this change ignores it (an unknown
  push, `200 Ignored`) instead of running it as a merge prefetch with no cap and no giving way to a deploy;
- what remains: anyone who can change `candidate-image.yml` in a same-repository pull request (people with write
  access) could make that job sign any request, including a release trigger, before review. That was already true:
  `WEBHOOK_SECRET` is a repository secret, not an environment secret, so any workflow a same-repository branch adds
  could read it. What is new is a routine, reviewed path that holds it on every such pull request. Moving to a second,
  prefetch-only key, or the release key into a protected environment, would close both; that needs a listener change
  and a second secret.

`.github/workflows/candidate-prefetch-drop.yml` sends `release-prefetch-pr<n>-drop-<run>-<attempt>` with `drop: true`
when a same-repository pull request closes unmerged, on the same terms (no permissions, no checkout, inline script).
The listener runs `prefetch-images.sh --drop-pr <n>`, which removes that pull request's prefetch tags and nothing
else. A merged pull request's prefetch is left for its release, and dropped once that release has run: `deploy.yml`'s
`release-completion` sends the same drop for the pull request merged as the commit (`promotion.mjs`'s `pull_request`
output, known whether or not the push was promoted) after its wait, so a set main rebuilt over (promotion said no, and
`consumed` never matches its digests) does not hold a slot until it expires. With `DEPLOY_WAIT_FOR_RELEASE=false` that
job does not run, and the expiry removes it.

**A speculative prefetch gives way.** A pull request's prefetch never pulls beside a release's pull: it does not start
while a deploy holds its lock (`/tmp/autodeploy-*.lock`) or a merge's prefetch is waiting, asks again once it holds the
prefetch lock, and keeps asking every 2 s (`PREFETCH_YIELD_POLL_SECONDS`) while it pulls; on either answer it stops its
pulls (each `docker pull` is the script's direct child, so dockerd cancels it) and exits. So its pull and a deploy's
never overlap, and neither free-disk check has to count the other's layers (the 2026-10-25 disk-full failure), and a
merge's prefetch never waits behind it. A deploy-side prefetch (`deploy.sh`'s, which will not wait) that finds one
holding the lock queues as a merge and waits up to `PREFETCH_PR_YIELD_WAIT_SECONDS` (30) for it to step aside instead of
skipping. A TERM to the script (`deploy.sh`'s `stop_queued_prefetch`) stops every pull it started.

**Disk hygiene.** A pull request's prefetch has its own tag namespace, `<repo>:prefetch-pr<n>-<epoch>-<digest 12 hex>`,
which `deploy.sh`'s superseded-run rule never reads. After each one, `prefetch-images.sh` removes that pull request's
older set (the newer candidate replaces it), sets older than `PREFETCH_TAG_TTL_SECONDS` (2 h), and every set beyond the
newest `PREFETCH_PR_KEEP` pull requests (3), newest first. `deploy.sh` drops a set once a release used its digests
(`consumed`) or it expired. A removal is an unforced `docker rmi` of the prefetch tag: it only untags an image that has
other tags (`:latest`, `:rollback`, a SHA), and Docker refuses it while a container uses the image. An image a removal
left with no tag at all is removed too, unforced. Each removal holds the deploy lock (`/tmp/autodeploy-*.lock`,
taken without waiting and released right after its `docker rmi`), and none runs while a deploy holds it: a release
between its on-disk check and its tags must not lose an image, and a deploy that arrives during a removal waits a moment
on its `flock`. The next prefetch, the deploy or the expiry removes what was left. The expiry and cap removals run before
the free-disk check, so a short disk still frees stale sets; the free-disk skip then applies as for any prefetch. A
merge's prefetch never removes anything. Pull requests' prefetches queue apart from merges' (`<lockfile>.queue.pr`), so a speculative one never
supersedes a merge's.

`deploy.sh` takes `production` and an optional SHA (no SHA deploys
the branch tip). It can also be run directly on the VPS.

## Automated deploys — CI build → GHCR → VPS pull

Every push to `main`, `.github/workflows/deploy.yml` builds the images
**in GitHub Actions** (native ARM64 runner, matching the Oracle ARM VPS), pushes
them to GHCR tagged with the commit SHA, then POSTs an HMAC-signed request to the
VPS webhook listener (`webhook-server.cjs`). The listener runs
`./deploy.sh production <sha>`, which **pulls** those images (no on-host build),
migrates, and blue/green-swaps. The listener self-serializes via `deploy.sh`'s
flock, and `deploy.sh` reports the outcome to Discord (it holds no GitHub token: the `release-completion` job in `deploy.yml` waits for the host's validated outcome and sets the `deploy/production` commit status with the built-in token, `pending` while deploying and `success` or `failure` after. It is on by default; set the repository variable `DEPLOY_WAIT_FOR_RELEASE` to `false` to turn it off). It runs when the trigger was accepted, or when its answer was lost after the request may have reached the listener (a timeout, a dropped connection, an edge proxy's 5xx: `release-webhook.mjs trigger` writes `delivery=unknown`), since the host may then be deploying; it does not run when the listener refused the release (a 4xx, its own 503s) or the connection was never made, since nothing was sent to wait for.

`deploy-outcome.yml` runs after every deploy run, however it ended, and sets the same status where
`release-completion` could not: `failure` for a deploy blocked before it shipped ("Blocked: build failed; nothing
shipped"), the host's own result for a release whose run a newer push cancelled (it reads the journal until the release
and its bake end, in a workflow nothing cancels), and `success` with the reason when there was nothing to deploy or a
newer deploy replaced this one. It never overwrites the status of a later run for the same commit.

Discord gets one message per commit. A commit can deploy twice (`i18n-translate.yml` redeploys a merge whose images
lacked its translations, or someone re-runs the workflow); the later deploy edits the message the earlier one posted
(`discord-notify.sh card`, which finds its id in a "Discord card" notice on the earlier run's job). A run a newer push
cancelled reads "superseded", and "deploy BLOCKED" is kept for a real failure.

A **promoted** push (the merged pull request's candidate images were tested for the same tree; `docs/testing.md`,
"Promotion") builds nothing. Its `release-promoted` job runs after `changes` and `go-test` and, in order, checks the
deploy variables, posts the Discord embed, checks the static assets, sends the same signed release request with the
promoted digests, and only then retags them as the commit SHA and `latest` (three tries each). A retag that still
fails does not fail the run, whose conclusion the delivery metrics and asset syncs read as the deploy's, but it is
reported as an error annotation, in the run summary and on Discord with the command that fixes it: until the commit
has its `:<sha>` tag, a digest-less `./deploy.sh production <sha>` of it cannot pull. The assets are checked through
per-namespace completion markers: a full sync (`scripts/sync-static-assets-to-r2.mjs`) writes
`static/<hash>/<dir>.complete.json` after every file of that namespace is in the bucket, and `changes` reads each
marker the release needs from the public CDN (`.github/scripts/asset-markers.mjs`, no secret). Only when every one is
there does the `assets` job skip; any doubt runs the full sync as on an unpromoted push, and `release-promoted`
checks the markers once more before the trigger (`asset-markers.mjs recheck`). That recheck fails the release only on a
definite miss (a 404 or 410, or a marker naming another namespace): the keys never change, and with `assets` skipped
there is no sync left to fall back to, so a timeout, a 403 challenge or a 5xx only warns, as the full path's CDN check
treats them. A marker the CDN serves also proves the bucket the sync wrote is the
one the CDN serves, which the full sync verifies with a sample file.

Why the listener is triggered by CI (not by GitHub's raw push webhook): the image
must exist in GHCR *before* the deploy runs, so the deploy is sequenced after the
build. **Remove GitHub's old push webhook** (repo Settings → Webhooks) so only this
workflow drives the listener.

One-time setup:

1. **Repo variables** (Settings → Secrets and variables → Actions → **Variables**).
   These are baked into the client bundle by `vite build`, so they must be the
   **production** values. They are public (they end up in client JS / are public
   URLs), so they belong in variables, not secrets. Keep them in sync with the
   VPS `.env.production`:
   - `PROD_BETTER_AUTH_URL`
   - `PROD_VITE_BETTER_AUTH_URL`
   - `PROD_VITE_SOCKET_URL`
   - `PROD_VITE_RMHBOX_SOCKET_URL`
   - `PROD_VITE_RMHTUBE_SOCKET_URL`
   - `PROD_VITE_DISCORD_ACTIVITY_CLIENT_ID`
   - `PROD_VITE_CDN_BASE_URL`
2. **Repo secrets**:
   - `DEPLOY_WEBHOOK_URL` — the public URL that proxies to the listener
     (`127.0.0.1:7002/webhook`), e.g. `https://<host>/webhook`.
   - `WEBHOOK_SECRET` — the **same** value as the listener's `WEBHOOK_SECRET` env
     (the HMAC key). Nothing deploys unless the signatures match.
   - `DEEPSEEK_API_KEY` — optional (library cover titles); may be unset.
   - `GITHUB_TOKEN` (built-in) pushes the images — no PAT needed in CI.
3. **On the VPS**, give `deploy.sh` a way to pull the GHCR packages. Either make
   the three packages (`rmhstudios-app`, `rmhstudios-app-full`, `rmhstudios-exchange`) **public** on GHCR,
   or export a token with `read:packages` for the deploy user (the listener's
   systemd unit / `.env`):
   ```bash
   GHCR_TOKEN=<classic PAT with read:packages>
   GHCR_USER=stickms
   ```
   The host needs no `GITHUB_TOKEN`: the commit status is set from Actions (see above). If the
   packages are public, which they are today, no token is needed at all.

### Image layer compression (zstd)

Images and the reusable stage caches are compressed with **zstd** by default (`IMAGE_COMPRESSION` in
`docker-bake.hcl`, overridable with the repo variable `DEPLOY_IMAGE_COMPRESSION`). It shrinks the push and the VPS
pull/unpack, but the VPS must run Docker Engine ≥ 23.0 to pull it.

If a pull ever fails on zstd, `deploy.sh` stops at the pull step, before containers on the host change, and logs a
hint. Set `DEPLOY_IMAGE_COMPRESSION=gzip` (Settings → Variables) and re-run the deploy. The first zstd build also
re-exports the cached layers, so it can be slower than later ones.

The web image also carries its own layer cache (`cache-to = type=inline`), and the next build reads it back from
`latest`. Unchanged runner layers then stay registry references, so the push and the VPS pull skip them. Its ~310 MB
static layer is built from `public/` alone, in its own cached stage (`cache-static`, refreshed by `build-cache.yml`). A
build checks that it equals the layer the Vite/Nitro output would give, or no image is made. After a switch of
`DEPLOY_IMAGE_COMPRESSION`, the first build is slower: it converts the cached blobs to the new compression.

Manual runs: Actions → deploy → "Run workflow" (rebuilds + re-triggers), or on the
VPS directly `./deploy.sh production <sha>` (or with no SHA to deploy the branch
tip). Deploy history + the build logs live in the Actions tab; the `deploy.sh`
run log lives on the VPS (`/home/rmhstudios/webhook.log`).

> The old SSH-based flow (`DEPLOY_HOST` / `DEPLOY_USER` / `DEPLOY_SSH_KEY`) is
> retired — those secrets are no longer used and can be deleted.

### Library covers

No special handling — the static bundled-PDF library was retired. The catalogue
JSON and the bundled PDFs have been removed from the repo, and
`lib/library/library.server.ts` reads `LibraryDocument` rows (DB) with
covers served from R2 (`coverKey` → `asset()`). Nothing about the library depends
on where the image is built, so moving the build to CI changes nothing here. (The
old host-side cover-render step in `deploy.sh` was a no-op and has been removed.)

## Rollback

**Automatic (web):** after the flip, `hotswap-web.sh` runs the smoke gate (a 4-minute budget, `GATE_BUDGET_SECONDS`,
not a fixed number of tries) and then bakes the new web container for `BAKE_SECONDS` (default 120; it was 300) with the old one
stopped beside it. The policy for when that rolls back lives in `deploy/bake-policy.sh` and is built not to roll back a
healthy release that is merely slow:

- the first `BAKE_GRACE_SECONDS` (30) of the bake are a startup grace: failed rounds are logged, not counted (the smoke
  gate before it has already proved the release once);
- `smoke-test.sh` exits 1 for a **broken** response (a 4xx/500, or a 200 without the page) and 2 for a **slow or
  unreachable** one (a timeout, no connection, a 502/503/504). Broken rolls back after `BAKE_FAIL_THRESHOLD` (3) in a row;
  slow only after `BAKE_SOFT_FAIL_THRESHOLD` (4) failed rounds of any kind in a row, about 80 s at the 20 s
  `BAKE_INTERVAL`. Probes that time out make rounds longer, so a release that is only slow may outlast the bake; the
  post-deploy guard (below) watches latency and errors for 15 minutes;
- up to `BAKE_RESTARTS_TOLERATED` (1) container restart is tolerated if it is running again, and a container seen down
  once is retried a round before it counts. A restart also lengthens the bake: it then runs until
  `BAKE_RESTART_WATCH_SECONDS` (300) after the round that saw it, so a crash loop slower than two minutes still shows its
  second restart while the old container can take traffic back. A release that never restarts bakes for two minutes.

It will not flip back to an old container that is not itself healthy (that points at a shared dependency, so the new
one stays live and the deploy fails as "ROLLBACK FAILED"). When only slow or unreachable answers called the rollback
(`BAKE_REASON_KIND=soft`, in the bake or the smoke gate), "healthy" also means the old container's own `/api/ready`
answers within `ROLLBACK_READY_SECONDS` (30): a Redis outage fails `/api/ready` on both releases while `/` still
renders on both, and flipping would blame a release that is fine. The new container also gets `HEALTH_TIMEOUT` (120 s) to start
before the deploy gives up on it, which moves no traffic. It is web-only and runs after migrations: keep each release's
schema change backward-compatible with the previous web (expand/contract). `BAKE_SECONDS=0` skips the bake.

The release is reported validated once the smoke gate and the health checks pass, while the bake goes on (see *The
swap* above), so a bake rollback can come after `validated`: it is the journal phase `bake-rolledback` (or
`bake-rollback-failed`), pages D02 (or D01) like one before, and turns CI's `deploy/production` status to `failure`.

The deploy lock is held through the bake, so a release pushed meanwhile waits for it. A request that finds the lock
held writes the deploy queue file (`/tmp/autodeploy-production.queue`) on arrival, replacing whatever was there, and
blocks on the lock. Once it holds the lock it deploys only if the queue file still names it; otherwise a newer request
replaced it, whether that request still waits or has already run, and it exits superseded (journal phase
`superseded`). So the newest arrival runs next, and every older waiter is superseded, whichever takes the lock first.
Nothing removes the queue file: the request that runs leaves its entry, so a newer request that writes the file while
it deploys keeps its place (removing the file after the read used to drop that entry, and the newest commit then exited
as superseded). A request that finds the file gone after the lock refuses to deploy and exits with a failure, since it
cannot tell whether a newer request was dropped. A request that gives up on the lock (`DEPLOY_LOCK_WAIT_SECONDS`, 2700)
removes only its own temp file, never a newer request's entry. The checks
that end a request, a stale rollback (`DEPLOY_EXPECT_LIVE_ID` is no longer the live release) and a late push (the
commit is an ancestor of the live release), run only after the lock, since the running deploy can still change `live`.
When `deploy.sh` changes in the pull and re-execs itself, it keeps the lock: fd 200 stays open across the exec, and the
new process uses it instead of reopening the file, so no waiter can take the lock in between.

The queue file has four lines, written to a temp file beside it and renamed over it: the waiting `deploy.sh`'s PID,
the commit it asks for (`DEPLOY_TARGET_SHA`, empty for a branch-tip run), its kind (`rollback` when
`DEPLOY_EXPECT_LIVE_ID` or `ALLOW_OLDER_DEPLOY=1` is set, as the webhook's rollback action and the post-deploy guard do,
else `push`), and the epoch second its lock wait runs out (arrival plus `DEPLOY_LOCK_WAIT_SECONDS`).

`bake_policy_preempt` ends the bake early, **as a pass**, only when the release that runs next is sure to replace this
one, the bake has run `BAKE_PREEMPT_MIN_SECONDS` (default: the grace window plus two probe intervals, 70 s), the last
probe round was OK, and there has been no counted failure after the grace window (not one failed round past
`BAKE_GRACE_SECONDS`, even one an OK round followed; the container not seen down; no restart at all). The lock holder
decides what "sure to replace" means, since it holds the lock and knows its own commit: `deploy.sh` gives
`hotswap-web.sh` the commit it reset to (`DEPLOY_HOLDER_SHA`), and `bake_newer_release_waiting` counts a waiter only
when the queue file names a running `deploy.sh` other than this one, its kind is `push`, its commit is a full 40-hex SHA,
this deploy's commit is a strict ancestor of it, and at least `BAKE_PREEMPT_WAITER_MIN_LOCK_SECONDS` (900 s) of its
lock wait is left, so it does not give up on the lock while this deploy runs its health checks. A commit the clone lacks is fetched once
(`timeout 20 git fetch origin <sha>`, safe under the lock and touching no worktree), the verdict is cached per waiting
PID and SHA, and any failure means a full bake. So a late push for an older commit, a duplicate for the same commit, an
unrelated commit, a branch-tip run, any rollback and a waiter about to give up on the lock all get the full bake; the log says once why a waiting request did
not count. The log, the Discord checklist line ("bake cut short at 1m 32s: a newer release is waiting") and the release
journal (phase `bake-cut-short`) say when a bake was cut. The waiting release then runs its own smoke gate and full
bake. `BAKE_PREEMPT=0` always runs the full bake.

The residual risks: the descendant push that cut the bake can still fail before it moves traffic (a fetch, pull or
migration error, or its lock wait running out after all because this deploy's post-bake steps took longer than
`BAKE_PREEMPT_WAITER_MIN_LOCK_SECONDS`), and a request that arrives after the cut, before this deploy releases the lock, replaces it in the
queue file and runs instead (a late push for an older commit is then skipped once it holds the lock). In both cases
nothing replaces the release whose bake was cut, and only the post-deploy guard watches it for the rest of what would
have been its bake.

**Automatic (everything else):** `deploy.sh` health-checks the hubs (`/health`, `HTTP_HEALTH_TRIES` x 5 s, 5 minutes)
and waits for each worker to run steadily: the same container on the same start across looks spanning
`WORKER_SETTLE_SECONDS` (30), reached within `WORKER_HEALTH_DEADLINE_SECONDS` (300, the hubs' budget). Restarts on the
way there do not count: a worker restarting while the fleet, the new web container and the migrations open their pools
is ordinary, and counting them (a baseline a second after `compose up`, more than one restart in the next 30 s failed)
failed the first wave in 6 of 14 releases and rolled back two good ones (2026-12-10, 2026-12-13). A worker that never
stays up for the settle window inside the deadline is a crash loop and fails. A failed wave is not final: it looks
again, the workers needing to stay steady for `HEALTH_RECHECK_SECONDS` (90) within twice that, and only then restores
the non-web services to the previous release. `HEALTH_RECHECK_SECONDS=0` restores the old first-failure rule. The first
wave runs in the background from the start of the swap, and when it fails its second look starts at once, in the same
job, so it ends inside the web bake; after the bake only a 0 s re-probe runs, comparing each worker with the state it
was proven steady in (up to `WORKER_RESTARTS_TOLERATED`, 1, restarts since are logged and pass), and the decision is
made. A failure first seen in that re-probe still gets its own second look before any rollback. Each failing worker's
first and last `<container> <running> <restarts>` are logged (`health: jobs failed: not running steadily for 30s within
300s (first '…', now '…', 9 change(s))`), and each failing service is journaled (`first-wave-failed-<svc>`,
`second-look-failed-<svc>`, `unhealthy-<svc>`), so the release-status workflow shows from CI which service failed.

**Manual:** `deploy.sh` keeps the previous SHA-tagged images (one per env). To roll back,
re-run `./deploy.sh <env> <previous-sha>` on the VPS — it pulls (or reuses) that
SHA's images and blue/green-swaps back. Replaced Node workers can be revived by
restoring their compose command blocks (see
[`../docs/runbooks/2026-06-22-go-runtime-cutover.md`](../docs/runbooks/2026-06-22-go-runtime-cutover.md)).
An older commit than the live one needs `ALLOW_OLDER_DEPLOY=1`, or it is skipped as a late push.

**Back to React, without another release:** the web container runs the Rust web server in front of the Node workers
([`../docs/web-rs.md`](../docs/web-rs.md#how-a-request-is-answered)). If a page drawn by Rust is what broke, set
`WEB_RS=0` in `.env.production` and run `./deploy.sh production <live-sha>`: React then draws every page.
`WEB_RS_MEMBERS=0` does so for signed-in readers only. Take the line out again to go back.

## Disk usage on the VPS

The heavy build runs in CI, so the VPS no longer keeps a BuildKit build cache
— it only holds the **pulled** images. After each release `deploy.sh` prunes stopped containers, dangling images and
old BuildKit cache, and keeps at most **2** SHA-tagged rollback images per environment (dropping to 1 if free space
falls under the headroom). Before the pull it only checks free space: the routine cleanup (`reclaim_disk gentle`, which
trims rollback images to 1) runs there only when free space is under what the pull needs, because its `rmi` competes
with the pull's extraction for the same disk. So during a pull the disk can hold one more image set than between
releases, which the free-space check accounts for. Tune via `DEPLOY_HEADROOM_GB` (2) and `DEPLOY_PULL_RESERVE_GB` (6 —
transient space the incoming image layers need).

If the disk fills, find out what's actually using it before blaming Docker:

```bash
df -h /                                   # is the disk really full?
sudo du -xh --max-depth=1 / | sort -h     # where the space is
docker system df                          # Docker's own split: images vs cache
./deploy/disk-report.sh                   # read-only summary
```

**Automatic cleanup between deploys.** `deploy.sh` can only clean Docker's data (the
webhook is sandboxed) and only runs on a push, so a root timer covers the rest:

```bash
sudo cp deploy/systemd/rmh-disk-cleanup.{service,timer} /etc/systemd/system/
sudo systemctl daemon-reload && sudo systemctl enable --now rmh-disk-cleanup.timer
sudo DRY_RUN=1 bash deploy/disk-cleanup.sh      # preview what it would remove
```

Every 6 hours it removes only what no release reads again (stopped containers older than
24h, dangling images, BuildKit cache older than 72h, crash core dumps older than a day,
stale deploy temp files). Past 80% used it also drops all BuildKit cache, every core dump,
journald overflow, and SHA-tagged release images beyond the newest two per repository. It
never touches `:latest`, `:rollback`, a running container's image or anything in a home
directory, and does nothing while a deploy holds the lock. Builds happen on GitHub's runners
with a registry cache, so none of this slows a build or a pull. Anything it cannot safely
automate is listed in the journal (`journalctl -u rmh-disk-cleanup.service`).

**Deploys ask for more space themselves.** The webhook's sandbox stops `deploy.sh` from
touching host files (core dumps, journald, the apt cache, stale deploy temp files), so a
second pair of units lets a deploy that is short of disk request a root cleanup:

```bash
sudo cp deploy/systemd/rmh-disk-cleanup-urgent.{path,service} /etc/systemd/system/ && sudo systemctl daemon-reload && sudo systemctl enable --now rmh-disk-cleanup-urgent.path
```

When free space is under `DEPLOY_HEADROOM_GB + DEPLOY_PULL_RESERVE_GB` after the gentle
pass (and again if a pull dies on "no space left"), `deploy.sh` steps through these tiers
and stops the moment the target is free, logging the free space after each:

1. all BuildKit cache;
2. host cleanup as root (`.deploy-run/disk-request` → `rmh-disk-cleanup-urgent.path` →
   `disk-cleanup-urgent.sh` → `disk-cleanup.sh` with `DISK_CLEANUP_TARGET_GB`), itself
   progressive: BuildKit cache, every core dump, journald down to 200M, apt clean, stale
   deploy temp files (not the live lock or the running deploy's log), SHA release images
   beyond the newest 2 per repository, then beyond the newest 1;
3. rollback images trimmed to 1;
4. every unused image (last resort; removes `:rollback`).

The deploy waits up to `DEPLOY_HOST_CLEANUP_WAIT_SECONDS` (300) for the answer in
`.deploy-run/disk-done`. The request is validated as `<integer> <hex nonce>` and the target
is clamped to the disk size, so the root side can only ever run the safe cleanup. If the
path unit is not installed the deploy logs the install line and carries on with tiers 1, 3
and 4 as before. A refusal ("insufficient disk") names the host-cleanup outcome.

The usual real culprit is non-Docker cruft in `/home` (dev-tool caches like
`~/.vscode-server`, `~/.cache`, `~/.npm`, `~/go`) that `docker system df` won't
show. Docker's own footprint is small — `runner` and `runner-full` are both
built on the same `runtime-base` stage, so they share their base layers, and the
web image's Chromium layer only changes when it is refreshed (monthly), not on
every deploy.

**If you attach a genuinely separate large volume**, move Docker's data-root onto
it so the images no longer compete with the root disk (one-time, brief downtime):

```bash
sudo ./deploy/move-docker-storage.sh /mnt/<separate-volume>/docker
```

It copies `/var/lib/docker` and repoints the daemon (old copy kept → reversible),
refusing if the target lacks `used + 5 GB` headroom.

## Scaling note

The realtime tier is stateful: `socket`/`rmhbox`/`rmhtube` hold in-memory
game/lobby state, so they run single-instance. The socket.io Redis adapter is
there but off (`REALTIME_REDIS_ADAPTER=1`), and it carries messages, not state.
`web` runs multiple Nitro cluster workers in one container; the
`redis`/`redis-state` planes back caching and durable rate-limit/presence state.
Horizontal scaling of the realtime hubs would need sticky sessions plus shared
room state first: see the scalability audit in
[`../docs/archive/2026/scalability-audit-2026-07-17.md`](../docs/archive/2026/scalability-audit-2026-07-17.md).

## Enabling the crossing (hosted worlds)

Worlds of a game that players host in turn ([contract](../docs/hosted-worlds.md)) run on the players' own machines. The
crossing, a small Rust service in the web image, carries the packets between them, so that no player learns another's
address. Without it the site works and everybody can open their own world, but nobody can join another's.

1. Open UDP 24600 to 25000 to the internet, in both firewalls:
   - The provider's. On Oracle Cloud that is an ingress rule in the security list of the instance's subnet: not stateless,
     source `0.0.0.0/0`, UDP, source port empty, destination ports `24600-25000`.
   - The machine's own. Production runs firewalld, whose rules neither `ufw status` nor `iptables -S` shows:

     ```bash
     Z=$(sudo firewall-cmd --get-zone-of-interface=enp0s6 2>/dev/null || sudo firewall-cmd --get-default-zone)
     sudo firewall-cmd --zone="$Z" --add-port=24600-25000/udp
     sudo firewall-cmd --permanent --zone="$Z" --add-port=24600-25000/udp
     ```

     With ufw: `ufw allow 24600:25000/udp`.
2. Make a DNS name that points at the machine itself, for example `play.rmhstudios.com`, with Cloudflare's proxy **off**
   ("DNS only"), since Cloudflare carries no UDP. Whoever looks that name up learns the machine's own address, which the
   proxied names hide. So let the firewall take web traffic (TCP 80 and 443) from
   [Cloudflare's addresses](https://www.cloudflare.com/ips/) only.
3. Add `CROSSING_HOST=play.rmhstudios.com` to `.env.production` and run `./deploy.sh production`, or let the next release
   do it.

Everything after that is `deploy.sh`'s, whether CI or a person runs it: it derives the service's key from
`BETTER_AUTH_SECRET`, starts it, checks that it answers, and warns while the name has no address. It restarts the service
only when that or its settings changed. Whoever plays through it then is back in their world within half a minute.
Without `CROSSING_HOST` it removes the container.

`curl http://127.0.0.1:24600/health` on the machine says how many hosts and lines there are and what was carried. The
jobs worker asks for the same over UDP 24600 at `host.docker.internal` and `/admin/alarms` draws it
([its numbers](../docs/hosted-worlds.md#its-numbers)).
`deploy.sh` checks the service only from the machine itself, so it says that the crossing is up even when a firewall lets
nobody through. If `hosts` stays 0 while somebody hosts a world online, no valid call arrives: look at both firewalls
first.

`CROSSING_LINES` (400) is how many guests can play at once, over all worlds, and
`CROSSING_TOTAL_BYTES` (25000000, 200 Mbit/s in and as much out) is what it may take of the machine's line.

## Enabling RMexcHange (rmx-server)

The exchange has one switch: a non-empty `RMX_INTERNAL_SECRET=<a long random string>` in `.env.production`. Web and
rmx-server share it. While it is empty, every `/api/v1/exchange/*` route answers 503, the page shows "Exchange
offline", and deploy.sh leaves the `exchange` compose service alone (a failed exchange image pull only warns).

Once it is set, every production deploy (deploy.sh: the services stage starts it, and the best-effort tail, beside the
bake, starts it again if that failed and waits for health):

1. pulls the exchange image by its release digest with web and full. A failed pull now fails the deploy, as theirs do;
2. runs `docker compose --profile exchange up -d --no-build exchange`. That starts the service the first time and
   recreates it when `rmhstudios-prod-exchange:latest` moved; an unchanged image is left running;
3. waits up to `DEPLOY_EXCHANGE_WAIT_SECONDS` (120) for its healthcheck, and stops waiting early on a crash loop.

That step is best-effort: an exchange that does not start or stay healthy is logged with its last 30 log lines. The
site release is kept either way, and the page shows "Exchange offline" until the engine is healthy. On restart
rmx-server recovers from its latest snapshot plus the journal.

`/health` (also `https://rmhstudios.com/exchange-ws/health`) answers 503 while Postgres has fallen behind the
engine: writes failing for over 15 s, or more than 1,200 batches queued. Member orders are refused with
`exchange_unavailable` and the market's agents pause until the backlog is written.

`RMX_FLOW_MULT` in `.env.production` (optional) sets how busy the background traders are: 1 is the original
calibration, empty means the default (4), and values are clamped to 0.5-10. Busier flow means more trade rows and a
larger journal. It is read when rmx-server starts, so recreate the container to apply it:
`docker compose -p rmhstudios-prod --env-file .env.production --profile exchange up -d --no-build --force-recreate exchange`.
Replay stays exact at any level: bot orders are journaled like members' and replay never re-runs the agents.

To turn it off again, empty `RMX_INTERNAL_SECRET` and run
`docker compose -p rmhstudios-prod --env-file .env.production --profile exchange stop exchange`.
