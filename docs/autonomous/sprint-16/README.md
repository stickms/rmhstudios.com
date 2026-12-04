# Sprint 16 — Flyover

Twenty-six features that together are one experience: **Flyover**, RMH Studios' own take on the "Expo Mode" of
Shopify's Fall '26 Editions page, made the **default** way to read the home feed and every other long scrolling page
on the site. The page you have read lies back on a drawn floor and curls up into a wall behind you; the post you are
reading turns to face you; posts rise into slabs, buttons into keys, pictures prop up, section names stand up as ink
letters; and the margins become a hairline technical drawing — rulers, callouts naming every post, engineering marks,
formulas with live plots, wireframe solids you can throw, tumbling cubes, line models of RMH things with dimensions in
metres, node graphs over each section and a map of the page at its top. At the end of a list a platform waits with a
game. Everything is the real page: links, menus, selection, keyboard, screen readers and the liquid globe work exactly
as before. One setting in Appearance turns it off, and reduced motion turns it off by itself.

The reference was studied in [`reference/expo-mode-analysis.md`](reference/expo-mode-analysis.md) (64 requirements,
32 visual elements). Specifications are in [`features/`](features/), the architecture, traceability and build order in
[`plan.md`](plan.md), implementer briefs in [`briefs/`](briefs/).

## The owner's request (verbatim, 2026-12-01)

> We are beginning a new sprint. This sprint should contain as many features (at least 20) as necessary to capture the
> entire functionality of the "expo mode" UI animation found on this site: https://www.shopify.com/editions/fall2026.
> Adhere to all the same standards for feature and sprint organization and rigor as before.
>
> The new "flyover" UI/UX should be the default mode for the RMH Studios home feed and any other scrolling content.
> Reduced motion should opt out and return to the original experience.
>
> Be extremely thorough in capturing functional and non-functional requirements from the reference website. The
> primary difference in operation on our website should be that it is opt-out via setting and not opt-in via keybind.
> Ensure your implementation includes just as many visual elements as the reference and is at least as, if not more,
> interesting visually. Adopt the margin wireframe style for the experience.

Follow-up (verbatim): "make sure to keep the liquid globe".

## Owner decisions (2026-12-01)

These amend Steel **for the flyover only** (inside an opt-out-able, motion-permitted mode; `lib/flyover/**` and
`components/flyover/**`, while `html[data-flyover-active]`). The original experience (flyover off) stays exactly Steel,
and every existing gate still passes for it. Wave 0 writes them into the Steel plan as a short "Flyover" section.

- **O-16-1 Default on, on every scrolling content surface.** The home feed first, then posts and threads, people and
  discovery, the inbox and collections, and reading surfaces (`plan.md` §Surfaces lists 23 route patterns), with the
  exclusions and their reasons: full-screen games and apps (L8), conversations, settings and money, admin, editors,
  login and legal, tile catalogues, overlays and island documents.
- **O-16-2 Opt out by a setting, never opt in by a keybind.** An Appearance row "Flyover: On / Off", stored with the
  other appearance preferences, signed in (account sync) and signed out (the device), applied before the first paint
  by the pre-paint script. A per-page convenience toggle (`Shift + ~`, and a dock button on desktop) exists; it never
  changes the stored value.
