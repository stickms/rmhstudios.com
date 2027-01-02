# Runtime Architecture & Deploy Pipeline

> What actually runs where, and how code gets to production. Companion to
> [`codebase-overview.md`](./codebase-overview.md) (code layout) and the per-directory `CLAUDE.md` guides. Sources of
> truth: `docker-compose.yml`, `deploy.sh`, `deploy/`, `.github/workflows/` — when any doc (including this one)
> disagrees with those files, the files win.

## 1. The big picture

```
                     Cloudflare (TLS)
                          │
                       Apache (VPS)          ← security headers, vhosts
   ┌──────────┬───────────┼─────────────┬──────────────┐
   │ /        │ /socket/  │ /rmhbox-ws/ │ /rmhtube-ws/ │
   ▼          ▼           ▼             ▼              │
 web:7005   socket:7001  rmhbox:7676  rmhtube:7003     │   ← containers
 (Rust, then (Socket.IO) (Socket.IO)  (Socket.IO)      │
  Nitro SSR)                                           │
   │                                                   │
   │  ladder-worker · medschools-worker · jobs         │
   │     (Node crons + pg-boss backbone, no port)      │
   │                                                   │
   │    (jobs also holds the Discord bot's gateway)    │
   │                                                   │
   │  status:7008 (Go)   assets:7007 (Go)              │
   │  exchange:7020 (Rust, /exchange-ws/)              │
   │  crossing (Rust, UDP)   wiki:7010                 │
   │  redis / redis-state (infra; minio = local-s3)    │
   ▼                                                   ▼
 PostgreSQL                                     R2/S3 (media)
```

**Production is a hybrid runtime.** In the web container a Rust server answers first: it draws the pages that have moved
to Rust and passes the rest, and the whole API, to the Node workers behind it ([the Rust web server](web-rs.md)). Node
runs the realtime hubs and every background worker (the jobs worker holds the Discord bot too); Go runs only the status
dashboard and asset streaming. Two Rust services stand apart, each behind a compose profile: RMexcHange's engine
(`exchange`) and the UDP way between players of [hosted worlds](hosted-worlds.md) (`crossing`). All container ports bind
to `127.0.0.1` and Apache is the front door; only the crossing answers the internet itself. RMHMusic (the piano & guitar
learning app) has no hub or socket handler: it is web tier only, over HTTP routes.

The former **full-Go topology** — a `gateway` fronting Go hubs (gamehub/rmhbox/rmhtube and the old listening-party
rmhmusic hub) with a Redis backplane, plus its Helm chart and k8s manifests — was **removed in the rewrite** (design
§5.2): it never served a production request and duplicated the Node hubs. Go now runs only what production uses —
`status` and `assets` (the `supervisor` and its last worker, the Discord bot, went to the Node `jobs` worker, D3). The
Node hubs are the realtime tier. Recover the deleted topology from git history (tag `pre-rewrite-go-realtime`) if it is
ever revived.

### The Discord bot (D3)

The Discord bot (Alex `/chat`, the tamagotchi and `/sohumtracker`) runs in the Node `jobs` worker
(`server/discord-bot/`) whenever `DISCORD_BOT_TOKEN` (or `DISCORD_ACTIVITY_BOT_TOKEN`) is set, and logs
`discord_bot.disabled` otherwise. It is the only copy: the Go original (`go-services/internal/discordbot/`), its
standalone `cmd/discord-bot`, the `supervisor` process that ran it, `pkg/worker`, `pkg/db` and the git base image were
deleted once the port shipped. Its periodic work is pg-boss crons in `jobs` (`discord-bot.care-tick`, `.watch-flush`,
`.watch-identity`, `.watch-summary`), plus `discord-bot.gateway-heartbeat`, a per-minute job that completes only while
the gateway is READY; the Go `status` service reads that queue from pg-boss and raises B07 when the last completed
heartbeat is over 5 minutes old (`go-services/internal/status/workers.go`). Outside `NODE_ENV=production` the bot also
needs `DISCORD_BOT_GUILD_ALLOWLIST` (`server/discord-bot/guard.ts`), so a dev `.env` carrying the shared token never
opens a second production session.

