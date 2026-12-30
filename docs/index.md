# rmhstudios.com

A single web platform: a social feed (RMHarks), 25 browser games (several
multiplayer/3D), full apps (RMHTube, RMHMusic, RMHType, RMHStudy, RMHCode,
RMHLadder), a blog/news/library system, a coin economy with Stripe
memberships, and a scoped developer API — served by a Rust web server in front
of a React SSR tier, with Node realtime hubs and workers, two Go services and
two Rust ones.

This site is the rendered form of the repository's `docs/` tree. The Markdown
files are the source of truth and are written for both humans and coding
agents. The inventories in {doc}`site-reference/index` and the endpoint pages of
{doc}`developer-api/index` are generated from code.

## Stack of record

**Leptos + hyper for the pages that have moved to Rust, TanStack Start + Vite 8 +
React 19 + Nitro SSR for the rest** ({doc}`web-rs`). This is **not** Next.js —
some older design docs say otherwise and are flagged as stale below.
TypeScript strict, Tailwind CSS v4, framer-motion, Zustand + React Query,
PostgreSQL + Drizzle, Better Auth (email, Discord, GitHub and others,
passkeys, Stripe), Socket.io Node hubs, two Go services built with Bazel, i18next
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
- {doc}`web-rs` — the Rust web server: how a request reaches Rust or Node, what
  React still draws, how a page moves to Rust, and what was measured.
- {doc}`design/sets` — the redesign of the main pages: what makes one bold and
  useful, what stays the same on all of them, and which page is what. The globe
  is {doc}`design/navigation`, the space behind every page {doc}`design/epoch`,
  the shared controls {doc}`design/kit`.
- {doc}`design-language` — the working reference for design: the definition of
  done for a UI change, the `--site-*` tokens, surfaces, the spine, motion,
  accessibility and the gates that enforce them.
- {doc}`testing` — the test suites and which CI workflows gate them.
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
hosted-worlds
csp
testing
ios-safari-screenshots
performance-slo
status-page
web-rs
rust-port
rust-games
rust-wasm
critical-css
static-articles
fouc
open-graph
design-language
design/sets
design/navigation
design/epoch
design/kit
design-sources
page-consistency
explore-modal
search
elections
wiki
email-brand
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
3d-performance-audit
article-islands-spike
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
altair-multiplayer
hearthworks-*
slice-it*
tf2-*
cursed-logic/**
vega/**
game-art-credits
rmhtube/**
rmhvibe/**
signal-forge/**
temple-of-joy/**
void-breaker/**
daily-puzzles/**
rmhpoetry/**
alex-tamagotchi/**
```