- **O-16-3 Reduced motion opts out completely.** OS `prefers-reduced-motion: reduce` turns the flyover off, live; so
  does Globe motion "Still". This supersedes the reference, where reduced motion only stilled the ambient motion.
  **Reconciled with CLAUDE.md** ("the retired reduced-motion setting must not return", "M7 is the one reduced-motion
  rule"): "Flyover: On / Off" is a feature setting — it names one presentation, defaults On, and switches that
  presentation and nothing else; no other motion on the site reads it, and M1–M9 are unchanged. Reduced motion is
  honoured through the OS signal M7 already uses. The new account column (`AppearancePreference.flyover`) is not the
  retired `reduceMotion` column, which stays retired and untouched.
- **O-16-4 Steel amendments, flyover only.** R5: ambient motion is allowed while the flyover is active and visible, and
  idles when hidden or still (and, by this design, after 20 s without input). The 360 ms cap: the flyover's transitions
  run to the reference's timings (800 ms lift and set-down, 240 / 320 ms fades). B3: one `requestAnimationFrame` loop
  (`lib/flyover/scheduler.ts`) exists while active and idles when nothing changes; one `ResizeObserver` (on the surface root
  and `main`) and one `IntersectionObserver`, scoped to the flyover. R1: shadows and lighting on slabs only if needed for depth; ink
  hairlines preferred — **and not needed**: depth is engraved (hatching), so no shadow, gradient or translucency is
  used anywhere. Gates change only by named, documented allowances in the feature that needs them (`plan.md` §Gates).
- **O-16-5 Keep the liquid globe.** It stays present, working, never hidden, replaced or covered: the one fixed element
  above the scene; opening it pauses the flyover; the site keeps its single WebGL context (the flyover creates none:
  CSS 3D transforms on the real DOM plus SVG and Canvas2D line art).
- **O-16-6 Margin wireframe style.** The flyover's margins (the L2 sidebar and margin columns' empty space and the
  space beside the content on desktop; the gutters and an edge band on phones) become a hairline technical drawing in
  `--site-*` ink, in Day, Night and every bought theme; content stays solid and readable.
- **O-16-7 Visual parity or better.** Every element of the reference's inventory (E1–E32) has a counterpart or a better
  substitute (`plan.md` §Visual element coverage: 19 matched, 3 bettered, 10 adapted, none dropped), and the
  end-of-page game is its own feature, original in design and assets.
- **O-16-8 Everything that works flat works in the flyover**: links, buttons, menus, the composer, infinite scroll,
  arrival fades, focus order, screen readers (the accessibility tree and tab order unchanged), selection, find-in-page,
  and SSR with scripting off (a progressive enhancement over the same DOM).
- **O-16-9 Performance.** No critical-path change beyond a tiny pre-paint flag and a sub-700-byte idle installer; the
  engine loads at idle or on the first scroll; the site CSS sheet does not grow (the flyover's CSS is its own lazy
  sheet); 60 fps on a mid laptop, adaptive quality on phones, idle when not scrolling; iOS Safari's edge rules kept.

## Decisions on the analysis's open questions (Q1–Q10)

- **Q1 The setting and M7:** the recommended default, as O-16-2 and O-16-3: a new Appearance row "Flyover: On / Off"
  (default On), off under OS reduced motion and under Globe motion Still.
- **Q2 Which surfaces:** the recommended default, made concrete in `plan.md` §Surfaces, phased over waves 2, 7, 8 and 9;
  catalogues of tiles are left for a follow-up (they need a slab layout of their own and a buy path).
- **Q3 Steel exceptions for the look:** the default (no exception for colour, light or shadow) — the owner's O-16-4
  permits slab shadows "only if needed"; engraving made them unnecessary. Ink line art on `--site-bg`, tonal bands
  instead of colour bands.
- **Q4 Ambient motion:** **overridden by O-16-4.** Ambient effects (pulses, turning solids, live formulas, tumbling
  cubes, graph trails, the turntables) run on the ambient clock while the flyover is active and visible; we add the
  20 s idle timeout so a still reader gets a still page. When ambient is off, formula plots follow the scroll instead.