**No double bot on deploy.** Deleting the `supervisor` service from `docker-compose.yml` does not stop a supervisor
container an earlier release left running, and that container would hold a second gateway session on the same token as
the new `jobs`. `deploy.sh` therefore runs `retire_supervisor` right before
`docker compose up -d --no-build --remove-orphans --scale web=0`: it finds the container by its compose labels
(`com.docker.compose.project=<project>`, `com.docker.compose.service=supervisor`) or its `<project>-supervisor` name,
`docker stop -t 90` (the Go bot's old drain grace), `docker rm -f`, and fails the deploy before anything starts if it is
still there. It is a no-op once the container is gone. `--remove-orphans` on that `up` (and on the non-web rollback's)
would remove it as well. Nothing else ever started the supervisor (no systemd unit or cron), and the web hotswap never
touched it.

A non-web rollback past this change restores the previous `jobs` image, which only ran the bot with
`DISCORD_BOT_RUNTIME=node`; compose no longer passes that variable and there is no supervisor to bring back, so the bot
stays offline until the roll-forward. If that rollback has to last, put `DISCORD_BOT_RUNTIME=node` in `.env.production`
(`jobs` reads its `env_file`) and recreate `jobs`.

### Diagrams

Rendered by GitHub and by the docs site (`sphinxcontrib-mermaid`). Dashed edges are optional or dormant paths
(`redis-state`, `pgbouncer`, direct-to-R2 media, workflows that run only for some changes). Keep these in step with
`docker-compose.yml`, `deploy.sh` and `.github/workflows/` — when they disagree, the files win.

**Runtime — what serves a request**

```mermaid
flowchart LR
  subgraph Clients
    B["Browser / PWA<br/>React 19 + TanStack<br/>Leptos on Rust pages"]
    API3P["3rd-party apps<br/>(Bearer API keys)"]
    DACT["Discord Activity"]
  end

  subgraph Cloudflare["Cloudflare (TLS, CDN, DNS)"]
    CF["Proxy + cache"]
    R2[("R2 object storage<br/>media · library · models")]
  end

  subgraph VPS["Oracle ARM VPS — Docker Compose (all ports bound to 127.0.0.1)"]
    AP["Apache :80<br/>only front door · CSP/headers"]

    subgraph Node["Node tier"]
      WEB["web — rmh-web (Rust) in front<br/>of the Nitro SSR workers<br/>pages + API routes<br/>Better Auth · defineHandler<br/>:7005 ⇄ :7015 blue/green"]
      SOCK["socket :7001<br/>games"]
      BOX["rmhbox :7676<br/>party games"]
      TUBE["rmhtube :7003<br/>watch-together"]
      JOBS["jobs<br/>pg-boss queues<br/>+ Discord bot gateway"]
      LAD["ladder-worker<br/>pg-boss consumer"]
      MED["medschools-worker<br/>pg-boss consumer<br/>CycleTrack · Admit · SDN"]
    end

    subgraph Go["Go tier (Bazel)"]
      STAT["status :7008<br/>uptime dashboard"]
      ASSET["assets :7007<br/>range-aware R2 streaming"]
    end

    subgraph Rust["Rust services (compose profiles)"]
      EXCH["exchange :7020<br/>matching engine"]
      CROSS["crossing<br/>UDP 24600 to 25000"]
    end

    WIKI["wiki :7010<br/>MediaWiki (profile)"]

    subgraph Data["Data plane"]
      RED[("redis<br/>LRU cache")]
      REDS[("redis-state<br/>durable · dormant")]
      PGB["pgbouncer<br/>opt-in · dormant"]
    end

  end

  PG[("PostgreSQL on host<br/>Drizzle · pgvector")]

  subgraph Ext["External services"]
    STRIPE["Stripe<br/>memberships"]
    OAUTH["OAuth: Discord · GitHub · Steam · Twitch · Microsoft · GitLab · X"]
    AI["AI: Anthropic · DeepSeek · Kimi<br/>embeddings"]
    MISC["Spotify · Klipy GIFs · web push · email"]
    DISC["Discord<br/>deploy embeds · bot · #rmh-oncall"]
  end

  WD["On-call watchdog<br/>Cloudflare Worker (off-box)<br/>probes every minute · pages @oncall"]

  B -->|HTTPS| CF
  API3P -->|/api/v1| CF
  DACT --> CF
  CF -->|HTTP| AP
  B -.->|static media| R2

  AP -->|"/"| WEB
  AP -->|"/socket/"| SOCK
  AP -->|"/rmhbox-ws/"| BOX
  AP -->|"/rmhtube-ws/"| TUBE
  AP -->|"/exchange-ws/"| EXCH
  AP -->|"wiki vhost"| WIKI
  WEB -->|"/api/v1/exchange"| EXCH
  EXCH --> PG
  B -.->|"hosted worlds, UDP"| CROSS

  WEB --> PG
  WEB --> RED
  WEB -.-> REDS
  WEB -.-> PGB
  PGB -.-> PG
  SOCK --> PG
  BOX --> PG
  TUBE --> PG
  JOBS --> PG
  LAD --> PG
  MED --> PG
  ASSET --> R2
  WEB --> R2

  WEB --> STRIPE
  WEB --> OAUTH
  WEB --> AI
  WEB --> MISC
  JOBS --> DISC
  JOBS --> AI
  STAT -->|probes| AP

  WD -->|"probes / and /api/ready"| CF
  WD --> DISC
  VPS -.->|"signed alerts + heartbeats"| WD
```

**Delivery — push to production**

```mermaid
flowchart LR
  DEV["Developer / agent<br/>pnpm check:consistency<br/>(pre-commit gate)"] -->|PR| PR

  subgraph PRCI["PR checks (parallel)"]
    PR["Pull request"] --> CHK["web-ci.yml → ci-checks.yml<br/>typecheck · lint + docs freshness<br/>test (1/3 to 3/3) · audit · web-rs<br/>and go-test, migrations"]
    PR --> CAND["candidate-image.yml<br/>the production images, built once<br/>then smoke + integration against them"]
    PR --> REV["senior-review<br/>(advisory)"]
    PR -.->|path-filtered| OTHER["database · compose · epic<br/>· product · game suites"]
  end

  PRCI -->|merge| MAIN["main"]

  subgraph DEPLOY["deploy.yml (parallel)"]
    MAIN --> CI["ci: ci-checks.yml"]
    MAIN --> INT2["integration (merged commit)"]
    MAIN --> IMG["build: 3 ARM64 images<br/>buildx bake → GHCR"]
    MAIN --> REST["go-test · assets → R2"]
    IMG -.->|live CI checklist| DISC2["Discord embed"]
    CI --> GATE{"deploy-gate<br/>all green?"}
    INT2 --> GATE
    IMG --> GATE
    REST --> GATE
    MAIN --> CHG{"changes:<br/>promote the PR's<br/>tested images?"}
    CHG -->|"yes: skip ci, integration, build"| REL{"release-promoted<br/>go-test + assets green?"}
  end

  GATE -->|no| BLOCK["🔴 BLOCKED<br/>nothing ships"]
  REL -->|no| BLOCK
  GATE -->|"yes: HMAC webhook"| VPSD
  REL -->|"yes: HMAC webhook"| VPSD

  subgraph VPSD["VPS — deploy.sh (flock-serialized)"]
    F["fetch + reset<br/>(self-restart if changed)"] --> P["pull images"] --> M["apply migrations"] --> S["start services<br/>(new web prepared beside them)"] --> SW["blue/green web flip"] --> SG["smoke gate"] --> H["health checks"] --> V["validated"] --> BK["rest of the 2-min bake"]
    BK -->|"3 failures / crash"| RB["↩️ auto-rollback<br/>to previous web"]
  end

  VPSD -.->|stage checklist| DISC2
```

## 2. Images: web, full and exchange

The root `Dockerfile` builds the first two, and `vite build` runs once for them. `docker-bake.hcl` names all three:

| Image                   | Target                | Contents                                                                                                                                          | Runs                                                                           |
| ----------------------- | --------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------ |
| `rmhstudios-app` (slim) | `runner`              | The Rust web server and the crossing (`web-rs/`) + Node app: `.output/` (Nitro) + `dist-server/*.cjs` bundles                                     | web, socket, rmhbox, rmhtube, ladder-worker, medschools-worker, jobs, crossing |
| `rmhstudios-app-full`   | `runner-full`         | shared runtime base + Go binaries in `/app/bin/` (built by the Dockerfile's `go-builder` stage — plain `go build`, not Bazel); no Node app layers | status, assets                                                                 |
| `rmhstudios-exchange`   | `exchange/Dockerfile` | `rmx-server`, RMexcHange's engine                                                                                                                 | exchange                                                                       |

Inside `runner`, the Vite build (`vite-builder`) produces only the per-commit layers. The verbatim `public/` files and
Nitro's `.gz` of them form the static layer, which comes from its own stage, `public-static`. That stage reads `public/`
and the image variants, so it stays cached until they change. The bundle budget, the entry-composition guard and the
check that the static layer equals what the build would have shipped all run side by side in `build-gates`, a sibling
stage of the runner. The Rust web server and its browser code come from two stages beside it, `rust-builder` and
`rust-client`, which need nothing of the Vite build. The runner copies one empty directory from `build-gates`, so no
image exists unless the gates pass; that edge also keeps the gates on the image's critical path, overlapping only the
runner's copies from `vite-builder`. In the build, Tailwind runs in the client environment only, and the server bundles
take the entry sheets' URLs from the client build (`vite.config.ts`). Every environment keeps fonts out of stylesheets,
so the other `*.css?url` sheets compile to the same bytes, and the same name, on client and server.
`scripts/check-ssr-css-hash.mjs` then checks that every sheet the server render links exists in the client output.

### The web container

`server/web-cluster.mjs` starts the Rust web server on the container's port and two Node workers (`WEB_WORKERS`) on the
loopback behind it, on that port + 10000. The Rust server draws the pages that have moved to Rust and passes every other
request on: [the Rust web server](web-rs.md).

### Why the services run on Node

Measured on 2026-12-28 with Node 26.15.1, Bun 1.5.0 and Deno 2.9.10: the production build under
`server/web-cluster.mjs`, two workers on two cores, inside the web container's 2304 MB limit, two runs each. Pages are
`/`, `/library` and `/games`, averaged over the runs.

|                                | Node                 | Bun                                            | Deno                          |
| ------------------------------ | -------------------- | ---------------------------------------------- | ----------------------------- |
| Pages a second, 16 connections | 162, 232, 155        | 216, 258, 206 (11 to 33% more)                 | 178, 247, 166 (6 to 10% more) |
| 20 s burst of 150 connections  | 174 and 188 a second | 62 and 66 a second, a worker killed in one run | 157 and 159 a second          |
| Most memory used               | 1.6 to 1.7 GB        | the whole 2.3 GB                               | 2.0 GB                        |
| Hubs, idle                     | 139 to 150 MB        | 77 to 96 MB                                    | 134 to 144 MB                 |
| Pinned address in `safeFetch`  | enforced             | not enforced: `undici` is a stand-in           | enforced                      |

- **Deno** is within the noise of Node's own two runs (135 and 189 on `/`), uses more memory, and needs files the
  build's tracing leaves out (`takumi-js` and `@takumi-rs/wasm`). Nothing is gained.
- **Bun** needs more room: with a 5 GB limit it peaked at 2.7 GB and served 210 pages a second in the burst. A deploy
  runs two web containers at once. `BUN_JSC_forceRAMSize` at 1000, 1200 and 1500 MB did not keep it under the limit, and
  it has no equal of `--max-old-space-size`.
- The pin stops a host from passing the address check and then resolving somewhere private (issue #407). `safeFetch`
  refuses to send on such a runtime, so on Bun every feature that fetches a member's URL would fail.
- The admin profiler's flame graphs use `node:inspector`, which has not been tried on either.
- A shell that exports `BUN_OPTIONS=--smol` puts Bun in its low-memory mode: unset it before measuring.

CI tests on Node because that is what ships. The unit suite passes on Bun too: `pnpm test:bun` ([testing](testing.md)).
Try Bun again when it honours an undici `Agent` and the host can give each web container about 3 GB.

## 3. Deploy pipeline (push → production)

**Browser WebAssembly.** The pages drawn by Rust and a few games load WebAssembly in the browser (for example
`features/mjify/engine/core-loader.ts` and `features/balatro/engine/runtime.ts`), so the Apache policy in
`deploy/apache/rmhstudios.conf` allows `'wasm-unsafe-eval'` in `script-src`. Updating the app image does not update the
host vhost: an operator syncs the canonical config, validates it and reloads Apache. `deploy.sh` warns when the live
policy lacks the permission.

1. **Trigger:** push to `main` → `.github/workflows/deploy.yml` builds the three images on a native ARM64 runner, pushes
   them to GHCR tagged with the commit SHA, then POSTs an HMAC-signed request to the VPS webhook receiver
   (`webhook-server.cjs`), which runs `./deploy.sh production <sha>`. (A newer commit to `main` **cancels** the
   in-progress _build_ and starts fresh — `concurrency: cancel-in-progress`, keyed by ref so branch dispatches don't
   interfere. The _deploy_ phase is never cancelled mid-flight: `deploy.sh`'s flock+queue lets a running deploy finish
   and runs the newest queued one next. The listener is driven by CI — not a raw push webhook — so the deploy runs after
   the image exists.) When the merged pull request's candidate images were tested for the same tree (promotion,
   `docs/testing.md`), `deploy.yml` builds nothing: the `release-promoted` job triggers the VPS with those digests as
   soon as `go-test` (and the asset sync, when the CDN lacks a namespace) passed, then retags them as the commit SHA (a
   failed retag is reported, not fatal: the release went out by digest). The VPS is asked to prefetch the images earlier
   still: from the pull request once it is approved or set to merge, and again from `changes` the moment promotion
   decides (deploy/README.md, "Pre-merge prefetch"). A pull request's prefetch gives way to any deploy or merge
   prefetch, and its set is dropped once the merge's release has run.
2. **`deploy.sh production <sha>`** (flock-serialized; reports to Discord; the `deploy/production` commit status is set
   by the `release-completion` job in `deploy.yml`):
   - `git fetch` + `reset --hard <sha>` (self-restarts if `deploy.sh` or `deploy/stages/` changed)
   - **pull** the GHCR images for `<sha>` and retag them to the local names compose expects (also tagged with the git
     SHA for rollback); an image already on disk by its approved digest (prefetched) is not pulled again, and the
     routine disk cleanup runs before the pull only when free space is short. Meanwhile the live web container sizes the
     DB pools (`docker exec` of `scripts/db-connection-budget.mjs`; a throwaway container from the new image when it
     cannot, or when the env file, `docker-compose.yml` or `hotswap-web.sh` changed since it was created, or its
     database settings differ from the env file's)
   - (the static assets were already published to R2 by the `assets` job in `deploy.yml`, before this script is
     triggered)
   - one `scripts/db/migrate.mjs` container (a no-op when current; skipped outright when no migration changed since the
     last successful release, `deploy/migrate-policy.sh`); a container that did not start and a connection refused
     before any migration are retried, anything else fails the release at once
   - `docker compose up -d --scale web=0` — everything **except** web
   - **blue/green web hotswap** (`deploy/hotswap-web.sh`), in two halves. `prepare` starts the new web container on the
     spare port (7005 ⇄ 7015) and health-gates it in the background, once the DB pools are sized, while
     `docker compose up` runs; a failed prepare leaves the old web live and fails the release. `flip` (after `up`)
     checks the prepared container is still the right one (release, image, pool sizes, `/api/ready`; otherwise it
     prepares again inline), flips Apache's active-port include with a graceful reload and proves the reload landed by
     polling Apache's `X-RMH-Upstream` response header (loopback probes of `/__rmh-upstream`, which the vhost answers
     itself with a 204, `deploy/apache/rmhstudios.conf`) until it names the new port. A flip the header never confirms
     is reverted with the old container still running. While the live vhost lacks the header, it falls back to the older
     proof (stop the old container, then probe). The old container is drained by polling its established connections
     (`ss`) and then stopped (not deleted).
   - **smoke gate + bake** (`deploy/smoke-test.sh`, policy in `deploy/bake-policy.sh`): probe the real user path through
     Apache — `/` renders, `/api/ready` is 200, `/blog/rss.xml` and `/sitemap.xml` carry their XML — right after the
     flip (a 4-minute budget), then every 20s for `BAKE_SECONDS` (default 120) with the old container kept stopped as a
     rollback target. The first 30 s of the bake are a startup grace, 3 consecutive _broken_ rounds (or 4 _failed_ ones
     of any kind), or the new container restarting more than once or staying down, **automatically flips traffic back**
     to the old container (only if the old one comes back healthy, and, when only slow or unreachable answers called it,
     its own `/api/ready` answers — a shared-dependency outage leaves the new one live and fails the deploy loudly
     instead). A restart the policy tolerates lengthens the bake to 5 minutes after it, so a slow crash loop is still
     caught. The bake runs on while the deploy goes on to the health checks (`DEPLOY_ASYNC_BAKE=0` restores the old
     order). The deploy flock is held until the bake ends, so a newer push queues behind it and can still preempt a
     clean bake.
   - parallel health checks, observed while the bake runs (a failed wave is re-checked for 90 s before the non-web
     services are rolled back; that path first waits for the bake's outcome); beside them, a niced background job starts
     the wiki from its image, checks the Demucs model and waits for the exchange's health (best-effort, never a gate; a
     rollback or an early exit asks it to stop instead of waiting for it)
   - Apache vhost sync, then **validated** — once the smoke gate and the health checks pass, even if the bake is still
     running (a bake that has already rolled back by then, or is rolling back, is reported as a web rollback instead,
     never as a success); then the success notifications (the Discord card and graph marker from a background job, the
     on-call resolves inline, under the lock).
   - The deploy then waits for the bake, still under the lock: a bake that rolls web back after validated records the
     post-validated terminal phase `bake-rolledback` in the release journal (`deploy/release-state.mjs`, which restores
     the previous `last-successful` record), sets the deploy status to `rolledback`, pages as D02 does and exits 1; a
     failed rollback records `bake-rollback-failed` and pages as D01. A bake that passes is journaled as ended
     (`bake: passed`), which CI waits for before it posts `Deployed` (until then the status reads
     `Validated; web bake running`; a CI run cancelled before the bake ended says its outcome is unknown there).
   - Only after the bake: the wiki rebuild when `deploy/mediawiki` changed (or weekly) and the prunes of stale +
     rollback images (which would remove the bake's stopped rollback target), all of which give way to the post-deploy
     guard's rollback or a newer deploy as soon as one waits for the lock.
3. **Rollback:** _web_ rolls back automatically during the bake (above), even after the release was validated, and the
   deploy reports "auto-rolled back" to Discord. The commit status shows `failure`, set by Actions from the host's
   outcome; after a rollback that came once the release was validated, the `release-completion` job, which waits for the
   bake, turns its `Validated; web bake running` into `failure`. The rollback is web-only and runs after migrations, so
   a release must keep the old web compatible with its schema (expand/contract). Beyond the bake, previous SHA-tagged
   images are kept (one per env); replaced Node workers can be revived by restoring their compose command blocks (see
   `docs/runbooks/2026-06-22-go-runtime-cutover.md`).

## 4. CI

The workflows (count: `workflows` in `_generated/facts/ci.json`) live in `.github/workflows/`. The ones that test, and
which of them block, are in [testing](testing.md#ci). The rest:

| Workflow                                                                 | Gates                                                                                                                                                                                                                                                                                                                                                                                                            |
| ------------------------------------------------------------------------ | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `deploy.yml`                                                             | CD — push to `main` → build + push images to GHCR → trigger VPS listener (above). Its in-workflow `ci` job re-runs typecheck/lint/tests and its `integration` job the integration suite on the merge result — all block the deploy. The Discord embed shows a live CI checklist (`.github/scripts/ci-checklist.sh`) before the VPS stages take over.                                                             |
| `deploy-outcome.yml`                                                     | Reports every ended deploy run on its commit as `deploy/production`: blocked, replaced, or the host's result after a cancelled run                                                                                                                                                                                                                                                                               |
| `go-test.yml`                                                            | Go fleet: the Bazel test, called by `deploy.yml`'s `go-test` job (gates the release) and by `web-ci.yml` on every pull request (diffing against its base; `go-credit` then posts `ci/go-verified-tree` for the tree). Skips the Bazel checkout and test (the job still succeeds) when `go-changes.mjs` finds no Go-relevant change, or on a push whose pull request passed it on the same tree (`go-credit.mjs`) |
| `senior-review.yml`                                                      | A review of the diff by a language model, posted as a comment when a pull request opens, reopens or leaves draft. Advisory: it always succeeds and must not be a required check                                                                                                                                                                                                                                  |
| `synthetic-perf.yml`                                                     | Lighthouse runs against the deployed site, every night, scored by `scripts/ci/synthetic-perf-report.mjs`; a page over budget two nights running gets an issue                                                                                                                                                                                                                                                    |
| `i18n-translate.yml`                                                     | After each deploy of `main` when the English strings changed, or by hand: commits the translations the merged pull requests made (`candidate-image.yml`'s `translate`) and whatever is still missing to the `i18n/catalogs` branch (no PR), then redeploys `main` only if the live images lack them. Image builds copy that branch in with `scripts/i18n-pull.sh` (`docs/translations.md`)                       |
| `compose-validate.yml`, `database.yml`                                   | Build/deploy guards — `docker compose config`, `pnpm db:verify` (migrations and schema agree)                                                                                                                                                                                                                                                                                                                    |
| `candidate-prefetch-drop.yml`, `build-cache.yml`, `pr-cache-cleanup.yml` | Housekeeping: images prefetched for a pull request that closed, the image build's cache, a closed pull request's typecheck cache                                                                                                                                                                                                                                                                                 |
| `oncall-watchdog.yml`                                                    | Tests and deploys the watchdog Worker (`deploy/oncall-watchdog/`)                                                                                                                                                                                                                                                                                                                                                |
| `release-status.yml`, `dora-metrics.yml`                                 | Where a release stopped on the host (by hand), and the weekly delivery figures. Both only read                                                                                                                                                                                                                                                                                                                   |
| `steam-asset-sync.yml`, `site-archive.yml`                               | The Source games' files, and the old versions `/site-history` plays, to R2                                                                                                                                                                                                                                                                                                                                       |
| `ios-safari-screenshots.yml`                                             | Pictures of the site in iOS Safari, by hand ([how](ios-safari-screenshots.md))                                                                                                                                                                                                                                                                                                                                   |

Dependabot (`.github/dependabot.yml`) covers npm (root), gomod (`go-services/`), cargo (`web-rs/`), the images' base
images and github-actions weekly. Run at least `pnpm typecheck`, `pnpm lint`, and `pnpm test` locally before pushing —
or just `pnpm check:consistency`, which runs the changed-file subset of all three. Test suites and what gates them:
[`testing.md`](./testing.md).

## 5. Ports reference

| Port               | Service                                                                    | Runtime    | Exposure                            |
| ------------------ | -------------------------------------------------------------------------- | ---------- | ----------------------------------- |
| 7005               | web: `rmh-web`, with the Node workers inside the container on 17005 (blue) | Rust, Node | Apache `/`                          |
| 7015               | web, green (hotswap spare)                                                 | Rust, Node | Apache flip target                  |
| 7001               | socket-server (games)                                                      | Node       | Apache `/socket/`                   |
| 7676               | rmhbox                                                                     | Node       | Apache `/rmhbox-ws/`                |
| 7003               | rmhtube                                                                    | Node       | Apache `/rmhtube-ws/`               |
| 7020               | exchange, RMexcHange's engine (`exchange` profile)                         | Rust       | Apache `/exchange-ws/`              |
| UDP 24600 to 25000 | crossing, for [hosted worlds](./hosted-worlds.md) (`crossing` profile)     | Rust       | open to the internet, no Apache     |
| 7010               | [wiki](./wiki.md) (`wiki` profile)                                         | PHP        | its own Apache vhost                |
| 7007               | assets                                                                     | Go         | internal (Apache off-disk CDN path) |
| 7008               | status                                                                     | Go         | dashboard                           |
| 6379               | redis (LRU cache) · redis-state (durable, dormant)                         | infra      | internal                            |
| 9000/9001          | MinIO                                                                      | infra      | internal                            |

(The `ladder-worker`, `medschools-worker`, and `jobs` Node workers bind no port. The old Go
`gateway`/`gamehub`/`rmhmusic`:7002 hubs were removed with the Go realtime topology.)

## 6. Auth across tiers

- **Issuance:** Better Auth in the web tier (`lib/auth.ts`) — cookies + OAuth + passkeys + Stripe customer creation.
  `/api/auth/$` splat route. It is also where other sites sign their readers in:
  [Sign in with RMH Studios](hosted-worlds.md#sign-in) (`lib/auth/oauth-provider.server.ts`).
- **Node hubs:** validate the session token against the shared `session` table (each hub has its own `auth.ts`;
  socket-server is soft-auth, rmhbox/rmhtube hard-auth).
- **Go services:** validate no sessions. `status` and `assets` are internal-only and never terminate user-facing
  traffic; the old identity-injecting `gateway` was removed with the Go realtime topology, and `pkg/auth` (its Go copy
  of the session lookup) went after it.
- **Server-to-server:** shared-secret via `lib/internal-auth.ts` (`INTERNAL_API_SECRET`), used e.g. by workers bridging
  events to the web tier's SSE.

## 7. Data & media

- **PostgreSQL** via Drizzle (`lib/db`) in Node and raw pgx in Go — one shared schema (`lib/db/schema/` (per-domain
  files), table count in `_generated/facts/database.json`). Go models mirror its column casing verbatim.
- **Media:** R2/S3 via `lib/storage/` (local-FS fallback for dev); MinIO provides the bucket locally; the Go `assets`
  service streams `/library /music /models /sprites` range-aware (main user path still goes through web/Apache under
  Compose).
- **Async work:** the `jobs` service (pg-boss over Postgres) drains durable queues — engagement progression, event
  reminders, the weekly digest email. The web tier is send-only; `jobs` owns queue maintenance/scheduling. With no
  `DATABASE_URL`, `jobs` exits and the web tier runs the work inline.
- **Redis:** two planes in Compose. `redis` (7.4, `allkeys-lru`, ~320 MB) is a best-effort **cache** the web tier uses
  (feed/view/presence). `redis-state` is a durable state plane (`noeviction` + AOF) for rate-limit counters, dirty
  view/counter buffers, and presence sets — **dormant by default** (profile `redis-state`); the app routes state keys
  there only once `REDIS_STATE_URL` is set, otherwise it falls back to the cache connection (`lib/redis.server.ts`). If
  Redis is entirely absent the web tier degrades to in-process. Node realtime hubs hold state process-locally
  (single-instance; the socket.io Redis adapter is wired but off unless `REALTIME_REDIS_ADAPTER=1`).
- **Durable rmhbox lobbies (D2 step 2, off by default):** with `RMHBOX_DURABLE_LOBBIES=1` **and** `REDIS_STATE_URL`
  reachable at boot, the rmhbox hub writes each lobby to the `redis-state` plane (never the cache plane) as
  `rmhbox:lobby:<id>` (versioned JSON, 30 min TTL refreshed on every save, indexed by the set `rmhbox:lobbies`), saves
  every lobby inside its graceful shutdown, and restores them before it listens. A deploy then keeps the lobby, its
  seats, cumulative scores, match history and chat; a round in progress is cancelled (the lobby comes back in `WAITING`
  with a system chat line). Restored members start disconnected under the normal 15 s grace, so a lobby nobody returns
  to disbands as it always has. With the flag unset, or the plane unreachable, nothing is constructed and lobbies are
  lost on restart as before. Details: `server/CLAUDE.md` (rmhbox).
- **Durable casino tables (third-pass audit OP3, off by default):** with `CASINO_DURABLE_TABLES=1` **and**
  `REDIS_STATE_URL` reachable at boot, the socket hub writes each blackjack, roulette and baccarat table to the
  `redis-state` plane as `casino:table:<game>:<roomId>` (versioned JSON, no TTL, indexed by the set
  `casino:tables:<game>`): after every change (coalesced, 500 ms), at once after a stake moves, and once more inside its
  graceful shutdown, where the save replaces the refund. The next process restores the tables before it listens. A
  deploy during a round then keeps the round: the same seats and bets, and the blackjack hands and shoe, the number a
  roulette wheel landed on, or the baccarat hands and shoe. Betting windows and turn clocks restart in full; a round
  that was only waiting to be paid is paid 10 s after the restore. A player who does not reconnect is paid by user id,
  as after any disconnect. A stake is saved or refunded, never both: if the shutdown save is not acknowledged the stakes
  are refunded under a per-stake ledger key (`<game>-return:<stakeId>`), payouts are credited under
  `<game>-payout:<stakeId>`, and restore reads both, so a returned stake comes off its seat and a round that was already
  paid is not played again. With the flag unset, or the plane unreachable at boot, nothing is constructed and every
  casino table refunds at shutdown as before. Hold'em cashes out at shutdown in both cases: its chips move between seats
  without ledger rows and it has no rejoin path. Do not unset the flag while the store still holds tables: the off path
  never reads them. Details: `server/CLAUDE.md` (socket-server).

## 8. Observability

- **Client:** Core Web Vitals → `/api/rum`; uncaught errors → `/api/client-error`. React installs both in
  `app/routes/__root.tsx`, a Rust page in `web-rs/crates/ui/src/browser/` (`rum.rs`, `report.rs`).
- **Server:** structured JSON logs everywhere (Node `server/shared/logger.ts`, Go `pkg/log` with matching field names).
  Go services expose Prometheus metrics (`pkg/telemetry`, `assets` /metrics).
- **Status page:** the Go `status` service (7008) keeps uptime history on disk and is designed to survive platform
  outages — its dashboard loads its script and font from itself and nothing from the site
  ([status page](status-page.md)). Two kinds of probe: the **web-facing** ones (`/`, `/api/ready`, `/blog/rss.xml`,
  `/sitemap.xml`) go through the public origin, so they traverse the real user path and assert on response CONTENT — a
  200 serving an empty shell reads as degraded, not operational; the **internal** ones (the three Node hubs) hit each
  container's own `/health` over compose DNS. The jobs worker has no port: its liveness is the A16 check-in, its jobs'
  freshness B06 and the Discord bot's gateway B07, read from pg-boss. The hubs are deliberately NOT probed at
  `<origin>/socket/health` etc: those paths exist only as rewrites in the hand-installed Apache vhost, so probing them
  reported a permanent 404 outage for hubs that were serving traffic normally.
- **Deploy telemetry:** Discord webhooks from `deploy.sh`; the `deploy/production` GitHub commit status from the
  `release-completion` job in `deploy.yml`, and from `deploy-outcome.yml` for a deploy that was blocked or whose run was
  cancelled.

## Feature flags

`feature_flag` (model `FeatureFlag`) holds runtime flags so deploy and release are separate: code ships dark, an admin
turns it on (optionally for a percentage of users), and turning it off is a row update, not a rollback or a migration
question. Server code asks `isFeatureEnabled(key, userId)` (`lib/flags/flags.server.ts`, 15 s per-process cache, fails
closed); clients read `GET /api/flags`. Admins manage flags with `GET/PUT/DELETE /api/admin/flags`. Percentage rollouts
bucket per `(key, userId)` and are monotonic (raising 10% → 50% never switches anyone off); anonymous callers only see
fully rolled-out flags.

## Feature-sliced code (`features/`)

Redesign audit A1 moves each game/app into one folder, `features/<id>/{engine,ui,server}` plus a `feature.ts` manifest
(`lib/core/feature.ts`), imported as `@features/<id>/...`. Routes stay thin in `app/routes/`. Socket handlers live in
`features/<id>/server/` and the socket hub registers them from `server/socket-server/features.ts`; the esbuild server
bundle follows those imports and the Dockerfile `server-builder` stage copies `features/`. A game that is not in
`features/` is still in `lib/<id>` and `components/<id>`. Details: [`features/CLAUDE.md`](../features/CLAUDE.md).
