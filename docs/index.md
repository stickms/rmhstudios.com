# rmhstudios.com

A single web platform: a social feed (RMHarks), ~20 browser games (several
multiplayer/3D), full apps (RMHTube, RMHMusic, RMHType, RMHStudy, RMHCode,
RMHLadder), a blog/news/library system, a coin economy with Stripe
memberships, and a scoped developer API — served by a Rust web server in front
of a React SSR tier, with Node realtime hubs and workers and two Go services.

This site is the rendered form of the repository's `docs/` tree. The Markdown
files are the source of truth and are written for both humans and coding
agents; nothing here is generated from code.

## Stack of record

**Leptos + axum for the pages that have moved to Rust, TanStack Start + Vite 8 +
React 19 + Nitro SSR for the rest** ({doc}`web-rs`). This is **not** Next.js —
some older design docs say otherwise and are flagged as stale below.
TypeScript strict, Tailwind CSS v4, framer-motion, Zustand + React Query,
PostgreSQL + Drizzle, Better Auth (Discord/Google/GitHub + passkeys +
Stripe), Socket.io Node hubs, two Go services built with Bazel, i18next
(9 locales, RTL for `ar`).

## Start here

- {doc}`site-reference/index` — what the platform consists of, area by area,
  plus a generated inventory of every route, game and app.
- {doc}`developer-api/index` — the public REST API: guides and a generated
  endpoint reference.
- {doc}`codebase-overview` — canonical code-layout overview: stack, repo
  layout, conventions, and where to look first.
- {doc}`architecture` — runtime topology and the deploy pipeline: what runs
  where in production, images, CI, ports, auth across tiers.
- {doc}`web-rs` — the Rust web server: how a request reaches Rust or Node, how
  a page moves to Rust, and what was measured.
- {doc}`design/sets` — the redesign of the main pages: what makes one bold and
  useful, what stays the same on all of them, and which page is what.
- {doc}`design-language` — the working reference for design: the definition of
  done for a UI change, the `--site-*` tokens, surfaces, the spine, motion,
  accessibility and the gates that enforce them.
- {doc}`testing` — the test suites (Vitest main + epic, Go Bazel) and which
  CI workflows gate them.
- {doc}`README` — the full annotated map of `docs/`, including freshness
  flags for every directory.

## Trust order for conflicting information

Code > `docker-compose.yml` + `deploy.sh` (runtime truth) > root `CLAUDE.md`
and the per-directory `CLAUDE.md` files > the reference docs below > dated
design docs and plans. Those dated documents are historical snapshots: they
describe intent at the time of writing, not necessarily the current code.
Anything claiming Next.js or PM2 is out of date.

```{toctree}
:caption: Reference
:maxdepth: 1
:hidden:

README
site-reference/index
developer-api/index
codebase-overview
architecture
csp
testing
hearthworks-multiplayer
performance-slo
status-page
web-rs
rust-wasm
critical-css
fouc
open-graph
design-language
design/sets
design-sources
page-consistency
explore-modal
people
adsense
albums-storage
coins
account-deletion
translations
```

```{toctree}
:caption: Operations
:maxdepth: 1
:hidden:
:glob:

runbooks/**
rmhladder-operations
go-migration/go-backend-and-bazel
misc/**
opti/**
```

```{toctree}
:caption: Audits
:maxdepth: 1
:hidden:

mobile-friendliness-audit
```

```{toctree}
:caption: Plans & design snapshots
:maxdepth: 1
:hidden:
:glob:

website-improvement-plan
plans/**
feed/**
superpowers/**
autonomous/**
```

```{toctree}
:caption: Apps & games
:maxdepth: 1
:hidden:
:glob:

rmhbox/**
rmhmusic/**
altair/**
rmhtube/**
rmhvibe/**
signal-forge/**
temple-of-joy/**
void-breaker/**
daily-puzzles/**
rmhpoetry/**
alex-tamagotchi/**
```
