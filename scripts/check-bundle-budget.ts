/**
 * OPT-01 — bundle-size budget gate (docs/archive/2026/optimization-ideas-2026-08-05.md).
 *
 * Measures the **critical path**: the transitive STATIC-import closure of the
 * Vite client entry — the set of chunks the browser must have in hand before
 * hydration can start. Fails the build when it grows past budget.
 *
 *   pnpm run check:bundle-budget          # after a build; exit 1 if over budget
 *   pnpm run check:bundle-budget --json   # machine-readable, same exit code
 *
 * Dynamic imports are deliberately NOT followed. The whole point of the
 * 2026-08-04 audit was that async chunks are fine — they load on their own
 * route. Only what the entry pulls in statically is a per-page cost.
 *
 * ── Why this does not read `.vite/manifest.json` ──────────────────────────
 * OPT-01's sketch assumes `.output/public/.vite/manifest.json`. **That file
 * does not exist in this build.** Verified 2026-08-05 against a real
 * `pnpm build`: TanStack Start + Nitro emit no Vite client manifest anywhere
 * under `.output/` (the same finding is recorded in scripts/ci/bundle-budget.ts).
 * The authoritative entry pointer is TanStack Start's generated server
 * manifest, `.output/server/_tanstack-start-manifest_v-*.mjs`, whose
 * `routes.__root__` carries the entry `scripts[]` and its `preloads[]`.
 *
 * A Vite manifest is still preferred when one is present, so this keeps
 * working if a future Vite/Start version starts emitting one.
 *
 * ── Why the closure is walked out of the emitted JS ───────────────────────
 * `routes.__root__.preloads` is NOT the full closure. Measured 2026-08-05: it
 * lists 68 JS chunks where the real transitive static closure is 114 — it
 * under-reports by 46 chunks (e.g. everything `Providers-*.js` reaches:
 * QueryClientProvider, auth-client, the theme/dialog chunks). The closure
 * computed here is a strict superset of `preloads` (0 chunks missing), which
 * is the cross-check that proves the walk is complete.
 *
 * So the walk parses static `import`/`export ... from` specifiers straight out
 * of the emitted chunks — the method docs/archive/2026/performance-audit-2026-08-04.md
 * §"Re-running the measurement" describes.
 *
 * ── Why the TanStack Router versions are pinned exactly ───────────────────
 * `@tanstack/react-router`, `@tanstack/react-start` and their two build
 * plugins are pinned in package.json WITHOUT a caret. This is deliberate and
 * this gate is why.
 *
 * Measured 2026-08-08: bumping `react-router` 1.170.18 → 1.170.23 and
 * `react-start` 1.168.32 → 1.168.40 — a PATCH bump — moved 35.5 KB of
 * `@tanstack/router-core` OUT of an async chunk and INTO the entry chunk
 * (3.8 KB → 39.3 KB attributed to the entry), taking `entry, raw` from
 * 273.4 KB to 311.6 KB and failing this gate at +8.5%. Total critical-path
 * bytes barely moved (1217.0 → 1213.4 KB) — the payload did not grow, it
 * RELOCATED onto the pre-hydration path, which is exactly the regression this
 * gate exists to catch and the reason `entry, raw` is budgeted separately from
 * the critical path.
 *
 * Nothing was gained in exchange: it was a patch bump taken during a routine
 * dependency sweep, not a feature. So the versions are held at the last build
 * that measured clean. Before widening those ranges, rebuild with
 * `pnpm run build:frontend:sourcemap` and re-check `entry, raw` — and if a
 * later release fixes the chunking, unpin it and say so here.
 */
/* eslint-disable no-console -- CI reporter intentionally writes a human-readable budget table */
import { existsSync, readFileSync, readdirSync } from 'node:fs';
import path from 'node:path';
import { pathToFileURL } from 'node:url';
import { brotliCompress } from 'node:zlib';

const ROOT = process.env.BUNDLE_BUDGET_ROOT || process.cwd();
const OUT_DIR = path.join(ROOT, '.output', 'public');

/**
 * Budgets are the **2026-08-05 measured values + a 5% headroom band**, taken
 * from a real `pnpm build` on this tree.
 *
 * These are NOT the numbers in OPT-01's sketch. That sketch encodes the
 * 2026-08-04 audit's headline (253.6 KB entry / 1028.5 KB raw / 297.6 KB
 * brotli / 94 chunks); main has moved since, and this script's closure is also
 * more complete than the audit's hand-rolled walk (see the header note —
 * `preloads` under-reports by 46 chunks). Measured here, from a real
 * `pnpm build` on the day this gate landed:
 *
 *   | metric                |    measured | this budget | headroom |
 *   | --------------------- | ----------: | ----------: | -------: |
 *   | entry, raw            |   281,907 B |   294,000 B |    +4.3% |
 *   | critical path, raw    | 1,246,997 B | 1,291,000 B |    +3.5% |
 *   | critical path, brotli |   357,570 B |   370,000 B |    +3.5% |
 *   | chunks on the path    |         116 |           — |        — |
 *
 * **2026-08-07 — entry raised 281,000 → 294,000 B (OPT-01 line).** The bytes
 * were bought by the Slice It! feature branch: eight new route modules
 * (`/games/slice-it`, two admin surfaces, the artist page, the chart editor,
 * the developer-API pages) plus the client modules they reach — the chart
 * picker, the library's genre/tag facets, the preview player and the lobby
 * prefetch. `routeTree.gen.ts` imports every route module statically, so a
 * route's top-level imports land here whatever the route is; the two heaviest
 * new bodies (the admin content dashboard and the public hub) are lazy for
 * exactly that reason and are NOT in this number.
 *
 * The band also absorbs ordinary build-to-build variance: three builds of this
 * tree produced entry chunks of 267,233 / 268,726 / 269,212 B (a 0.7% spread),
 * so a much tighter band would be flaky rather than strict.
 *
 * **2026-09-13 — entry raised 294,000 → 296,500 B (OPT-01 line).** The bytes
 * were bought by **Rebar & Rutabaga** (`/services/rebar-rutabaga`), the
 * molecular-gastronomy restaurant page under Services. Measured on this tree:
 * `origin/main` 292,045 B, the feature branch 294,510 B — +2,465 B, against
 * 1,955 B of headroom.
 *
 * What is actually in that number is the part that CANNOT be split: the route
 * module itself. `routeTree.gen.ts` imports all 739 route modules statically,
 * so a route's `head()` — its title, description, canonical and, here, the
 * `Restaurant` JSON-LD with its address and menu literals — is entry weight the
 * moment the route exists, plus the `restaurantSchema()` builder it calls in
 * `lib/schema.ts` (already on the critical path via `__root.tsx`'s site-wide
 * Organization/WebSite JSON-LD).
 *
 * Splitting was measured before raising, not assumed. `React.lazy()` on the
 * page's three section components moved the entry by ~100 B, and on the menu
 * globe alone by ~100 B: the component bodies, the copy deck and the canvas
 * were already being emitted as async route chunks by rolldown. Three Suspense
 * boundaries that defer server-rendered content to buy 0.03% of the budget is
 * complexity pretending to be an optimisation, so the page imports its sections
 * directly and the raise carries the route module instead. (This is the
 * opposite finding to the Slice It! raise above, whose two heaviest bodies were
 * genuinely worth deferring — hence the measurement rather than the habit.)
 *
 * The new band is measured + 0.68%, the same headroom ratio the 2026-08-07 band
 * carried, so it still absorbs the ~0.7% build-to-build spread documented above
 * rather than being flaky-tight.
 *
 * **2026-10-06 — entry raised 296,500 → 299,000 B (OPT-01 line).** The bytes
 * were bought by **Dunesday** (`/dunesday`), the MCU + Dune marathon planner.
 * Measured on this tree with `vite build --sourcemap` (maps stripped):
 * `main` before Dunesday (bd1fc49) 295,908 B, with it 296,823 B — +915 B, against
 * 592 B of headroom.
 *
 * As with Rebar & Rutabaga, what is left is the part that cannot be split:
 * the route's registration and `head()` in the statically imported route
 * tree. Everything else was trimmed before raising — the meta description and
 * the catalog's long description were cut to a sentence and a redundant meta
 * tag dropped (together ~400 B) — and the page body, its 7.css stylesheet,
 * the gadgets and the sound engine are all in the route's own async chunk.
 * The new band is measured + 0.68%, the same ratio as the previous raises.
 *
 * **2026-10-07 — entry raised 299,000 → 307,700 B (OPT-01 line).** The bytes
 * were bought by **no finished page blanking to a spinner during hydration**
 * (docs/archive/2026/fouc-audit-2026-10-06.md §13). Measured on this tree with
 * `vite build --sourcemap`: `main` (45584d5) 290.5 KB, this branch 305,601 B —
 * about +8 KB.
 *
 * Thirty-two routes server-rendered their page inside an inner `lazy()` (two
 * more one component down); if anything updated the boundary before that chunk
 * arrived, React threw the server markup away and showed "Loading…" for
 * 90–1800ms. The fix imports the page statically, so it rides in the route
 * component's own chunk — which Start loads BEFORE hydrating. The page itself stays out of the entry (verified by
 * per-module sourcemap attribution, not assumed). What lands here is each
 * route's lazy-component stub now carrying Vite's `__vite__mapDeps` preload list
 * for the bigger chunk — ~100–500 B per route, ~6 KB in all — plus ~2 KB of new
 * shell code: the not-found head guard (`lib/router/not-found-head.ts`), the
 * account appearance seed (`lib/appearance/account-seed.ts`) and the client
 * entry that gives a production hydration error its component stack
 * (`app/client.tsx`). The preload list
 * is not dead weight: a client navigation into a game now fetches its whole
 * chunk graph in parallel instead of route-chunk-then-lazy-chunk.
 *
 * The critical path is still 3.5% (raw) and 3.9% (brotli) under its own budgets.
 * The new band is measured + 0.68%, the same ratio as the previous raises.
 *
 * **2026-10-08 — entry raised 307,700 → 537,900 B; critical-path brotli
 * LOWERED 370,000 → 359,500 B (OPT-01 line).** No feature bought these bytes:
 * the same code moved. Vite 8.2 → 8.3 brought rolldown 1.2.3 → 1.2.13, whose
 * automatic chunking folds the small shared chunks of the static graph into the
 * entry instead of emitting each as its own file. Bisected by upgrading ONLY
 * `vite` on a clean `main` (dbc9f9b): entry 298.9 → 517.1 KB, critical path
 * 112 → 62 chunks, brotli 347.9 → 330.2 KB. With every other dependency at
 * latest too, measured with `vite build --sourcemap`:
 *
 *   | metric                | main (dbc9f9b) | this tree |
 *   | --------------------- | -------------: | --------: |
 *   | entry, raw            |      306,088 B | 534,208 B |
 *   | critical path, raw    |    1,247,737 B | 1,245,932 B |
 *   | critical path, brotli |      356,219 B | 347,293 B |
 *   | chunks on the path    |            112 |        67 |
 *
 * Every page downloads the whole critical path before it hydrates, so this is
 * fewer bytes in 45 fewer requests — the regression the entry budget exists to
 * catch (a library leaking onto every page) would grow the critical path, and
 * it shrank. Unlike `codeSplitting.minSize` (measured and rejected in
 * vite.config.ts), the chunks merged here were already on the critical path;
 * nothing route-only was pulled in. React 19.3 grows react-dom by ~28 KB raw,
 * which the merge more than pays for. zod is held at 4.4.x: 4.5 and 4.6 grow
 * it past its dated entry-composition cap, and that cap shrinks, not grows.
 *
 * The entry band is measured + 0.68%, as before. The brotli band is
 * re-anchored to the new measurement + 3.5% (the original 2026-08-05
 * headroom), handing back the ~9 KB this upgrade saved instead of letting it
 * become slack for the next regression to spend.
 *
 * **2026-11-11 — entry raised 537,900 → 541,700 B; critical-path raw LOWERED
 * 1,291,000 → 1,156,000 B and brotli LOWERED 359,500 → 328,000 B (OPT-01 line).**
 * Same mechanism as 2026-10-08, and again no feature bought the bytes. Redesign
 * phase 30 (#1562) put the typed API client on the static graph of three site-wide
 * hooks (experiments, playtime heartbeat, history beat); rolldown then folded the
 * shared chunks that carry TanStack Start's serializer (`seroval`, +25.0 KB),
 * `@tanstack/query-core` (+14.7 KB) and `start-client-core` (+8.4 KB) into the
 * entry instead of shipping them as separate critical-path files. Measured with
 * `vite build --sourcemap`, bytes attributed per package from the entry's map:
 *
 *   | metric                | phase 29 (00a9d94) | phase 30 (f3c15ab) | phase 31 |
 *   | --------------------- | -----------------: | -----------------: | -------: |
 *   | entry, raw            |          477,414 B |          536,718 B | 537,952 B |
 *   | critical path, raw    |        1,125,789 B |        1,116,281 B | 1,116,833 B |
 *   | critical path, brotli |          322,243 B |          316,769 B | 316,849 B |
 *   | chunks on the path    |                101 |                 76 |       76 |
 *
 * Every page downloads the whole critical path before it hydrates, so this is
 * ~9 KB fewer raw bytes in 25 fewer requests; phase 31's own change (the rest of
 * the C1 contract migration) is +1.2 KB of entry. The entry band is measured +
 * 0.68%, as before; both critical-path bands are re-anchored to the measurement
 * + 3.5% (the original 2026-08-05 headroom), so the requests and bytes this saved
 * are handed back instead of becoming slack for the next regression.
 *
 * Budgets that only ever move up are theatre. Per OPT-01: raising one requires
 * a line in the PR body naming the user-visible feature that bought the bytes.
 */
