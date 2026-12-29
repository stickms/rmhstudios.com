# Codebase Overview — rmhstudios.com

A single, ambitious web platform: a social feed (RMHarks), ~20 browser games (several multiplayer/3D), full apps
(RMHTube, RMHMusic, RMHType, RMHStudy, RMHCode, RMHLadder), a blog/news/library system, a coin economy with Stripe
memberships, and a scoped developer API — served by a Rust web server in front of a React SSR tier, with Node realtime
hubs (Socket.IO) and workers, and two Go services beside them.

> **Stack of record:** Leptos + axum (`web-rs/`) for the pages that have moved to Rust, TanStack Start + Vite 8 + React
> 19 + Nitro SSR for the rest and for the API. The site is moving to Rust section by section:
> [`web-rs.md`](./web-rs.md). (This project is **not** Next.js — earlier revisions of this doc said so; that is stale.)

> **Companion docs:** agent guides live at [`/CLAUDE.md`](../CLAUDE.md) and in each major directory (`app/`,
> `components/`, `lib/`, `server/`, `go-services/`). Runtime topology & deploy pipeline:
> [`architecture.md`](./architecture.md). Visual system: [`design-language.md`](./design-language.md) +
> [`page-consistency.md`](./page-consistency.md). Docs index: [`README.md`](./README.md).

---

## 1. Tech stack

