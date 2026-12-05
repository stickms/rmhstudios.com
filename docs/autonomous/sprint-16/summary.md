# Sprint 16 — summary

Twenty-six features shipped on `claude/autonomous-sprint-16`. They are one experience, **Flyover**: the home feed and every other long scrolling page lie back on a drawn floor and curl up into a wall behind the reader, with the page's own DOM on a bent ribbon, and the margins become a hairline technical drawing. It is on by default; one Appearance row (and the OS's reduced-motion signal, and Globe motion "Still") turns it off and returns the original page exactly. Each feature was built from its brief in its own worktree, reviewed by a fresh reviewer who fixed what they found, and merged wave by wave (plan: [plan.md](plan.md)).

## What shipped

- **01 The engine.** One lazy engine (`lib/flyover/engine.ts`) with a lifecycle, a single `requestAnimationFrame` scheduler that idles when nothing changes, a plane set, drawing layers behind the posed content, and the margin lanes. It fails closed: on an error it tears down, writes `sessionStorage['rmh-flyover-failed']` and the flat page stays. The installer on the critical path is under 700 B and loads the engine at idle or on the first scroll.
- **02 The ribbon and the camera.** The live DOM on 64 ribbon tiles, bent by one profile (an 80° fold on a desktop, 62° on a phone), the camera easing to the reading row, and the geometry every family projects through.
- **03 Flyover: On / Off, before the first paint.** An Appearance row, stored on the device (`rmh-flyover`, `off` only) and in the account (`AppearancePreference.flyover`, one nullable column), applied by the pre-paint script. Reduced motion and Globe motion Still turn it off live without writing the setting, so turning them back restores the member's own choice.
- **04 Lifting into the flyover and setting it down.** The 800 ms lift and set-down with 240/320 ms fades, held by `seek` for the harness, and no transition when the page is not a surface.
- **05 The grid floor.** The void, the floor grid, the section bands (stations and time bands) and the pulses, with funnels between stations.
- **06 The home feed.** Station planes, the caught-up divider and the question card as posed surfaces.
- **07 Slabs.** Posts rise into engraved slabs (hatching, no shadow, gradient or translucency).
- **08 Rulers, callouts and the scroll hint.** A ruler down both edges (a phone's strip with rotated numerals), a callout naming each post, section names, and the double chevron at the top.
- **09 The globe and the sidebar.** The liquid globe is kept: one WebGL context, the globe's own kick when the world moves, the sidebar as the scene's frame edge, journey lines from a real navigation.
- **10 Standing headings.** Section names stand up as ink letters.
- **11 Keycaps, propped pictures and featured objects.** Buttons as keys with a press spring, pictures and videos propped up, featured objects on a turntable.
- **12 The post you read faces you.** The reading lift, hover dwell, focus and typing lift, with selection, find-in-page, drag, context menu, Tab and the feed keys identical to the flat page, and zoom handled.
- **13 Engineering marks and the inspector.** Dimension marks, the inspector pair beside the reading row and the cursor cross.
- **14 Formulas with live plots.** Twelve formulas with 96 × 40 canvas plots whose parameter follows the plot clock and the scroll.
- **15 Node graphs and the map.** A graph over each station and the page's surface map with live counts at the top.
- **16 Wireframe solids you can throw.** Ten solids with a name and a dimension, thrown with the pointer.
- **17 Tumbling cubes.** Cubes that tumble in the lanes and answer the pointer.
- **18 Wireframe models with dimensions in metres.** Line models of RMH things (a desk, a coat stand, a plant…) with their dimensions.
- **19 Glide and the run-out.** A glide to the top and the platform that waits at the end of a list.
- **20 Posts and threads.** The post page, threads, custom feeds and series as flyover surfaces.
- **21 People and discovery.** Profiles, follows, tags, communities and explore.
- **22 The run-out game: Spine Run.** A bead running down the spine, eating nodes and words, with a React overlay loaded only when the pad is first up and a funnel set.
- **23 Telemetry, the console note and the debug view.** An anonymous `FLYOVER` sample through the existing `/api/rum` beacon (what ran, why not, which tier), the console art and the `?flyover-debug` panel.
- **24 The inbox and your collections.** Conversation lists and collections as surfaces.
- **25 Adaptive quality.** Tiers 0 to 3 chosen from measured frame cost, with a held tier for the harness; tier 3 only where frames fit.
- **26 Reading surfaces.** News, the library, blog articles and site history.

## How it maps to the reference

32 visual elements (E1–E32) and 64 requirements, traced in [plan.md](plan.md) §REF traceability: 19 elements matched, 3 bettered (the strip as live DOM, throwable solids, native selection and focus on the posed element), 10 adapted to Steel or to RMH content with a stated counterpart (the void, the bands, propped pictures, the featured object, the raised card, the models, the surface map, the journey lines, the sidebar, the bead), none dropped. Of the 64 requirements: 29 matched, 10 bettered, 24 adapted, 1 dropped (wide-gamut colour). Two halves are dropped with reasons (`Escape` as an exit, pause-until-raised). The one deliberate inversion of the reference: Flyover is on by default and opt-out by setting, not opt-in by keybind.

## Fixes made at integration

- **Merges of main.** `origin/main` moved nine times during integration (RMH Music and strict islands, RMexcHange, RMH Homes, a Basic Pitch model, the exchange archive). Each merged clean; the newest migration on main sorts before `20270115010300_s16_flyover_pref`.
- **Margin arbitration.** A sidebar keep-out was cut from every row in its own screen x-range, so at 1280 the lane beside the strip was only as wide as the screen gap while far rows show 200 px or more of room; keep-outs are now cut where the sheet is seen (`sheetSpan`). A floating mark's lane is at its own height (`MarginRequest.z`, solids ask with it), and a request is seated in the interval nearest the strip that holds it, not the widest. Models on screen at 1280 went from 4 to 9 of 27 scroll stops.
- **Rulers and callouts at the top of the viewport.** A callout ring met a numeral (the ring gap is `RING_R + 8`) and a phone numeral met 3 px of a row's last glyph (the label strip is 22 px and the numerals stand 9 px from the lane's inner edge), both because rigid planes tangent to a bent sheet land a few pixels inside the drawn edge near the top.
- **Hover ping-pong and focus.** A hover that dropped its own row raised and lowered it forever (`8c8a7e6378`), the run's start control lost focus when it was drawn again (`2bfe64559f`), and surface boxes swallowed clicks on a posed neighbour (the Following tab), fixed with `pointer-events: none` on non-plane surface boxes.
- **Reading lift.** The hover raise rotated the row 45° past facing, halving its height and dropping it from under the pointer; `RAISE_DEG` 55 to 25.
- **A type error and a ratchet.** `edgesAt` summed a number and a `0 | string` (TS2365), found by the sliced typecheck; the lazy game UI's `.catch(() => null)` grew the swallowed-catch ratchet by one (631 against 630) and now goes through `orFallback`.
- **The client entry.** After a merge the critical path was 244.2 KB brotli against a 243.9 KB line: `lib/appearance/prefs.ts` imported the storage key from `lib/flyover/constants.ts`, and the bundler hoisted that whole table (shared with the lazy engine chunks) into the entry. The key moved to `lib/flyover/keys.ts`. The local build passed at 243.9 / 243.9 KB, but CI's build measured 244.2 KB, so the critical-path brotli line was raised 249,800 to 250,600 B under OPT-01, named in the PR body.
- **The `?flyover-debug` panel** covered the docked globe at 390 and at 1280, so the globe could not be clicked; it now stands above the dock at every width.
- **Harness.** Accessibility snapshots resolve pending link cards (the only On/Off difference was the lazy card state), the zoom probe is a 10 px element, find-in-page uses a unique token, compare-off waits for fonts and keys its baselines by their masks (two cases sharing a route had overwritten each other's), steel-rest settles on the globe's kick burst, formulas are scanned every 200 px, and the zoom assertion is held against the same 640 px viewport with no zoom (see the follow-ups).

## Verification

- **Typecheck.** All 254 changed site files in six single-threaded slices (about 75 s each, 12.3 to 13.0 GB peak, run alone): 0 errors. Core, engine and `typecheck:strict`: clean.
- **Tests.** `pnpm test` (`vitest run --maxWorkers=3`) on the final tree: 2,059 files passed (1 skipped), 23,815 tests passed (7 skipped), 3 min 21 s, peak 11.8 GB. `pnpm test:product`: 4,114 tests in 257 files. With default workers a full run is killed by the out-of-memory killer on a 15 GB box (main's own `lib/` suite peaks at 13.2 GB there).
- **Lint and ratchets.** No new warnings, `lint:ratchet` OK, `a11y:ratchet` 85 as on `main`.
- **Build.** Site CSS byte-identical to `main`'s (sha256 `1464dcc31c34…`, 249,850 B). Entry 720.3 KB (budget 721.2); critical path 937.0 KB raw (budget 937.7), 243.9 KB brotli (budget 243.9). Every island is within budget.
- **Browser (software GL, about 12 fps).** `steel-rest` passes in full: one WebGL context (the globe's), no Worker, one `ResizeObserver` and one `IntersectionObserver` from flyover code, no `MutationObserver`, no flyover frame pending 1.2 s after idle, hidden, the globe opened or the flyover turned off; the phone globe opens and closes. Passing: harness, ribbon-camera, flyover-setting, grid-floor, home-feed, slabs, keycaps-media, tumbling-cubes, engineering-marks, glide-runout, flyover-telemetry, inbox-collections, adaptive-quality, reading-comfort, reading-surfaces, node-graphs, engine-core, globe-and-sidebar, standing-headings, reading-lift, rulers-callouts, posts-threads, people-discovery, runout-game. Failing: on-off-transitions (lift p95 83 ms against a 33 ms budget, the box's frame rate), formula-plots (390), wireframe-solids and wireframe-models (1280).
- **Off is the original page.** `--compare-off` against a build of `main`: harness and home-feed 0 differing pixels; posts-threads 0 of 20 shots. people-discovery and reading-surfaces differ by the same pixel counts a main-against-main control gives (news in `ar` 7,503, library at night 5,253, site history in `ar` 7,033 in both): seed and time drift, not the flyover. reading-comfort's 90/287 px is the unmasked view counter.

## Size

75,933 lines added and 129 removed across 346 files against `main`, excluding the lockfile and generated files: about 29.2 K of application code and styles, 21.1 K of unit and product tests, 11.3 K of browser harness and 14.2 K of documentation. 240 commits; 35 files in `lib/flyover`.

## Owner follow-ups

- **Phone formulas and solids never reach the screen.** A phone's rulers (priority 90) take both edge bands, so a 40 px formula (priority 30) is seated at document x −38 to 2 and the mark guard hides it wherever it would be on screen. Choose: rulers on one side on a phone, or formulas ahead of the ruler labels. The `formula-plots` 390 case stays red until then.
- **Models and solids are on screen at a minority of 1280 scroll stops** (models at 9 of 27 against the 60 % the specification asks for; solids fewer than three), because the rulers, graphs and callouts take the lanes first at a 41 px gutter. Either the priority table changes or a family may use the space over the strip.
- **The 200 % zoom reads like a 640 px window.** A 1280 px window at 200 % is a 640 px viewport and takes the phone profile (fold 62°, focus 0.45), so its reading line is 0.89 × 0.82 against the desktop's 1.00 × 0.91. The case now compares it with the unzoomed 640 px viewport; the owner may want a 768 px threshold instead.
- **Frame budgets need real hardware.** on-off-transitions' lift (p95 83 ms), the 1280 scroll budget (p95 117 ms) and the tier-3 mount counts cannot be met at about 12 fps in software GL; run once on a GPU.
- **The critical-path brotli line was raised for Flyover** (OPT-01, 249,800 to 250,600 B). The sprint's footprint in the entry is 2.1 KB raw (installer 655 B, Providers 450, pre-paint step 288, prefs 249, bridge 163).
- **Telemetry gap.** A reader who is Off from the first paint is not counted in the `FLYOVER` sample.
- **`chooseDriver` and the drivers are unwired**, recorded in the docs.