const BUDGETS = {
  // Steel phase 7 (2026-11-12): lowered to the measured values plus ~2% for build-to-build variance (the plan's
  // ledger, section 17, has the numbers). Measured: site CSS 31,941 B brotli; entry 441,074 B raw; critical path
  // 1,091,976 B raw and 309,564 B brotli. (Phase 6 had measured 32,190, 442,305, 1,093,213 and 309,620.)
  //
  // Third-pass audit RT1 (2026-11-12), one line per cut, each measured + ~2% on a `vite build --sourcemap`:
  //   sonner on the first toast: entry 441,074 -> 408,202 B raw; critical path 1,091,976 -> 1,059,228 B raw and
  //   309,564 -> 301,992 B brotli.
  //   auth client out of the shell: critical path 1,059,228 -> 1,012,555 B raw and 301,992 -> 287,739 B brotli. The
  //   entry is 408,202 -> 409,201 B (the session store that replaces it), so its line stays where it was.
  //   confirm dialog on first use: critical path 1,012,555 -> 961,788 B raw and 287,739 -> 270,249 B brotli, in 61
  //   chunks instead of 72; entry 409,201 -> 408,395 B.
  //   framer's `m` and AnimatePresence off the critical path (the one static user was a route's pending
  //   component): critical path 961,788 -> 945,407 B raw and 270,249 -> 263,171 B brotli, 54 chunks; entry 408,401 B.
  //
  // Third-pass audit AR2 (2026-11-12): entry RAISED 416,400 -> 448,100 B; critical path LOWERED 964,300 -> 957,800 B
  // raw and 268,400 -> 265,600 B brotli. No feature bought the entry bytes: the same code moved, by the mechanism of
  // the 2026-10-08 and 2026-11-11 notes above. The 22 `*.queries.ts` files lost their `createServerFn` twins, so the
  // server-function client runtime (TanStack Start's RPC stub and its serializer, a 37,155 B `createServerFn` chunk
  // plus a 963 B `qss` chunk, both already on the critical path) is no longer shared with any lazily loaded chunk,
  // and rolldown folds it into the entry instead of emitting it beside it. Measured on a plain `vite build` of the
  // parent commit and of this one: entry 408,401 -> 439,342 B; critical path 945,407 -> 938,977 B raw and
  // 263,171 -> 260,371 B brotli, 54 -> 52 chunks. Every page downloads the whole critical path before it hydrates,
  // so this is 6.4 KB fewer bytes in two fewer requests. Each line is the measurement + ~2%, as above.
  //
  // Chunk shaping (2026-11-14): entry RAISED 448,100 -> 699,400 B; critical path LOWERED 957,800 -> 926,100 B raw and
  // 265,600 -> 244,600 B brotli. No feature bought the entry bytes: the same code moved, on purpose this time. The
  // `shell` group in vite.config.ts (`$initial`, every module the entry imports statically) folds the other 49 files
  // of the critical path into the entry file, and the `icons` group stops lucide icons from being one file each.
  // Measured on a plain `vite build` of the parent commit and of this one: entry about 442,200 -> 685,698 B; critical
  // path about 942,000 -> 907,905 B raw and about 261,200 -> 239,841 B brotli, 52 -> 3 chunks. Every page downloads
  // the whole critical path before it hydrates, so this is 21 KB fewer brotli bytes in 49 fewer requests. From here
  // the entry line and the critical-path line watch nearly the same bytes (the path is the entry, React and the
  // rolldown runtime); a library leaking onto every page now shows in both. Each line is the measurement + ~2%.
  //
  // Account consolidation (2026-11-16): entry RAISED 699,400 -> 700,800 B (OPT-01 line). The feature that bought the
  // bytes is the new /account/connect page (join a new, empty account to an existing one) and the `error` search
  // param on /login and /settings/security that carries a sign-in failure back to them: the router registers every
  // route in the entry, so a new page costs its route record whatever its component weighs. Measured on a plain
  // `vite build`: entry about 699,190 B on main -> 699,983 B. main was already 210 B under the old line, so this keeps
  // the ~800 B the feature added plus ~800 B of headroom, not the ~2% re-anchor.
  //
  // RMH Research (2026-11-17): entry RAISED 700,800 -> 708,900 B, critical path RAISED 926,100 -> 931,100 B raw and
  // 244,600 -> 245,300 B brotli (OPT-01 line). The feature that bought the bytes is RMH Research, the research
  // microsite at /rmh-research: fourteen new public routes (home, fields, field, archive, paper, authors, author,
  // r-index, psychology, two reports, and three redirects from the pages it absorbed), each a route record plus its
  // title and description in the entry, and the archive's and ranking's search-param parsers. The catalogue itself
  // stays off the critical path: the paper, author and field titles come from server functions
  // (lib/rmh-research/meta.server.ts) and the parsers from the catalogue-free lib/rmh-research/params.ts, which took
  // the first build's +146 KB down to this. Measured on a plain `vite build`: entry about 699,983 B on main ->
  // 707,866 B; critical path 930,099 B raw and 244,941 B brotli. Each line keeps the feature's bytes plus about
  // 1 KB of headroom (0.3 KB brotli), as the account-consolidation line did, not the ~2% re-anchor.
  //
  // Site history (2026-11-17): entry RAISED 708,900 -> 710,300 B and critical path RAISED 931,100 -> 932,500 B raw
  // (OPT-01 line); brotli unchanged. The feature that bought the bytes is /site-history, the timeline of every homepage
  // redesign and launch: its route record, its section card in lib/og/static-cards.ts (buildMeta runs in the entry),
  // and its namespace name. The timeline, its 60 entries and its pictures stay off the critical path (their own route
  // chunk; the screenshots are excluded from the image-variant manifest, which the entry carries, after the first
  // deploy of the page put 117 manifest rows, about 11 KB, on every page and failed this gate). Measured on a plain
  // `vite build`: entry 708,500 B on the parent commit -> 709,355 B; critical path about 931,530 B raw and 245,050 B
  // brotli. Each raised line keeps the feature's bytes plus about 1 KB of headroom, as the two lines above did.
  //
  // Site moderation (2026-11-18): entry RAISED 710,300 -> 711,300 B and critical path RAISED 932,500 -> 933,500 B raw
  // (OPT-01 line); brotli unchanged. The feature that bought the bytes is admin moderation of user content with
  // per-feature timeouts: its client UI is one lazily used chunk (components/moderation/moderation-ui.tsx, folded from
  // four so the entry names one file), and the entry pays only for naming it in the preload map, which renumbers the
  // map's indices after it, plus the lucide icon chunks regrouping around ShieldAlert. No moderation code is in the
  // entry. Measured on a plain `vite build`: entry 710,273 B on the parent commit (27 B under the old line) ->
  // 710,525 B. Each raised line keeps the feature's bytes plus about 750 B of headroom.
  //
  // Team Fortress 2 and TF2 Loadout Previewer (2026-12-22): the image-variant manifest line
  // (lib/__tests__/image-manifest-entry-cost.test.ts) RAISED 11,800 -> 12,000 B (OPT-01 line). RMH TF2 Hub was split
  // into three listed titles, and each new one has the card, banner and logo every listed game has: six manifest rows,
  // about 0.4 KB of the client entry before compression. No budget below changed.
  // RMHCharacters (2026-11-19): the image-variant manifest line (lib/__tests__/image-manifest-entry-cost.test.ts)
  // RAISED 16,400 -> 16,700 B (OPT-01 line). The feature that bought the bytes is RMHCharacters, the D&D 5e and
  // Pathfinder 2e character builder at /rmhcharacters: its catalog card, banner and logo are three manifest rows
  // (about 280 B raw), the same three every listed app carries. The app itself, its rules data and its stylesheet are
  // their own route chunks; the entry pays for the route record and those rows only.
  //
  // Settings simplification (2026-11-18): critical path brotli RAISED 245,300 -> 245,700 B (OPT-01 line); raw lines and
  // site CSS unchanged. The feature that bought the bytes is bought themes' quiet gradients (R1 amendment): Providers
  // applies a user theme on every page, so the two derivation helpers that build `--site-theme-wash` and
  // `--site-accent-fill` (lib/themes/tokens.ts) ride the entry, plus the profile route's `?edit=1` search validator.
  // The rest of the delta is the shared-chunk file names in the entry's preload map, renamed because three settings
  // routes became redirects. The button sheen was moved out of the site sheet to keep site CSS under its line (B5), and
  // the site sheet stops scanning public/vibe-packages (app/site-tier.css), which only the Docker build could see.
  // Measured on a plain `vite build`: main at cd58353f 245,137 B -> this branch merged with main at b49e51c9 245,331 B
  // brotli; entry 710,820 B raw. The line keeps the feature's bytes plus about 0.3 KB brotli of headroom, as the
  // lines above did.
  //
  // Phone back-to-top and compose disc (owner exception L1a, 2026-11-20): site CSS brotli RAISED 32,600 -> 32,800 B
  // (OPT-01 line). The feature that bought the bytes is those two buttons, back on phones: the lane step for the
  // compose disc and `lg:hidden` on two fixed controls. The same change deleted the dead mini-player stack and folded the
  // lane's cookie lift into one variable, so the raw sheet SHRANK (main at a3842378 250,592 B -> 249,999 B), but brotli
  // moved the other way (32,577 -> 32,614 B), and main had sat 23 B under the old line. Measured on a plain
  // `vite build`. The Docker image build measures about 0.2% more than a plain build (it measured 32,698 B on this
  // branch's first push, where the plain build gave 32,610), so the line keeps about 0.2 KB brotli of headroom over
  // that, as the lines above did.
  //
  // RMH Med Schools public pages (2026-11-22): entry RAISED 711,300 -> 716,000 B, critical path RAISED 933,500 ->
  // 938,200 B raw and 245,700 -> 246,500 B brotli (OPT-01 line); site CSS unchanged (it measures 31,287 B, under its
  // line). The feature that bought the bytes is the public RMH Med Schools pages (/med,
  // /med/live, /med/$slug): three route records with their head() and search parsers, the
  // contract, the query factories and the pure read rules those import (features/medschools/engine/{public-read,
  // search,cycle}.ts), all of which the router registers for every page. Per-module sourcemap attribution of the
  // entry puts 6,157 B on features/medschools and the three routes (136 B of it the phase 1 admin route); no zod, no
  // d3-* and no chart or page component is in the entry (check-entry-composition --strict passes; charts live in
  // the lazy page chunk). Measured on a plain `vite build` (the sourcemap build gives the same figures): main at
  // 3fe20109e entry 710,356 B, critical path 932,378 B raw and 245,292 B brotli, site CSS 32,483 B; this branch
  // entry 715,093 B, critical path 937,275 B raw and 246,097 B brotli, site CSS 31,287 B. Each raised line keeps
  // the feature's bytes plus about 0.9 KB raw (0.4 KB brotli) of headroom, as the lines above did.
  //
  // Underline affordance and shared UI primitives (owner, 2026-12-02): site CSS brotli RAISED 32,800 -> 33,100 B
  // (OPT-01 line, named in the PR body). The feature that bought the bytes is "text-only controls read as clickable":
  // the 1px underline rules on ghost text buttons and `.feed-action--text` (steel-surfaces.css, feed.css), plus the
  // utilities the shared `FeedAction` and `ListRow` primitives carry once instead of every call site writing its own.
  // The Docker image build measured 32.1 KB (about 32,870 B) on the branch's first push, 70 B over the old line, so the
  // line keeps about 0.2 KB brotli of headroom over that, as the lines above did.
  // MJify (2026-12-06): site CSS brotli RAISED 33,100 -> 33,200 B (OPT-01 line). The feature that bought the bytes is
  // the /mjify page, a site-tier page: the two-column stage layout, the three-pane crop dialog at its own width, the
  // pressed-swatch outline and the `--z-idle-takeover` layer token. Its card reuses gradient classes other cards
  // already put in the sheet, and the Rust core is excluded from the scan (app/site-tier.css), which took the growth
  // from 141 B to 74 B. Measured on a plain `vite build`: main at c42f8833 32,977 B -> this branch 33,051 B. The Docker
  // image build measures about 0.2% more (about 33,120 B), so the line keeps about 0.1 KB brotli over that.
  // Motion follow-ups (2026-12-09): site CSS brotli RAISED 33,200 -> 33,400 B (OPT-01 line). The features that bought
  // the bytes are the margin lists' first-frame reserve (site-shell.css: show exactly the rows this device last saw, so
  // "Write a post" no longer drops 124 px when Trending lands) and the Still rule that makes dialogs, scrims, sheets
  // and menus appear and go at once (page-motion.css, design.md section 1). The Docker build measured 32.5 KB, about
  // 100 B over the old line; the selectors were shortened first (about 13 B), and the line keeps about 0.1 KB over.
  // Orbit rollout (2026-12-14): site CSS brotli RAISED 33,400 -> 33,600 B (OPT-01 line, named in the PR body). The
  // feature that bought the bytes is the Orbit plate on the rule primitives (app/styles/steel-rules.css: Cells and
  // Definitions on one surface with a hairline ring and --site-depth, and a Notice as a tinted card in its tone) and the
  // 404 page's new utility classes. CI measured 32.6 KB against 32.6 KB (+0.0%), a few dozen bytes over; the notice's
  // two tones were folded into one --tone variable first.
  // Neue Montreal default (2026-12-14): site CSS brotli RAISED 33,600 -> 34,000 B (OPT-01, named in the PR body). The
  // owner's default face is static, not variable: five files (Book, Medium, Bold, two italics), each split into a
  // Latin and a Cyrillic subset so only the 40 KB Latin Book file is preloaded, is ten @font-face rules where DM Sans
  // was two. CI measured 33.0 KB against 32.8 KB; each range was shortened to a compact superset first.
  // Sidebar groups and section views (2026-12-18): site CSS brotli RAISED 34,000 -> 34,300 B (OPT-01, named in the PR
  // body). The feature that bought the bytes is the sidebar's member-named groups (`.site-sidebar__group-name`) and the
  // sub-items under a place (`.site-sidebar__sub`, the toolbox's pinned tools), plus Explore's single-section view
  // (`.xs[data-only]`) in site-shell.css. CI measured 33.3 KB against 33.2 KB.
  siteCssBrotli: 34_300,
  // RMH Med Schools design polish (2026-11-24): entry RAISED 716,000 -> 716,800 B (OPT-01, named in the PR body).
  // The feature that bought the bytes is "settings change in place": the four /med route loaders read
  // TanStack's `cause` and import `waitUnlessStay` (features/medschools/medschools.queries.ts), so a filter, tab or
  // toggle change keeps the page on screen instead of the pending screen. CI measured the entry at 699.2 KB against a
  // 699.2 KB line (+0.0%), i.e. a few hundred bytes over; no library, page component or chart entered the entry
  // (check-entry-composition --strict is unchanged). The line keeps about 0.8 KB of headroom.
  // Inbox icon toolbars and the ghost-button bleed (2026-11-24): entry RAISED 716,800 -> 717,800 B and critical path
  // RAISED 939,000 -> 940,000 B raw (OPT-01, named in the PR body). The bytes are the icon buttons that replace the text
  // buttons on the Messages, Groups and Notifications tabs (their lucide glyphs and the IconButton wrapper) and the one
  // `first:-ms-4` class string every ghost text Button now carries. CI measured the entry at 700.3 KB against 700.0 KB
  // (+0.0%), about 300 B over; no library, page component or chart entered the entry. The void-breaker island CSS line
  // below goes 20,900 -> 21,000 B brotli for the same class (the island's Button carries it too).
  // RMH Med Schools list import (2026-11-25): entry RAISED 717,800 -> 718,200 B raw (OPT-01, named in the PR body) for
  // the four MEDSCHOOLS_LIST_IMPORT_* error codes and their refusal sentences in the site-wide catalogues
  // (lib/errors/codes.ts, components/errors/refusal-sentence.ts), which every page carries. CI measured 701.1 KB
  // against 701.0 KB; the import view itself is a lazy chunk.
  // RMH Med Schools share cards (2026-11-25): entry RAISED 718,200 -> 718,600 B raw (OPT-01, named in the PR body) for
  // `cardVersionFor` in lib/seo.ts (the med cards carry their own version) and the /med routes' shorter titles; the
  // title and description builders load on demand. CI measured 701.6 KB against 701.4 KB.
  // RMH Med Schools source toggle (2026-11-25): entry RAISED 718,600 -> 719,000 B raw (OPT-01, named in the PR body). The
  // feature that bought the bytes is the reader's CycleTrack / Admit.org choice: the `source=` URL parser the /med and
  // /med/$slug routes' validateSearch and loaderDeps reach (features/medschools/engine/search.ts) and the one-line
  // query helper the loaders call, so the server HTML of a shared `?source=admit` link already shows Admit.org's
  // figures; measured +309 B on a plain `vite build`. The toggle, its store, the favicons and the reordering rules stay
  // in page chunks.
  // Toolbox expansion (2026-12-01): entry RAISED 719,000 -> 725,300 B raw (OPT-01, named in the PR body). The feature that
  // bought the bytes is the new client-side tools under /tools (JWT, URL, colour, YAML/JSON/TOML, SQL, HTTP status,
  // ISO duration, escape, semver, User-Agent, JSON diff, TOTP and cron builder): thirteen route records, each with its
  // head() title and description, plus their catalog rows. `routeTree.gen.ts` imports every route module statically, so
  // this is the part that cannot be split; the tools' components, the yaml, smol-toml, sql-formatter and semver
  // packages are lazy route chunks and not in the entry. CI measured 707.3 KB (724,300 B) against 702.1 KB, about 400 B
  // per route. The line keeps about 1 KB of headroom, as the lines above did.
  // Toolbox text tools (2026-12-02): entry RAISED 725,300 -> 729,600 B raw (OPT-01, named in the PR body) for eight more
  // tool route records and their catalog rows (Markdown preview, text cleaner, lorem and fake data, readability, slugs,
  // ciphers, Unicode inspector, keyword density), about 420 B each plus 1 KB of headroom, measured on the same basis as
  // the line above. Their components and the react-markdown and remark-gfm packages are lazy route chunks.
  // Toolbox time and everyday tools (2026-12-02): entry RAISED 729,600 -> 733,300 B raw (OPT-01, named in the PR body) for
  // six more tool route records and their catalog rows (countdown, Pomodoro, typing test, coin, age, time card), about
  // 460 B each (CI measured 715.1 KB, 732,300 B), with 1 KB of headroom. Their components are lazy route chunks.
  // Toolbox web tools (2026-12-02): entry RAISED 733,300 -> 738,500 B raw (OPT-01, named in the PR body) for eight more
  // tool route records and their catalog rows (QR, image, colour-blindness, data URI, code format, CSS, locale, calculator),
  // about 630 B each (CI measured 720.1 KB, 737,400 B) plus 1 KB of headroom. Their components and the prettier and terser
  // loaders are lazy chunks and not in the entry.
  // Loading-state audit, apps and games library (2026-12-04): entry RAISED 738,500 -> 740,500 B raw (OPT-01, named in
  // the PR body). The feature that bought the bytes is the routes that now pend as their own page instead of the
  // router's viewport-tall ring: 22 settings and library/Steam routes gained a `pendingComponent`, and a route module's
  // pendingComponent is not split out of it. Each is a lazyRouteComponent, so only the record is in the entry, and the
  // routes that share a pending module share one import thunk (components/settings/settings-pending-route.ts,
  // components/steam/game-page-pending-route.ts), which took the cost from 724.7 KB to 720.9 KB on a plain
  // `vite build`. CI measures about 1.2 KB more; the line keeps about 1 KB of headroom over that.
  // RMexcHange pages (2026-12-04): entry RAISED 740,500 -> 740,800 B raw (OPT-01, named in the PR body), the minimum
  // that passes. The feature that bought the bytes is Leaderboard, Street, Account and API as their own pages
  // (/rmexchange/leaderboard, /street, /account, /api) under one layout route: five route records with their head()
  // titles in place of the one /rmexchange record. The pages, the trading screen and the exchange store are lazy route
  // chunks. CI measured 723.3 KB against 723.1 KB.
  // Loading-state audit, full-screen apps (2026-12-04): entry RAISED 740,800 -> 744,500 B raw (OPT-01, named in the PR
  // body). The feature that bought the bytes is the four /med routes that now pend as their own page in its loading
  // state (lazy pendingComponents from the page modules `component` already splits into, so only the records are in
  // the entry) and RMHCharacters' server-drawn roster frame. 724.8 KB on a plain `vite build` with main at 6cdb53f5;
  // CI measures about 1.2 KB more, and the line keeps about 1 KB of headroom over that.
  // RMH PMC redesign (2026-12-05): entry RAISED 744,500 -> 748,800 B raw (OPT-01, named in the PR body). The feature that
  // bought the bytes is the RMH PMC microsite: eight route records under /rmh-pmc with their head() titles and
  // descriptions, the two redirect records (intelligence -> newsroom, operators -> careers), the newsroom server-function
  // stubs and the capabilities route's English names and summaries. The pages, GSAP and the media are lazy chunks; the
  // server functions validate with plain checks rather than zod so no schema ships. 728.6 KB on a plain `vite build`;
  // the line keeps CI's usual 1.2 KB plus about 1 KB of headroom.
  // Feeds in the world (2026-12-05): entry RAISED 748,800 -> 750,900 B raw (OPT-01, named in the PR body). The feature
  // that bought the bytes is the world opening on the feed pages: the shell's WorldHost now reads the route list and
  // the session's read-flat pages (since deleted, 2026-12-08) on arrival, and the feed frames carry the "Open in 3D" button.
  // The world's engine and overlay stay lazy chunks, warmed on idle. CI measured 728.1 KB (745,574 B); the line keeps
  // about 1 KB of headroom. Rebased onto the RMH PMC raise: its 748,800 plus this change's 2,100.
  // RMH Datacenter hyperbaroque (2026-12-06): entry RAISED 750,900 -> 755,000 B raw (OPT-01, named in the PR body). The
  // feature that bought the bytes is the RMH Datacenter microsite leaving the site shell for its own layout: the layout
  // record (its stylesheet, font stylesheet and preload URLs) and eleven page records under /rmh-datacenter, five of
  // them new (cooling, sustainability, sla, tour and facilities/$campus, whose beforeLoad and head read only the six
  // slugs and English names in lib/datacenter/campus-ids.ts), each with its own head() title and description. The pages,
  // the estate data, GSAP and the ornament are lazy chunks. CI measured 736.3 KB (about 753,970 B); the line keeps
  // about 1 KB of headroom.
  // MJify (2026-12-06): entry RAISED 755,000 -> 756,400 B raw (OPT-01 line, named in the PR body). The feature that
  // bought the bytes is the MJify app: its catalog card (features/mjify/catalog.ts), the /mjify route record, its four
  // pictures in the responsive image manifest and its i18n namespace name. The engine (WASM loader, worker, renderer,
  // capture) and the idle takeover are lazy chunks; none is in the entry's static graph. Measured on a plain
  // `vite build` against the merge base: main at c42f8833 749,398 B -> the branch 750,766 B (+1,368). The raise is
  // the feature's bytes on top of the RMH Datacenter line, so the headroom is main's.
  // RMH Cars, the Royal Mews (2026-12-06): entry RAISED 756,400 -> 760,300 B raw (OPT-01, named in the PR body). The
  // feature that bought the bytes is the standalone /rmh-cars site: its seven route records (the two $param routes serve
  // every model and editorial page), their short head literals (lib/rmh-cars/site.ts, no components)
  // and the OG card and search catalog entries. The pages, the apps and the motion are lazy route chunks. CI measured
  // 741.5 KB (about 759,300 B) against 738.7 KB; the raise is that overshoot plus about 1 KB of headroom.
  // RMH Capital palazzo (2026-12-06): entry RAISED 756,400 -> 759,900 B raw (OPT-01, named in the PR body) for the six
  // new /rmh-capital route records (businesses, deals and insights detail pages, strategy, history, governance); the
  // route modules import only their page components. CI measured 741.1 KB (about 758,886 B).
  // Both sites together (Cars +3,900 and Capital +3,500 on 756,400).
  // RMH Cars effects (2026-12-06): entry RAISED 763,800 -> 764,800 B raw (OPT-01, named in the PR body) for the five
  // new rmh-cars pictures' rows in the responsive image manifest (lib/images/variants.gen.ts, which the entry reaches)
  // and the kit stylesheet link in the /rmh-cars layout head. CI measured 746.0 KB (about 763,900 B).
  // RMH Elections hyperbaroque (2026-12-06): entry RAISED 764,800 -> 769,400 B raw (OPT-01, named in the PR body). The
  // bytes are the two new route records under /elections (the overview index and the one `$section` record for the nine
  // sub-pages), each with a head() reading the small section table in lib/elections/site.ts and the card builder in
  // lib/elections/site-head.ts. The pages, the live store, GSAP and the ornament are lazy chunks.
  // CI measured 750.4 KB (about 768,400 B); the raise is that plus about 1 KB of headroom.
  // RMH Ladder microsite (2026-12-07): entry RAISED 769,400 -> 771,400 B raw (OPT-01, named in the PR body). The feature
  // that bought the bytes is /rmhladder leaving the site shell for its own layout route: the layout record (stylesheet,
  // font stylesheet and preload URLs, a viewer loader) and the one new `$page` record for how-it-works, rungs and faq,
  // whose head() holds three short English titles and descriptions. The twelve app routes moved and cost nothing new;
  // the front pages, GSAP and the effects are lazy route chunks. A plain `vite build` measured 765,783 B on a main of
  // 764,800 B; the line is main's value plus the site's +2,000 B delta.
  // RMH Research academy (2026-12-06): entry raw RAISED 769,400 -> 772,400 B (OPT-01, named in the PR body) for the
  // /rmh-research route records. CI measured 748.8 KB (about 766,800 B) on a main of 764,800 (+2,000 B); the line is main's value plus that and headroom.
  // RMH Elections effects (2026-12-07): entry RAISED 769,400 -> 770,400 B raw (OPT-01, named in the PR body) for the kit
  // stylesheet link in the /elections layout head (about 150 B) plus headroom; the effects themselves are lazy page chunks.
  // An estimate, not a measurement.
  // RMH Deeplink (2026-12-06): entry RAISED 772,400 -> 779,300 B raw (OPT-01, named in the PR body) for the /deeplink
  // route records (the layout, the `$page` route that serves ten pages, and the `capabilities/$id` and `atlas/$region`
  // routes) with their short head literals. Pages, figures, math and the brain tour are lazy chunks. CI measured about
  // 770,050 B on a main of 764,800 (+5,250 B); the line is main's value plus the site's +6,900 B delta, with headroom.
  // RMH Fashion atelier (2026-12-07): entry RAISED 769,400 -> 775,400 B raw (OPT-01, named in the PR body) for the ten
  // /rmh-fashion route records (layout, home, maison, collections and collections/$id, atelier, studio, lookbook,
  // appointments) with their head() titles and descriptions, and the static layout import (the route plugin splits the
  // pages; the layout is imported statically because lazyRouteComponent raced hydration). The collection route reads
  // only the four slugs (lib/fashion/collection-ids.ts). A plain `vite build` on main + this branch measured 769,762 B
  // (+4,962 on main's 764,800); the line is main's value plus that delta and headroom.
  // Rebar & Rutabaga banquet site (2026-12-07): entry RAISED 769,400 -> 774,800 B raw (OPT-01, named in the PR body). The
  // bytes are the ten new route records under /rebar-rutabaga (layout, home, six pages, the `menu/$course` record and the
  // not-found/error shell), each with a head() reading small literals, plus the 301 record for /services/rebar-rutabaga.
  // The pages, their copy, the ornament and GSAP are lazy chunks. CI-equivalent local build measured 773,779 B on the
  // merged tree; the raise is main's value plus this site's delta (about 5.4 KB) and about 1 KB of headroom.
  // RMH Deeplink effects (2026-12-06): entry RAISED 777,300 -> 778,300 B raw (OPT-01, named in the PR body) for the
  // venture-fx stylesheet link in the /deeplink layout head. The effects themselves are lazy page chunks.
  // Combined venture merge (2026-12-07): entry raw is main's 777,300 B (after RMH Deeplink) plus the deltas the lines above
  // state for RMH Research, RMH Fashion, RMH Rebar & Rutabaga and RMH Deeplink's effects: 792,700 B (OPT-01).
  // Adaptive Intelligence (2026-12-07): entry RAISED 792,700 -> 806,800 B raw (+14,100, OPT-01, named in the PR body): +13,100 for the
  // twelve new /adaptive-intelligence route records and +1,000 for the kit stylesheet link in the layout head and the effects' imports.
  // RMH Ladder effects + merge (2026-12-07): entry 795,700 B = main's 792,700 + the Ladder microsite's +2,000 B base delta + its effects'
  // +1,000 B (the kit stylesheet link in the /rmhladder layout head and the extra route-chunk imports; an estimate, not a measurement; OPT-01).
  // RMH Research effects (2026-12-07): entry RAISED 792,700 -> 793,700 B raw (OPT-01, named in the PR body) for the two
  // stylesheet links (venture-fx and the academy's fx sheet) in the /rmh-research layout head. The effects are lazy page chunks.
  // Combined venture merge 2 (2026-12-07): entry raw 810,800 B = main's 792,700 + Adaptive Intelligence +14,100 + RMH Ladder
  // +3,000 + RMH Research effects +1,000; the Fashion and Rebar effects add no entry bytes (OPT-01, named in the PR body).
  // Adaptive Intelligence chunk 2 (2026-12-07): entry RAISED 810,800 -> 811,800 B raw (OPT-01, named in the PR body) for the five
  // route records' font-stylesheet link and two preloads each (the faces are self-hosted and route-scoped; the pages are lazy chunks).
  // RMH Deeplink chunk 2 (2026-12-07): entry RAISED 811,800 -> 814,900 B (+3,100, OPT-01, named in the PR body). The feature that
  // bought the bytes is the Deeplink atlas, capabilities index and co-scientist moving from one catch-all route to three static
  // routes: each is a route record plus its head() (title, description, canonical, stylesheet and preloaded font links). The
  // pages, their stylesheets and faces are route chunks. Measured alone on a plain `vite build`: entry 813,143 B.
  // AI chunk 2 + Fashion chunks 1+2 + Deeplink chunk 2 together (2026-12-07): entry RAISED 814,900 -> 817,200 B (OPT-01,
  // named in the PR body). CI measured 797.5 KB against 795.8 KB: the Fashion routes' head() records (each page's own
  // font stylesheet and preload links) were not counted in the two lines above. Pages, sheets and faces stay route chunks.
  // RMHHomes chunks 1+2 (2026-12-07): entry RAISED 817,200 -> 819,800 B (+2,600, OPT-01, named in the PR body). CI
  // measured 800.5 KB against 798.0 KB: the Homes routes' head() records (each page's own font stylesheet and preload
  // links) sit in the route tree, as Fashion's did. Pages, sheets and faces stay route chunks.
  // WebP pictures (2026-12-07): entry RAISED 819,800 -> 820,100 B (+300, OPT-01, named in the PR body). CI measured
  // 800.6 KB against 800.6 KB, over by bytes: the venture picture paths in route modules changed from .jpg/.avif to .webp,
  // on top of main's slider-thumb change. The pictures themselves are not in any bundle.
  // RMH Elections chunk 3 (2026-12-07): entry +1,800 B (measured alone against 817,200) (OPT-01, named in the PR body). The methodology
  // page's route-record links (its stylesheet, the Noticia Text preload and the page colour) in components/elections/pages/
  // assets.ts, which the one elections route record reads. Measured on a plain `vite build`: 818,381 B. The page, its
  // sheet and the faces stay route chunks.
  // Merged after the WebP raise (2026-12-07): entry 820,100 + Elections' 1,800 = 821,900 B (OPT-01).
  // RMH Elections chunks 1-3 on CI (2026-12-07): entry RAISED 821,900 -> 822,300 B (+400, OPT-01, named in the PR body);
  // CI measured 802.7 KB against 802.6 KB, the same methodology route-record links.
  // RMH Datacenter chunks 1-3 (2026-12-07): entry RAISED 822,300 -> 824,300 B (+2,000, OPT-01, named in the PR body). CI
  // measured 804.8 KB against 803.0 KB: the tour and contact route records' head() links (stylesheets and the Lexend Giga
  // and Recursive Mono preloads). Pages, sheets and faces stay route chunks.
  // RMH Research chunks 1-3 (2026-12-07): entry RAISED 824,300 -> 826,200 B (+1,900, OPT-01, named in the PR body). CI
  // measured 806.7 KB against 805.0 KB: the Research route records' head() links (each page's stylesheet and face
  // preloads for the colophon, author, academy, methods and psychology pages). Pages, sheets and faces stay route chunks.
  // Rebar & Rutabaga chunks 2-3 (2026-12-07): entry RAISED 826,200 -> 828,100 B (+1,900, OPT-01, named in the PR body). CI
  // measured 808.3 KB against 806.8 KB: the Rebar route records' head() links (each page's stylesheet and face preloads for
  // kitchen, cellar, house, rooms, private dining and visit), plus 300 B deploy headroom. Pages, sheets and faces stay route chunks.
  // RMH Capital, One axis (2026-12-07): entry +1,000 B (OPT-01, named in the PR body). CI
  // measured 807.1 KB against 806.8 KB on a main of 806.7 KB (+0.4 KB). The rebuild adds no route record and one fewer
  // stylesheet link; the bytes are the entry's preload table naming the kit's shared chunks. The build lists ten new
  // ones (Tape, Ticket, Cta, Prose, Quote, ArcSegment, arc-math, axes, gsap and one more businesses chunk) where the
  // Palazzo had four, and each capital route's import lists them. Read off the two builds' chunk lists, not a sourcemap attribution.
  // Merged after Rebar & Rutabaga chunks 2-3 (2026-12-07): entry 828,100 + RMH Capital's 1,000 = 829,100 B (OPT-01).
  // RMH Cars chunks 1-4 (2026-12-07): entry RAISED 828,100 -> 830,200 B (+2,100, OPT-01, named in the PR body). The branch
  // measured +1,808 B on a full `pnpm build:frontend`: the five /rmh-cars route modules (head(), canonical, the per-page
  // font and stylesheet links, preloads), plus 300 B deploy headroom.
  // RMH Cars on CI (2026-12-07): entry 830,200 -> 830,800 B (+600, OPT-01): the image build measured 810.7 KB against
  // 810.7 KB, at the line; headroom for the same route modules.
  // RMH Cars merged after RMH Capital (2026-12-07): entry 829,100 (Capital) + Cars' 2,700 = 831,800 B (OPT-01).
  // RMH Ladder chunk 2 (2026-12-07): entry raw RAISED 824,300 -> 825,100 B (+800) for the route records of jobs/index, jobs/$jobId and the
  // pipeline, offers and referrals heads (each links its own font sheet, preload and page sheet); OPT-01, named in the PR body.
  // RMH Ladder chunk 2 merged after RMH Cars (2026-12-07): entry 831,800 + Ladder's 800 + 300 B deploy headroom = 832,900 B (OPT-01).
  // RMH Ladder chunk 2 on CI (2026-12-07): entry 832,900 -> 833,900 B (+1,000, OPT-01): CI measured 813.7 KB against 813.4 KB once AI chunks 3-4 (#2136) had merged under it; the same Ladder route records, plus headroom for the image build.
  // RMH Deeplink chunk 3 (2026-12-07): entry RAISED 822,300 -> 824,800 B (+2,500, OPT-01, named in the PR body) for the route
  // records of the instrument, methods, ethics and open-problems pages (links to their own sheets and faces); a plain
  // `vite build` measured 804.7 KB.
  // RMH Deeplink (pi/deeplink-3 + lapis A/B) merged after RMH Ladder chunk 2 (2026-12-08): entry 833,900 + Deeplink's 2,500 = 836,400 B (OPT-01, named in the PR body).
  // RMH Research sources (2026-12-14): entry RAISED 836,400 -> 838,700 B (+2,300, OPT-01, named in the PR body). CI
  // measured 818.5 KB against 816.8 KB: the route records of the new /rmh-research/sources page and the
  // /rmh-research/paper/doi/$ splat route (head(), canonical, robots), plus about 500 B headroom. Pages stay route chunks.
  // RMH Research concept-script redesign (2026-12-14): entry RAISED 838,700 -> 841,400 B (+2,700, OPT-01, named in the
  // PR body). A local `vite build` measured 840,868 B (821.2 KB) against 819.0 KB: the route records of the new
  // /rmh-research/credits page, the r-index route's loader and researcher head, the layout's four new sheet links
  // (notation, composer, extension, effects) and the legacy-face links on the three folio routes, plus about 500 B
  // headroom. Every page's code stays in its route chunk.
  // RMH Research papers on a topic (2026-12-14): entry RAISED 841,400 -> 842,700 B (+1,300, OPT-01, named in the PR
  // body). A local `vite build` measured 842,128 B: the route record of the new /rmh-research/topics page (head(),
  // canonical, robots, its sheet link) and its search parser in lib/rmh-research/params.ts, plus about 570 B headroom.
  // The page, its queries and its sheet stay route chunks.
  // Orbit, the site tier's redesign (2026-12-14): entry RAISED 842,700 -> 843,700 B (+1,000, OPT-01, named in the PR
  // body). CI measured 823.6 KB against 822.9 KB: the shell's new pieces every page carries (the halftone globe's SVG
  // first paint and degree bezel, its theme palette reader, the margin's local clock, the /credits route record and the
  // Home route's lazy-chunk import), plus about 300 B headroom. three.js and the laptop scene stay a lazy chunk.
  // Orbit sweep (2026-12-14): entry RAISED 843,700 -> 844,300 B (+600, OPT-01, named in the PR body). CI measured
  // 823.9 KB against 823.9 KB, tens of bytes over: the Home route's loader now waits 150 ms for the announcement and
  // otherwise places it under the stations (no first-paint shift), plus about 500 B headroom.
  // Orbit interface (2026-12-14): entry RAISED 844,300 -> 846,000 B (+1,700, OPT-01, named in the PR body). A local
  // `vite build` measured 825.4 KB against 824.5 KB: the router's view-transition `types` callback
  // (lib/orbit-transition.ts: the place order read from the stem's links, the app-route check, the motion and tempo
  // reads) that turns the page between places, plus about 800 B headroom. The gestures, the tempo reader and the
  // altimeter stay in the shell's chunks (the altimeter in its own idle chunk).
  // Neue Montreal default (2026-12-14): entry RAISED 846,000 -> 846,800 B (+800, OPT-01, named in the PR body). CI
  // measured 826.6 KB against 826.2 KB: the new face's catalogue entry and its sheet and preload URLs
  // (lib/appearance/font-assets.gen.ts), and the library loader's on-demand import of the reading helpers (which took
  // 2.4 KB brotli of them OFF the critical path), plus about 300 B headroom.
  // RMH Deadlock (2026-12-15): entry RAISED 846,800 -> 851,200 B (+4,400, OPT-01, named in the PR body). A local
  // `vite build` measured 850,241 B (CI read about 600 B above a local build of the same tree): the four /deadlock route
  // records (paths, titles and descriptions, the lazy page chunks' dependency lists, the two stylesheet URLs) and the
  // `deadlock` namespace and error-code rows. The loaders' contract and query code was moved behind an on-demand import
  // first (features/deadlock/ui/load.ts, -0.6 KB); what is left is the route table itself. About 350 B headroom in CI.
  // RMH Deadlock stack page and Valve faces (2026-12-15): entry RAISED 851,200 -> 852,200 B (+1,000, OPT-01, named in
  // the PR body). The fifth /deadlock route record (/deadlock/stack, the owner's separate page for editing the stack) and
  // the layout's two font preload links (the fix for the tracker's faces not showing on a first visit). The four routes'
  // loaders were first shared (features/deadlock/ui/route-loaders.ts) and their head strings shortened; a local `vite
  // build` then measured 831.2 KB, which CI reads about 600 B higher.
  // RMH Deadlock game-wide tabs (2026-12-15): entry RAISED 852,200 -> 856,400 B (+4,200, OPT-01, named in the PR body).
  // Six route records (/deadlock/heroes, a hero, items, builds, leaderboard, patches: paths, titles, descriptions, the
  // lazy page chunks' dependency lists and the one shared search reader) and the nav's five new tabs. Their loaders
  // share two functions in ui/route-loaders.ts and load their query code on demand; a local `vite build` measured
  // 835.2 KB, which CI reads about 600 B higher.
  // RMH Deadlock members' builds and advisor (2026-12-15): entry RAISED 856,400 -> 859,300 B (+2,900, OPT-01, named in
  // the PR body). Four route records (/deadlock/b/$slug, /editor, /my-builds, /ask: paths, titles, descriptions, the
  // lazy page chunks' dependency lists, the build page's noindex head and the editor's search reader) and the nav's two
  // new tabs. The editor's search reader was first moved out of the page module into ui/route-loaders.ts, which had
  // pulled the whole editor into the entry (-54 KB); a local `vite build` then measured 838.0 KB.
  // Rebar & Rutabaga maximalist redesign (2026-12-17): entry RAISED 859,300 -> 861,600 B (+2,300, OPT-01, named in the
  // PR body). Forty-one asset URLs in the eleven pages' head records: each page's own face sheet and the preload links
  // for the faces on its first screen (the sheets are `font-display: optional`, so an unpreloaded face never shows on a
  // first visit), plus the shell's status sheet. The page code itself stays in the lazy page chunks; CI measured 841.1 KB.
  // RMH Research understood search (2026-12-17): entry RAISED 861,600 -> 862,800 B (+1,200, OPT-01, named in the PR
  // body). CI measured 842.0 KB against 841.4 KB: the search address's five new keys in lib/rmh-research/params.ts
  // (institution, author, venue, drop, interpret), which the search route's validateSearch reaches, and the layout's
  // room.css link, plus about 590 B headroom. The query options were first moved behind the loader's dynamic import
  // (-600 B); the page, its queries and the room stay lazy chunks.
  // RMH Research, one room for the whole site (2026-12-18): entry RAISED 862,800 -> 863,800 B (+1,000, OPT-01, named in
  // the PR body). CI measured 843.0 KB against 842.6 KB: the layout route's gate that holds a load until the leaving
  // sheet is edge-on (silo/room-gate.ts, in beforeLoad), its silo.css link, and notFoundComponent on the paper,
  // researcher and field routes so a missing record stays a sheet in the room, plus about 570 B headroom. The room,
  // three.js and its queries stay lazy chunks.
  // Toolbox file tools and pinning (2026-12-18): entry RAISED 863,800 -> 866,300 B (+2,500, OPT-01, named in the PR
  // body). CI measured 845.4 KB against 843.6 KB: the three new routes' head metadata in the route tree
  // (/tools/convert, /tools/compress, /tools/clip), and the sidebar's pinnable place (SIDEBAR_PINNABLE,
  // arrangeablePlaces and the Wrench icon) that the shell renders, plus about 600 B headroom. The tools, ffmpeg.wasm and
  // their settings stay lazy page chunks.
  // Sidebar groups, Explore section views and the cropper (2026-12-18): entry RAISED 866,300 -> 868,400 B (+2,100,
  // OPT-01, named in the PR body). CI measured 847.3 KB against 846.0 KB before /tools/crop's route record: the shell
  // renders the member's own sidebar groups (sidebarSegments and its defaults in lib/sidebar-nav.ts, the segments
  // parser in lib/home-widgets.ts), the sidebar slot keys the toolbox's sub-items, the account menu mounts at idle, and
  // /explore's validateSearch reads `section`. /tools/crop adds one route record and /tools/image (gone in #2278)
  // removes one. The editor, the crop tool and the previews stay lazy page chunks.
  // Dependency upgrade (2026-12-22): entryRaw RAISED 868,400 -> 872,900 B (+4,500, OPT-01, named in the PR body)
  // for seroval 1.8.2 -> 1.9.4 (+7.1 KB raw), the serializer TanStack Start hydrates every page with; the router, React and
  // query core each lost a little. Measured 851.6 KB against 846.5 KB for main on the same machine.
  // Steam store, library and store pages (2026-12-22): entry RAISED 872,900 -> 875,900 B (+3,000, OPT-01, named in the PR
  // body) for the /games/store/$gameId route record, its page chunk's preload list, and the two TF2 titles split out of
  // RMH TF2 Hub. A plain `vite build` measured 854.5 KB against 851.6 KB for main. The page's head text is built on the
  // server (lib/games/store-title-head.server.ts) and its pending view shares GamePagePending.
  // Toolbox social media downloader (2026-12-23): entry RAISED 875,900 -> 878,100 B (+2,200, OPT-01, named in the PR
  // body) for the /tools/downloader route record (path, title, description, its page chunk's preload list) and the
  // shared chunk table it renumbers. CI measured 857.0 KB against 855.0 KB for main, plus about 550 B headroom. The
  // link and post readers, the music step and the converter queue stay lazy page chunks.
  // Bingo sets (2026-12-23): entry RAISED 878,100 -> 878,900 B (+800, OPT-01, named in the PR body) for the
  // /tools/bingo/$id route record: its path, its noindex head and its `card` and `tab` search reader. CI measured 857.7 KB
  // against 857.5 KB, plus about 600 B headroom. The library, the editor and the sharing dialog stay lazy page chunks.
  // Keelsong (2026-12-23): entry RAISED 878,900 -> 880,400 B (+1,500, OPT-01, named in the PR body) for a new listed
  // game: its catalog entry, capabilities row, three image-manifest rows and the /keelsong route record. CI measured
  // 859.2 KB against 858.3 KB, plus about 500 B headroom. The game itself is an island, off this path.
  // Toolbox metadata editor (2026-12-27): entry RAISED 880,400 -> 881,400 B (+1,000, OPT-01, named in the PR body) for
  // the /tools/metadata route record (path, title, description, its page chunk's preload list). A plain `vite build`
  // measured 860.0 KB. The editor, the formats and the archive reader stay lazy page chunks.
  // 2026-12-28: LOWERED 881,400 -> 843,500 B. Every page's `head()` moved out of the entry into the page's own chunk
  // (patches/README.md, "head"), with the metadata helpers only heads used. A page's record went from a median 255 B to 88.
  // PDF editor (2026-12-29): entry RAISED 843,500 -> 844,900 B (+1,400, OPT-01, named in the PR body) for the /tools/pdf
  // route record: its loaders and the list of files its page needs. CI measured 824.6 KB. The editor, its PDF library
  // and its typefaces stay lazy page chunks.
  // 2026-12-29: +2,500 B raw (OPT-01, named in the PR body) for lib/worlds.ts, which makes a move between the site and a
  // game a page load, and for lib/stale-build.ts noticing that the reader is leaving. Both must be in place before the
  // first click. Measured 826.8 KB locally.
  // 2026-12-30: +2,000 B raw (OPT-01, named in the PR body) for Industrial Messiah, a new listed game: its catalog entry,
  // capabilities row and three image-manifest rows (whose own line rose to 12,300 B). Its download button is a page chunk.
  // Measured 829.1 KB locally.
  entryRaw: 849_400,
  // RMH Med Schools round 2 (2026-11-24): critical path RAISED 938,200 -> 939,000 B raw (OPT-01, named in the PR body).
  // The bytes are the /med URL parsers the routes' validateSearch reaches (features/medschools/engine/search.ts): a
  // states LIST (`state=CA,NY`, the owner's multi-state filter) and the by-day chart's category list (`daily=`), plus
  // the school queries' cache lifetimes in medschools.queries.ts. CI measured 916.4 KB against 916.2 KB (+0.0%), about
  // 200 B over; no state-name table, library, page component or chart entered the entry (those stay in page chunks).
  // RMH Med Schools list import (2026-11-25): critical path RAISED 940,000 -> 940,400 B raw for the same error codes
  // and sentences (OPT-01, named in the PR body); CI measured 918.1 KB against 918.0 KB.
  // RMH Med Schools share cards (2026-11-25): critical path RAISED 940,400 -> 940,800 B raw for the same bytes (OPT-01,
  // named in the PR body); CI measured 918.6 KB against 918.4 KB.
  // RMH Med Schools source toggle (2026-11-25): critical path RAISED 940,800 -> 941,200 B raw for the same bytes as the
  // entry line (OPT-01, named in the PR body). Brotli stays under its line.
  // Toolbox expansion (2026-12-01): critical path RAISED 941,200 -> 947,000 B raw for the same route records and catalog
  // rows (OPT-01, named in the PR body). CI measured 923.8 KB (945,900 B) against 919.1 KB; brotli stays under its line.
  // Toolbox text tools (2026-12-02): critical path RAISED 947,000 -> 951_300 B raw for the same route records and catalog
  // rows (OPT-01, named in the PR body).
  // Toolbox time and everyday tools (2026-12-02): critical path RAISED 951,300 -> 955,000 B raw for the same route records
  // and catalog rows (OPT-01, named in the PR body). CI measured 931.6 KB (953,960 B).
  // Toolbox web tools (2026-12-02): critical path RAISED 955,000 -> 960,200 B raw for the same route records and catalog
  // rows (OPT-01, named in the PR body). CI measured 936.6 KB (959,100 B).
  // RMexcHange trade cards (2026-12-04): critical path RAISED 960,200 -> 960,400 B raw (OPT-01, named in the PR body),
  // the minimum that passes. The feature that bought the bytes is the new public /rmexchange/trade/$id route: its route
  // record and server-function stub in the entry, plus the feed's lazy stub. The card, its chart and its fetch are a
  // lazy chunk, and the page's head is built on the server. CI measured 937.8 KB; entry and brotli lines unchanged.
  // Loading-state audit, apps and games library (2026-12-04): critical path RAISED 960,400 -> 962,400 B raw for the same
  // route records as the entry line (OPT-01, named in the PR body); 937.6 KB on a plain `vite build`.
  // RMexcHange pages (2026-12-04): critical path RAISED 962,400 -> 962,700 B raw for the same five route records
  // (OPT-01, named in the PR body); CI measured 940.0 KB against 939.8 KB. Brotli stays under its line.
  // Loading-state audit, full-screen apps (2026-12-04): critical path RAISED 962,700 -> 966,400 B raw for the same route
  // records as the entry line (OPT-01, named in the PR body); 941.5 KB on a plain `vite build`.
  // RMH PMC redesign (2026-12-05): critical path RAISED 966,400 -> 970,700 B raw for the same route records as the entry
  // line (OPT-01, named in the PR body); 945.3 KB on a plain `vite build`.
  // Feeds in the world (2026-12-05): critical path RAISED 970,700 -> 972,800 B raw for the same bytes as the entry line
  // (OPT-01, named in the PR body); CI measured 944.8 KB (967,475 B). Brotli stays under its line.
  // RMH Datacenter hyperbaroque (2026-12-06): critical path RAISED 972,800 -> 976,900 B raw for the same /rmh-datacenter
  // route records as the entry line (OPT-01, named in the PR body); CI measured 953.0 KB (about 975,870 B).
  // MJify (2026-12-06): critical path RAISED 976,900 -> 978,300 B raw for the same bytes as the entry line (OPT-01
  // line, named in the PR body); a plain `vite build` measured 971,299 B on main at c42f8833 and 972,667 B on the
  // branch (+1,368).
  // RMH Cars, the Royal Mews (2026-12-06): critical path RAISED 978,300 -> 982,200 B raw for the same route records
  // as the entry line (OPT-01, named in the PR body); CI measured 958.2 KB (about 981,200 B) against 955.4 KB.
  // RMH Capital palazzo (2026-12-06): critical path RAISED 978,300 -> 981,800 B raw for the same route records as the
  // entry line (OPT-01, named in the PR body); CI measured 957.8 KB (about 980,787 B).
  // Both sites together (Cars +3,900 and Capital +3,500 on 978,300).
  // RMH Cars effects (2026-12-06): critical path RAISED 985,700 -> 986,700 B raw for the same bytes as the entry line
  // (OPT-01, named in the PR body); CI measured 962.7 KB (about 985,800 B).
  // RMH Elections hyperbaroque (2026-12-06): critical path RAISED 986,700 -> 991,300 B raw for the same /elections route
  // records as the entry line (OPT-01, named in the PR body); CI measured 967.1 KB (about 990,300 B).
  // RMH Ladder microsite (2026-12-07): critical path RAISED 991,300 -> 993,300 B raw for the same bytes as the entry line
  // (OPT-01, named in the PR body); a plain `vite build` measured 987,684 B on a main of 986,700 B (+2,000 B delta).
  // RMH Research academy (2026-12-06): critical path raw RAISED 991,300 -> 994,300 B (OPT-01, named in the PR body) for the
  // /rmh-research route records. CI measured 965.5 KB (about 988,700 B) on a main of 986,700 (+2,000 B); the line is main's value plus that and headroom.
  // RMH Elections effects (2026-12-07): critical path RAISED 991,300 -> 992,300 B raw for the same bytes as the entry line
  // (OPT-01, named in the PR body); an estimate.
  // RMH Deeplink (2026-12-06): critical path RAISED 994,300 -> 1,001,200 B raw for the same /deeplink route records as
  // the entry line (OPT-01, named in the PR body); main's value plus the site's +6,900 B delta.
  // RMH Fashion atelier (2026-12-07): critical path RAISED 991,300 -> 997,300 B raw for the same bytes as the entry
  // line (OPT-01, named in the PR body); a plain `vite build` measured 991,663 B (+4,963).
  // Rebar & Rutabaga banquet site (2026-12-07): critical path RAISED 991,300 -> 996,700 B raw for the same route records
  // as the entry line (OPT-01, named in the PR body); local build measured 995,680 B. Brotli stays within its budget.
  // RMH Deeplink effects (2026-12-06): critical path RAISED 999,200 -> 1,000,200 B raw for the same link (OPT-01, named in the PR body).
  // Combined venture merge (2026-12-07): critical path raw is main's 999,200 B (after RMH Deeplink) plus the deltas the lines above
  // state for RMH Research, RMH Fashion, RMH Rebar & Rutabaga and RMH Deeplink's effects: 1,014,600 B (OPT-01).
  // Adaptive Intelligence (2026-12-07): critical path RAISED 1,014,600 -> 1_028_800 B raw (+14,200) for the same route records and
  // effects wiring (OPT-01, named in the PR body).
  // RMH Ladder effects + merge (2026-12-07): critical path raw 1,017,600 B = main's 1,014,600 + 2,000 + 1,000, as the entry line (OPT-01).
  // RMH Research effects (2026-12-07): critical path RAISED 1,014,600 -> 1,015,600 B raw for the same links (OPT-01, named in the PR body).
  // Combined venture merge 2 (2026-12-07): critical path raw 1,032,800 B = main's 1,014,600 + 14,200 + 3,000 + 1,000, as the
  // entry line (OPT-01, named in the PR body).
  // Adaptive Intelligence chunk 2 (2026-12-07): critical path RAISED 1,032,800 -> 1,033,800 B raw, the same route-record links (OPT-01).
  // RMH Deeplink chunk 2 (2026-12-07): critical path raw RAISED 1,033,800 -> 1,036,800 B (+3,000), as the entry line above.
  // Same three merges (2026-12-07): critical path RAISED 1,036,800 -> 1,039,100 B raw for the same route records (OPT-01);
  // CI measured 1014.2 KB against 1012.5 KB.
  // RMHHomes chunks 1+2 (2026-12-07): critical path RAISED 1,039,100 -> 1,041,700 B raw (+2,600) for the same route
  // records (OPT-01); CI measured 1017.2 KB against 1014.7 KB.
  // WebP pictures (2026-12-07): critical path RAISED 1,041,700 -> 1,042,000 B raw (+300, OPT-01), as the entry line;
  // CI measured 1017.3 KB against 1017.3 KB.
  // RMH Elections chunk 3 (2026-12-07): critical path +1,900 B raw (measured alone against 1,039,100) for the same route-record links
  // (OPT-01). Measured 1,040,282 B.
  // Merged after the WebP raise (2026-12-07): critical path 1,042,000 + Elections' 1,900 = 1,043,900 B raw (OPT-01).
  // RMH Datacenter chunks 1-3 (2026-12-07): critical path RAISED 1,043,900 -> 1,046,200 B raw (+2,300, OPT-01); CI measured
  // 1021.5 KB against 1019.4 KB, the same route records.
  // RMH Research chunks 1-3 (2026-12-07): critical path RAISED 1,046,200 -> 1,048,100 B raw (+1,900, OPT-01); CI measured
  // 1023.4 KB against 1021.7 KB, the same route records.
  // Rebar & Rutabaga chunks 2-3 (2026-12-07): critical path RAISED 1,048,100 -> 1,050,000 B raw (+1,900, OPT-01); CI measured
  // 1025.0 KB against 1023.5 KB, the same route records, plus 300 B deploy headroom.
  // RMH Capital, One axis (2026-12-07): critical path +1,000 B raw (OPT-01); CI measured
  // 1023.8 KB against 1023.5 KB, the same preload-table bytes as the entry line.
  // Merged after Rebar & Rutabaga chunks 2-3 (2026-12-07): critical path 1,050,000 + RMH Capital's 1,000 = 1,051,000 B raw (OPT-01).
  // RMH Cars chunks 1-4 (2026-12-07): critical path RAISED 1,050,000 -> 1,052,000 B raw (+2,000, OPT-01): measured +1,709 B
  // for the same route modules, plus 300 B deploy headroom.
  // RMH Cars on CI (2026-12-07): critical path raw 1,052,000 -> 1,052,800 B (+800, OPT-01): measured 1027.4 KB against
  // 1027.3 KB, the same route modules, plus headroom.
  // RMH Cars merged after RMH Capital (2026-12-07): critical path 1,051,000 (Capital) + Cars' 2,800 = 1,053,800 B raw (OPT-01).
  // RMH Ladder chunk 2 (2026-12-07): critical path raw RAISED 1,046,200 -> 1,047,000 B (+800), the same route records (OPT-01).
  // RMH Ladder chunk 2 merged after RMH Cars (2026-12-07): critical path 1,053,800 + Ladder's 800 + 300 B headroom = 1,054,900 B raw (OPT-01).
  // RMH Ladder chunk 2 on CI (2026-12-07): critical path raw 1,054,900 -> 1,055,900 B (+1,000, OPT-01): CI measured 1030.4 KB against 1030.2 KB after #2136; same route records plus headroom.
  // RMH Deeplink chunk 3 (2026-12-07): critical path RAISED 1,043,900 -> 1,046,800 B raw (+2,900, OPT-01, named in the PR body)
  // for the same route records; measured 1021.4 KB.
  // RMH Deeplink (pi/deeplink-3 + lapis A/B) merged after RMH Ladder chunk 2 (2026-12-08): critical path 1,055,900 + Deeplink's 2,900 = 1,058,800 B raw (OPT-01, named in the PR body).
  // RMH Research sources (2026-12-14): critical path RAISED 1,058,800 -> 1,060,600 B raw (+1,800, OPT-01, named in the
  // PR body) for the same two route records; CI measured 1035.2 KB against 1034.0 KB. Brotli stays within its budget.
  // RMH Research concept-script redesign (2026-12-14): critical path RAISED 1,060,600 -> 1,063,300 B raw (+2,700,
  // OPT-01, named in the PR body) for the same route records; measured 1037.9 KB against 1035.7 KB.
  // RMH Research papers on a topic (2026-12-14): critical path RAISED 1,063,300 -> 1,064,600 B raw (+1,300, OPT-01,
  // named in the PR body) for the same route record; measured 1,064,029 B.
  // Orbit (2026-12-14): critical path RAISED 1,064,600 -> 1,065,700 B raw (+1,100, OPT-01, named in the PR body) for the
  // same bytes; CI measured 1040.3 KB against 1039.6 KB. Brotli stays within its budget (267.8 KB against 268.2 KB).
  // Orbit interface (2026-12-14): critical path RAISED 1,065,700 -> 1,067,900 B raw (+2,200, OPT-01, named in the PR
  // body) for the same bytes; measured 1042.1 KB against 1040.7 KB.
  // RMH Deadlock (2026-12-15): critical path RAISED 1,068,700 -> 1,073,100 B raw (+4,400, OPT-01, named in the PR body)
  // for the same entry bytes; measured 1,072,142 B locally.
  // RMH Deadlock stack page and Valve faces (2026-12-15): critical path RAISED 1,073,100 -> 1,074,100 B raw (+1,000,
  // OPT-01, named in the PR body) for the same entry bytes; measured 1047.9 KB locally.
  // RMH Deadlock game-wide tabs (2026-12-15): critical path RAISED 1,074,100 -> 1,078,300 B raw (+4,200, OPT-01, named
  // in the PR body) for the same entry bytes; measured 1051.9 KB locally.
  // RMH Deadlock members' builds and advisor (2026-12-15): critical path RAISED 1,078,300 -> 1,081,200 B raw (+2,900,
  // OPT-01, named in the PR body) for the same entry bytes; measured 1054.7 KB locally.
  // Rebar & Rutabaga maximalist redesign (2026-12-17): critical path RAISED 1,081,200 -> 1,083,500 B raw (+2,300,
  // OPT-01, named in the PR body) for the same entry bytes; CI measured 1057.8 KB.
  // RMH Research understood search (2026-12-17): critical path RAISED 1,083,500 -> 1,084,700 B raw (+1,200, OPT-01,
  // named in the PR body) for the same entry bytes; CI measured 1058.7 KB against 1058.1 KB.
  // RMH Research, one room (2026-12-18): critical path RAISED 1,084,700 -> 1,085,700 B raw (+1,000, OPT-01, named in
  // the PR body) for the same entry bytes; CI measured 1059.7 KB against 1059.3 KB.
  // Toolbox file tools and pinning (2026-12-18): critical path RAISED 1,085,700 -> 1,088,200 B raw (+2,500, OPT-01,
  // named in the PR body) for the same entry bytes; CI measured 1062.1 KB against 1060.3 KB.
  // Sidebar groups, Explore section views and the cropper (2026-12-18): critical path RAISED 1,088,200 -> 1,090,400 B
  // raw (+2,200, OPT-01, named in the PR body) for the same entry bytes; CI measured 1064.0 KB against 1062.7 KB.
  // Dependency upgrade (2026-12-22): criticalPathRaw RAISED 1,090,400 -> 1,094,900 B (+4,500, OPT-01, named in the PR body)
  // for the same bytes as entryRaw's note; measured 1,068.1 KB against 1,063.2 KB.
  // Steam store, library and store pages (2026-12-22): critical path RAISED 1,094,900 -> 1,097,900 B raw (+3,000, OPT-01,
  // named in the PR body) for the same entry bytes; a plain `vite build` measured 1071.0 KB against 1068.1 KB for main.
  // Toolbox social media downloader (2026-12-23): critical path RAISED 1,097,900 -> 1,100,100 B raw (+2,200, OPT-01,
  // named in the PR body) for the same entry bytes; CI measured 1073.4 KB against 1071.4 KB for main.
  // Bingo sets (2026-12-23): critical path RAISED 1,100,100 -> 1,100,900 B raw (+800, OPT-01, named in the PR body) for
  // the same route record; CI measured 1074.1 KB against 1074.3 KB, so it was within 200 B of the line.
  // Keelsong (2026-12-23): critical path RAISED 1,100,900 -> 1,102,400 B raw (+1,500, OPT-01, named in the PR body) for
  // the same entry bytes; CI measured 1075.6 KB against 1075.1 KB.
  // 2026-12-27: +1,000 B raw for the same route record as entryRaw's metadata editor note (OPT-01).
  // 2026-12-28: LOWERED 1,103,400 -> 1,065,500 B with entryRaw (heads in their page's chunk).
  // 2026-12-29: +1,000 B raw for the same bytes as entryRaw's PDF editor note (OPT-01); CI measured 1041.0 KB.
  // 2026-12-29: +2,500 B raw for the same bytes as entryRaw's note on worlds (OPT-01); measured 1043.3 KB locally.
  // 2026-12-30: +2,000 B raw for the same bytes as entryRaw's note on Industrial Messiah (OPT-01); measured 1045.5 KB.
  criticalPathRaw: 1_071_000, // 2026-12-14: +800 B raw for the same entry bytes as entryRaw's Neue Montreal note (OPT-01); CI measured 1043.3 KB against 1042.9 KB
  // Inbox icon toolbars (2026-11-25): critical path brotli RAISED 247,500 -> 248,000 B (OPT-01, named in the PR body). The
  // raw lines were raised for the same bytes in the previous change (the inbox icon buttons and the ghost-button bleed
  // class) but this one was left, and the deploy build measured 241.7 KB against 241.7 KB (+0.0%), about 100 B over,
  // where the PR build had measured 241.4 KB. No library or page component entered the entry.
  // /med My schools filter (2026-11-25): RAISED 248,000 -> 248,400 B (+0.4 KB, OPT-01, named in the PR body) for the
  // index and live URL parsers of `mine=` and `list=`; the filter itself and the saved-filter code load on demand.
  // Toolbox tools (2026-12-02): critical path brotli RAISED 248,400 -> 249,000 B (OPT-01, named in the PR body) for the
  // tool route records and catalog rows added over the last batches; CI measured 242.7 KB against 242.6 KB (+0.0%).
  // Toolbox web tools (2026-12-02): critical path brotli RAISED 249,000 -> 249,800 B for the same eight routes (OPT-01,
  // named in the PR body).
  // Flyover (Sprint 16, 2026-12-04): critical path brotli RAISED 249,800 -> 250,600 B (OPT-01, named in the PR body).
  // The feature that bought the bytes is Flyover, the 3D drawing the feed and long pages lie on, on by default: its
  // 655 B installer (since deleted, 2026-12-08), the event bridge it and Providers share (since deleted),
  // the setting's effect in Providers, its prefs helpers and storage key, and the pre-paint step that stamps
  // `data-flyover` before the first paint, about 2.1 KB raw. The engine and every drawing family are lazy chunks loaded
  // at idle; the site CSS is byte-identical to main's. CI measured 244.2 KB (about 250,060 B) against 243.9 KB; the
  // raw lines stay under theirs. The line keeps about 0.5 KB brotli of headroom, as the lines above did.
  // Flyover in CSS (2026-12-04): the engine, the event bridge and the drawing families were deleted; the installer now
  // imports one small scroll-timeline stylesheet (since deleted, 2026-12-08). The build measured 244.5 KB brotli.
  // Loading-state audit, full-screen apps (2026-12-04): RAISED 250,600 -> 251,200 B (OPT-01, named in the PR body) for
  // the same /med and RMHCharacters route records as the raw lines; CI measured 244.7 KB against 244.7 KB (+0.0%).
  // RMH PMC redesign (2026-12-05): RAISED 251,200 -> 251,900 B (OPT-01, named in the PR body) for the same /rmh-pmc route
  // records; 245.1 KB on a plain `vite build`, which leaves CI's usual margin no room under the old line.
  // RMH Datacenter hyperbaroque (2026-12-06): RAISED 251,900 -> 253,500 B (OPT-01, named in the PR body) for the same
  // /rmh-datacenter route records as the raw lines; CI measured 246.8 KB (about 252,720 B) against 246.0 KB.
  // MJify (2026-12-06): RAISED 253,500 -> 254,000 B (OPT-01 line, named in the PR body) for the same catalog card
  // and route record as the raw lines; a plain `vite build` measured 251,343 B on main at c42f8833 and 251,841 B on
  // the branch (+498).
  // RMH Cars, the Royal Mews (2026-12-06): RAISED 254,000 -> 255,500 B (OPT-01, named in the PR body) for the same
  // route records as the raw lines; CI measured 248.5 KB (about 254,460 B) against 248.0 KB.
  // RMH Elections hyperbaroque (2026-12-06): RAISED 255,500 -> 257,300 B (OPT-01, named in the PR body) for the same
  // /elections route records as the raw lines; CI measured 250.5 KB (about 256,500 B).
  // RMH Ladder microsite (2026-12-07): RAISED 257,300 -> 257,900 B (OPT-01, named in the PR body); a plain `vite build`
  // measured 255,626 B on a main of 255,500 B (+600 B delta).
  // RMH Research academy (2026-12-06): critical path brotli RAISED 257,300 -> 258,300 B (OPT-01, named in the PR body) for the
  // /rmh-research route records. CI measured 249.9 KB (about 255,900 B) on a main of 255,500 (+400 B); the line is main's value plus that and headroom.
  // RMH Elections effects (2026-12-07): RAISED 257,300 -> 257,600 B (OPT-01, named in the PR body) for the same bytes as the
  // raw lines; an estimate.
  // RMH Deeplink (2026-12-06): critical path brotli RAISED 258,300 -> 260,500 B for the same /deeplink route records
  // (OPT-01, named in the PR body); main's value plus the site's +2,200 B delta.
  // RMH Fashion atelier (2026-12-07): RAISED 257,300 -> 258,800 B (OPT-01, named in the PR body) for the same route
  // records as the raw lines; a plain `vite build` measured 256,440 B (+940).
  // RMH Rebar & Rutabaga (2026-12-07): RAISED 257,300 -> 258,300 B (OPT-01, named in the PR body) for the same
  // /rebar-rutabaga route records as the raw lines; CI measured 251.3 KB (about 257,330 B), just over main's line.
  // RMH Deeplink effects (2026-12-06): critical path brotli RAISED 259,800 -> 260,100 B for the same link (OPT-01, named in the PR body).
  // Combined venture merge (2026-12-07): critical path brotli is main's 259,800 B (after RMH Deeplink) plus the deltas the lines above
  // state for RMH Research, RMH Fashion, RMH Rebar & Rutabaga and RMH Deeplink's effects: 263,600 B (OPT-01).
  // Adaptive Intelligence (2026-12-07): brotli RAISED 263,600 -> 267_400 B (+3,800) for the same bytes (OPT-01, named in the PR body).
  // RMH Ladder effects + merge (2026-12-07): critical path brotli 264,500 B = main's 263,600 + 600 + 300 (OPT-01).
  // RMH Research effects (2026-12-07): critical path brotli RAISED 263,600 -> 263,900 B for the same links (OPT-01, named in the PR body).
  // Combined venture merge 2 (2026-12-07): critical path brotli 268,600 B = main's 263,600 + 3,800 + 900 + 300 (OPT-01, named in the PR body).
  // RMH Elections chunks 1-3 (2026-12-07): critical path brotli RAISED 268,600 -> 269,200 B (+600, OPT-01, named in the PR
  // body). CI measured 262.7 KB against 262.3 KB: the Elections route-record links plus main's WebP and Homes route records.
  // RMH Datacenter chunks 1-3 (2026-12-07): critical path brotli RAISED 269,200 -> 269,800 B (+600, OPT-01); CI measured
  // 263.4 KB against 262.9 KB, the same route records.
  // RMH Research chunks 1-3 (2026-12-07): critical path brotli RAISED 269,800 -> 270,200 B (+400, OPT-01); CI measured
  // 263.8 KB against 263.5 KB, the same route records.
  // Deploy build fix (2026-12-07): critical path brotli RAISED 270,200 -> 270,600 B (+400, OPT-01, named in the PR body).
  // The image build on main measured 263.9 KB against the 263.9 KB budget after #2128 and #2130 (a few bytes over:
  // the PR job had measured 263.8 KB for the same Research route records), so the deploy failed by bytes.
  // Rebar & Rutabaga chunks 2-3 (2026-12-07): critical path brotli RAISED 270,600 -> 270,900 B (+300, OPT-01): CI measured
  // 264.1 KB against 264.3 KB, inside the line by about 200 B; the deploy build measures a little higher.
  // RMH Capital, One axis (2026-12-07): critical path brotli RAISED 270,900 -> 271,200 B (+300, OPT-01, named in the PR
  // body). Before Rebar's merge CI measured this branch at 264.1 KB (PR job) and 264.2 KB (image build) on a main of
  // 263.9 KB: the same preload-table bytes as the raw lines, on top of Rebar's 264.1 KB.
  // RMH Cars chunks 1-4 (2026-12-07): critical path brotli RAISED 270,900 -> 271,500 B (+600, OPT-01): the same five route
  // modules' head() records (about +400 B compressed, as Rebar's similar set measured) plus deploy headroom.
  // RMH Cars on CI (2026-12-07): critical path brotli 271,500 -> 271,900 B (+400, OPT-01): the image build measured
  // 265.1 KB against 265.1 KB.
  // RMH Cars merged after RMH Capital (2026-12-07): critical path brotli 271,200 (Capital) + Cars' 1,000 = 272,200 B (OPT-01).
  // RMH Ladder chunk 2 (2026-12-07): critical path brotli RAISED 269,800 -> 269_900 B (+100), the same route records (OPT-01, named in the PR body).
  // RMH Ladder chunk 2 merged after RMH Cars (2026-12-07): critical path brotli 272,200 + Ladder's 100 + 300 B headroom (the image build measures higher) = 272,600 B (OPT-01).
  // RMH Deeplink chunk 3 (2026-12-07): critical path brotli RAISED 269,200 -> 269_800 B (+600, OPT-01, named in the PR body) for the same
  // route records; measured 263.1 KB.
  // RMH Deeplink (pi/deeplink-3 + lapis A/B) merged after RMH Ladder chunk 2 (2026-12-08): critical path brotli 272,600 + Deeplink's 600 = 273,200 B (OPT-01, named in the PR body).
  // RMH Research concept-script redesign (2026-12-14): critical path brotli RAISED 273,200 -> 273,900 B (+700, OPT-01,
  // named in the PR body) for the same route records; measured 267.1 KB against 266.8 KB, plus headroom.
  // RMH Research library map (2026-12-14): critical path brotli RAISED 273,900 -> 274,300 B (+400, OPT-01, named in the
  // PR body). CI's image build measured 267.5 KB against 267.5 KB, about 300 B above a local build: the library route's
  // third view (`map`) in lib/rmh-research/params.ts, on a main that had about 100 B left. The map itself is a route chunk.
  // RMH Research papers on a topic (2026-12-14): critical path brotli RAISED 274,300 -> 274,600 B (+300, OPT-01, named
  // in the PR body) for the /rmh-research/topics route record; a local build measured 273,806 B, and CI's image build
  // measures about 300 B above that.
  // Orbit interface (2026-12-14): critical path brotli RAISED 274,600 -> 275,200 B (+600, OPT-01, named in the PR body)
  // for the same bytes; measured 268.3 KB against 268.2 KB.
  // 2026-12-14 (Neue Montreal default): RAISED 275,200 -> 275,500 B (OPT-01, named in the PR body). The face's catalogue
  // entry and URLs in the entry; CI measured 268.8 KB against 268.8 KB, a few bytes over, after the library loader's
  // reading helpers had already been moved off the path (-2.4 KB).
  // RMH Deadlock (2026-12-15): critical path brotli RAISED 275,500 -> 276,500 B (+1,000, OPT-01, named in the PR body)
  // for the same route records; measured 275,872 B locally, and CI read about 200 B above that.
  // RMH Deadlock stack page and Valve faces (2026-12-15): critical path brotli RAISED 276,500 -> 276,900 B (+400,
  // OPT-01, named in the PR body) for the same bytes as entryRaw's note; measured 270.0 KB against 270.0 KB locally.
  // RMH Deadlock game-wide tabs (2026-12-15): critical path brotli RAISED 276,900 -> 277,500 B (+600, OPT-01, named in
  // the PR body) for the same bytes as entryRaw's note; measured 270.6 KB locally, which CI reads about 200 B higher.
  // RMH Deadlock members' builds and advisor (2026-12-15): critical path brotli RAISED 277,500 -> 278,200 B (+700,
  // OPT-01, named in the PR body) for the same bytes as entryRaw's note; measured 271.2 KB locally.
  // Rebar & Rutabaga maximalist redesign (2026-12-17): critical path brotli RAISED 278,200 -> 279,000 B (+800, OPT-01,
  // named in the PR body) for the same bytes as entryRaw's note; CI measured 272.3 KB.
  // RMH Research, one room (2026-12-18): critical path brotli RAISED 279,000 -> 279,300 B (+300, OPT-01, named in the
  // PR body) for the same entry bytes as entryRaw's note; CI measured 272.5 KB against 272.5 KB, over by under 100 B.
  // Toolbox file tools and pinning (2026-12-18): critical path brotli RAISED 279,300 -> 279,900 B (+600, OPT-01, named
  // in the PR body) for the same entry bytes as entryRaw's note; CI measured 273.0 KB against 272.8 KB.
  // Sidebar groups, Explore section views and the cropper (2026-12-18): critical path brotli RAISED 279,900 -> 280,600 B
  // (+700, OPT-01, named in the PR body) for the same entry bytes as entryRaw's note; CI measured 273.6 KB against
  // 273.3 KB.
  // Dependency upgrade (2026-12-22): criticalPathBrotli RAISED 280,600 -> 281,700 B (+1,100, OPT-01, named in the PR body)
  // for the same bytes as entryRaw's note; measured 274.3 KB against 273.2 KB locally, and CI reads up to 300 B higher.
  // Steam store, library and store pages (2026-12-22): critical path brotli RAISED 281,700 -> 282,300 B (+600, OPT-01, named
  // in the PR body) for the same entry bytes; a plain `vite build` measured 275.1 KB, on the old line.
  // Bingo sets (2026-12-23): critical path RAISED 282,300 -> 282,700 B brotli (+400, OPT-01, named in the PR body) for the
  // same route record; CI measured 275.7 KB, tens of bytes over.
  // 2026-12-27: +0.3 KB brotli for the /tools/metadata route record (OPT-01, named in the PR body).
  // 2026-12-28: LOWERED 283,000 -> 252,400 B with entryRaw; measured 251,494 B locally, and CI reads up to 300 B higher.
  // 2026-12-29: +600 B brotli for the same bytes as entryRaw's note on worlds (OPT-01); measured 246.7 KB locally.
  // 2026-12-30: +500 B brotli for the same bytes as entryRaw's note on Industrial Messiah (OPT-01); measured 247.0 KB
  // locally, and CI reads up to 300 B higher.
  criticalPathBrotli: 253_500, // 2026-11-23: +~0.7 KB brotli (achievement catalog, icon and device registries) from the Vault games' move into the library; OPT-01, named in the PR body
};