- **Q5 Transition length:** **overridden by O-16-4.** 800 ms lift and set-down with the reference's 240 / 320 ms fades;
  on page load the lift plays once when the engine is ready (a deliberate entrance — the engine is lazy, so "already
  on at first paint" would need the scene on the critical path); never on a client navigation between surfaces (M8).
- **Q6 The game:** **overridden by O-16-7.** The full game, original: Spine Run (22), at the run-out of every list that
  ends, behind its own start control.
- **Q7 Rendering technology:** the default: CSS 3D transforms on the real DOM plus SVG and Canvas2D line art, no new
  WebGL or WebGPU context. Better than the reference in the ways that matter most: native hit testing, selection,
  focus and accessibility in every browser, with no texture capture.
- **Q8 Phones:** the default: on by default, a gentler curl (62°, sharpness 5.2), the focus row at 0.45 H, margins as
  the gutters plus an edge band, tier 1, the docked globe untouched.
- **Q9 The keybind:** the default: `Shift + ~` toggles the current page only, announced, never overriding the setting.
- **Q10 Analytics:** the default: anonymous `FLYOVER` samples through the existing `/api/rum` beacon (off reasons,
  fallbacks, tiers, frame times, the setting turned off), no account data, Do Not Track honoured, no third party.

## Decisions taken by default (design pass, 2026-12-01)

The owner's standing rule is to take the most reasonable decision and record it.

- **Architecture:** the flat page is the truth (P-1): the flyover never changes layout, so off is the original page
  with no scroll correction; everything is a plane on one bent sheet (P-5); one clock that sleeps (P-4); chrome stays
  chrome (P-7). A ScrollDriver (WAAPI `ScrollTimeline`, compositor-driven) where supported, a FrameDriver elsewhere.
- **01** the 20 s ambient idle timeout; failure is no first frame in 3 s, an engine error, two family errors, or lost
  coverage; announcements silent on the page-load entrance.
- **02** read content lies behind and curls into the far wall (as the stills show); the **reading lift** (ours) keeps
  the post being read within 18 % of facing; rigid planes on a smooth curve; perspective folded into each plane.
- **03** a new `flyover` column (not the retired `reduceMotion`); the attribute present only when off before paint;
  `Escape` is not an exit; no phone button (L1a); `?flyover=on|off` for QA and links.
- **04** no view transition (the DOM never swaps); the lift waits for a moving finger to settle; route changes keep or
  drop the scene with no animation (M8).
- **05** fog as ink steps, the pool of light as full-ink grid; pulses as four stepped strokes, not a gradient.
- **06** time bands in the reader's zone, client-only; signed-out home is whatever D6 decides.
- **07** engraved depth instead of shadows; every wall a posed plane, so slabs cost nothing per frame.
- **08** callouts name the author and time, never the post's text (no content-warning leak); A1 contrast over the
  reference's 0.53 alpha.
- **09** never covered by construction and by pixel test; one `GlobeView.kick` method reached through the bridge (V-7); journey lines from a dot on the
  sidebar's rule.
- **10** the real heading stays put and accessible; the standing word is a decorative copy with a stroked extrusion.
- **11** keycaps and propped pictures as child planes (the flyover's only `preserve-3d`); "pause until raised" dropped.
- **12** a click still opens a post; raise comes from reading, hover dwell, focus and typing.
- **13** upright labels (no italics in Steel); pills only on the one or two raised slabs.
- **14** twelve formulas, six of them the flyover's own curves; left-to-right in every locale.
- **15** graphs are tables of contents (a click scrolls to the post); the map counts what the page holds.
- **16** ten solids including a Klein bottle and the "spine bead"; each named with a dimension.
- **17** cubes on the desktop only; the knock swallows its click.
- **18** eight original RMH models; no storefront of the reference.
- **19** glide only for plain wheel input with no nested scroller; the run-out spacer lives in the host.
- **20–26** surfaces as `plan.md` lists; `/search` is a redirect, so it is Explore's.
- **22** Spine Run with the reference's physics and grade scale, an original bead, ink targets, generated music; the
  globe stays usable during play.
- **23** one beacon a page view; Do Not Track honoured although anonymous.
- **25** measure-then-step tiers, a fallback only below tier 0, a driver probe.

## Features

| #   | Feature | Surface | Wave | Schema |
| --- | ------- | ------- | ---- | ------ |
| 01  | [The flyover engine: lifecycle, scheduler, planes, layers, margins](features/01-engine-core.md) | every surface | 1 | no |
| 02  | [The ribbon and the camera](features/02-ribbon-camera.md) | every surface | 1 | no |
| 03  | [Flyover: On / Off, before the first paint](features/03-flyover-setting.md) | Appearance, desktop dock, `Shift + ~`, pre-paint | 1 | one nullable column |
| 04  | [Lifting into the flyover and setting it down](features/04-on-off-transitions.md) | every surface | 2 | no |
| 05  | [The grid floor, its bands and its pulses](features/05-grid-floor.md) | every surface | 2 | no |
| 06  | [The home feed in the flyover](features/06-home-feed.md) | `/` | 2 | no |
| 07  | [Posts rise into slabs](features/07-slabs.md) | every surface | 3 | no |
| 08  | [Rulers, section names, callouts and the scroll hint](features/08-rulers-callouts.md) | margins | 3 | no |
| 09  | [The globe and the sidebar in the flyover](features/09-globe-and-sidebar.md) | the shell | 3 | no |
| 10  | [Headings stand up](features/10-standing-headings.md) | stations, titles, headings | 4 | no |
| 11  | [Keycaps, propped pictures and featured objects](features/11-keycaps-media.md) | rows, `/` cards | 4 | no |
| 12  | [The post you read faces you: reading lift and input parity](features/12-reading-lift.md) | every surface | 4 | no |
| 13  | [Engineering marks and the inspector](features/13-engineering-marks.md) | slabs | 5 | no |
| 14  | [Formulas with live plots](features/14-formula-plots.md) | margins | 5 | no |
| 15  | [Node graphs over the stations, and the map at the top](features/15-node-graphs.md) | stations, surface heads | 5 | no |
| 16  | [Wireframe solids you can throw](features/16-wireframe-solids.md) | margins | 6 | no |
| 17  | [Tumbling cubes](features/17-tumbling-cubes.md) | margins | 6 | no |
| 18  | [Wireframe models with dimensions in metres](features/18-wireframe-models.md) | margins (desktop) | 6 | no |
| 19  | [Glide and the run-out](features/19-glide-runout.md) | desktop wheel, list ends | 7 | no |
| 20  | [Posts and threads in the flyover](features/20-posts-threads.md) | post, thread, custom feed, series | 7 | no |
| 21  | [People and discovery in the flyover](features/21-people-discovery.md) | profile, Explore, tag, community, follows | 7 | no |
| 22  | [The run-out game: Spine Run](features/22-runout-game.md) | the run-out | 8 | no |
| 23  | [Flyover telemetry, the console note and the debug view](features/23-flyover-telemetry.md) | `/api/rum`, console, `?flyover-debug` | 8 | no |
| 24  | [The inbox and your collections in the flyover](features/24-inbox-collections.md) | inbox lists, saves, lists, history, drafts, QOTD | 8 | no |
| 25  | [Adaptive quality and the performance budget](features/25-adaptive-quality.md) | every surface, every device | 9 | no |
| 26  | [Articles, news and the library in the flyover](features/26-reading-surfaces.md) | blog, news, library, reading, site history | 9 | no |

### Why each one

- **01** Twenty-five features need one engine with a frozen contract; without it every family would invent its own
  clock, layer and margin, and the rest budget would be lost on the first wave.
- **02** The bend is the reference's defining shape (§3.2) and everything is projected through it.
- **03** The owner's primary difference from the reference: opt-out by a setting, before first paint.
- **04** The reference's lift and set-down (§2.4–2.5) are what make it read as the page moving.
- **05** The floor, its bands and its pulses (E1–E5) are the world the content sits in.
- **06** The owner's named first surface.
- **07–11** The reference's raised geometry (E6–E10), each a different physical form.
- **12** The reference's raise (E17), re-cut so a click still opens a post, and the proof of input parity (O-16-8).
- **13–18** The margin wireframe families (E11–E16, E18–E22), each a separate drawing a reader can see and use.
- **19** The run-out (E26) and the reference's glide (F44).
- **20, 21, 24, 26** "Any other scrolling content" (O-16-1), one family of surfaces each.
- **22** The game (E27–E29), its own feature by O-16-7.
- **23** Telemetry and debug (N13, N14, E32), so a default-on mode is judged by evidence.
- **25** The performance budget (O-16-9) across everything, last, when everything exists to measure.

## Rejected ideas

| Idea | Why not |
| ---- | ------- |
| HTML-in-Canvas + WebGPU, as the reference | Chrome-desktop-only and experimental: unacceptable for a default-on mode (O-16-5); two GPU devices against B3. |
| Sharing the globe's WebGL context for the floor | Couples the owner's globe to the flyover's frame budget; CSS and SVG reach the look (§11.2 option b, not needed). |
| A fixed full-viewport canvas for the scene | iOS edge bands (the edge contract), and it would take content out of the DOM. |
| A corner dock button on phones | The pill lane is closed to new controls (L1a); the setting is the phone's control. |
| `Escape` as an exit | It closes menus, dialogs and the globe everywhere; a default-on mode must not be lost to it. |
| Raise on click (E17 as is) | A click on a post opens it; stealing the click breaks the site. Raise comes from reading, hover, focus, typing. |
| Colour bands in the reference's palette | No accent exists (Steel); tonal bands, and a bought theme's own colours. |
| Italic formulas and x(t) labels | Steel's seven classes have no italic; upright mono reads as notation. |
| Flying tile catalogues (games grid, store, library collections) this sprint | A 2D tile grid needs its own slab layout and a buy path; recorded as a follow-up. |
| A game leaderboard | New member data, a report path and moderation for little value; a best time on the device instead. |
| Smooth scrolling for every input | Keyboard, touch, scrollbar and find stay native; glide is for plain wheel input on desktop only. |

### Corrections from the design pass's own validation (2026-12-01)

While checking each claim against the tree at `d047c192b`, the design pass changed: the fonts (DM Sans and DM Mono since
the owner's 2026-11-23 change, B4 — not Geist as an older `CLAUDE.md` sentence says); `/search` (a redirect to
`/explore`, so not a surface of its own); the tag page and the QOTD archive (both on `VirtualPostList`, so they moved to
the families that own or follow its overscan change: 21 and 24, keeping one editor of `VirtualPostList` per wave); the
blog article (rendered by `components/blog/ArticleContent.tsx`, which renders `ArticleBody`); the virtualiser's row
wrappers (they carry their own `translateY`, so 01's discovery never makes a transformed element a plane and 21 marks
the untransformed inner box); the browser harness (needed from Wave 1, so Wave 0 creates it and the home feed's marker,
and Wave 1 runs on `/?flyover=on` until 06 enables the row); slab walls (posed planes rather than per-frame redraws, so
the ScrollDriver's no-main-thread scrolling holds); the engine contract (a `BandSource` registry, `pointer` and
`sheet-click` events, and `share`/`read` between families were added to `types.ts` before freezing, because 06, 10 and
22 needed them); and the run-out (the one place the flyover adds height, inside the host, stated as P-1's exception).

### Corrections from the independent validation (2026-12-02)

A fresh validator (two runs: the first was interrupted before committing; the second kept its corrections V-1 to V-17
after re-checking each against the code and added V-18 to V-31) checked the design at `beadc5f4b` against the reference stills, the owner decisions and the code
(`SiteShell`, `Spine`, `HomeFeed`, `VirtualPostList`, `GlobeView`, `base-interaction.css`'s wash, the prepaint stack,
the gates) and corrected the documents in place. Each correction carries its id in the text it changed.

- **V-1 Behind the camera (02, plan §The ribbon and the camera).** The part of the sheet still to come runs under and
  behind the camera; a CSS `matrix3d` with `w ≤ 0` at a corner renders garbage, and dropping the transform would show
  the row flat, on screen. Added the off-stage rule (`NEAR_W`), a step in the ScrollDriver's keyframes, and a midway
  check because browsers interpolate `matrix3d` by decomposition (48 samples, else the FrameDriver).
- **V-2 The live region and the game's buttons were inside an `aria-hidden`, `inert` host (01, 22, plan, every
  brief).** Neither attribute can be undone by a descendant, so the announcements would never be heard and Spine Run's
  buttons would be dead. Now only the four drawing layers are hidden and inert; the host and tail are not.
- **V-3 Paint order and the run-out (01, 19, plan §Layers, Wave 0 item 5).** Negative `z-index` layers after the frame
  would paint under `<body>`'s own ground, and making `.site-shell` a stacking context would confine the globe's
  `--z-floating` under body-level portals; a spacer inside an absolutely positioned host in a clipped shell adds no
  scroll height. Wave 0 now renders two markers: the host **before** the frame (layers in tree order under the posed
  rows; `margin`/`over` at z 1/2 over them) and the tail **after** `FabLane` (the hud, the live region, the run-out
  spacer, in flow).
- **V-4 A patch on bought themes (01, plan §Layers).** The raised chrome painted `--site-bg` over a theme's
  viewport-held wash, the very patch `site-shell.css` warns about. It now paints the ground exactly as `<body>` does
  (the wash with `background-attachment: fixed`, none on iOS), and only the sidebar cell and the margin column's content
  boxes are raised: the margin column's empty area stays a lane, as O-16-6 needs at 1280 px, where the in-frame lanes
  are otherwise only 48 px wide.
- **V-5 Two holes in the frozen contract (plan §Engine API, 01, 11, 22).** 11 had no way to pose a button or picture
  inside a row (only the engine may write transforms, and `preserve-3d` needs a save, restore and overflow check), and
  22's word boxes, read with `Range` inside posed rows, would be projected boxes. Added `FamilyContext.child()` /
  `ChildPlane` and `FamilyContext.measure()` before the freeze; 01 implements both.
- **V-6 Hit regions (01, plan §Hit regions).** A listener on layers with `pointer-events: none` never fires. The engine
  now listens on `window` in the capture phase, writes the cursor on `<html>` over a region, and the `pointer` event
  carries down/up/cancel so 11's key press can use it.
- **V-7 The globe's kick (09, 19, plan §The globe).** A module-level `kickGlobe` export would need a mutable handle to
  the mounted view and pull `lib/globe/view` into the flyover chunk. Now a `globe-kick` bridge event that `GlobeNav`
  forwards to one public `GlobeView.kick(dy)` (the scroll handler's own body).
- **V-8 Virtualised rows stayed flat (21, plan §How a surface opts in).** Mounting a row inside `VirtualPostList`'s
  fixed-height container changes no observed size, and B3 forbids a `MutationObserver`; the list now raises
  `invalidate` when its rendered range changes while active.
- **V-9 `raf-loop-allowlist` (01, plan §Gates).** Its header and failure message say IDLE-WHEN-UNSEEN has "exactly ONE
  exception"; the amendment naming the owner's second exception (O-16-4) is now part of 01's change, said so.
- **V-10 Tailwind scanning (plan §Gates).** `lib/flyover` and `components/flyover` are scanned by the site sheet and
  cannot be skipped (`style-tiers`); utility-shaped strings in flyover code are forbidden and B5 is the arbiter.
- **V-11 `page.accessibility.snapshot()` does not exist in Playwright 1.65** (06, 12, brief 12, the harness). The
  harness's `a11ySnapshot` uses `ariaSnapshot()` plus Chromium's AX tree, with the host and tail excluded (the live
  region is the one intended addition).
- **V-12 Holes were hidden under the strip (05, 22).** The funnels are now drawn in `under`, above the ribbon tiles, on
  the strip where the bead rolls.
- **V-13 The game and native scrolling (22).** "Native scroll input is ignored" needed a mechanism: non-passive `wheel`
  and `touchmove` listeners that `preventDefault` only while playing. 22's start bar mounts into a `hud` plane that 19's
  `onPad` now hands over (with the context), never into an inert drawing layer.
- **V-14 `USER_TEXT_RENDERERS` (08, 15, plan, every brief).** The direction test scans `components/**/*.tsx` only and
  requires a literal `dir="auto"` or `<bdi>` in a listed file; listing a `lib/flyover` drawing (or a labels file) would
  fail it. The flyover's name drawings are not listed and prove direction in their own product tests; 08 and 15 no
  longer edit `lib/i18n/user-text.ts`.
- **V-15 Zoom (12).** Page zoom, text-spacing overrides and pinch zoom were unspecified; added FR-6 and a 200 % browser
  check, and FR-7 (the typing hold poses with the FrameDriver, since the camera stops following `scrollY`).
- **V-16 Erasure and export of the new column (03).** Verified: `AppearancePreference` is `erase` and deleted by row,
  and the data export carries no appearance field (like `jellyMotion`); stated as an acceptance criterion.
- **V-17 Phones had almost no margin (plan §Margins, 01, 05).** The lanes stopped at the viewport edge in sheet
  coordinates, but away from the reading row the camera sees far more sheet than the viewport's width (the reference's
  phone stills are mostly void beside a narrow strip). Lanes and the grid now reach to where the projected sheet meets
  the viewport edge, so phones get the far field's drawings.
- **V-18 Opaque faces (01, 02, 07, 12, plan §The plane model, P-1).** Rows on the site are transparent (content sits
  on `--site-bg`), so a posed row showed whatever lay behind it in projection: a farther slab's hatched wall and
  footprint through the text of the next post, and, where a raised or reading-lifted row overlaps a farther one, the
  farther row's text through its own. The engine now writes one presentation attribute, `data-fly-face` (the band's
  tone), painted by a zero-specificity rule in the lazy `flyover.css` (a row's own hover or card fill still wins), so
  painter's order is correct occlusion. 07's top outline moved from `over` (where it crossed nearer raised rows) to
  `under`, as a ring 1px outside the face; nothing of a slab paints over a face. 02's continuity bound now covers
  overlap as well as gaps.
- **V-19 The spine stayed flat (01, 05, plan §The plane model).** The spine's 1px line is the `.spine` container's own
  `::before`; the container is descended into, not posed, so a straight vertical line would have cut through the bent
  scene on every surface. `flyover.css` hides it while active and 05's ribbon redraws it on the strip tiles, so the
  spine bends into the wall with the posts on it. Any other descended container that paints is reported by discovery
  and fails the surface's coverage check.
- **V-20 Hit regions over content (plan §Hit regions, 01, 15).** "Regions never cover content" was stated but 15's
  station graphs hover over the strip by design. The hit module now applies **content wins**: regions are tested only
  when the target is outside `main` or inside a station or title plane.
- **V-21 Standing words over the text being read (10).** A standing word is in `margin`, above every face; it now lies
  down while it would cover the row at the reading line or the one before it, with a browser check at 20 offsets.
- **V-22 The game's holes (05, 22).** "Exported for 22" gave 22 no way to reach the mounted family. The `holes` family
  now shares its API with `ctx.share('holes', …)` (the frozen contract's own mechanism); 22 reads it and, at tier 0
  where it is absent, drops the jumps term of the score.
- **V-23 The "setting turned off" sample had no sender (23, plan §Shared files).** The change happens on the settings
  page, where the engine never loads; 23 now adds one lazy `reportSettingOff()` call to 03's row in
  `AppearancePanel.tsx` (no other feature of Wave 8 touches it).
- **V-24 The installer could not hold the surfaces table (01, plan §How the flyover is loaded).** Twenty-three route
  patterns and the excluded list would not fit 700 B; the installer imports only `bridge.ts`, and the route-row check
  (with `?flyover=on`) is `boot.ts`'s first step.
- **V-25 Markers in the loading state (plan §How a surface opts in, Wave 0 item 5, 06, 20, 21, 24, 26).** The installer
  checks once at idle or on the first scroll; `HomeFeed`'s `FeedSkeleton` renders its own `Spine`, which had no marker,
  so a cold load still showing the skeleton never started the engine. Wave 0 marks both spines, and every surface
  carries its marker in its skeleton or fallback state.
- **V-26 P-1 said more than it could (plan).** The server markup also carries the features' `data-fly*` hint attributes
  (no style outside the lazy sheet, so no pixel changes), and setting `content-visibility: visible` on a not-yet-rendered
  `feed-card-cv` row lays it out at its real height earlier than a flat scroll would; both are now stated with why they
  keep "Off is pixel-identical".
- **V-27 Wrappers on reading surfaces (26).** `FlyoverSurface` wrappers could change `>` / `:first-child` selectors and
  flex or grid items; 26 now puts the attribute on its own roots and proves any wrapper layout-neutral, as 24 already did.
- **V-28 The setting's wording and the page toggle's reach (03).** The attribute and the stored key were described as
  both following the effective state; the key holds the member's choice only. `Shift + ~` is a `global` shortcut,
  which the registry keeps live in games; a `when` guard limits it to pages with a flyover surface, and its label names
  its namespace.
- **V-29 A leftover of V-14 (15 FR-5)** still told 15 to list its drawing in `USER_TEXT_RENDERERS`; corrected.
- **V-30 iOS containing block (plan §Layers).** On iOS WebKit `<body>` is positioned and isolated
  (`base-interaction.css`), so the layers are positioned against it; same coordinates, same z comparison, now stated.
- **V-31 22 does not depend on 10.** Its words, headings included, are measured from the real page; the dependency
  graph and 22's header said otherwise.
- **V-32 The wall was above the screen (02 review, constants `BEND_SPAN`).** With the curl spread over 2.6 H behind the
  reading row, the sheet is still under 30° 2.2 H back, and that projects above the top edge for every camera that
  keeps the reading row legible. At 1280 × 800 the 45° point sat at y = −59 with 02's camera, at y = +29 only with the
  reference's own 1.015 H camera (a 0.25 H reading row then at 0.58 × 0.50), and the steep wall came into the frame only
  once the reading row was below 0.45. The screen showed a receding floor and no wall. The settled pitch is no better a
  lever: −15° shows the wall but squashes a 0.25 H reading row to 0.62 vertically. `BEND_SPAN` is now **1.0**: the curl
  starts about 0.6 H behind the reading row and stands up past 1 H, so the top quarter of the screen is the wall (its
  sides stand vertical and its rows face the reader), as in the reference stills. The camera, `FOCUS_SCALE` 0.94 and
  the reading row are unchanged (≥ 0.82 on both axes for rows up to 0.15 H, the spec's test). `CAM_HEIGHT` stays
  unused.
- **R-07a Slab walls by tier (07 review).** 07's FR-1 put walls and footprints at tier 1; plan §Quality tiers, the
  frozen `QualityTier` comment and `quality.ts` give tier 1 (phones) the slabs' outlines only and add the walls at tier
  2. The plan wins: `WALL_TIER` is 2 and FR-1 now says so. **R-07b Walls as children (07 review).** The walls and the
  footprint are children of one posed drawing plane per slab (each wall stood by a `matrix3d` in the plane's
  `preserve-3d` context, `backface-visibility: hidden`, `pointer-events: none`, inside the `aria-hidden`, inert `under`
  layer) rather than separate `stand = π/2` planes: the engine still poses every slab drawing (P-5), the compositor moves
  them with the row, and it is one plane per slab instead of up to four. Accepted.
- **Tooling (every brief, plan §Machine budget).** ESLint was replaced by oxlint on 2026-11-27 (`4c3091502`):
  `eslint.boundaries.config.mjs` no longer exists. Briefs now run oxlint on changed files and `pnpm lint:ratchet` /
  `pnpm a11y:ratchet`, and the strict island through `pnpm typecheck:strict` (a raw `tsc -p tsconfig.strict.json` also
  fails on imported non-island debt).
- **Checked and unchanged:** every backticked path in `features/`, `briefs/` and `plan.md` exists or is created by its
  feature; the migration name sorts after `20270108090000_medschools_person_profile` (still `main`'s newest); the five
  namespaces are free; every brief keeps the touched-files type check and `flock /home/user/wt/.s16-build.lock pnpm
  build:frontend`; no two features of a wave edit the same file outside the anchored registries, the locale files and
  `surfaces.ts`'s per-family blocks; the REF (29 M, 10 B, 24 A, 1 D) and E (19 M, 3 B, 10 A) counts match the tables.
  The wave plan is already as parallel as three slots allow (26 features need nine waves; every dependency points to an
  earlier wave), so it is unchanged; the one note is that 25 tunes 26's surfaces at integration, since they merge
  together.

## Follow-ups this design records for the owner

- **Tile catalogues in the flyover** (the games and apps grid, the store, the library's collections): a slab layout for
  2D grids, and what a buy button does on a tilted card.
- **Conversations:** whether a read-only scroll-back of a long conversation could fly, with the composer staying flat.
- **The R1 amendment for slab shadows** is unused; the owner may withdraw it.
- **Telemetry review:** after two weeks of `FLYOVER` samples, the owner decides whether the default stays On.

## Totals (filled in at integration)

`summary.md` reports code and documentation lines per feature, the critical-path and site-CSS bytes per wave (the §17
"flyover" ledger row), the frame-time table per surface and device, the rest results, the accessibility-tree
comparisons, and the owner decisions met.