| Layer               | Choice                                                                                                                                            |
| ------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------- |
| Framework / router  | [TanStack Start](https://tanstack.com/start) (file-based routing) on [Vite 8](https://vite.dev)                                                   |
| SSR runtime         | [Nitro](https://nitro.build)                                                                                                                      |
| Pages in Rust       | [Leptos](https://leptos.dev) drawn by `rmh-web` (axum), with WebAssembly for what a reader operates (`web-rs/`)                                   |
| Language            | TypeScript (strict)                                                                                                                               |
| UI                  | React 19, Tailwind CSS v4, Framer Motion, Radix primitives                                                                                        |
| State / data        | Zustand, TanStack React Query                                                                                                                     |
| DB / ORM            | PostgreSQL + Drizzle (`lib/db`)                                                                                                                   |
| Auth                | Better Auth (email/password + Discord/GitHub, plus Steam/Twitch/Microsoft/GitLab/X when configured; Google off), Stripe via `@better-auth/stripe` |
| Realtime            | Socket.io (Node) hubs and pg-boss workers; Go (Bazel) for status and assets                                                                       |
| 3D / audio / canvas | React Three Fiber + Rapier, Pixi.js, Howler, Tone.js                                                                                              |
| i18n                | i18next / react-i18next — 9 locales, RTL for ar                                                                                                   |
| Media / OG          | Takumi (dynamic OG cards), sharp                                                                                                                  |

---

## 2. Repository layout

```
app/                TanStack Start routes (file-based)
  routes/
    __root.tsx      Root document: head, theme/locale bootstrap, error + 404 boundaries,
                    client error reporting + Core Web Vitals (RUM), site-wide JSON-LD
    _site.tsx       Pathless layout for the public site (components/shell: the stem, the page column, the margin, the globe)
    _site/          Public pages: feed (index), profiles (u/$userid), messages, explore,
                    search, achievements, ranked, wallet, admin, developer docs, …
    api/            Server routes (~415 files): feed, auth, games, AI, og, rum, client-error, …
    <game>.tsx      Full-screen games/apps (altair, rmhbox, velum2099, slice-it, …)
    sitemap[.]xml.ts  Dynamic sitemap
  globals.css       Theme tokens (Day, Night, the curated themes and accent presets) and the Still motion setting
  router.tsx        Router config (intent preloading), routeTree.gen.ts (generated)
components/          React components by feature (~860 files); ui/ holds shared primitives
lib/                Utilities, schemas, server helpers (~950 files); seo.ts, schema.ts, rum.ts,
                    client-errors.ts, rate-limit.ts, auth.ts, db.server.ts, i18n/
server/             Node service tier (socket-server, rmhbox, rmhtube, ladder-worker,
                    medschools-worker, jobs, nitro/ plugins, shared/) — see §3
web-rs/             The Rust web server and the pages it draws: crates/ui (Leptos), crates/server (rmh-web),
                    crates/client (what the browser runs) — see web-rs.md
exchange/           RMexcHange's matching engine (Rust)
go-services/        Go services: status + assets (Bazel + gazelle) — see §4
stores/             Zustand stores (theme, locale, feed, …)
hooks/              Custom hooks (useReducedMotion, useCelebration, useIsMobile, …)
drizzle/            migrations (the schema is lib/db/schema, one file per domain)
data/               Static JSON (RMHBox content packs, library metadata)
scripts/            One-off scripts (seeding, i18n, OG/icon generation, coverage, …)
public/             Static assets (favicon, manifest, og/icons, robots.txt)
deploy/             Apache vhosts, blue/green hotswap, Postgres/backups, Terraform DNS, runbooks
testing/            Vitest tests (RMHBox phases, game logic, auth)
docs/               This overview, the improvement plan, per-feature design docs, runbooks
locales/            en only (the reference); other locales come from the i18n/catalogs branch (pnpm i18n:pull)
```

---

## 3. Runtime & ports (local `pnpm dev`)

`pnpm dev` runs Vite (the SSR app) plus the Node WebSocket servers concurrently.

| Service           | Port | Role                                                                          |
| ----------------- | ---- | ----------------------------------------------------------------------------- |
| web (Vite/Nitro)  | 7005 | React SSR app + API routes. Rust is not started here: React draws every page  |
| socket-server     | 7001 | Games realtime hub (Slice It!, Neon Driftway, …)                              |
| rmhtube           | 7003 | Watch-together                                                                |
| rmhbox            | 7676 | Party-game hub                                                                |
| ladder-worker     | —    | RMHLadder job-discovery cron (`lib/rmhladder` pipeline)                       |
| medschools-worker | —    | RMH Med Schools CycleTrack + Admit ingest (`features/medschools`)             |
| jobs              | —    | Durable async backbone (pg-boss): progression, event reminders, weekly digest |

In production these same Node services serve traffic directly behind Apache — there is no Go edge/gateway in front of
them. See [`architecture.md`](./architecture.md) for the production picture.

---

## 4. Go microservice fleet (`go-services/`)

**Production today is a hybrid:** Go (built with Bazel + gazelle) runs `status` and `assets`; Rust answers web requests
first and draws the pages that have moved to it; Node runs the rest of the web SSR, the API, every realtime hub and
every background worker (the Go workers, the Discord bot last, were ported to the `jobs` worker and deleted with their
`supervisor`, D3). The old full-Go realtime topology (a `gateway` fronting Go `gamehub`/`rmhbox`/`rmhtube` hubs with a
Redis backplane, plus its Helm/k3s charts) was **removed in the rewrite** — it never served production. Details:
[`architecture.md`](./architecture.md) and [`../go-services/CLAUDE.md`](../go-services/CLAUDE.md).

| Service  | Port | Role                                                                         |
| -------- | ---- | ---------------------------------------------------------------------------- |
| `status` | 7008 | Standalone health dashboard (`/`, `/api/status`); survives outages           |
| `assets` | 7007 | Range-aware S3/R2 asset streaming (`/library` `/music` `/models` `/sprites`) |

```bash
make gazelle        # regenerate Bazel BUILD files after adding Go files
make test           # bazel test //go-services/... (+ vitest)
make build          # bazel build //go-services/cmd/... + frontend bundle
```

In production the Go binaries ship from the root `Dockerfile`'s `go-builder` stage (`go build ./cmd/...`), not Bazel;
Bazel is the CI unit-test gate.

---

## 5. Cross-cutting conventions

- **Routing/data:** routes live in `app/routes`; `routeTree.gen.ts` is generated by the TanStack plugin on dev/build —
  **add a route file, then let a `vite dev` or build regenerate the tree** (there is no standalone CLI wired). An API
  endpoint is one of two things: a route file, `createFileRoute('/api/...')({ server: { handlers: { GET, POST } } })`,
  or, when every handler goes through `implement()` or `defineHandler()` (most of them), a registered module in its
  domain's `api/` folder (`route = apiRoute('/api/...', { GET: implement(...) })`, listed in the generated
  `lib/api/route-table.server.ts` and served by the one dispatcher route `app/routes/api/$.ts`; see `app/CLAUDE.md`).
- **Server-only code:** `*.server.ts(x)` files are stubbed out of the client bundle by a Vite plugin (`vite.config.ts`).
  Heavy client-only deps (three, monaco, pixi, tone, …) are externalized from the Nitro server bundle and manually
  chunked.
- **Head / SEO:** per-route `head()` returns `{ meta, links, scripts }`. Use `lib/seo.ts` (`buildMeta`,
  `buildCanonical`) and `lib/schema.ts` (JSON-LD builders). Site-wide Organization/WebSite JSON-LD is emitted from
  `__root`.
- **Errors & telemetry:** route `errorComponent`/`notFoundComponent` render `components/errors/*`; uncaught client
  errors and Core Web Vitals are beaconed to `/api/client-error` and `/api/rum` (see `lib/client-errors.ts`,
  `lib/rum.ts`).
- **Auth/validation:** `auth` from `lib/auth.ts`; validate API input with zod and rate-limit writes/AI/uploads via
  `lib/rate-limit.ts` (`rateLimit`, `getClientIp`).
- **i18n:** user-facing strings go through `t(...)`. Run `pnpm i18n:coverage` to see per-locale key coverage vs. `en`.
- **Two worlds of styles:** the site's pages and each full-screen game or app are separate worlds (`lib/worlds.ts`). A
  move between two is a page load, so the browser keeps the old page until the new one is painted
  ([`fouc.md`](./fouc.md)).
- **Theming/motion:** themes (`.style-*` classes: default is Day, graphite is Night, and the curated and members' own
  themes) plus accent presets, over CSS tokens in `globals.css`. Each main page has a design of its own on those tokens
  ([`design/sets.md`](./design/sets.md)). The Globe motion setting Still (`motionStill()`) is the still path;
  `useReducedMotion()` is a stub that returns false.
- **Accessibility:** oxlint runs the jsx-a11y rules; native/Radix primitives preferred; the site shell exposes a
  `<main>` landmark + skip link.

---

## 6. Build, test, deploy

```bash
pnpm install
pnpm db:migrate         # create the tables in a local Postgres
pnpm dev                # Vite + WS servers → http://localhost:7005
pnpm typecheck          # typecheck    pnpm lint    pnpm format
pnpm build              # Vite/Nitro build + esbuild bundles the WS servers
```

- **Web tier:** production is **Docker Compose** on a VPS (not PM2 — that claim is stale). `rmh-web` (Rust) answers in
  front of the Node SSR workers; Node also runs the realtime hubs + the ladder/medschools/jobs workers; a blue/green
  `deploy/hotswap-web.sh` swaps the web container with a health-gated Apache port flip (7005 ⇄ 7015). Apache (behind
  Cloudflare TLS) is the only front door and sets security headers; a Nitro `security-headers` plugin adds
  defense-in-depth response headers. (The Helm/Traefik path was removed in the rewrite.)
- **Go tier:** Bazel unit-test gate in `.github/workflows/go-test.yml`
  (`bazelisk test --build_tests_only //go-services/...`); the old e2e + `helm lint` jobs were removed. Production
  binaries build via the root `Dockerfile`.
- **CI overall:** `web-ci.yml` gates the frontend (typecheck, lint, vitest, `build:frontend`, prod dependency audit and
  the integration suite, which compares the Rust pages with React's); the `web-rs` job in `ci-checks.yml` runs format,
  clippy and the crates' tests; `senior-review.yml` is an LLM review gate; plus Dependabot. See
  [`architecture.md`](./architecture.md) §4.

---

## 7. Where to look first

| I want to…                          | Start at                                                                                           |
| ----------------------------------- | -------------------------------------------------------------------------------------------------- |
| Understand the shell / global setup | `app/routes/__root.tsx`, `app/routes/_site.tsx`, `components/Providers.tsx`                        |
| Add a page                          | a new file under `app/routes/_site/`                                                               |
| Change a page drawn by Rust         | `web-rs/crates/ui/src/pages/` ([`web-rs.md`](./web-rs.md)), and its React version while both exist |
| Add an API endpoint                 | a new file under `app/routes/api/` (then regenerate the route tree)                                |
| Work on the feed                    | `components/feed/*`, `lib/feed/api/rmharks.server.ts`, `lib/feed/*`                                |
| Work on a game                      | `app/routes/<game>.tsx` + `components/<game>/*` + `server/socket-server/*` (or `go-services/`)     |
| Change theming                      | `app/globals.css`, `stores/themeStore.ts`                                                          |
| Understand priorities / open work   | `docs/website-improvement-plan.md`                                                                 |