/**
 * ── Islands (redesign audit B1) ──────────────────────────────────────────
 *
 * An island (`features/<id>/island.tsx`, built by `vite.islands.config.ts` into
 * `dist-islands/`) is a whole page's first load on its own: its entry chunk, the
 * chunks that entry imports statically, and its one stylesheet. None of it is in
 * the site's critical path above, so each island carries its own line here, and
 * an island WITHOUT a line fails the gate (a new island is a deliberate budget).
 *
 * **2026-11-10 — void-breaker, the first island.** Measured on the build that
 * moved it (the island's whole JS is one chunk: React, three.js, the game):
 * JS 1,312,047 B raw / 304,265 B brotli, CSS 210,376 B raw / 27,303 B brotli.
 * Before the move the same page loaded 2,507,212 B of JS (194 files) and the
 * 503,615 B app-tier sheet. Budgets are measured + 3.5% (the critical path's
 * original headroom).
 *
 * **2026-11-10 — nightrail, vega, signal-forge.** Three more islands, measured on
 * the build that moved them (JS = the entry's static closure):
 *   nightrail     JS 1,125,335 B raw / 268,397 B brotli (10 files), CSS 203,768 / 26,550
 *   signal-forge  JS   616,357 B raw / 163,972 B brotli  (9 files), CSS 199,733 / 26,309
 *   vega          JS   454,958 B raw / 129,568 B brotli (11 files), CSS 185,341 / 24,433
 * With four entries in one island build, rolldown now splits what they share into
 * shared chunks (React + the island providers in one, three.js + the shared game
 * UI that nightrail and void-breaker both use in another), so a player moving
 * between islands keeps them cached. That re-split void-breaker's single chunk
 * into 16 files: the same code (1,312,047 → 1,317,286 B raw, +0.4% of chunk
 * boundaries) but 304,653 → 316,522 B brotli (+3.9%), because each file is
 * compressed on its own. Its JS line is re-measured + 3.5% for that reason alone
 * (no game code changed; `codeSplitting.minSize` and a React group were tried and
 * moved it by < 0.2%).
 */
