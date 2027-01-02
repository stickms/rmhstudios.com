# Testing

How tests are organized, how to run them, and how CI gates them. For the build and deploy pipeline see
[`architecture.md`](./architecture.md) §2–3 and [`../deploy/README.md`](../deploy/README.md); this doc is about tests.

> Sources of truth: `vitest.config.ts`, `vitest.epic.config.ts`, the `testing/` tree, `go-services/**/*_test.go`, and
> the `.github/workflows/*` files. When a doc disagrees with those, the files win.
>
> File counts are generated, not hand-written: see `testFiles` in `_generated/facts/tests.json` (written by `pnpm gen`;
> not committed, so it matches your own checkout). Timings are not recorded here; measure with `time pnpm test`.
> `lib/__tests__/test-discovery.test.ts` keeps that accounting honest.
>
> The suite is deliberately **narrow**: it covers what costs money, data, or access if it breaks, and does not cover how
> the games play. Read [What is not tested](#what-is-not-tested) before assuming a green run means a working feature.

## TL;DR — run tests locally

```bash
pnpm check:consistency        # the commit gate (guard tests + lint + tsc + docs freshness)
pnpm check:consistency --fast # what the hooks run: no tsc, no docs freshness (about 10 s, under 1 GB)
pnpm test                     # main suite (vitest.config.ts); measure with `time pnpm test`
pnpm test features/slice-it/engine        # one file or directory
pnpm test:watch               # watch mode
pnpm test:coverage            # V8 coverage → text + coverage/index.html + lcov
pnpm test:epic                # epic content-build suite (needs Chromium)
pnpm test:reader              # the book reader's pages, drawn against shown (needs Chromium)
pnpm test:integration         # real flows against a running app + throwaway Postgres (see §8)
pnpm test:bun                 # the main suite's files on Bun's runner
pnpm web-rs:test              # the crates' own tests (cargo; see §5c for the browser side)
make test                     # Go (Bazel) + the frontend vitest suite
```

`pnpm test <path>` takes any file or directory. It did not always: discovery used to be a hand-written list of globs and
a path outside it answered _"No test files found."_ See [Discovery](#discovery) — that is now a gate.

**Per-commit:** `pnpm check:consistency` (`scripts/check-consistency.sh`) runs the subset of the suite that encodes the
site's conventions — the design/tab gate, the game-viewport contract, the filter-cost budget, the theme-token and
colour-vision contracts, the API-handler adoption backlog, the i18n catalog and namespace integrity, the rAF-loop
allowlist, the server-bundle copy check, the FOUC contract and the test-discovery gate — plus oxlint on the changed
files, the `lint:ratchet` and `a11y:ratchet` lint ratchets, `tsc`, and the generated-docs freshness checks. The
class-string conventions (raw palette colours, hardcoded radii, `transition-all`, dead `tailwindcss-animate` classes)
are not tests: they are oxlint `local/no-raw-palette-color`, `local/no-hardcoded-radius`, `local/no-transition-all` and
`local/no-dead-animate-classes`, scoped by `eslint-local-rules/design-scope.js` through `scripts/gen-oxlintrc.mjs`. That
subset is deliberately the fast one (measure with `time pnpm check:consistency --fast`). It is wired into `git commit`
by `.githooks/pre-commit` (`pnpm hooks:install`) and by `.claude/hooks/commit-gate.sh` in agent sessions. A new guard
test belongs in the `GATE_TESTS` list in `scripts/check-consistency.sh`.

### The commit gate's budget

The fast gate (`pnpm check:consistency --fast`, what both hooks run) has a budget: **under 60 s and under 3 GB peak** on
a 4-core / 15 GB cloud container. It was already inside it before audit OP1 touched it, which is the finding: the fast
gate was never the step that ran out of memory. Measured 2026-11-12 on that box, wall time and peak resident memory
summed over the step's whole process tree:

| Staged change               | Step                  | Before (time · peak) | After (time · peak) |
| --------------------------- | --------------------- | -------------------- | ------------------- |
| 3 components (`.tsx`)       | whole gate            | 10.2 s · 907 MB      | 10.2 s · 643 MB     |
|                             | vitest, 28 gate files | 7.9 s · 1010 MB      | 8.1 s · 656 MB      |
|                             | eslint, cold cache    | 2.1 s · 464 MB       | 1.7 s · 395 MB      |
|                             | eslint, warm cache    | 1.4 s · 334 MB       | 1.1 s · 227 MB      |
| 1 stylesheet                | whole gate            | 9.9 s · 916 MB       | 8.8 s · 742 MB      |
|                             | vitest, 28 gate files | 10.9 s · 985 MB      | 7.6 s · 664 MB      |
|                             | eslint                | not started          | not started         |
| 40 files (`.tsx` and `.ts`) | whole gate            | 13.1 s · 962 MB      | 11.4 s · 676 MB     |
|                             | vitest, 28 gate files | 7.1 s · 913 MB       | 7.1 s · 647 MB      |
|                             | eslint, cold cache    | 3.8 s · 602 MB       | 3.4 s · 499 MB      |
|                             | eslint, warm cache    | 1.5 s · 342 MB       | 1.1 s · 227 MB      |
| 1 Markdown file             | whole gate            | 9.8 s · 1031 MB      | 8.2 s · 659 MB      |
|                             | vitest, 28 gate files | 8.9 s · 893 MB       | 8.6 s · 723 MB      |
|                             | eslint                | not started          | not started         |
| any `.ts` (not in `--fast`) | `tsc`, cold           | over 10 GB at 33 s   | unchanged           |
|                             | `tsc`, warm buildinfo | 9.9 s · 2942 MB      | unchanged           |

"Before" is the gate as it stood at `a2892d634`, run back to back with "after" on the same staged change with no other
heavy job on the box. The added-line scans (steps 1 to 3) are under half a second and are inside the whole-gate rows.
Time did not need fixing and barely moved; the cap on workers took about 300 MB off the peak.

Three things follow from the numbers.

**Every gate runs on every commit; nothing is scoped to the staged paths.** The gate files cost the same whatever is
staged (7–9 s for the 28 there were), so a path-to-gate map would save a few seconds and add a hand-maintained list that
must be right for every gate that reads the tree by glob. The fast path caps vitest at 3 workers (`FAST_GATE_WORKERS`)
so the step's memory does not grow with the core count, and starts `node <bin>` instead of `pnpm exec <bin>`.

**The step that does not fit is a cold `tsc`, and the fast gate never starts it.** The whole-repo typecheck is
incremental, and what it costs depends on whether its `.tsbuildinfo` exists. Cold (a fresh clone, a new worktree, a new
container), `pnpm run typecheck` was past 10 GB after 33 s when the measurement stopped it; single-threaded with
`GOMEMLIMIT=4GiB GOGC=25` it finishes at a 10.0 GB peak, which only fits if nothing else heavy is running. Warm, the
same check is 10 to 13 s and 2.9 GB. So the full `pnpm check:consistency` is a pre-PR run on a box with nothing else
going on, and its first run in a checkout is the expensive one; it is not a per-commit step here (audit AR1 is the fix).

**The typecheck is three projects (audit AR1 steps 1 and 2, AR4; measured 2026-11-12 on the same box, alone).**
`pnpm typecheck` is `tsc -b` over `tsconfig.core.json`, `tsconfig.engine.json` and `tsconfig.site.json`; a project whose
inputs did not change is not loaded. "Before" is the single project at `cf699d712`. Peak is resident memory summed over
the process tree.

| Run                                                     | Before                     | After                   |
| ------------------------------------------------------- | -------------------------- | ----------------------- |
| cold, `GOMEMLIMIT=4GiB GOGC=25 --singleThreaded`        | 151–159 s · 9.60 GiB       | 150 s · 9.22 GiB        |
| cold, no flags                                          | killed at 13.29 GiB, twice | 61–65 s · 12.6–12.9 GiB |
| no source change                                        | 7.8 s · 2.83 GiB           | 0.3–0.4 s · 0.06 GiB    |
| one site file (`components/feed/PageLayout.tsx`)        | 24.6 s · 6.83 GiB          | 23.0 s · 6.69 GiB       |
| one engine file, body only (`lib/tf2-game/core/vec.ts`) | 23.6 s · 6.96 GiB          | 1.3 s · 0.40 GiB        |
| one engine file, a new export                           | 24.6 s · 7.00 GiB          | 26.7 s · 6.69 GiB       |
| one core file, body only (`lib/core/math.ts`)           | 64.6 s · 12.95 GiB         | 0.5 s · 0.11 GiB        |
| one core file, a new export                             | killed at 13.29 GiB        | 66.8 s · 13.25 GiB      |
| the engine and core projects alone, cold                | not possible               | 2.5 s · 0.83 GiB        |

What moved: a run with nothing to do, and a change that stays inside the core or the engine project. What did not: the
site project is still about 1.2 million lines in one program, so a cold run and any site change cost what they did, and
a change to a declaration the site imports rechecks the site. The cold run does not fit in 4 GB; that needs the site
project split (AR1 steps 3 and 4). A site change loads neither other project's source, which `tsc -b --verbose` shows.

**By 2026-12-06 the cold site check no longer fits a 16 GB CI runner.** The CI command
(`GOMEMLIMIT=6GiB GOGC=25 tsc -b --singleThreaded`) passed 13.6 GB and was killed after 229 s on the 15 GB cloud box. In
CI, a pull request that rechecks most of the site (a global `.d.ts` or `declare module` augmentation, a database schema
change, no restored cache) can exhaust the runner, which then stops answering until GitHub ends the job about 25 minutes
later. The CI typecheck therefore runs under `.github/scripts/tsc-memory-guard.mjs`. It stops tsc while the machine or
its cgroup still has 1 GB free, which fails the job in minutes with an annotation, and it logs every run's peak memory.
The job restores the newest build info (`.cache/tsc`) and every passing run saves its own: a pull request's first push
starts from main's, and each later push from its own previous passing push, in the pull request's cache scope, which no
other pull request reads. The key has a dependency segment (the lockfile and `pnpm-workspace.yaml`) and a config segment
(`tsconfig*.json`). A dependency change starts cold, because a build info from another dependency layout can keep an
import resolution that no longer holds. A config change falls back to the newest entry with the same dependencies and
the log says so: a new tsc process re-resolves every import and `tsc -b` rebuilds a project whose root files or options
changed (one line added to a tsconfig's `files` ran cold at 489 s and 11.0 GB before the split, and rebuilds in under 30
s warm). An entry is about 7 MB. A pull request holds one at a time (web-ci's `prune-typecheck-cache` job deletes the
entries a passing push supersedes) and none once it closes (`pr-cache-cleanup.yml`), so the typecheck adds about 7 MB
per open pull request to the 10 GB repository cache, beside the `setup-deps` entries that only main saves.

**Since 2026-12-07 the typecheck is six projects (AR1 step 3).** `tsconfig.json` lists core, engine, lib (the shared
logic and each feature's engine and contracts), backend (`server/`, every endpoint and the route table), site (the React
app) and tests, and `tsc -b` builds them one program at a time. The site keeps the routes, `components/` and the feature
UI together because TanStack Router types every link and search param from the route tree `app/router.tsx` registers:
below the routes, those files would compile against an untyped router with no error. Cold, single-threaded with the CI
flags on the 15 GB cloud box, the whole build is 354 s at an 11.6 GB peak (lib 34 s, backend 12 s, site 255 s, tests 45
s), where the single program was killed at 13.6 GB. The tests import `app/router` through `testing/router-register.ts`
for the same reason. The projects see each other through declarations in `.cache/tsc`, and an import in one that does
not resolve from the root (a dependency's dependency, which pnpm does not link there) is `any` under `skipLibCheck`,
silently: `pnpm typecheck` and CI run `.github/scripts/check-declaration-imports.mjs` after the build, and
`pnpm-workspace.yaml` hoists the two TanStack packages the route types name.

**Since 2026-12-22 the build splits the site at the router.** The typecheck was the last job to finish on 27 of the 45
pull-request commits before that date, and its step took over 3 minutes on 32 of them although its cache was restored.
Any file that names `@tanstack/react-router` depends, to TypeScript, on every file that augments it, the route tree
included, and the route tree on every page. So a changed export anywhere under a page rechecks the site. Three things
made that recheck slow:

- _The route tree's declarations._ TypeScript spelled each inferred route type out in full, 7.6 MB of it, and emitting
  them took longer than checking the site. `scripts/gen-route-tree.ts` now names each type instead (0.6 MB). A tree Vite
  wrote has no names; the next `pnpm gen:routes` adds them.
- _The Go memory limit._ It was 6 GiB, below what the site program holds, so the garbage collector never stopped. It is
  10 GiB, with two checkers (four since TypeScript 7.1, below).
- _One program._ About 2,100 of the site's 4,500 files never reach the router, through any import at any depth, so they
  mean the same without the route tree. `scripts/typecheck-projects.ts` derives that half from the imports on every run
  and builds it first as the project `ui`. The configs it writes are in `.cache/typecheck`, not in git: a file that
  starts to use `<Link>` moves to the site by itself, with its importers. `tsconfig.json` still lists the six committed
  projects for editors, Vite and oxlint.

Measured on the 15 GB cloud box, alone:

| Run                                               | Before           | After           |
| ------------------------------------------------- | ---------------- | --------------- |
| cold                                              | stopped at 12 GB | 154 s · 10.3 GB |
| a 71-file TF2 change (`f69d6595..545bc2a6`), warm | 285 s · 8.7 GB   | 97 s · 10.3 GB  |

TypeScript 7.1 (2026-12-22) needs about half the memory for the same build, which leaves room for four checkers: cold,
66 s at 5.2 GB with two and 52 s at 6.2 GB with four, on the same box.

A bare `tsc --noEmit` at the root checks nothing and exits 0, because the root `tsconfig.json` has no files of its own.
`lib/__tests__/tsconfig-projects.test.ts` fails if a script, workflow or contributor document tells anyone to run it.

**A killed step says so.** `scripts/gate-step.sh` runs every tool and tells a rule failure from a step that never
finished: exit 129–192 (`137` SIGKILL, `143` SIGTERM, `134` SIGABRT), the `Command was killed with SIG…` line
`pnpm exec` prints while exiting 1, and a JavaScript heap-limit abort. The step gets a `☠` line with its name and the
signal, and the gate exits **3** ("incomplete"), not 1 — a killed step proves nothing about the change. Before this, an
out-of-memory-killed `tsc` printed `✗ tsc --noEmit`, which read as "the gate cannot run here" and was skipped on every
commit of five phases.

The agent hook had its own reason for not gating: it ran the gate in `$CLAUDE_PROJECT_DIR` whatever the command said, so
a commit made in a git worktree was checked against the main checkout's tree (usually clean: an instant pass) and
`git -C <dir> commit` was not seen at all. `.claude/hooks/commit-gate-parse.mjs` now reads the command for where each
commit happens, whether the command stages for itself (then the working tree is gated, untracked files included), and
whether it carries `RMH_SKIP_COMMIT_GATE=1`. `lib/__tests__/commit-gate-hook.test.ts` pins the hook, the parser and the
kill classification against a stub gate.

To re-measure, stage a change and run `time pnpm check:consistency --fast`; each `✓` line carries its step's wall time.

## The suites

### 1. Main Vitest suite (`vitest.config.ts`)

`pnpm test`. Node environment, `globals: true`, `@` aliased to the repo root, `pool: 'threads'`.

**These tests are environment-agnostic** — no real Postgres, network, Wikipedia API, or filesystem writes outside a temp
dir. External dependencies are mocked; shared mock helpers live in per-phase `setup.ts` files
(`testing/rmhbox/phase-N/setup.ts`), each building on the previous phase's helpers (`MOCK_USERS`, `createPlayer`,
default settings, …).

What's in it:

- **`lib/__tests__/`** (`ls lib/__tests__ | wc -l`; total test files in `testFiles` of `_generated/facts/tests.json`) —
  the bulk of the suite and the executable conventions: auth and the API-handler contract, the coin economy and the
  ledger, entitlements and membership tiers, media upload/quota/sweep, storage keys and compression, SSRF, rate limits,
  sessions, migration safety, the server-bundle copy check, i18n catalog integrity, sitemap/SEO, and the
  design/theme/colour-vision gates. See `lib/CLAUDE.md` §Testing; these are the authority for `docs/design-language.md`
  §13 and a subset of them are in the commit gate (the list in `scripts/check-consistency.sh` is authoritative).
- **`lib/rmhladder/` + `lib/homes/`** — the job/listing discovery pipelines. Kept whole: they fetch third-party sites
  (robots compliance, URL allowlists) and write to the database, and `lib/CLAUDE.md` calls this suite the contract for
  the pipeline.
- **A short list of game-tier files that guard something real** — Slice It's coin cap and idempotency, its anti-cheat
  and run-token forgery checks, its ranked-pool state machine, the guest-submission "persists nothing" property;
  RMHBox's cross-player state masking (all six phases), match persistence and REST surface; game-save conflict
  resolution; market creator earnings; the prediction-market pricing math. These survive the trim below because a bug in
  them costs coins, data or privacy.

#### Discovery

`include` is `**/*.test.{ts,tsx}` — everything, minus a short, commented `exclude`. A new test file runs the moment it
exists; there is nothing to register.

It used to be a curated list, one glob per feature directory, and it failed the way curated lists fail. `lib/liquid-gl/`
was renamed `lib/liquid/` and its glob silently matched nothing; `lib/http-body.server.test.ts` was written at the top
of `lib/` where no glob reached. Both files passed, both were committed, and neither had ever run.
`lib/__tests__/test-discovery.test.ts` now asks vitest itself which files each config collects and fails if any
`*.test.ts(x)` on disk is in no suite. Its opt-out list is empty and two of its assertions keep it that way: a file that
should not run should not be named `*.test.ts`.

#### Speed

Historically (2026-08-08 audit: 247 files / ~6.0k tests on 4 cores) this came down from ~50s to ~20s; the suite has
since grown several-fold and the figure is not re-measured here (`time pnpm test`). What moved it, in order:

| Change                                         | Why                                                                                                                                                               |
| ---------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Deleting 180 gameplay test files               | The single biggest lever, and the only one that trades something away. 37s → 20s. See [What is not tested](#what-is-not-tested).                                  |
| `maxWorkers` at 1.5× cores                     | Files are import-bound, so one worker per core leaves cores idle. Measured on the pre-trim suite: 3 → 46s, 4 → 41s, **6 → 37s**, 8 → 38s + flakes.                |
| `pool: 'threads'`                              | Nothing needs a process boundary; a worker thread starts far cheaper than a child process. ~8%.                                                                   |
| `LOG_LEVEL=silent` (`test.env`)                | A green run used to print ~10,000 JSON log lines (1.4 MB). Set via `env`, not `setupFiles` — a setup file is a module load per test file, 4.7s at this size.      |
| Compiling scripts under test once, not per-run | `migration-safety` booted `tsx` 15 times (~350ms each) to check 428 lines. esbuild compiles it once; each run is bare node. 5.5s → 1.4s.                          |
| Asserting once, not 20M times                  | `slice-it/visible-window` called `expect()` inside a triple loop. Recording the first counter-example and asserting once: 2.2s → 0.2s, identical failure message. |

Per-file overhead (transform + module graph) dominates, which is why deleting whole files moved the needle and
micro-optimising the slowest ones did not: after the six fastest-file fixes the suite was still 37s, and it was file
_count_ that took it to 20s.

**Two projects, split by isolation (2026-11-27).** A blanket `--no-isolate` took the pre-trim suite from ~37 s to ~20 s
but failed nine files (shared `vi.mock` registry), and `lib/rmhladder/pipeline/{run,process-source}.test.ts` failed _on
a different set of seeds every_ `--sequence.shuffle` because their in-memory database doubles are module state.
Re-measured on vitest 5.1.2: `--no-isolate` fails 2484 tests in 377 files. So the suite is two vitest projects
(`vitest.config.ts`): `isolated`, a fresh module registry per file, for every file whose source matches
`NEEDS_OWN_REGISTRY` (`vi.mock`, `vi.doMock`, `vi.stubGlobal`, `vi.stubEnv`, `vi.useFakeTimers`, `vi.setSystemTime`,
`vi.resetModules`, `vi.spyOn`, `vi.hoisted`) or named in `vitest.isolated-files.json`; and `shared`, `isolate: false`,
for the rest (about half the files). Measured on 4 cores: 247 s all-isolated, ~205 s split; the shared project passed
two plain runs and two shuffled-file-order runs on 2 workers. Order-dependent red is still worse than slow green: a file
that fails only in `shared` goes in the JSON list, and the list only shrinks.

To get logs back while debugging: `LOG_LEVEL=debug pnpm test <path>`.

**On Bun (2026-12-28).** `pnpm test:bun [path…]` runs the same files on Bun's test runner, and every one of them passes
there too. A file that fails is run again in Vitest, only to say whether the two disagree. What Bun needs first (the
Vite aliases, the pipes TypeScript's synchronous API reads) is in `scripts/test-bun-setup.mjs`. It uses the `bun` on
your PATH when that is the pinned version, or fetches it. A test for both runners keeps to what they share: no
`expect()` on a Proxy of a spy, no imports of packages the repo does not list, and one recording per JS engine for
anything built on `Math.sin` and its kind (`golden-master.jsc.json`).

**Worker threads, not `vmThreads` (measured 2026-12-28).** `vmThreads` with the module cache took about a tenth off the
whole suite and failed three tests that pass on threads, so the suite stays where it is.

#### What is not tested

On **2026-08-08** the suite was deliberately narrowed to what is mission critical, to cut the run from ~37s to ~20s. 180
test files were deleted. This section is the record of what that bought and what it cost; a green run does **not** mean
the games work.

The line, applied file by file. A test was kept if the bug it catches would:

1. move coins, real money or entitlements;
2. lose or corrupt a user's saved data;
3. leak one user's private state to another;
4. break auth/authz, or let a forged score reach a public leaderboard;
5. take a service down, or break a deploy or migration.

Everything whose worst case is **"the game plays wrong"** went. In full:

| Gone                                                                                                                                                                                                                                                       | Was                                                                          |
| ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------- |
| `features/slice-it/engine/**` (49 of 58) and `features/slice-it/engine/editor/**`                                                                                                                                                                          | judgement windows, note vocabulary, beatmaps, FFT, chart-editor tools        |
| `testing/rmhbox/phase-1…6` (49 of 57)                                                                                                                                                                                                                      | lobby FSM, voting, per-minigame rules, chat, spectator flow                  |
| `lib/cookgame`, `lib/kowloon-knockout`, `features/dream-rift/engine`, `lib/temple-of-joy`, `lib/versecraft/gen`, `lib/kaikai-debt`, `features/laundry-sort/engine`, `lib/massive-march`, `lib/isleworks`, `features/nightrail/engine`, `lib/daily-puzzles` | whole gameplay suites — simulation, scoring curves, world/content generation |
| `lib/__tests__/void-breaker-*` (7), `altair-enemy-navigation`, `desk-*` (3), `speedrun`                                                                                                                                                                    | per-game logic that happened to live in the shared directory                 |
| `lib/__tests__/whats-new`                                                                                                                                                                                                                                  | the release-announcement modal's copy and grid layout                        |
| `testing/factories.ts`                                                                                                                                                                                                                                     | deterministic model fixtures — **already had zero importers** at HEAD        |

**What this means in practice.** A regression in how any of the 18 games plays — wrong score, broken physics, a minigame
that never advances a round — now reaches production unless a human plays it. Games are the majority of this site's
surface area, so that is not a small exposure; it is a deliberate trade of coverage for a suite fast enough to run on
every commit.

Everything deleted is one `git revert` away (see the commit that references this section), and a file can come back on
its own if it earns one of the five criteria. If a game grows a coin payout, a leaderboard, or anything that reads
another player's state, it needs a test again.

### 2. Epic suite (`vitest.epic.config.ts`)

`pnpm test:epic`. Scoped to `scripts/epic/**/*.test.ts` — the epic (book/textbook) content-build pipeline: manuscript
validation, ornament rendering, typesetting, and the paginator.

Separate from the main suite for one reason: `scripts/epic/paginate.ts` measures real layout by launching Chromium
through Playwright, so three of its tests need a browser and a 60s timeout while every test in the main suite is
deliberately environment-agnostic. Without a browser those three fail at launch rather than skipping, on purpose — a
silent skip is how a content pipeline rots unnoticed.

```bash
pnpm exec playwright install chromium && pnpm test:epic
# or, against a Chromium the machine already has:
CHROME_PATH=/opt/pw-browsers/chromium-1194/chrome-linux/chrome pnpm test:epic
```

`CHROME_PATH` exists because a provisioned container Chromium usually carries a different build number than the pinned
Playwright version, and `chromium.launch()` then fails hunting for a build that will never be there. It is the same
variable `scripts/perf/canvas2d-probe.mjs` reads; both epic launch sites go through `scripts/epic/browser.ts`.

#### The book reader (`vitest.reader.config.ts`)

`pnpm test:reader`, gated by `reader-tests.yml` when the reader's EPUB code or `@likecoin/epub-ts` changes. It builds a
small EPUB, opens it with `lib/library/epub-raster.ts` in Chromium and compares every page the reader draws with a
screenshot of the same screen: no two pages alike, the text where the browser puts it, a cover inside an SVG drawn, from
right to left and in vertical lines too, and once more in a face, size and line spacing the reader chose. A page is a
picture, so nothing else sees that it is the wrong one. It takes `CHROME_PATH` as the epic suite does.

#### Game suites (`vitest.tf2.config.ts`, `vitest.balatro.config.ts`)

Gameplay tests for the browser games run in their own suites, which the main config excludes glob for glob:
`pnpm test:tf2` (the Source-engine port: TF2, HL2, Portal, CS:GO, and the tests of `lib/tf2-hud` and `lib/tf2-loadout`
that belong to the engine TypeScript project; `vitest.engine-tests.mjs` reads that list from `tsconfig.engine.json`, so
the two configs cannot disagree) and `pnpm test:balatro` (multiplayer Balatro, including its Lua specs, which need
`lua5.1` and fail without it). `pnpm test:balatro:e2e` is the Balatro browser suite. The
Source-engine suite runs inside the `test` shards (next section), Balatro's in a path-filtered workflow of its own,
`balatro-mp-tests.yml`. Its long nightly run is skipped when none of those paths changed since the last green night,
except on Sundays (`.github/scripts/nightly-changes.mjs`).

#### Where the smaller suites run

The product, toolbox and Source-engine suites are steps of `ci-checks.yml`'s `test` shards. `classify-change.mjs` names
the ones a pull request can reach (`suites`), the nightly run has all three, and a deploy has none: its pull request ran
them. Until January 2027 each had a workflow of its own, a minute of setup for half a minute of tests.

#### The Toolbox suite (`vitest.toolbox.config.ts`)

The twenty client-side utilities under `/tools` (`lib/toolbox/`, specified in `docs/autonomous/sprint-01/`) are pure
parsers, converters and calculators whose worst failure is a wrong answer on screen, so their tests are not
mission-critical and run in their own suite: `pnpm test:toolbox`, run when `lib/toolbox/` changes. The
main config excludes `lib/toolbox/**`, and `lib/__tests__/test-discovery.test.ts` holds that the two never overlap.

#### The product suite (`vitest.product.config.ts`)

Sprint 02 (`docs/autonomous/sprint-02/`) deepens existing product surfaces. Its pure product logic (flashcard question
generators, deck importers, typing lessons, in-book search) fails as a wrong answer on screen, so those tests are named
`*.product.test.ts` and run in their own suite: `pnpm test:product`, run on any TypeScript change. The main config
excludes that name, and `lib/__tests__/test-discovery.test.ts` holds that the two never overlap. A test that meets a
mission-critical criterion (ownership, secrets, auth, a member's data) keeps the plain `*.test.ts` name and stays in the
main suite. `features/mjify/engine/__tests__/core.product.test.ts` runs the committed WASM core in this suite.

### 3. Go tests (Bazel)

`make test` from the repo root runs `bazelisk test --build_tests_only //go-services/...` **and** the frontend vitest
suite. The `*_test.go` files live next to their packages (`go-services/cmd/status/main_test.go`,
`go-services/internal/status/*_test.go`, …). Add or move `.go` files → run `make gazelle` first so BUILD files pick them
up.

### 4. Browser smoke (not in CI)

`testing/e2e/smoke.mjs` drives the **built** app with the pre-installed Chromium and asserts public routes render with a
`<title>` and an `<html lang>`. It is not wired into any workflow; run it by hand against a built app:

```bash
pnpm build && node .output/server/index.mjs &
BASE_URL=http://localhost:3000 node testing/e2e/smoke.mjs
```

### 5. FOUC audit (not in CI)

`testing/e2e/fouc.mjs` drives the **built** app and measures what every page looked like frame by frame, across ten
stored-preference profiles, to prove no page flashes. It is the only check in this repo that can answer that question —
every mechanism that prevents a flash is correct in isolation and only provably correct together, in a browser, in the
order the browser does things.

```bash
pnpm build && node .output/server/index.mjs &
node testing/e2e/fouc.mjs --self-test    # prove the detectors fire, FIRST
node testing/e2e/fouc.mjs                # every page, every profile
node testing/e2e/fouc.mjs --quick        # three profiles: fresh, graphite, daylight
```

Dev mode injects CSS through JS and always flashes, so the audit is meaningless against `pnpm dev` — it must run against
a build. `node .output/server/index.mjs` alone has no Rust, so React draws every page there; to audit the pages visitors
get, point `BASE_URL` at the [Rust server](./web-rs.md#run-it). Moves between the site and its games and apps have a
script of their own, `testing/e2e/fouc-moves.mjs`. Its commit-time half, `lib/__tests__/fouc-contract.test.ts`, is in
`GATE_TESTS` and needs no browser. Full detail, including why each detector asks its question when it does:
[`fouc.md`](./fouc.md).

### 5c. Pages drawn by Rust (hand-run in Chromium and Firefox)

`testing/e2e/rust-pages.mjs` opens every page in the Rust server's `PAGES` in Chromium and Firefox, at 1280 px in Night
and 390 px in Day: it is drawn by Rust, has no script or request errors, fits the window, has one visible `h1` and the
right ground, holds 4.5:1 between each ink and each tone of that ground (in bought themes too), and its WebAssembly
answers a reader. Then, once per browser, it checks what spans pages: an answered cookie notice stays answered, the
report form names what is missing, the title of an Arabic Home reads the right way, and a link followed and the back
button bring both pages back whole. A stand-in for an extension that darkens pages (`darken.mjs`) must leave a whole
page in our Night ([why](./fouc.md#something-else-that-darkens-the-page)). A page added to `PAGES` is covered without a
change here. It needs a `node-cluster` build, because the Rust server stands in front of the cluster's workers and a
single-process build starts without it.

```bash
NITRO_PRESET=node-cluster pnpm build:frontend && pnpm web-rs:build
BASE_URL=http://localhost:7005 node testing/e2e/rust-pages.mjs                     # both browsers
BASE_URL=http://localhost:7005 node testing/e2e/rust-pages.mjs --browser firefox --page /news
BASE_URL=http://localhost:7005 node testing/e2e/rust-pages.mjs --member            # signed in
BASE_URL=http://localhost:7005 node testing/e2e/early-page.mjs                    # pages while their lists are on their way
```

#### Games drawn by Rust

`testing/e2e/rust-games.mjs` opens every game of `web-rs/games/` for a visitor and a member at 1280 and 390 px, in
Arabic, on the way from the site and back, and with a script that is late or broken; then it runs the game's own
`e2e.mjs`. `games-kit.mjs` checks the canvas, held keys and the hub on a page that is never on the site. With
`REACT_URL`, the Node app itself, saves are carried between the two versions.
[How a game is proven](./rust-games.md#move-a-game)

### 5d. The globe and the space, frame by frame (hand-run in Chromium, Firefox and WebKit)

`testing/e2e/liquid-frames.mjs` reads every frame while a hand points, presses and goes from page to page. The light
takes over from the still tree without a step; it is alive, 40 seconds on as well, and not drawn in a hidden tab or
under Still; the still tree is gone where there is light; the limb of the name pointed at lights up while the names stay
where they are; the phone's ball opens and closes with its names on it, is never blank, and ends as the same tree when
the light was held up or not there yet; no name jumps when the next page takes the last one's place; the page goes once
and the next one comes once without a cut, with its colour there first (how much of a page is left is read at the moment
it is taken out, on `rmh:leave`: a compositor goes on with a fade while the page's thread is busy, so the last frame
that thread saw can be from long before); the globe ends in the colours that page has when it is loaded; and a second
later the page's own thread asks for no frame. Where the browser has no WebGL in a worker (Playwright's WebKit on Linux)
it says so, and holds the still tree to the rest. Run it after any change to `lib/planet/` or `web-rs/crates/client/`.
It prints how long frames took and does not judge them, since that is the machine's doing. Playwright's WebKit is
Safari's engine; Safari itself is checked on macOS.

```bash
BASE_URL=http://localhost:7005 node testing/e2e/liquid-frames.mjs
BASE_URL=http://localhost:7005 node testing/e2e/liquid-frames.mjs --browser webkit
# Firefox needs a screen of 24 bits, or it has no WebGL
BASE_URL=http://localhost:7005 xvfb-run -a -s "-screen 0 1800x1100x24" node testing/e2e/liquid-frames.mjs --browser firefox
```

### 5e. Page moves (hand-run in Chromium, Firefox and WebKit)

`testing/e2e/page-moves.mjs` follows links between pages drawn by Rust and compares each page with the same page loaded:
`<html>`, `<body>`, head, sheets, colours, structure. The document and the globe's canvas must stay, Back must give the
page as it was left, and eighteen moves must leave no node or listener behind. Run it after a change to
`web-rs/crates/client/` or `scripts/web-rs/client.mjs`. In Firefox each part needs a screen of its own, because a window
behind another is not drawn.

```bash
BASE=http://localhost:7005; node testing/e2e/page-moves.mjs --url $BASE
node testing/e2e/page-moves.mjs --url $BASE --member
for i in 1 2 3; do HEADED=1 xvfb-run -a node testing/e2e/page-moves.mjs --url $BASE --browser firefox --part $i/3 & done; wait
```

### 5b. MJify browser scripts (hand-run, not in CI)

`testing/e2e/mjify-app.mjs` drives `/mjify` (upload, solve, cancel, GIF, drawing, no-WebGL2) and
`testing/e2e/mjify-idle.mjs` drives the idle takeover (prepare, morph, interrupt, suppression), both against a running
app with the pre-installed Chromium.

### 5f. Other browser scripts (hand-run, not in CI)

| Script                           | Answers                                                                                             | Needs                                          |
| -------------------------------- | --------------------------------------------------------------------------------------------------- | ---------------------------------------------- |
| `testing/e2e/page-switch.mjs`    | how long a click in the shell leaves a page drawn by React dead                                     | a built server                                 |
| `testing/e2e/site-controls.mjs`  | whether the shared controls and their preferences work in each theme                                | nothing running                                |
| `testing/e2e/vibe-frame-csp.mjs` | whether a member's page still runs in its frame under a nonce policy ([csp.md](./csp.md))           | nothing running; start it with `pnpm exec tsx` |
| `pnpm test:hearthworks:models`   | how Hearthworks' character models stand and move ([hearthworks-models.md](./hearthworks-models.md)) | the network                                    |

### 6. Still path and globe check (CI: `site-rest`, nightly and manual)

`testing/e2e/site-rest.mjs` drives the **built** app in Chromium and pins what a unit test cannot see: the still path
that [`design.md`](../design.md) section 1 owes a reader who sets Motion to Still. For `/`, `/terms` and `/settings`,
with Motion set to Still and over a 1.5 s window once the page has settled: no `requestAnimationFrame` callback is
pending, none is requested and no animation runs. The number of WebGL contexts and workers is logged and not asserted.
With motion allowed, on `/`, the globe settles too, and the only animations left are the space's (`space-*`). Then, at
390 x 844 on `/` under Still: the globe is a button with `aria-expanded=false` that controls a nav, a tap opens it
(every place in view, two to a row, 44px high each), Escape closes it and returns focus, and frames stop once the move
is over.

Last comes the scroll budget on `/`, which is always asserted. At 1280 x 800, p95 is at most 18 ms and at most 2% of
frames are dropped (over 25 ms). At 390 x 844 with the CPU slowed 4x, p95 is at most 22 ms and at most 5% are dropped.
`SITE_REST_FRAME_SLACK=2` doubles both limits. `SITE_REST_SOFTWARE=1`, which CI sets, is for a machine without a graphics
card: the processor draws the space there, at 10 to 20 frames a second at 1280 px, so the script only prints that scroll and
holds the page without its space to limits measured on GitHub's runners.

```bash
pnpm build && PORT=7005 node .output/server/index.mjs
BASE_URL=http://localhost:7005 node testing/e2e/site-rest.mjs
CHROMIUM_PATH=/path/to/chrome ...     # optional: a specific browser
```

The `site-rest` job in `web-ci.yml` runs it against the checked build on the nightly and manual runs (it needs the
`checked-frontend` artifact, which pull requests do not retain), with a Postgres service and the runner's own Chrome
(`.github/actions/use-system-chrome`). A red night opens an issue, "The nightly web check is failing", and the next green
one closes it (`nightly-report`). There it serves `.output/server/index.mjs`, so it checks the pages as React draws
them, not as Rust does. Point `BASE_URL` at the [Rust server](./web-rs.md#run-it) to check those.

### 8. Integration suite (`vitest.integration.config.ts`, `testing/integration/`)

`pnpm test:integration`. Black-box tests of real user flows against a **running, built** app and a **real** Postgres —
the layer the main suite deliberately never touches. Blocking on every PR that can change an image, against the
production web image (`candidate-image.yml`, `scripts/ci/integration-against-image.sh`), and on main and nightly against
an x64 build (the `integration` job in `ci-checks.yml`). `casino-restart.test.ts` is the exception: it never talks to
the app, so `vitest.integration.config.ts` leaves it out and it runs from `vitest.casino-restart.config.ts` in the
`casino-restart` job of `ci-checks.yml` (below).

| File                                                          | Covers                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                            |
| ------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `auth.test.ts`                                                | email sign-up → session → handle assigned; sign-out revokes the session; wrong password sets no session; writes need a session                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                    |
| `posts.test.ts`                                               | create + read back; invalid body → 400 and nothing written; another user's like (toggle) and comment; only the author can delete (soft delete → tombstone)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                        |
| `coins.test.ts`                                               | a tip moves exactly the amount and writes one ledger row; overdraft and self-tip are refused with every balance unchanged                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                         |
| `developer-api.test.ts`                                       | free accounts cannot mint keys; a paid key authenticates `/api/v1/me`; revoked and made-up keys → 401; scopes (read-only key cannot post, `write:posts` can)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                      |
| `stripe-webhook.test.ts`                                      | signed `customer.subscription.created/updated/deleted` events POSTed to `/api/auth/stripe/webhook`: bad/forged/missing signature gives 4xx and no row; created grants the tier (visible in the session's `tier`); replays are idempotent (one row); updated changes plan; deleted downgrades to free; unknown customer grants nothing                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                             |
| `account-merge.test.ts`                                       | joining an empty account (lib/auth/consolidation.server.ts): an account with history is never offered it; a browser that did not start the merge, and a session older than the merge, cannot finish it; the real flow moves the sign-in and closes the empty account; no replay; placeholder addresses cannot be signed up or switched to; an old session cannot change sign-in methods                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                           |
| `public.test.ts`                                              | `/api/ready`, the OpenAPI 3.1 spec, `/` SSR and the sitemap — the deploy smoke probes, run before merge                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                           |
| `medschools-ask.test.ts`                                      | RMH Med Schools AI Q&A (phase 6): 401 and no public cache signed out; the daily cap, the shared budget and the in-flight lease (`MEDSCHOOLS_QA_BUSY`, reservation rows `medschools-qa-ask`) stop a question before any model call; citations name retrieved rows only; a suppressed RMH figure never reaches the prompt; an ungrounded number is dropped; planted text in a stored interview question is data and is never obeyed; the member's own estimate comes back beside the answer and is never shown to the model; the question is in no table. The model cases run against `lib/fake-deepseek.ts`, hosted by the test on `INTEGRATION_AI_FAKE_PORT` (the app gets `DEEPSEEK_API_KEY=integration-fake` and `DEEPSEEK_BASE_URL=http://127.0.0.1:<port>/v1`); CI sets both, and without the port those cases are skipped. The fake lives only while this file runs (files run one at a time); in CI the app is started pointing at it, so every other integration file sees an AI-configured app whose provider is a closed port. None of them calls an AI route (a test that does must host a fake of its own, or expect `AI_UNAVAILABLE`) |
| `medschools-ask-limits.test.ts`                               | the daily question caps (free, approved, member, admin) and the requests for a higher one                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                         |
| `medschools-builder.test.ts`                                  | the private stats and the AI list builder: nothing of either is public, and a reply that names something it was not given is cut                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                  |
| `medschools-import.test.ts`, `medschools-list-import.test.ts` | reading a pasted text or a file into the tracker or a list: a preview writes nothing, a save writes only the rows it is sent, and nothing of the file is kept                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                     |
| `medschools-private.test.ts`                                  | the tracker, sharing, lists and preferences. Needs `MEDSCHOOLS_DEDUPE_SECRET` in both the app and the test                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                        |
| `medschools-public.test.ts`                                   | the public school pages and their figures, signed out                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                             |
| `page-previews.test.ts`                                       | every page opens and has a title, a description and a share picture of its own ([the rule](./open-graph.md#0-the-rule-every-page-has-its-own-title-description-and-picture))                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                      |
| `static-documents.test.ts`                                    | a route that opts in with `staticDocument` reaches the browser with its text and without the app's script                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                         |
| `web-rs-parity.test.ts`                                       | a page drawn by Rust says and shows what React's does ([web-rs.md](./web-rs.md#tests)). Skipped with `WEB_RS=0`, which the x64 `integration` job sets because it has no Rust server; the candidate image's run includes it                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                        |
| `harbours.test.ts`                                            | Two games trade over the harbours API ([harbours.md](harbours.md)): friends by code, a ship offered, haggled over, agreed and unloaded, lost answers said again, a hosted world whose host changed, and a harbour that is deleted while ships are out                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                             |
| `worlds.test.ts`                                              | Sign in with RMH Studios and the hosted worlds, as a game goes through them ([hosted-worlds.md](hosted-worlds.md)): a loopback redirect and PKCE, consent once, refresh tokens that rotate, sign-out ends them, a token opens only the worlds; join codes and passwords, one host at a time, a hand-over and a crash, saves fenced by epoch, a ban, no address before the code and the password are right                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                         |
| `casino-restart.test.ts`                                      | a deploy during an open blackjack round and during a baccarat deal (third-pass audit OP3): each settles to the same players with the cards, results, balances and ledger rows of the same round with no restart; an absent player is still paid. About 20 s on a quarter-speed table clock. Not through the web app: see below                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                    |

How it works: `global-setup.ts` waits for `/api/ready`, then signs up the shared cast (`alice`, `bob`, `carol`) once and
hands their cookies to the files via `inject()`. `lib/client.ts` is a cookie-jar `fetch` client (it sends the `Origin`
Better Auth's CSRF check wants) plus a `pg` pool on the **same** database, used only to seed what no endpoint can (a
paid subscription, a starting coin balance) and to assert on what a response cannot prove (the ledger row, the
`deletedAt` stamp). Files run one at a time and the app's per-IP rate limits stay on (10 sign-ups / posts per minute);
the suite budgets its requests under them.

Locally — never against a database you care about:

```bash
pnpm build:frontend
DATABASE_URL=postgresql://…/scratch node scripts/db/migrate.mjs
DATABASE_URL=… BETTER_AUTH_SECRET=local-secret-at-least-32-chars-long BETTER_AUTH_URL=http://localhost:7005 PORT=7005 \
  node .output/server/index.mjs &
INTEGRATION_BASE_URL=http://localhost:7005 DATABASE_URL=… pnpm test:integration
```

(`INTEGRATION_BASE_URL`, not `BASE_URL`: Vite reserves that name and vitest overwrites it.) Restart the server between
back-to-back runs — the rate-limit counters are in memory.

**Found by this suite:** a session's cookies copied before sign-out kept writing for up to 5 minutes, because
`session.cookieCache` let `getSession` trust the signed cookie without reading the (deleted) session row. Fixed by
forcing `disableCookieCache` on non-GET requests (the wrapper at the bottom of `lib/auth.ts`); `auth.test.ts` › _a
revoked session cookie cannot write_ pins it.

**Stripe is simulated, not mocked.** The CI `integration` job sets placeholder `STRIPE_WEBHOOK_SECRET`,
`STRIPE_STARTER_PRICE_ID` and `STRIPE_PRO_PRICE_ID` (no `STRIPE_SECRET_KEY`, so nothing can reach api.stripe.com). The
test signs payloads with `stripe.webhooks.generateTestHeaderString` and the server verifies them as in production. Only
events the Better Auth plugin handles from the payload alone are covered; `checkout.session.completed` (the plugin calls
`subscriptions.retrieve`) and checkout-session creation need a live or mocked Stripe API and are not. Locally, export
the same three variables for both the server and the test run. The tip endpoint has no `Idempotency-Key` support, so
replay protection is covered for the webhook only.

**The casino restart test runs the hub tier in the test process.** It is the one file that does not talk to the web app.
It starts a real Socket.IO server with the casino handlers (`features/casino/server`), connects `socket.io-client`
players, and uses the hub's own database client and `ledger-core` on the suite's Postgres. A restart is the casino part
of the hub's shutdown sequence (`CASINO_SHUTDOWN_REFUNDS`, `io.close()`, close the store and the database) followed by
`vi.resetModules()` and a second server that restores before it listens. It is not a second OS process, the hub's
session middleware is replaced by one that reads the user id from the handshake, and the shoe is stacked so the two
rounds can be compared card for card. The table store is Redis when `INTEGRATION_REDIS_STATE_URL` is set (the CI job
runs a `redis:7.4-alpine` service and sets it; each simulated process opens its own connection) and one in-memory store
carried across otherwise; the describe title names the one that ran. If the variable is set and Redis is unreachable the
test fails. Use a throwaway Redis: the test writes `casino:table:blackjack:*` and `casino:table:baccarat:*`.

It seeds its own users directly and needs no app, so it has its own config with the same aliases and no `globalSetup`:
`DATABASE_URL=… INTEGRATION_REDIS_STATE_URL=… pnpm exec vitest run --config vitest.casino-restart.config.ts` against a
migrated database. CI runs it in `ci-checks.yml`'s `casino-restart` job (a Postgres and a Redis service, a migration,
then the file), wherever the checks run: every pull request that is not docs-only, main, the nightly run and the full
run after a promoted merge. The candidate image's run does not include it: it proves nothing about the image, and it was
65 s of that 90 s suite. The tables run on their own clocks at a quarter of their length:
`features/casino/server/clock.ts` scales every blackjack, baccarat and roulette phase timer by `CASINO_TEST_CLOCK_SCALE`
(the test sets 0.25), so each round keeps the order of its events. Production ignores the variable (the hub runs with
`NODE_ENV=production`) and keeps its 20 s betting window and 10 s restore delay; set `CASINO_TEST_CLOCK_SCALE=1` to run
the test on the real clocks (about 65 s).

Out of scope (each needs external services): live Stripe checkout, OAuth providers, the Socket.IO hubs other than the
casino restart above, email delivery.

### 9. Hearthworks real-WebRTC e2e (not in CI)

`testing/hearthworks-e2e/` runs real Chromium pages with real `RTCPeerConnection`s against a Node socket.io harness that
hosts the production Hearthworks hub handler (fake session lookup, no DB). Host crash/freeze, migration, late join,
flood, password and hub-restart scenarios. Opt-in:

```bash
pnpm test:hearthworks:e2e                  # default scenarios
pnpm exec tsx testing/hearthworks-e2e/run.ts --list
```

Details, what it proved and what loopback cannot prove: [`hearthworks-multiplayer.md`](./hearthworks-multiplayer.md).

### Server perf harness (not in CI)

The server-side performance program
([`docs/archive/2026/server-perf-2026-10-21/`](./archive/2026/server-perf-2026-10-21/index.md)) measures the production
build against a seeded dataset. Like the integration suite above it boots the built app (`.output/server/index.mjs`)
against a real Postgres, but it measures latency and query counts rather than asserting behaviour, and it is never run
in CI. Method, budgets and the agent procedure are in that folder; the instruments live in `scripts/perf/`:

```bash
pnpm tsx scripts/perf/seed-perf-db.ts --db rmh_perf_build   # ~2 min: 20k users, 200k posts, 1.2M likes, ...
createdb -T rmh_perf_template rmh_ws<N>                     # a private copy of the seeded database
flock /tmp/rmh-perf-build.lock pnpm build                   # latency is only ever measured on the prod build
NODE_ENV=production PORT=71<N>5 RMH_PERF_HEADERS=1 node .output/server/index.mjs &
node scripts/perf/server-bench.mjs --base http://localhost:71<N>5 --auth both --out out.json
node scripts/perf/server-bench.mjs --compare before.json after.json    # markdown diff, flags regressions
node scripts/perf/server-bench.mjs --summary baseline.json             # the P0 summary tables
node scripts/perf/cold-start.mjs --port 71<N>5                          # restart + first request to /
```

Raw bench output (`--out *.json`, ~9k lines per run) stays out of the repo: `--compare` and `--summary` take any paths,
so no checked-in baseline is needed. Commit the derived table (`--compare … > compare.md`) and the report instead. The
program's own raw runs are in git history at `1b437552d`
(`docs/archive/2026/server-perf-2026-10-21/results/{baseline,after,after-run2}.json`).

`RMH_PERF_HEADERS=1` adds `x-rmh-queries: <n>` to every response (off by default; `lib/__tests__/perf-headers.test.ts`
pins that). `Server-Timing` is always on and carries `dur`-only `sess` / `cache` / `db` / `total` phases. The tests for
the instrumentation itself are `lib/__tests__/otel-server-timing.test.ts` and `perf-headers.test.ts`, and they run in
the main suite; the harness does not.

### Coverage

```bash
pnpm test:coverage          # text summary + coverage/index.html + lcov.info
```

`@vitest/coverage-v8` is a devDependency, so this just works — it used to require an ad-hoc `npm install --no-save`.
Scoped to `lib/`, `server/`, `components/`, `hooks/`, `stores/`, `features/` (extensions pinned: an extensionless glob
hands the provider every `CLAUDE.md` in the tree and it tries to parse them as source). It is **informational, not a
gate**, and it is not run in CI. The number today is ~18% of statements; treat it as a map of what is untested, not a
target to farm.

## CI

Quality workflows live in `.github/workflows/`. The release graph and operator activation are documented in
[deployment-speed-implementation-2026-10-24.md](./archive/2026/deployment-speed-implementation-2026-10-24.md). The ones
that touch tests/quality (every web job sets up through `.github/actions/setup-deps`, which restores `node_modules` from
a cache keyed on the lockfile + runner OS/arch and only installs on a miss):

| Workflow                                                     | Runs                                                                                                                                                                               | Gate?                                                                           |
| ------------------------------------------------------------ | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------- |
| `ci-checks.yml` (`typecheck`, `lint`, via `web-ci`/`deploy`) | `tsc -b`; `typecheck:strict` → `oxlint` → `lint:ratchet` → `lint:types` → `a11y:ratchet` → `knip:ratchet` → docs freshness                                                         | **all block**                                                                   |
| `ci-checks.yml` (`test (1/3)` … `test (3/3)`)                | `pnpm test --shard=N/3`; on a pull request only the affected test files (below), on main and nightly the whole suite                                                               | **blocks**                                                                      |
| `ci-checks.yml` (`audit`)                                    | `pnpm audit --prod --audit-level=high`; on a pull request only when an install input changed                                                                                       | blocks on high-severity prod advisories                                         |
| `ci-checks.yml` (`integration`)                              | x64 `build:frontend` → Postgres → migrate → boot `.output/server` → `pnpm test:integration`; main (unpromoted) and nightly                                                         | **blocks**; see §8                                                              |
| `ci-checks.yml` (`casino-restart`)                           | `vitest.casino-restart.config.ts` with Postgres and Redis                                                                                                                          | **blocks**; see §8                                                              |
| `ci-checks.yml` (`web-rs`)                                   | `cargo fmt --all --check` → `cargo clippy --all-targets` and, for the browser's part, `-p site-client --target wasm32-unknown-unknown`, warnings as errors → `cargo test --locked` | **blocks**                                                                      |
| `candidate-image.yml` (`build`, `test`, `candidate-image`)   | the production ARM images, built once with the production config → smoke → the integration suite against the web image                                                             | **blocks** once the ruleset requires `candidate-image` (recommended); see below |
| `web-ci.yml` (`site-rest`)                                   | checked build → serve → `testing/e2e/site-rest.mjs` (zero frames at rest, the globe)                                                                                               | non-blocking; **nightly + manual dispatch only** (not on PRs); see §6           |
| `deploy.yml` (`ci`, `integration`)                           | the same `ci-checks.yml` on the merged commit (skipped when the commit's images are promoted, below)                                                                               | **block the deployment** (`deploy-gate`)                                        |
| `ci-after-promotion.yml` (`checks`)                          | the whole of `ci-checks.yml`'s checks after a promoted push, beside the release, in its own run that nothing cancels                                                               | turns main red; does not hold, fail or roll back the release                    |
| `epic-tests.yml`                                             | the runner's Chrome → `pnpm test:epic`                                                                                                                                             | blocks; **path-filtered** to `scripts/epic/**`                                  |
| `reader-tests.yml`                                           | `pnpm test:reader`: the EPUB reader's pages in Chromium                                                                                                                            | blocks; **path-filtered** to the reader's EPUB code and `pnpm-lock.yaml`        |
| `web-ci.yml` (`go-test`)                                     | `go-test.yml` on every pull request (seconds without a Go change); `go-credit` then posts `ci/go-verified-tree`                                                                    | non-blocking; a pass lets the merge skip Bazel on main                          |
| `ci-checks.yml` (`test`, its last steps)                     | `pnpm test:product`, `test:toolbox`, `test:tf2` and the converters' Python tests, where the change can reach them; all at night                                                    | **blocks** a pull request, not a deploy                                         |

The repository ruleset requires `required-checks` (web-ci) with strict up-to-date branches, and should also require
`candidate-image`. Without it, auto-merge lands a pull request as soon as `required-checks` passes, about ten minutes
before the candidate images are tested, and promotion then has to wait for them (below). There is no merge queue (the
repository is not under a GitHub organization).

**A pull request builds the frontend once, as the production image.** web-ci passes `frontend=false` on a pull request,
so no x64 Vite build runs there. `candidate-image.yml`'s `build` job builds web, full and exchange with exactly the
configuration `deploy.yml`'s build job uses (`vars.PROD_*`, `STATIC_ASSET_VERSIONS`, the translation catalogs, the layer
compression); its `test` job pulls them by digest and runs `scripts/ci/candidate-tests.sh`: the production smoke
(`scripts/ci/candidate-smoke.sh`, on its own Postgres and ports, 5433 and 7006, in the background), the exchange image's
refusal without its secret, and the integration suite against the web image (`scripts/ci/integration-against-image.sh`:
the integration job's Postgres, migration, environment and fake DeepSeek, with the app as the image's own process), side
by side, each with its own log and verdict. While `build` builds, `test` migrates the suite's Postgres with main's
`latest` web image (`integration-against-image.sh prepare`), so the candidate's own `scripts/db/migrate.mjs` applies
only the pull request's new migrations, as on the production database; only when every file of main's `drizzle/` is in
the checkout byte for byte, and a prepare that failed or never finished means a fresh database. The from-scratch
migration still runs nightly in ci-checks' `integration` job. Both test paths share `.github/actions/candidate-test`; a
fork's or Dependabot's images, which are never pushed, are tested inside `build-local`: the same steps as `build` (a
YAML anchor) with a token that can only read, so a Dependabot action bump never runs new action code with
`packages: write` (`.github/dependabot.yml` also holds every bump back for a 7-day cooldown). `build` can push packages,
so it runs no dependency code on the runner (no setup-deps, pnpm or `node_modules`), and its registry login lives in a
private `DOCKER_CONFIG` that only the BuildKit builder, the login and the image step read; the install and the suite run
in `test`, whose token can only read. `build` starts with `seed`, not after it, and `test` once the Rust `prebuild`
jobs are done: `build` then needs another 50 to 110 s, which is `test`'s setup. Until 2027-01-02 its four runners
started with `seed` and waited about nine minutes each. `build` boots the
BuildKit builder in the background before its checkout (`docker buildx create --bootstrap`, no setup-buildx-action), and
fetches the catalogs in the background while it waits (at most a minute, then it encodes cold) for the seed; `test`
starts the smoke's Postgres, pulls main's images (most of the candidate's layers) and installs, then waits for the
`candidate-digests` artifact `build` uploads (`scripts/ci/await-run-artifact.mjs`, which polls the run's jobs and
artifacts with `actions: read`). The run's API requests share the repository's 1,000 an hour with every other run, so
the wait polls every 10 s for four minutes (where `build`'s upload usually lands, so the tests start within seconds of
it), then every 30 s (60 s after ten minutes), reads the jobs only every third round while `build` runs, and waits for
the limit's reset when the API refuses for it. It waits 45 minutes, or longer while `build` still runs, until 2 minutes
past build's own 90-minute limit. A build that succeeds without images (no image can change) ends `test` with nothing tested; a build that fails or
is cancelled fails `test` too. `test` does not depend on `build`, so only then does "Re-run failed jobs" re-run both; a
passing `test` would keep its first attempt's "nothing tested" and the check could never pass again. The digests
artifact is kept 14 days, so `test` alone can be re-run after a flaky suite; past that it fails and says to re-run all
jobs. `test` runs even when `seed` says no image can change, only without getting ready first: `build` classifies again
for itself, and if its base fetch fails where `seed`'s did not, it builds and pushes images only `test` can test. The
required check then requires that `test` tested exactly the tree and digests `build` reported. The bundle budget and the
entry-composition guard run in the image's `build-gates` stage, beside the runner. They read a hardlinked copy of the
Vite output and its client maps, and the runner copies an empty directory from that stage, so a failing gate still means
no image.

**A change no image can see reuses the base commit's images.** When every file a same-repository pull request changes is
outside the build contexts (`.dockerignore`, and `exchange/.dockerignore` under `exchange/`, matched by BuildKit's own
rules, `github.com/moby/patternmatcher`; a pattern it cannot reproduce exactly builds) and none defines or feeds the
build (a Dockerfile, an ignore file, `docker-bake.hcl`, this workflow or `deploy.yml`, `static-asset-versions.mjs`,
`i18n-pull.sh`, `public/music`, `public/sprites`), `build` reads the base commit's images (`<image>:<base sha>`, by the
digest the tag names now) and reuses them only when they were built with this run's catalogs commit, layer compression,
static asset versions, production variables (the config hash) and this month's Chromium refresh. Then it copies their
manifests to `candidate-<tree>` instead of baking, and `test` and the statuses proceed exactly as for built images: the
smoke and the integration suite still run against those digests. This covers pull requests that change only workflows,
`deploy/` or `testing/`. Anything unknown or unreadable builds (`scripts/ci/reuse-base-images.mjs`,
`lib/__tests__/ci-reuse-base-images.test.ts`). deploy.yml's own build records the catalogs commit on web and full as the
candidate build does, so a base commit main built itself qualifies as well as a promoted one; images main built before
that annotation are never reused. The nightly and manual web-ci runs still build on x64 (with sourcemaps, both gates)
and keep the build for `site-rest` and `payload-diagnostics`.

**Image build gates.** That empty-directory edge keeps `build-gates` on the image's critical path: the exporter starts
only when the whole runner graph is solved. After the Vite stage the image waits for the longer of the gates' RUN and
the runner's three copies from `vite-builder` (traced, output, nitro), so the separate stage saves only the overlap with
those copies, not the gates' whole time. Most of the drop from the ~13 s the gates took inline came from the budget
script compressing each file once, in parallel (11.5 s to about 4 s). The gates' three checks (budget, entry
composition, and the static layer's sha256 equality over ~310 MB, which the inline layout did not have) run side by side
through `scripts/docker/parallel.mjs`, which fails the RUN if any of them fails, so the RUN takes about as long as the
slowest one: measured locally on 4 cores (2026-12-09, warm cache) the budget took 3.0 s, entry composition 1.0 s and the
static-layer check 0.5 s, 4.4 s in series and 3.1 s side by side. The pre-paint bundle and the island build run side by
side the same way before `vite build` (in that build, pre-paint 5.5 s cold beside the islands' 23.7 s). On CI, compare
`[web build-gates` with the runner's `--from=vite-builder` copies in the bake log to see which branch is longer. The
server render must link only sheets the client build wrote: `scripts/check-ssr-css-hash.mjs` checks the two entry sheets
by name and every other `/assets/*.css` the render references by existence.

**Affected tests on a pull request.** With `test-scope: affected`, each shard runs `scripts/ci/select-tests.mjs` (about
3 s) against the base commit: a change to anything global (manifests, lockfile, patches, Vitest/Vite/TypeScript
configuration, the unit-test workflows `web-ci.yml` and `ci-checks.yml` and the `setup-deps` action, the global setup
and what it imports, the scripts it runs) or an unreadable diff runs everything; the rest of `.github/` is selected like
any other file (its scripts through the import graph, its workflows by the tests that read them); otherwise the shards
run the test files that reach a changed file through the import graph (static and dynamic imports, re-exports, `vi.mock`
targets, `import.meta.glob` and template imports expanded over the files on disk, deleted modules), every test that
reaches a module reading the repository as data (`readFileSync`, `readdirSync`, `globSync`, `execSync`, `git`, …; for a
source module, only when the read names the checkout), and the changed tests. `vitest.sequencer.mjs` splits that list
across the three shards (below); an empty list or shard passes. Measured 2026-12-08 on the 2,247-file suite: a component
change selects 612 files, a widely imported `lib/coins.server.ts` 955, a tsconfig change all of them. main, the nightly
run and the run after a promoted merge run the whole suite, so a test the selection misses fails there.

**Shards are balanced by measured time.** `pnpm test --shard=N/3` uses `vitest.sequencer.mjs`, which gives the files out
longest first, each to the shard with the least time so far, by the per-file durations in `vitest.timings.json` (a file
it does not name costs the median). Vitest's own split cut a hash-ordered list into equal counts: on the 2026-12-09
timings it would give the shards 628, 474 and 551 s of file time, against 551 s each. Every file lands in exactly one
shard whatever the timings say (`lib/__tests__/vitest-sequencer.test.ts`), so stale timings cost balance, never
coverage. Refresh them from a whole-suite run (main, nightly or ci-after-promotion): `gh run view <id> --log > run.log`,
then `node scripts/ci/vitest-timings.mjs run.log --source "<id>"`. Both files match select-tests' global `vitest*` rule,
so a change to either runs the whole suite. A test file that alone takes most of a shard (as
`deploy-orchestration.test.ts` did, 174 s) is split into files instead: a file runs on one worker. For the same reason
the `deploy.sh` and `hotswap-web.sh` files under `lib/__tests__/deploy-orchestration/` and `deploy/__tests__/` stay near
30 s each on CI or less (the 41-84 s files were split again on 2026-12-13).

**Promotion: main ships what the pull request tested.** For a same-repository pull request, candidate-image's `build`
pushes its images as `candidate-<tree>` (the merge ref's `git rev-parse HEAD^{tree}`). Only after `test` passes against
those digests does the final `candidate-image` job, which checks out nothing, post three commit statuses on the pull
request's head: `ci/candidate-web`, `ci/candidate-full` and `ci/candidate-exchange`, each `tree <tree> <digest>`, with
the run attempt as the target URL. The image builds are not reproducible, so a re-run posts new digests: promotion reads
the newest status of each context and refuses three that come from different attempts. A trailing `tree-tags` job, after
the check, tags the images `tree-<tree>` for people reading the registry; nothing trusts those tags. web-ci's
`required-checks`, once everything it requires passed, posts `ci/verified-tree` (`tree <tree>`) on the same head. On a
push to main, `deploy.yml`'s `changes` job (`.github/scripts/promotion.mjs`) finds the merged pull request and promotes
only if all four statuses come from `github-actions[bot]` and name the tree main now has, the three digests exist in
GHCR (fetched by digest and hashed), and the production build variables, the layer compression
(`vars.DEPLOY_IMAGE_COMPRESSION`) and the catalogs commit are the ones the candidate was built with. When the commit
lands while the head's candidate-image run is still queued or running (and `ci/verified-tree` already names the tree),
`changes` waits for that run, polling every 20 s for up to `vars.DEPLOY_PROMOTION_WAIT_SECONDS` (1200 when unset, 0
never waits, 1500 at most, inside the job's 30-minute timeout). The run has less left to do than a fresh build followed
by the integration suite. Only this repository's runs count, a failed request during the wait is retried, whether a run
exists or is still going is never evidence, and a wait that runs out takes the full path. Then `ci`, `integration`,
`build` and `deploy-gate` skip, and one job, `release-promoted` (after `changes` and `go-test`, and after `assets` when
that runs), releases the commit: it decides like the gate (`changes` and `go-test` passed, the assets synced or proven
on the CDN, three well-formed digests), checks the deploy variables, posts the Discord embed, checks the static assets'
completion markers on the CDN when `assets` was skipped, triggers the VPS with the promoted digests, and only then
retags them as the commit SHA and `latest` (`docker buildx imagetools create`, registry side, three tries; a failure
does not fail the run but is reported as an error annotation, in the summary and on Discord, because a digest-less
`deploy.sh production <sha>` pulls `:<sha>`). Its decision step itself fails on a blocked push, so the Discord
checklist's "Images promoted" row reads red. The markers recheck fails only on a definite miss (404, or a marker naming
another namespace); a timeout, a 403 challenge or a 5xx only warns. It checks out `.github/scripts` alone and runs no
dependency code, restores no cache and uses no local action, which `lib/__tests__/ci-promotion.test.ts` pins, since it
holds the webhook secrets and a `packages: write` token. `release-completion` waits for whichever job triggered, when
the listener accepted the release or its answer was lost (`delivery=unknown`), never for a release the listener refused;
afterwards it asks the host to drop the merged pull request's pre-merge prefetch. The `assets` job runs for a promoted
push only when `changes` could not read every namespace's completion marker on the public CDN
(`.github/scripts/asset-markers.mjs probe`; `scripts/sync-static-assets-to-r2.mjs` writes
`static/<hash>/<dir>.complete.json` after a full pass over that namespace); any doubt runs the full sync, as on an
unpromoted push. `changes` also writes its answer as a stable `code` output and a
`promotion promoted=… certain=… code=…` notice on the job, which the delivery-metrics workflow (`dora-metrics.mjs`)
counts into a promotion rate with the reasons for each no. `ci-after-promotion.yml` runs the whole check set beside the
release. That is a workflow of its own, with one concurrency group per commit and no cancelling, so a later push cannot
stop it and its result does not fail the deploy run (which the asset syncs and the delivery metrics read). Its `decide`
job reads the evidence again a little after `deploy.yml` did, so it fails toward testing: it skips the suite only on a
certain no from `promotion.mjs`, one that rests on what cannot change after the push (a manual run, another ref, no pull
request merged as the commit). Any no about the statuses is uncertain, because a status can still be posted after the
push (a candidate run finishing or re-run, a required-checks re-run) and the two workflows read them minutes apart; so
is a request error or a catalogs, registry or variable mismatch. Strict up-to-date branches make the tested tree the
landed tree; a fork's read-only token can neither push an image nor post a status, so a fork never promotes; any missing
piece takes the full build path. The trust model, including which jobs can write the evidence, is in the header of
`promotion.mjs`.

**The full build path compiles Rust on its own runners.** `deploy.yml`'s `prebuild` job, like candidate-image's, builds
the seven Rust stages on seven runners while `build` warms Vite, waits for them (`scripts/ci/await-prebuilds.mjs`) and
assembles the images. It reads the merged pull request's `cache-pr-<number>-<part>` stages and keeps its own under
`cache-main-<part>`. Compiling them inside `build` exhausted the runner's memory, or took long enough for the next merge
to cancel the deploy (2027-01-01). The wait's timeout counts only time in which every prebuild has a runner. A merge with new English strings is promoted like any other, because the pull
request's images already hold its translations ([translations](translations.md#translating)).

**Lighter checkouts.** Jobs check out only what they read (non-cone sparse patterns). A job that drops `public/` or
keeps only a few paths fetches trees without blobs (`filter: blob:none`, which actions/checkout applies to any sparse
checkout on its own); a job that keeps `public/` sets `filter: blob:limit=1g`, which leaves out no file, because a
partial clone asks for its 24k blobs at checkout (36-46 s) where one pack takes about 20 s
(`lib/__tests__/ci-checkouts.test.ts`). Typecheck and audit drop `public/` (357 MB; no tsconfig includes or imports it)
and the book images under `docs/indonesia-history/assets/img/` (73 MB); lint, the unit shards and the x64 integration
build drop only those book images (the suite reads `public/` and `docs/` as data); the image builds drop what
`.dockerignore` excludes anyway, `docs/` (except the workspace manifests pnpm needs), `data/balatro`, `data/balatro-mp`,
`testing/`, `deploy/` and the root `*.md` but `README.md` (a fork's build checks `testing/` and `deploy/` out again
before it runs the tests); candidate-image's `test` drops `public/` and `data/balatro` (the suite talks to the image
over HTTP). The static asset versions still read `public/music` and `public/sprites`, so the builds keep those. Each
exclusion is justified in a comment beside it.

**Image variants are seeded.** Every image build restores `.cache/variants-seed` (actions cache
`image-variants-arm-v1-<encoder hash>-<public/images hash>`, falling back to the newest seed of the same encoder) and
passes it to the image-variants stage, so only new or changed masters are encoded. In candidate-image the restore runs
in its own `seed` job, which holds no write token, and reaches `build` as an artifact (which `build` waits for, a minute
at most): a pull request's cache scope can be written by its own dependency code (any job that runs `pnpm install`), and
an actions/cache restore can write outside its path, so no job that can push packages or post statuses restores a cache
(`lib/__tests__/ci-promotion.test.ts` pins it). On main, a build that did not restore the exact set saves its own export
(`variants-export`) as the next seed; `build-cache.yml` does the same after a promoted push. **The VPS prefetches**: as
soon as main's images are in GHCR the host is asked to pull them, so it pulls while the rest of CI finishes: from
`changes` the moment promotion says yes, or from the build job once it pushed. Earlier still, candidate-image's final
job asks for a pull request's tested images once they passed, when the pull request is approved or set to auto-merge
(deploy/README.md, "Pre-merge prefetch"). **Go tests run only for Go changes**: `go-test` (its own reusable workflow,
`go-test.yml`, whose check run is `go-test / go-test`) diffs the push against its `before` commit in a blobless clone
first and skips the Bazel checkout and tests when nothing the Bazel test can read changed
(`.github/scripts/go-changes.mjs`: `go-services/`, `bazel/`, the root BUILD/MODULE/WORKSPACE/`.bazel*` files with
`.bazeliskrc`, `tools/bazel`, any BUILD or `.bzl` file, `scripts/preflight.sh` and `go-test.yml`; `ci-promotion.test.ts`
pins the list and that every label under `go-services/` and `bazel/` stays inside it); a missing or unfetchable
`before`, or any diff error, runs them. `deploy.yml` itself is not on the list, since it only calls `go-test.yml`: a
push that edits its other jobs no longer holds a promoted release for the ~70 s Bazel run. `build-cache.yml` also saves
the ARM `node_modules` tree that candidate-image's `test` restores for its integration run.

**The web image reuses its unchanged layers.** The static layer (the verbatim `public/` files and Nitro's `.gz` of them,
about 310 MB) is built from `public/` and the variants in its own stage (`public-static`, saved by `build-cache.yml` as
`cache-static`). A build after a code-only change finds it cached instead of gzipping it again. `build-gates` fails the
image if that layer differs, file for file and by sha256, from what the Vite/Nitro build split out
(`scripts/docker/static-layer.mjs verify`), so a Nitro change in what it compresses cannot ship a stale layer. The
runner's other stable layers are cached inline in the image and read back from `latest` (`docker-bake.hcl` `web`). A hit
reuses identical bytes only, and `force-compression` converts only blobs in another compression. The pins are in
`lib/__tests__/dockerfile-stable-layers.test.ts`, `lib/__tests__/static-layer.test.ts` and
`lib/__tests__/vite-build-config.test.ts`.

**Where enforcement lives.** web-ci's Test step is a hard gate on the PR, and the deploy's own `ci` matrix re-runs the
suite on the merge result as a hard gate too, unless the commit's images are promoted, when `ci-after-promotion.yml`
runs it without holding the release. It used to be advisory on the premise that `main` is reached only through a PR —
but nothing enforced that, so a direct push or a merge over a red PR could ship untested code. A direct push has no pull
request, so it is never promoted and always takes the full path.

The web-ci test step was advisory for a long stretch, for a reason that no longer holds: `i18n-catalogs` was permanently
red, and the Test step used to sit _before_ the build in a single job, so a red test meant the build never ran on PRs
and build breakage was discovered during production deploys (`docs/archive/2026/ci-speed-audit-2026-07-17.md` §2). The
build is its own job now and the suite is green, so an advisory test step bought nothing except a suite nobody had to
keep green — which is how a permanently-red test got to stay that way.

Plus checks that aren't tests but run on PRs: `senior-review.yml` (a review by a language model, advisory: it never
blocks), `compose-validate.yml` (when a compose file changes) and `database.yml` (migrations and schema agree, when
either changes). `synthetic-perf.yml` runs nightly and by hand.

## Writing a test

- **First: does it need to exist?** Since 2026-08-08 this suite is scoped to the five criteria in
  [What is not tested](#what-is-not-tested). A test of how a game plays will be correct, will pass, and will still be
  the wrong thing to add — that coverage was deliberately traded for a suite fast enough to run on every commit. Adding
  one back means arguing that it meets a criterion.
- **Main suite:** put it in a feature `__tests__/` dir (or next to the module, or under `testing/`) and it runs. Keep it
  environment-agnostic: mock DB/network/FS, reuse the `setup.ts` helpers for RMHBox.
- **Assert what the code must do, not that it exists.** A test that checks a file is present and has a default export is
  a slower restatement of `tsc --noEmit`; one of those (28 assertions over 14 rmhbox components, ~1s of every run) was
  deleted in the audit. If deleting the module would break the typecheck, the typechecker already covers it.
- **`expect()` is not free.** It builds an assertion context per call. Inside a property-style sweep, record the first
  counter-example and assert once.
- **Assert what you mean.** `expect(true).toBe(true)` after calling a function passes whether or not the function did
  anything. `expect(fn).not.toThrow()` plus a check on the observable effect says the same thing honestly.
- **Reading source files?** List them with `sourceFiles` and filter with `mentioning` or `tally`
  (`lib/__tests__/source-scan.ts`), and parse (`lib/__tests__/ts-ast.ts`) only the files that mention the word the rule
  is about. Parsing every file is most of such a test's time: 3 to 15 seconds here against 0.2 to 2.
- **Driving a script under test?** Compile it once with esbuild in `beforeAll` and run the bundle with plain `node` —
  `tsx` costs ~350ms of loader boot per spawn, and under CPU contention those spawns are also where the suite's timeout
  flakes came from. `lib/__tests__/migration-safety.test.ts` is the pattern.
- **`vi.mock` is hoisted**, always, even written inside a test body. Put it at the top of the file where it actually
  runs; vitest warns about the nested form today and will make it an error. Shared factories belong in a sibling module
  imported _inside_ the factory (`testing/rmhbox/phase-5/wiki-race-mocks.ts`).
- **Go:** add `*_test.go` beside the code and `make gazelle` before `make test`.

### Migration rollback-compatibility gate

`web-ci.yml` job `migrations` runs `.github/scripts/check-migrations-additive.mjs` over migrations **added** in the PR.
Production rollbacks (the post-deploy guard) redeploy the previous image on the already-migrated database, so a new
migration must not drop, rename, retype or tighten (`SET NOT NULL`, `NOT NULL` without `DEFAULT`, `DROP DEFAULT`)
anything the previous release uses. Do it as expand → ship → contract. A deliberate contract step opts in with
`-- rmh:contract-ok <why it is safe>` in the migration file.

### Merge queue and delivery metrics

`web-ci.yml` still listens for `merge_group`, treated like a PR except that it keeps the x64 frontend build
(candidate-image does not run on `merge_group`). The repository does not use a merge queue: it is not under a GitHub
organization, and strict up-to-date required checks give the same guarantee that the tested tree is the landed tree,
which promotion relies on.

`dora-metrics.yml` posts deploy frequency, merge→deployed lead time, change-failure rate and time-to-restore to the run
summary every Monday (and on demand), computed from the deploy workflow's own run history.