export const ISLAND_BUDGETS: Readonly<Record<string, { jsBrotli: number; cssBrotli: number }>> = {
  // Steel phase 6: re-measured + 3%.
  // Third-pass audit RT1 (2026-11-12): an island's toaster now loads on its first toast too, so sonner left every
  // island's first load. JS re-measured + 3%: nightrail 257,072, signal-forge 151,112, vega 117,079,
  // void-breaker 304,606 B brotli. CSS unchanged.
  // 2026-11-25 (Steel K3): the flush ghost-button rules in steel-surfaces.css reach every island. CSS re-measured + 2.5%.
  // 2026-12-09 (motion follow-ups): nightrail CSS RAISED 20,700 -> 20,800 B (OPT-01 line). The Still rule for dialogs,
  // scrims, sheets and menus (page-motion.css) reaches every island; nightrail had the least headroom (+0.1%).
  // 2026-12-14 (Orbit): nightrail CSS RAISED 20,800 -> 21,000 and cursed-logic CSS 21,100 -> 21,300 B brotli (OPT-01,
  // named in the PR body). The site tokens and the shared controls every island loads gained Orbit's depth, edge and
  // card tokens and the button sheen; CI measured nightrail 20.3 KB at its line and cursed-logic 20.7 KB against 20.6 KB.
  // 2026-12-14 (Neue Montreal default): nightrail CSS 21,000 -> 21,400, cursed-logic 21,300 -> 21,600, signal-forge
  // 21,300 -> 21,500 and void-breaker 22,000 -> 22,200 B brotli (OPT-01, named in the PR body). The default face's ten
  // @font-face rules (siteCssBrotli's note) ride every island built from the site sheet; CI measured each 0.0 to 0.7%
  // over its line.
  nightrail: { jsBrotli: 264_800, cssBrotli: 21_400 },
  // 2026-11-23: the Vault games joined the library (listed, own namespaces, the `/secret` frame gone,
  // a session hook mounted in each). Re-measured + 3%: cursed-logic (a new island) JS 125,440 / CSS
  // 19,471 B brotli; signal-forge CSS 19,958 and vega CSS 18,389 B brotli (JS unchanged). To be
  // re-measured when the per-game rework lands (docs/superpowers/plans/2026-11-23-vault-games-migration.md).
  'cursed-logic': { jsBrotli: 136_300, cssBrotli: 21_600 }, // after the rework: JS 132,303 / CSS 20,463 B brotli (+3%)
  // 2026-12-14 (pill books, pastel globe): signal-forge CSS RAISED 21,100 -> 21,300 and void-breaker CSS
  // 21,800 -> 22,000 B brotli (OPT-01, named in the PR body). The site tokens every island loads gained the pastel
  // group (`--pastel-*`, tokens-themes.css) that the library's books, the globe's dots and the home stations draw with;
  // CI measured both at +0.1% over their lines.
  'signal-forge': { jsBrotli: 155_650, cssBrotli: 21_500 },
  vega: { jsBrotli: 124_800, cssBrotli: 18_900 }, // after the rework: JS 121,139 / CSS 17,6xx B brotli (+3%)
  // 2026-12-14 (Explore nebula): void-breaker CSS RAISED 21,700 -> 21,800 B brotli (OPT-01, named in the PR body). The
  // site tokens every island loads gained the nebula's scoped colour group (`--nebula-*`, tokens-themes.css: space is
  // the same in every theme, so its colours are domain-fixed); CI measured 21.3 KB against 21.2 KB.
  'void-breaker': { jsBrotli: 313_750, cssBrotli: 22_200 },
  // 2026-12-23: Keelsong, a new island (three.js, the hub's socket client and the game). Measured + 3%: JS 273,639 / CSS
  // 20,057 B brotli.
  keelsong: { jsBrotli: 281_900, cssBrotli: 20_700 },
};

const ISLANDS_DIR = path.join(ROOT, 'dist-islands');

/**
 * Brotli size of a file, compressed once and on libuv's thread pool.
 *
 * The islands' static closures share chunks, and every closure used to compress each of its files again, serially,
 * at quality 11 on the main thread, so the script took about 11 s (measured locally on 4 cores, 2026-12-09). A
 * file's brotli size does not depend on which closure counts it, so each (reader, file) pair is compressed once,
 * and the compressions run in parallel: 4 to 6 s on the same build, with byte-for-byte the same report (`--json`
 * included), since the input bytes and the default parameters (quality 11) are unchanged.
 */
const brotliSizes = new Map<string, Promise<number>>();
function brotliSize(key: string, read: () => Buffer): Promise<number> {
  let size = brotliSizes.get(key);
  if (size === undefined) {
    const input = read();
    size = new Promise<number>((resolve, reject) =>
      brotliCompress(input, (error, out) => (error ? reject(error) : resolve(out.length))),
    );
    brotliSizes.set(key, size);
  }
  return size;
}
/** A chunk's shipped bytes (sourceMappingURL stripped, see readChunk), brotli. */
const chunkBrotli = (outDir: string, relFile: string) =>
  brotliSize(`chunk:${path.join(outDir, relFile)}`, () => readChunk(outDir, relFile));
/** A file's bytes as they are, brotli. */
const fileBrotli = (file: string) => brotliSize(`file:${file}`, () => readFileSync(file));
const sum = (sizes: number[]) => sizes.reduce((n, size) => n + size, 0);

/** Each built island's first-load JS (static closure of its entry) and CSS, brotli. */
async function measureIslands(): Promise<
  Array<{
    id: string;
    jsBrotli: number;
    cssBrotli: number;
    files: number;
  }>
> {
  const manifestPath = path.join(ISLANDS_DIR, '.vite', 'manifest.json');
  if (!existsSync(manifestPath)) return [];
  const manifest = JSON.parse(readFileSync(manifestPath, 'utf8')) as Record<
    string,
    { file: string; isEntry?: boolean; src?: string; css?: string[] }
  >;
  const pending: Array<Promise<{ id: string; jsBrotli: number; cssBrotli: number; files: number }>> = [];
  for (const [key, chunk] of Object.entries(manifest)) {
    const id = /^features\/([^/]+)\/island\.tsx$/.exec(key)?.[1];
    if (!chunk.isEntry || !id) continue;
    const { files } = staticClosure(ISLANDS_DIR, chunk.file);
    pending.push(
      Promise.all([
        Promise.all(files.map((f) => chunkBrotli(ISLANDS_DIR, f))),
        Promise.all((chunk.css ?? []).map((f) => fileBrotli(path.join(ISLANDS_DIR, f)))),
      ]).then(([js, css]) => ({ id, jsBrotli: sum(js), cssBrotli: sum(css), files: files.length })),
    );
  }
  const out = await Promise.all(pending);
  return out.sort((a, b) => a.id.localeCompare(b.id));
}

/**
 * A build carrying `--sourcemap` (which the entry-composition guard needs)
 * appends a `//# sourceMappingURL=` line to every chunk. Those bytes are a
 * build-flag artifact, not shipped weight, so they are stripped before
 * measuring — that keeps the numbers identical whether or not the build that
 * produced `.output/` emitted maps.
 */
const SOURCE_MAPPING_URL = /\n?\/\/# sourceMappingURL=.*[ \t]*$/;

/** Static `import "x"` — the trailing quote is what excludes `import("x")`. */
const STATIC_BARE_IMPORT = /\bimport\s*["']([^"']+)["']/g;
/** Static `import ... from "x"` and `export ... from "x"`. */
const STATIC_FROM_IMPORT = /\bfrom\s*["']([^"']+)["']/g;

export function readChunk(outDir: string, relFile: string): Buffer {
  const text = readFileSync(path.join(outDir, relFile), 'utf8').replace(SOURCE_MAPPING_URL, '');
  return Buffer.from(text, 'utf8');
}

/**
 * Static import specifiers of one emitted chunk, resolved to output-relative
 * paths. Specifiers that are not relative, or that do not resolve to a file
 * that exists, are dropped — which is what makes the regex scan safe. Verified
 * 2026-08-05 across all 1,574 emitted assets: of 6,640 `from "…"` matches only
 * a handful sit inside string literals (`from "srgb-linear"`, `from "${e}"`,
 * `{from:N()}`), and every one of them fails both filters.
 */
export function staticImportsOf(outDir: string, relFile: string): Set<string> {
  const src = readFileSync(path.join(outDir, relFile), 'utf8');
  const dir = path.posix.dirname(relFile);
  const found = new Set<string>();
  for (const re of [STATIC_BARE_IMPORT, STATIC_FROM_IMPORT]) {
    re.lastIndex = 0;
    let match: RegExpExecArray | null;
    while ((match = re.exec(src)) !== null) {
      const spec = match[1];
      if (!spec.startsWith('.')) continue;
      const rel = path.posix.normalize(path.posix.join(dir, spec));
      if (existsSync(path.join(outDir, rel))) found.add(rel);
    }
  }
  return found;
}

/**
 * Transitive static closure of `entry`, plus the chunk-level import chain that
 * reached each member (used by the composition guard to explain a failure).
 */
export function staticClosure(
  outDir: string,
  entry: string,
): { files: string[]; reachedFrom: Map<string, string> } {
  const seen = new Set([entry]);
  const reachedFrom = new Map<string, string>();
  const queue = [entry];
  while (queue.length > 0) {
    const current = queue.shift() as string;
    for (const dep of staticImportsOf(outDir, current)) {
      if (seen.has(dep)) continue;
      seen.add(dep);
      reachedFrom.set(dep, current);
      queue.push(dep);
    }
  }
  return { files: [...seen], reachedFrom };
}

function walkFiles(dir: string): string[] {
  if (!existsSync(dir)) return [];
  const out: string[] = [];
  for (const ent of readdirSync(dir, { withFileTypes: true })) {
    const full = path.join(dir, ent.name);
    if (ent.isDirectory()) out.push(...walkFiles(full));
    else out.push(full);
  }
  return out;
}

type ViteManifestEntry = { file?: string; isEntry?: boolean };

/** A Vite client manifest, if this build ever emits one (it does not today). */
function findViteEntry(outDir: string): string | null {
  for (const candidate of walkFiles(outDir).filter((f) => f.endsWith('manifest.json'))) {
    try {
      const parsed = JSON.parse(readFileSync(candidate, 'utf8')) as Record<
        string,
        ViteManifestEntry
      >;
      const entry = Object.values(parsed).find((v) => v && v.isEntry && v.file);
      if (entry?.file && existsSync(path.join(outDir, entry.file))) return entry.file;
    } catch {
      /* not a Vite manifest — keep looking */
    }
  }
  return null;
}

type TanStackRoute = { preloads?: string[]; scripts?: Array<{ attrs?: { src?: string } }> };

/**
 * TanStack Start's generated server manifest is the authoritative entry
 * pointer in this build. `routes.__root__.scripts[0].attrs.src` is the module
 * script the document actually loads.
 */
async function findTanStackEntry(outDir: string): Promise<string | null> {
  const serverDir = path.join(ROOT, '.output', 'server');
  const candidates = walkFiles(serverDir).filter(
    (f) => path.basename(f).startsWith('_tanstack-start-manifest') && f.endsWith('.mjs'),
  );
  for (const candidate of candidates) {
    try {
      const mod = (await import(pathToFileURL(candidate).href)) as {
        tsrStartManifest?: () => { routes?: Record<string, TanStackRoute> };
      };
      const root = mod.tsrStartManifest?.().routes?.__root__;
      if (!root) continue;
      const src =
        (root.scripts ?? []).map((s) => s.attrs?.src).find((s) => s?.endsWith('.js')) ??
        (root.preloads ?? []).find((p) => p.endsWith('.js'));
      if (!src) continue;
      const rel = src.replace(/^\/+/, '');
      if (existsSync(path.join(outDir, rel))) return rel;
    } catch {
      /* not a usable Start manifest — keep looking */
    }
  }
  return null;
}

export async function findClientEntry(outDir: string): Promise<string> {
  const entry = findViteEntry(outDir) ?? (await findTanStackEntry(outDir));
  if (!entry) {
    throw new Error(
      'no client entry found. Looked for a Vite manifest under .output/public and for ' +
        '.output/server/_tanstack-start-manifest_v-*.mjs. Run `pnpm run build:frontend` first.',
    );
  }
  return entry;
}

function kb(bytes: number): string {
  return `${(bytes / 1024).toFixed(1)} KB`;
}

async function main(): Promise<number> {
  if (!existsSync(OUT_DIR)) {
    console.error(
      `check-bundle-budget: no ${path.relative(ROOT, OUT_DIR)} — run \`pnpm run build:frontend\` first.`,
    );
    return 1;
  }

  const entry = await findClientEntry(OUT_DIR);
  const { files } = staticClosure(OUT_DIR, entry);

  // Started before the critical path's sizes are awaited, so the islands compress on the same thread pool.
  const islandsMeasured = measureIslands();
  let raw = 0;
  for (const file of files) raw += readChunk(OUT_DIR, file).length;
  const brotli = sum(await Promise.all(files.map((file) => chunkBrotli(OUT_DIR, file))));
  const entryRaw = readChunk(OUT_DIR, entry).length;
  const siteSheets = readdirSync(path.join(OUT_DIR, 'assets')).filter((file) =>
    /^site-tier-[\w-]+\.css$/.test(file),
  );
  if (siteSheets.length !== 1)
    throw new Error('Expected exactly one render-blocking site stylesheet');
  const siteCssBrotli = await fileBrotli(path.join(OUT_DIR, 'assets', siteSheets[0]));

  const rows: Array<[string, number, number]> = [
    ['entry, raw', entryRaw, BUDGETS.entryRaw],
    ['critical path, raw', raw, BUDGETS.criticalPathRaw],
    ['critical path, brotli', brotli, BUDGETS.criticalPathBrotli],
    ['site CSS, brotli', siteCssBrotli, BUDGETS.siteCssBrotli],
  ];

  if (process.argv.includes('--json')) {
    console.log(
      JSON.stringify(
        {
          entry,
          chunks: files.length,
          entryRaw,
          criticalPathRaw: raw,
          criticalPathBrotli: brotli,
          siteCssBrotli,
          budgets: BUDGETS,
        },
        null,
        2,
      ),
    );
  }

  for (const island of await islandsMeasured) {
    const budget = ISLAND_BUDGETS[island.id];
    if (!budget) {
      rows.push([`island ${island.id}: NO BUDGET`, island.jsBrotli, 0]);
      continue;
    }
    rows.push([`island ${island.id} JS, br`, island.jsBrotli, budget.jsBrotli]);
    rows.push([`island ${island.id} CSS, br`, island.cssBrotli, budget.cssBrotli]);
  }

  let failed = false;
  console.log('\n  bundle budget — transitive STATIC closure of the client entry');
  console.log('  ──────────────────────────────────────────────────────────────');
  for (const [label, actual, budget] of rows) {
    const ok = actual <= budget;
    if (!ok) failed = true;
    const delta = (actual / budget - 1) * 100;
    const sign = delta >= 0 ? '+' : '';
    console.log(
      `  [${ok ? 'ok  ' : 'FAIL'}] ${label.padEnd(22)} ${kb(actual).padStart(10)}` +
        ` / ${kb(budget).padStart(10)} budget (${sign}${delta.toFixed(1)}%)`,
    );
  }
  console.log('  ──────────────────────────────────────────────────────────────');
  console.log(`  entry: ${entry}`);
  console.log(`  chunks on the critical path: ${files.length}\n`);

  if (failed) {
    console.error(
      'check-bundle-budget: FAIL — the critical path is over budget.\n' +
        '  The critical path is what every page must download and parse before it can\n' +
        '  hydrate, so this is a per-page cost on every route of the site.\n' +
        '  Usual cause: a module the shell reaches (__root.tsx / Providers.tsx /\n' +
        '  _site.tsx, or anything a route module touches at TOP LEVEL) started\n' +
        '  importing a library it only needs lazily. `routeTree.gen.ts` imports all\n' +
        '  739 route modules statically, so a top-level import in ANY route module\n' +
        '  lands on every page. See docs/archive/2026/performance-audit-2026-08-04.md.\n' +
        '  Run `pnpm run check:entry-composition` to see which packages are in there.\n' +
        '  Raising a budget requires a PR-body line naming the feature that bought\n' +
        '  the bytes (OPT-01).',
    );
    return 1;
  }
  return 0;
}

/** Only run the CLI when invoked directly — the guard imports the helpers above. */
const invokedDirectly =
  process.argv[1] !== undefined &&
  import.meta.url === pathToFileURL(path.resolve(process.argv[1])).href;

if (invokedDirectly) {
  main()
    .then((code) => process.exit(code))
    .catch((error: unknown) => {
      console.error(
        `check-bundle-budget: ${error instanceof Error ? error.message : String(error)}`,
      );
      process.exit(1);
    });
}

export { BUDGETS };
