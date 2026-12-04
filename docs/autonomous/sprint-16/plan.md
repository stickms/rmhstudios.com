# Sprint 16 — implementation plan: Flyover

How the twenty-six flyover features are built: one shared engine whose contract is frozen in Wave 0, then nine waves of
at most three concurrent implementers, each in its own git worktree and branch, merged into the sprint branch
`claude/autonomous-sprint-16` by one integration owner between waves. The reference is the analysis in
[`reference/expo-mode-analysis.md`](reference/expo-mode-analysis.md) (REF-F01..F50, REF-N01..N14, elements E1..E32); the
owner decisions it is built against are O-16-1..O-16-9 in [`README.md`](README.md).

This sprint is unlike sprints 1–15: it is **one experience delivered as twenty-six features**. Almost all of it is
client code. The only schema change is one nullable column (03). No feature adds an API endpoint or a page: the
setting rides the existing appearance sync route (03 adds a field to it), and telemetry rides the existing anonymous
`/api/rum` beacon (23 adds a sample kind to its schema).

## Precondition

`claude/autonomous-sprint-16` already holds `d047c192b` (the reference analysis) on top of `main` at `09ec134e7`
("Toolbox: regex builder…"). These documents are the next commit. Wave 0 is committed on top of them; Wave 1 does not
start before. `main`'s newest migration at the design pass is `20270108090000_medschools_person_profile`; 03's migration
sorts after it (`20270115010300_s16_flyover_pref`). Integration checks the newest migration on `main` when Wave 1 starts
and renames 03's forward if `main` has passed `20270115`.

## Features

| #   | Feature                                                                                        | Slug                  | Wave | Schema           |
| --- | ---------------------------------------------------------------------------------------------- | --------------------- | ---- | ---------------- |
| 01  | [The flyover engine: lifecycle, scheduler, planes, layers, margins](features/01-engine-core.md) | `engine-core`         | 1    | no               |
| 02  | [The ribbon and the camera](features/02-ribbon-camera.md)                                      | `ribbon-camera`       | 1    | no               |
| 03  | [Flyover: On / Off, before the first paint](features/03-flyover-setting.md)                    | `flyover-setting`     | 1    | one nullable column |
| 04  | [Lifting into the flyover and setting it down](features/04-on-off-transitions.md)              | `on-off-transitions`  | 2    | no               |
| 05  | [The grid floor, its bands and its pulses](features/05-grid-floor.md)                          | `grid-floor`          | 2    | no               |
| 06  | [The home feed in the flyover](features/06-home-feed.md)                                       | `home-feed`           | 2    | no               |
| 07  | [Posts rise into slabs](features/07-slabs.md)                                                  | `slabs`               | 3    | no               |
| 08  | [Rulers, section names, callouts and the scroll hint](features/08-rulers-callouts.md)          | `rulers-callouts`     | 3    | no               |
| 09  | [The globe and the sidebar in the flyover](features/09-globe-and-sidebar.md)                   | `globe-and-sidebar`   | 3    | no               |
| 10  | [Headings stand up](features/10-standing-headings.md)                                          | `standing-headings`   | 4    | no               |
| 11  | [Keycaps, propped pictures and featured objects](features/11-keycaps-media.md)                 | `keycaps-media`       | 4    | no               |
| 12  | [The post you read faces you: reading lift and input parity](features/12-reading-lift.md)      | `reading-lift`        | 4    | no               |
| 13  | [Engineering marks and the inspector](features/13-engineering-marks.md)                        | `engineering-marks`   | 5    | no               |
| 14  | [Formulas with live plots](features/14-formula-plots.md)                                       | `formula-plots`       | 5    | no               |
| 15  | [Node graphs over the stations, and the map at the top](features/15-node-graphs.md)            | `node-graphs`         | 5    | no               |
| 16  | [Wireframe solids you can throw](features/16-wireframe-solids.md)                              | `wireframe-solids`    | 6    | no               |
| 17  | [Tumbling cubes](features/17-tumbling-cubes.md)                                                | `tumbling-cubes`      | 6    | no               |
| 18  | [Wireframe models with dimensions in metres](features/18-wireframe-models.md)                  | `wireframe-models`    | 6    | no               |
| 19  | [Glide and the run-out](features/19-glide-runout.md)                                           | `glide-runout`        | 7    | no               |
| 20  | [Posts and threads in the flyover](features/20-posts-threads.md)                               | `posts-threads`       | 7    | no               |
| 21  | [People and discovery in the flyover](features/21-people-discovery.md)                         | `people-discovery`    | 7    | no               |
| 22  | [The run-out game: Spine Run](features/22-runout-game.md)                                      | `runout-game`         | 8    | no               |
| 23  | [Flyover telemetry, the console note and the debug view](features/23-flyover-telemetry.md)     | `flyover-telemetry`   | 8    | no               |
| 24  | [The inbox and your collections in the flyover](features/24-inbox-collections.md)              | `inbox-collections`   | 8    | no               |
| 25  | [Adaptive quality and the performance budget](features/25-adaptive-quality.md)                 | `adaptive-quality`    | 9    | no               |
| 26  | [Articles, news and the library in the flyover](features/26-reading-surfaces.md)               | `reading-surfaces`    | 9    | no               |

Families of work: the **engine** (01, 02, 04, 12, 19, 25), the **setting and gating** (03), the **scene** (05, 07, 10,
11), the **margin wireframe drawing** (08, 13, 14, 15, 16, 17, 18), **chrome** (09), **surfaces** (06, 20, 21, 24, 26),
**play** (22) and **operations** (23).

## Architecture

### Principles (each is a requirement every feature inherits)

- **P-1 The flat page is the truth.** The server renders the original experience, byte-for-byte as today except for
  three empty markers (the scene host `<div data-flyover-host hidden>` before the frame, the tail
  `<div data-flyover-tail hidden>` after it, and the `data-flyover-surface` attribute on a surface's list) and the
  `data-fly` / `data-fly-band` hint attributes the surface and scene features put on existing elements (06, 11, 20,
  21, 24, 26: attributes with no style attached outside the lazy flyover sheet, so they change no pixel; V-26). The flyover is a client-side presentation of the same DOM: it **never changes layout** (no reflow, no
  reparenting, no change to any box's size or position in flow). It writes only `transform`, `transform-origin`,
  `transform-style`, `content-visibility`, `cursor` and `pointer-events` on existing elements, plus one presentation
  attribute, `data-fly-face` on each posed content plane (V-18, §Layers: it makes the plane's face opaque in the band's
  tone through a zero-specificity rule in the lazy `flyover.css`), and it adds its own nodes
  only inside the host and the tail. Consequence: turning it off is removing those writes; the scroll position never needs
  correcting (the reference had to, §2.5); `window.scrollY`, anchors, scroll restoration, the virtualiser and infinite
  scroll behave exactly as without it. The one exception is the run-out (19): at the end of a list that has ended, a
  spacer inside the tail (in flow after the frame) lets the reader fly past the end; it exists only while the flyover is
  active there.
- **P-2 Real DOM, native input.** Content is never captured into a texture. Rows are laid on the ribbon with CSS 3D
  `matrix3d` transforms, so the browser does hit testing, hover, focus rings (K10), text selection, link clicks,
  context menus and the accessibility tree natively and correctly in every engine (Chrome, Safari, Firefox). The
  reference needed a GPU pick pass and a hidden-DOM shuffle for this (REF-F41); we need nothing.
- **P-3 No new GPU context.** The flyover creates no WebGL or WebGPU context (B3, O-16-5): line art is SVG and small
  Canvas2D tiles, the scene is the compositor's own 3D transforms. The globe keeps the site's one WebGL context.
- **P-4 One clock that sleeps.** Every frame the flyover draws comes from one scheduler (`lib/flyover/scheduler.ts`),
  the only file in the flyover that calls `requestAnimationFrame`. It runs only while something changes (scroll,
  layout, a transition, a pointer gesture, physics) or while ambient motion is permitted (O-16-4: flyover active, tab
  visible, scene on screen, globe closed, input within the last `AMBIENT_IDLE_MS`); otherwise nothing is pending.
- **P-5 Everything is a plane on one bent sheet.** The world is one sheet of paper, bent along its length by the
  exponential curl and extended without end across its width. The strip is the reading column on that sheet; the
  margins are the same sheet beside it. A content row, a ribbon segment, a ruler, a callout, a formula, a floor tile of
  the grid, a standing heading or a billboard for a wireframe solid is each a **plane**: an element with a document
  anchor rectangle and a pose (lift off the sheet, stand angle, yaw, raise). One function
  (`geometry.planeMatrix`) poses every plane; one driver writes every matrix. So everything moves together, follows
  the bend, and is never out of step.
- **P-6 Ink only.** Everything the flyover draws is a hairline or a flat fill in `--site-*` tokens (O-16-6): line art
  in `--site-text` and `--site-text-muted`, floors in `--site-border`, fills in `--site-bg` and `--site-bg-subtle`.
  Day, Night and every bought theme come for free; no colour, gradient, blur, glow, `filter`, `mask` or
  `mix-blend-mode` (B2). Depth is told by line weight and line density, and the reference's light by engraving: a
  slab's shaded walls are hatched, its lit walls are plain (O-16-4's R1 amendment is used only where 07 says).
- **P-7 Chrome stays chrome.** The sidebar (with the desktop globe), the margin column's search, lists and dock, the
  phone globe, the floating-actions pill (L1a), overlays and menus are never planes. They stay flat DOM above the
  scene; the scene passes under them. Nothing the flyover draws may enter a registered keep-out (09).

### Module layout

```
lib/flyover/                      framework-free client code (no React); never imports components/
  types.ts                        Wave 0, frozen: every shared type (§Engine API)
  constants.ts                    Wave 0, frozen: every reference number, with its REF id
  curves.ts                       Wave 0, complete: easeInOutCubic, easeOutCubic, remap, rise(t), fade(t), expCurl(u)
  bridge.ts                       Wave 0, complete: the tiny event bus between the site and the engine (theme, globe,
                                  setting, route, invalidate, toggle-page in; state, transition out); critical path,
                                  < 300 B
  band-sources.ts                 Wave 0 registry, anchored: BAND_SOURCES per surface kind (06, 20, 21, 24, 26)
  bands/                          time-bands (06), thread-bands (20), month-bands (24), section-bands (26)
  surfaces.ts                     Wave 0 table, rows flipped by 06/20/21/24/26: FLYOVER_SURFACES, FLYOVER_EXCLUDED
  eligibility.ts                  03: resolveFlyover(...) -> { on, reason } (pure)
  engine.ts                       01: startFlyover(), the state machine, teardown, failure fallback, live region
  scheduler.ts                    01: the one rAF loop (channels, dt clamp, ambient gating and idle timeout)
  planes.ts                       01: plane discovery (the partition of the main column), measuring, windowing
  layers.ts                       01: the host, the five layers, drawing planes (svg | canvas | div)
  margins.ts                      01: margin lanes, keep-outs, reservations, RTL mirroring, phone gutter mode
  hit.ts                          01: hit regions for drawings (cursor, grab, swallow-the-click), the pointer and
                                  sheet-click events
  globe.ts                        09: the globe's pause, kick and keep-outs
  ink.ts                          01: tokens read from computed style; re-read on theme change
  geometry.ts                     02: the bend, the reading lift, the camera, planeMatrix, project, ribbonAt
  drivers.ts                      02: ScrollDriver (WAAPI ScrollTimeline, compositor) and FrameDriver (rAF via
                                  scheduler); supportsScrollDriver()
  transition.ts                   04: the 800 ms lift and set-down, page-load entrance, route rules
  pose.ts                         12: raise sources (reading lift, hover dwell, focus, typing) as composited poses
  formulas/, solids/, models/     14, 16, 18: pure catalogues (formulas, meshes, line models)
  glide.ts, runout.ts             19
  quality.ts                      01 static tiers; 25 adaptive measurement and budgets
  telemetry.ts, debug.ts          23 (01 leaves a minimal debug hook)
  families/index.ts               Wave 0 registry, anchored: one lazy import line per family
  families/<id>.ts                one file (or folder) per drawing family: ribbon, grid, bands, pulses (05), slabs (07),
                                  rulers, callouts, scroll-hint (08), journey (09), headings (10), keycaps, media,
                                  featured (11), marks, inspect (13), formulas (14), graphs, map (15), solids (16),
                                  cubes (17), models (18), runout (19)
  game/                           22: Spine Run (physics, world, scoring); its UI is in components/flyover/game/
components/flyover/               the React and stylesheet half; lazily loaded except install.ts
  install.ts                      Wave 0 skeleton, 01 completes: installFlyover(router); critical path, < 700 B
  boot.ts                         01: the lazy entry: loads the flyover namespace, the stylesheet, the engine; starts it
  labels.ts                       01 (+ each feature's own labels file): t() calls with literal keys -> FlyoverLabels
  flyover.css                     01: the lazy stylesheet (host, layers, print, overflow, z-order); each feature adds its
                                  own <family>.css, imported by boot.ts under its anchor (lib/ never imports CSS from
                                  components/), never by the site sheet
  FlyoverIcon.tsx                 03: the square-to-cube-with-curve icon (settings row, desktop dock toggle)
  game/                           22: the run-out pad UI, HUD and finish card (rendered into the hud layer)
```

`lib/` never imports `components/` (the boundary rule). The lazy entry therefore lives in `components/flyover/boot.ts`,
which imports `@/lib/flyover/engine`, the labels and the stylesheet; `app/router.tsx` calls `installFlyover(router)`
from `components/flyover/install.ts` beside `installChrome(router)`.

### How the flyover is loaded (REF-N02, O-16-9)

1. **Pre-paint** (03): the step `lib/prepaint/flyover.ts` stamps `html[data-flyover='off']` when the stored setting is
   off, the OS asks for reduced motion, or Globe motion is Still. Absent means "eligible". It runs after
   `account-seed` (which writes a signed-in member's account value into storage first), so a member's choice is known
   before the first frame on every device. Contract as `data-jelly-motion`: present only for the non-default value.
2. **Install** (01, critical path, < 700 B): `installFlyover(router)` waits for `requestIdleCallback` (2 s timeout) or
   the first `scroll`, whichever comes first, then checks — synchronously, with no storage read — that
   `html[data-flyover]` is absent, `html.app-route` is absent, a `[data-flyover-surface]` element is on the page, and
   `CSS.supports('transform-style: preserve-3d')`; only then does it `import('./boot')`. It imports nothing but
   `bridge.ts`: the surfaces table (23 route patterns and the excluded list with reasons) would not fit 700 B, so
   whether the route's row is enabled (or `?flyover=on` overrides it) is checked first thing in `boot.ts`, which stops
   there when it is not (V-24; after Wave 9 every marker belongs to an enabled row, so this costs nothing in
   production). It re-checks on every
   `onResolved` (a client navigation to a surface page starts it; to a non-surface page, the running engine stops
   instantly — M8, no transition on a route change).
3. **Boot** (01, lazy chunk): loads the `flyover` namespace through the site's i18n runtime, imports `flyover.css`
   (Vite emits it as the chunk's own stylesheet: the site-tier sheet does not grow, B5), resolves eligibility (03), and
   calls `startFlyover()`. Families load lazily per quality tier through `families/index.ts`.
4. **Entrance** (04): when the engine is ready it plays the lift (800 ms; REF-F10) once per document. A reader who
   lands on a surface therefore sees the flat page first (the server's), then the page lifts into the flyover — a
   designed entrance, not a flash. It never plays on client navigations between surfaces (the scene persists) and
   never under reduced motion (which is off anyway).

### Eligibility (03; O-16-2, O-16-3)

`resolveFlyover(input) -> { on: boolean; reason: FlyoverOffReason | null }` is pure. Off when, in order: the browser
lacks 3D transforms (`unsupported`); the route is a full-screen app (`app-route`); the page has no surface
(`not-a-surface`); `prefers-reduced-motion: reduce` (`reduced-motion`, **live**: a `change` event turns it off at once,
with no transition); Globe motion is Still (`still`, live through the bridge); `forced-colors: active`
(`forced-colors`: the line art relies on tokens the forced palette replaces); the setting is Off (`setting`); the page
toggle (`Shift + ~`) turned it off for this page (`page-toggle`); it failed earlier in this tab (`failed`,
`sessionStorage`). Printing is handled by the stylesheet (`@media print` resets every transform and hides the host),
not by teardown.

### The plane model (01, 02)

- **Discovery** (`planes.ts`): the strip is the content box of `main#main-content`'s reading column
  (`[data-slot='site-main-column']`, else `main`). The engine partitions the main column into **content planes**: walk
  its element children; an element is a plane if it matches a plane selector (`.spine-item`, `.spine-station`,
  `[data-slot='page-header']`, `[role='tablist']`'s wrapper, `[data-fly]`) or is a leaf block, or is no taller than
  `PLANE_MAX_H` (0.6 viewport heights); otherwise descend into it. An element whose painted box is empty or clipped
  away (`.sr-only`, an empty spacer, a sentinel) is skipped; an element already carrying a `transform` the engine did
  not write (a virtualiser's `translateY` row wrapper) is never a plane and is descended into. An element marked `data-fly="none"` is never a
  plane and never descended (it stays flat; for sticky chrome inside a surface). Every painted box of the main column
  ends up inside exactly one plane, or the page is not eligible (a test per surface holds it).
- **Kinds**: `row` (a post, a reply, a notification, a list row), `station` (a `SpineStation`, a time band start, the
  caught-up divider), `title` (the page's `h1`), `heading` (an article's `h2`/`h3`), `key` (a button inside a row,
  11), `media` (a picture or video inside a row, 11), `feature` (the announcement, the question of the day, the
  fortune, 11), `prose` (a paragraph block of an article, 26), `composer` (an editable row, 12).
- **Measuring**: document rectangles are read with `getBoundingClientRect()` **before** any transform is written
  (the engine clears its own transform on a plane for the read, inside one batched read phase), only on `layout`
  invalidations: the one `ResizeObserver` on the surface root and on `main` (rows added by infinite scroll, a picture
  loaded, a font swap), `resize`, a route change, and the bridge's `invalidate`. Re-measurement is throttled to one
  per `REMEASURE_BUSY_MS` (80 ms) while changes keep coming and `REMEASURE_IDLE_MS` (1 s) otherwise (REF-N03).
- **Windowing**: only planes whose anchor lies in `[scrollY − WINDOW_ABOVE·H, scrollY + WINDOW_BELOW·H]` (3 and 2
  viewport heights) are posed; a plane leaving the window has its transform removed (its flat position is off screen
  by construction, so nothing shows). Planes in the window get `content-visibility: visible` inline while posed
  (`feed-card-cv` would otherwise skip a row whose flat box is off screen but whose posed box is on it). This is the
  one way the flyover can change a box's size (V-26): a `content-visibility: auto` row not yet rendered is laid out at
  its real height instead of its `contain-intrinsic-size` placeholder, exactly as scrolling to it would do on the flat
  page, only earlier; scroll anchoring keeps the reading row in place, and the remembered size stays after teardown as
  it does after a flat scroll (only `VirtualPostList`'s server-rendered plain list uses `feed-card-cv`).
- **Faces are opaque** (V-18): every posed content plane gets `data-fly-face="0"` or `"1"` (its band's `tone`; `0`
  outside any band), which `flyover.css` paints as `:where(html[data-flyover-active] [data-fly-face='0'])
  { background-color: var(--site-bg) }` and `'1'` as `var(--site-bg-subtle)`. Zero specificity, so a row's own fill
  (hover, selected, a card) wins. Without it a row's transparent face would show what lies behind it in projection: a
  farther slab's hatched wall or footprint (07), and, where a raised (12) or reading-lifted row overlaps a farther one,
  the farther row's text through the nearer row's text. With it, painter's order (DOM order, far to near) is correct
  occlusion. Removed on teardown with the other writes.
- **Container paint** (V-19): a container the discovery descends into is not posed, so anything it paints itself stays
  flat while its children bend. On every surface that is the spine's 1px line (`.spine::before`, `components/ui/spine.css`):
  `flyover.css` hides it while active (`html[data-flyover-active] .site-main .spine::before { visibility: hidden }`),
  and 05's `ribbon` redraws it on the strip tiles at the spine's inline offset, so the spine bends with the sheet (the
  dots and station rings are the rows' own pseudo-elements and move with them). Any other descended container that
  paints (a background, a border, an outline or a pseudo-element with content) fails the surface's coverage test in
  the browser (01's discovery reports it in debug), so a surface feature either marks it `data-fly="none"`, makes it
  a plane, or adds it to this rule with a reason.

### The ribbon and the camera (02; REF-F14, REF-F15)

World units are CSS px. The sheet's arc length `s` is document `y`. Walking up the page from the reading row (content
already read, which lies **behind** the reader on screen-top, as in the reference stills: ruler readings grow down the
screen), the sheet's slope is

```
angle(s) = progress · ( FOLD · expCurl(u) − LIFT · bump(s − focusY) ),   u = clamp((focusY − s) / (BEND_SPAN · H), 0, 1)
expCurl(u) = (e^(SHARPNESS·u) − 1) / (e^SHARPNESS − 1)        FOLD = 80°, SHARPNESS = 6.54  (REF-F14)
bump(d)    = a raised-cosine of half-width READ_HALF · H centred on the reading row            (O-16 reading lift, 12)
```

so the read part lies back on the floor and curls up exponentially into a wall that faces the camera at the far end
(the reference's shape, `SEGMENTS` = 64 floor tiles over the window), while the part about to be read runs toward the
viewer. The **reading lift** is ours: around the reading row the sheet tilts up toward the camera, so the post you are
reading is foreshortened by no more than `READ_MIN_SCALE` (0.82) at 1280×800 and 390×844 — the reference is a
showpiece page, ours is a feed people read; the bump is part of the geometry, so it moves with the scroll at no cost.
The camera follows the reference (REF-F15): pitch from −90° (identical to the flat page) to −30.2°, field of view 50° →
45°, height 1.015 H, the focus row `scrollY + FOCUS·H` (0.5 desktop, 0.45 phone), distance lerped from the flat-fill
distance `(H/2)/tan(25°)` to the pitched distance. Phones use a gentler curl (`FOLD_DEG_PHONE` 62°, `SHARPNESS_PHONE` 5.2;
Q8). `progress` is 0 on the flat page and 1 settled; 04 drives it.

**Behind the camera** (V-1): the part of the sheet still to come runs toward the viewer and passes under and behind the
camera. A CSS `matrix3d` whose homogeneous `w` reaches zero or below at any corner renders garbage (the browser does no
near-plane clipping for a flattened element), and removing the transform would show the row at its flat position, on
screen. So a plane with any corner at `w ≤ NEAR_W` (or projected more than one viewport below the bottom edge) is posed
**off stage**: a pure 2D translation that places its box one viewport height below the viewport, with no perspective.
It stays in the accessibility tree and keeps its tab stop (never `visibility`, `display` or `content-visibility:
hidden`); 12's focus raise poses a focused off-stage row normally, at the reading row. The ScrollDriver writes the
boundary as two keyframes at the same offset (a step, not an interpolation through `w = 0`).

`planeMatrix(plane, cam, vp)` returns the `matrix3d(...)` that maps the element's untransformed box onto its pose:
`T(origin) · P(perspective at the camera's principal point) · V(camera) · M(ribbon frame at the plane's anchor, its
lift along the normal, its stand angle about its base, its yaw, its raise) · T(−origin)`, with `transform-origin: 0 0`.
Perspective is folded into each plane's own matrix, so no ancestor needs `perspective` or `preserve-3d`, and a plane
inside a virtualiser's `translateY` wrapper or an `.arrive` fade still projects correctly. Planes are painted in DOM
order, which is already far-to-near (earlier in the document is further away); the layers are ordered by z-index.

### Drivers (02)

- **ScrollDriver** (Chrome ≥ 115, Safari ≥ 26; `supportsScrollDriver()`): for each posed plane, one Web Animation on
  `transform` whose timeline is the document's `ScrollTimeline` and whose keyframes are `planeMatrix` sampled at
  `SCROLL_SAMPLES` (24) scroll offsets across the plane's window, with `rangeStart`/`rangeEnd` in px. The compositor then
  moves the scene in the same frame as the scroll, with no main-thread work and no rAF while scrolling. Keyframes are
  rebuilt only on a layout invalidation or a viewport change.
- **FrameDriver** (everything else, and during a transition, a game, or a pose change that cannot be composited):
  the scheduler's `scroll` channel writes `planeMatrix` to every posed plane in one write phase per frame.
- **Raise** (12) on top of either: a second animation with `composite: 'add'` appends the local raise rotation, so a
  scroll-driven plane can still lift toward the reader.
- The two drivers are interchangeable per plane and produce the same pixels (a test samples both at the same scroll
  offsets); 25 may force the FrameDriver on a browser where the ScrollDriver measures worse. Between keyframes the
  browser interpolates `matrix3d` by decomposition, not linearly, so 02's browser case also samples **midway** between
  keyframes against `planeMatrix`; a plane whose midway error exceeds 1 px is rebuilt with 48 samples, and one still
  above it falls back to the FrameDriver (V-1).
- A non-passive `wheel` listener (19's glide) makes Chrome route wheel scrolling through the main thread; the
  ScrollDriver still moves the scene on the compositor, but 19 measures its frame times with the listener attached.

### Layers (01; REF §3.5)

Two empty markers rendered by `SiteShell` (Wave 0, validation correction V-3): the **host**
`<div data-flyover-host hidden>` directly after `<SkipLink />` and **before** `.site-shell__frame`, and the **tail**
`<div data-flyover-tail hidden>` after `<FabLane />`. Why two, and why the host comes first: the scene must paint under
the content planes and the drawings over them **without** a negative `z-index` (which would paint under `<body>`'s own
ground wherever it does not propagate to the canvas) and **without** making `.site-shell` a stacking context (which would
confine the globe's `--z-floating` / `--z-hub-orb-open` under every body-level portal). Positioned boxes with `z-index:
auto` paint in tree order with the posed (transformed) content planes, so layers placed before the frame paint under
them, and layers with a positive `z-index` paint over them in the root stacking context, exactly where the globe's own
z-index is compared today.

When active, `flyover.css` clips `.site-shell` (`overflow: clip` — not a scroll container, so `position: sticky` in the
sidebar and margin keeps working; posed planes beyond the viewport create no scrollbar). The five layers are children of
the host, each `position: absolute` against the initial containing block (no ancestor is positioned: `.site-shell` is
not made one), `inset-inline: 0`, `top: 0`, the document's height in px (written on `layout`), `overflow: clip`, never
`fixed` or `sticky` (the iOS edge contract holds by construction). On iOS WebKit `<body>` is `position: relative;
isolation: isolate` (`base-interaction.css`, for its `::before` ground at `z-index: -1`), so there the layers are
positioned against `<body>`, which starts at the document's top: the coordinates are the same, the layers still paint
above that ground (z `auto` and positive in body's stacking context), and the globe's `--z-floating` is compared in the
same context as today (V-30). Back to front: `floor` (z auto, first: grid tiles,
bands, pulses), `under` (z auto, second: ribbon segments, holes, slab walls and footprints), then the content planes
(the frame comes after the host in tree order), then `margin` (z 1: rulers, callouts, marks, formulas, solids, cubes,
models, graphs) and `over` (z 2: leader lines that cross onto a slab, the inspector pills). The tail holds, in flow, the
`hud` (z `--z-floating` − 1: the game's start bar on the pad as a posed `div` plane, the game's bar, the touch
controls), the one live region, and 19's run-out spacer (the only box of the flyover with in-flow height).

**The chrome above the scene, with no patch** (V-4): the sidebar cell (`.site-sidebar`) and the margin column's content
boxes (its page slot, `.site-margin__rail` and `.site-margin__dock` — not the column's empty area, which is a margin lane)
are raised while active (`position: relative; z-index: 3`) and paint the page's own ground exactly as `<body>` does:
`background-color: var(--site-bg); background-image: var(--site-theme-wash, none); background-size: 100% 100%;
background-repeat: no-repeat; background-attachment: fixed` (and `background-image: none` under `html.ios-webkit`, as
`base-interaction.css` does for `<body>`), so a bought theme's viewport-held wash continues through them seamlessly and
the scene passes under the chrome. The phone globe and the pill are already above (`--z-floating`).

A **drawing plane** is a node a family creates in a layer through `ctx.plane({...})`: an `svg`, a `canvas` (a 2D tile
whose backing store follows `devicePixelRatio`, REF-N12) or a `div`, with a document anchor rectangle and a pose. Lying
drawings (rulers, callouts, formulas, grid tiles, dimension lines) have stand 0; standing ones (headings, solids,
models, graphs) stand at 90° or are billboards (yaw follows the camera). Wireframe objects compute their own 3D
rotation inside the tile and draw with the camera's projection for their anchor (`geometry.project`), so their
perspective agrees with the scene.

### Margins (01; O-16-6)

The **margin lanes** are the parts of the sheet beside the strip: on desktop, from the strip's edges outward to the
viewport edges (across the 40–48 px column padding, the margin column's empty area below its lists, and the space
outside the 1240 px frame), minus keep-outs; on a phone, an 18 px gutter each side plus an **edge band** overlapping
the strip's outer 24 px, where annotations may lie over the content's padding but never over text (Q8). **The lanes are wider than the
document** (V-17): the sheet runs on without end across its width, and away from the reading row the camera sees far
more of it than the viewport's width (the reference's phone stills are mostly void beside a narrow strip). So a lane's
outer edge at document row `y` is the sheet `x` whose projection at that row meets the viewport edge (bisection on
`geometry.project`, cached per layout and progress), never nearer than the viewport edge itself; drawings there have
sheet rects outside the document's width (negative `x`, or beyond `vw`), which is fine because only their posed result
is painted, clipped by the layer's own box. On a phone this is where the far field's formulas, solids, cubes and
models go; the 18 px gutter is only the reading row's lane. Families ask
`ctx.margins.reserve({ family, side, y, h, w, priority })` and get a slot or `null`; reservations never overlap, higher
priority wins, a family that gets `null` skips that drawing (no stacking, no overflow). **Keep-outs** are registered
rectangles in viewport or document space: the sidebar column, the margin column's lists and dock, the globe's lane
(phone: its docked circle plus 24 px; desktop: the sidebar's cell), the pill's lane (L1a), any open menu or dialog, and
the game's pad. RTL mirrors `start`/`end`.

### Hit regions (01, 12)

Content planes need nothing (P-2). The same listener raises two events to families: `pointer` (every pointer move over
the host's area, for leans and hovers) and `sheet-click` (a click that hit no content and no region, for 10's wave). A drawing that can be touched (a solid to throw, a cube to knock, a graph node to
drag, a model's lamp to swing) registers a **hit region** with a cursor (`grab` or `pointer`, E30) and handlers. The
layers stay `pointer-events: none` throughout (a drawing never receives an event itself); the engine's one set of
listeners is on `window` in the capture phase (`pointermove`, `pointerdown`, `pointerup`, `pointercancel`, `click`;
passive except `pointerdown` and `click`, which call `preventDefault`/`stopPropagation` only when a region claimed the
gesture), tests regions with `contains(vx, vy)` topmost first, and routes the gesture to the region under the pointer;
the cursor is written on `<html>` while the pointer is over a region and restored when it leaves (V-6). A claimed
gesture swallows the following `click` (REF §5), a drag past `DRAG_SLOP` and a tap alike (17 review: a knock's click
never reaches the page; a region that tells a tap from a drag does so itself). **Content wins** (V-20): a region is tested only
when the event's target is not inside `main#main-content` (the pointer is over a lane, the sheet between rows or the
run-out) or is inside a `station` or `title` plane; over any other content plane (a row, a key, a composer) the region
is skipped and the content keeps its native hit testing (P-2). So a station graph (15) hovering over a post never
steals the post's click, and a family need not prove its regions avoid content. The `pointer` event families receive is every `pointermove`, `pointerdown`, `pointerup` and
`pointercancel` the listener sees (read `e.type`; 11's key press uses `pointerdown`/`pointerup` on content).

### The scheduler (01; REF-N01, REF-N05, O-16-4)

`request(channel)` asks for the next frame; channels are `scroll`, `layout`, `transition`, `pointer`, `physics`,
`ambient`. One `requestAnimationFrame` callback runs a frame: read phase (measure if `layout` is dirty), compute
(camera, poses), write phase (driver), then each mounted family's `frame(ctx)`; a family returns `true` to keep a
`physics` or `ambient` frame coming. `dt` is clamped to `DT_MAX` (1/30 s). **Ambient** frames (pulses, turning solids,
formula parameters, tumbling cubes, graph trails, the map's drift) run only when the state is `active`, the document
is visible, the host intersects the viewport, the globe is closed, the quality tier allows them, and the last input
(scroll, pointer move, key, touch) was within `AMBIENT_IDLE_MS` (20 s); then ambient motion eases to a stop over 1 s and
**nothing is pending** until the next input. They tick at `AMBIENT_HZ` (30 on a fine pointer, 15 on a handheld or tier
1), never per frame. The scheduler exposes `window.__flyover` only under the debug surface (23).

### The globe (09; O-16-5)

The globe stays exactly where it is, above the scene, in both docks. Opening it **pauses** the flyover (state `paused`,
reason `globe-open`: no frame, no ambient, the scene frozen under the veil) and closing resumes; `GlobeNav` raises
`globe` on the bridge when `open` changes (no observer). The globe's lane is a keep-out. The camera's motion is fed to
the globe as a disturbance through the globe's existing scroll input (`engine.scroll(dy)` already turns a docked
globe with the page): when the flyover's camera speed changes sharply (the transition, a glide, the run-out) 09 raises
`emitFlyover('globe-kick', dy)`; `GlobeNav` (which already holds its mounted `GlobeView`) forwards it to one new public
method `GlobeView.kick(dy)`, the scroll handler's own body (`if (this.open || !this.onScreen) return;
this.engine.scroll(dy); this.wake()`), so the globe turns as if the world moved, respecting its own Globe motion
setting. The flyover never imports `lib/globe/` (V-7: no module-level handle, no globe code in the flyover chunk). The flyover creates no WebGL context; the globe's renderer is untouched.

### Accessibility (12; REF-N08, O-16-8)

The accessibility tree, the tab order and the reading order are the flat page's, because the DOM is the flat page's
(P-1). Everything the engine draws is in the four drawing layers (`floor`, `under`, `margin`, `over`), each `aria-hidden="true"`
and `inert`. The host and the tail themselves carry neither (V-2: `aria-hidden` and `inert` cannot be undone by a
descendant, so a hidden host would silence the live region and disable 22's real buttons); the tail holds the `hud`
(22's real buttons, never hidden) and the one polite live region (`<output aria-live="polite">`, 01) that announces "Flyover on" / "Flyover
off" / "Flyover is unavailable on this page" on state changes after the first. Focus rings are drawn by the browser on
the posed element (K10). A focused element is always brought to face the reader (12's focus raise). Annotation text is
decorative and duplicated from the page (names, sizes), so it is hidden from assistive technology on purpose; nothing
the flyover draws carries information the page lacks. Every label it draws is ink on `--site-bg` at full token
contrast (A1): `--site-text` for words, `--site-text-muted` only for line art and numerals ≥ 12 px that pass 4.5:1 in
both editions (the reference's 0.53-alpha grey failed this, §7).

### Engine API (Wave 0 freezes this in `lib/flyover/types.ts`)

```ts
export type FlyoverSetting = 'on' | 'off';
export type FlyoverState =
  | 'unsupported' | 'off' | 'loading' | 'entering' | 'active' | 'paused' | 'leaving' | 'failed';
export type FlyoverOffReason =
  | 'unsupported' | 'app-route' | 'not-a-surface' | 'reduced-motion' | 'still' | 'forced-colors'
  | 'setting' | 'page-toggle' | 'failed';
export type PauseReason = 'hidden' | 'offscreen' | 'globe-open' | 'dialog' | 'game';
export type SurfaceKind = 'feed' | 'thread' | 'profile' | 'discovery' | 'inbox' | 'collection' | 'reading';
export type PlaneKind =
  | 'row' | 'station' | 'title' | 'heading' | 'key' | 'media' | 'feature' | 'prose' | 'composer';
export type QualityTier = 0 | 1 | 2 | 3; // 0 planes only · 1 + floor, rulers, callouts · 2 + marks, formulas, slabs' walls · 3 everything, ambient at 30 Hz
export type LayerId = 'floor' | 'under' | 'margin' | 'over' | 'hud';
export type Channel = 'scroll' | 'layout' | 'transition' | 'pointer' | 'physics' | 'ambient';

export interface Viewport { w: number; h: number; dpr: number; scrollY: number; coarse: boolean; rtl: boolean; phone: boolean }
export interface DocRect { x: number; y: number; w: number; h: number } // document px
export interface Strip { left: number; right: number; top: number; bottom: number } // the reading column, document px

export interface Pose { lift: number; stand: number; yaw: number; raise: number } // px, rad, rad, 0..1
export interface Plane {
  readonly id: number;
  readonly el: HTMLElement;
  readonly kind: PlaneKind;
  rect: DocRect;
  pose: Pose;
  band: number; // index into bands, -1 when none
  readonly meta: { label?: string; time?: number; interactive: boolean };
}
export interface Band { id: string; start: number; end: number; label: string; tone: 0 | 1 }

export interface Camera {
  progress: number; // 0 flat .. 1 settled (04)
  rise: number; fade: number; // curves.rise(t), curves.fade(t)
  fov: number; pitch: number; height: number; distance: number; focusY: number;
}
export interface Projection { x: number; y: number; depth: number; scale: number; visible: boolean } // viewport px
export interface Geometry {
  camera(vp: Viewport, progress: number): Camera;
  ribbonAt(y: number, cam: Camera, vp: Viewport): { wy: number; wz: number; angle: number };
  project(x: number, y: number, lift: number, cam: Camera, vp: Viewport): Projection;
  planeMatrix(rect: DocRect, pose: Pose, cam: Camera, vp: Viewport): string; // a CSS matrix3d(...)
}
export interface Ink { text: string; muted: string; border: string; bg: string; subtle: string; sans: string; mono: string }

export interface FrameContext {
  now: number; dt: number; time: number; // time = the ambient clock, s (frozen when ambient is off)
  vp: Viewport; cam: Camera; geometry: Geometry; strip: Strip;
  planes: readonly Plane[]; bands: readonly Band[]; ink: Ink; tier: QualityTier; ambient: boolean;
}
export interface DrawingPlaneSpec {
  layer: LayerId; kind: 'svg' | 'canvas' | 'div'; rect: DocRect; pose?: Partial<Pose>; billboard?: boolean;
}
export interface DrawingPlane {
  readonly el: HTMLElement | SVGSVGElement | HTMLCanvasElement;
  readonly ctx2d: CanvasRenderingContext2D | null; // for kind 'canvas'
  rect: DocRect;
  setPose(p: Partial<Pose>): void;
  setRect(r: DocRect): void;
  remove(): void;
}
export interface MarginRequest {
  family: string; side: 'start' | 'end' | 'either'; y: number; h: number; w: number; minW?: number; priority: number;
}
export interface MarginSlot { readonly side: 'start' | 'end'; readonly rect: DocRect; release(): void }
export interface HitRegion {
  id: string; cursor: 'grab' | 'pointer';
  contains(vx: number, vy: number): boolean; // viewport px
  onDown?(e: PointerEvent): boolean; onMove?(e: PointerEvent): void; onUp?(e: PointerEvent): void;
  onHover?(inside: boolean): void;
}
export interface FamilyContext {
  plane(spec: DrawingPlaneSpec): DrawingPlane;
  margins: { reserve(r: MarginRequest): MarginSlot | null };
  hit: { add(r: HitRegion): () => void };
  keepOut: { add(id: string, rect: () => DOMRect | null): () => void };
  request(ch: Channel): void;
  labels: Readonly<Record<string, string>>; // filled by components/flyover/labels.ts and each feature's labels file
  format: { number(n: number, unit?: 'px' | 'meter' | 'degree'): string }; // Intl, the page's locale
  on(ev: 'layout' | 'theme' | 'tier' | 'state', fn: () => void): () => void;
  on(ev: 'pointer' | 'sheet-click', fn: (e: PointerEvent | MouseEvent) => void): () => void; // sheet-click: a click that hit no content and no region
  share<T>(key: string, value: T): void; // publish data for another family (15 shares 'nodes'; 22 reads them)
  read<T>(key: string): T | undefined;
  state(): FlyoverState;
  // V-5: runs fn inside the next frame's read phase, while every posed plane's transform is cleared, so
  // getBoundingClientRect() and Range rects inside planes are flat document geometry (22's word boxes, 08's anchors).
  measure(fn: () => void): void;
  // V-5: poses an element INSIDE a content plane relative to that plane (11's keycaps and propped pictures). The engine
  // writes `transform-style: preserve-3d` on the parent while any child is posed and restores both on release/teardown;
  // null when the parent has non-visible overflow (a child would be clipped flat). `setLocal` takes a matrix in the
  // parent's own untransformed coordinates (no perspective: the parent's matrix already projects).
  child(el: HTMLElement, parent: Plane): ChildPlane | null;
}
export interface ChildPlane { readonly el: HTMLElement; readonly parent: Plane; setLocal(m: string | null): void; release(): void }
export type BandSource = (planes: readonly Plane[], now: number, zone: string) => Band[];
export interface DrawingFamily {
  id: string;
  minTier: QualityTier;
  ambient?: boolean;
  mount(ctx: FamilyContext): void;
  layout?(f: FrameContext): void;
  frame(f: FrameContext): boolean; // true = keep frames coming (physics or ambient)
  unmount(): void;
}
export interface FlyoverHandle {
  state(): FlyoverState;
  reason(): FlyoverOffReason | null;
  togglePage(): void; // Shift + ~ (03)
  on(ev: 'state', fn: (s: FlyoverState) => void): () => void;
  stop(): void;
}
```

`bridge.ts` (Wave 0, complete): `emitFlyover(ev: 'theme' | 'globe' | 'globe-kick' | 'setting' | 'route' | 'invalidate' |
'toggle-page' | 'state' | 'transition', detail?: unknown)` and `onFlyover(ev, fn)` (the engine raises `state` with the
`FlyoverState` and `transition` with the progress; `globe-kick` with a `dy` in px, which 09 raises
from the engine and `GlobeNav` forwards to its mounted view — V-7; the site raises the rest); a `Map` of listeners, no DOM events, no dependencies, so
`Providers`, `GlobeNav` and the settings row can raise events whether or not the engine has loaded.

`families/index.ts` (Wave 0, anchored): `export const FAMILIES: Record<string, () => Promise<{ family: DrawingFamily }>>`
with one line per family under its feature's anchor (`// s16-05 grid-floor` then
`ribbon: () => import('./ribbon'),` …). Before the family exists, its line is absent; the feature adds it.

### How a surface opts in (01 contract; 06, 20, 21, 24, 26 adopt)

1. Its list root carries `data-flyover-surface="<SurfaceKind>"` in **every state the route renders** — the loading
   skeleton or Suspense fallback included (V-25: the installer checks once, at idle or on the first scroll, and again
   only on a route change, so a marker that appears only after the data lands would never start the engine): either `<Spine flyover="feed">` (Wave 0 adds the
   optional `flyover?: SurfaceKind` prop to `components/ui/spine.tsx`, which renders only the attribute) or
   `<FlyoverSurface kind="reading">` (`components/flyover/FlyoverSurface.tsx`, Wave 0: a `div` with the attribute and
   nothing else, for a list that is not a spine).
2. Its route pattern's row in `FLYOVER_SURFACES` (`lib/flyover/surfaces.ts`) is flipped to `enabled: true` by the
   feature that adopts it, with a test that renders the surface's markup and finds the marker.
3. If the list is windowed (`VirtualPostList`, `TagColumn`, `QotdPage`, community panels), it widens its window while
   the flyover is active (`useFlyoverOverscan()` from `components/flyover/useFlyoverOverscan.ts`, Wave 0 stub returning
   0, 01 implements: the extra px above the viewport the wall needs, read from the bridge). A windowed list also raises
   `emitFlyover('invalidate')` when its rendered range changes while the flyover is active (V-8): mounting and
   unmounting rows inside a fixed-height container changes no observed box size, so 01's one `ResizeObserver` cannot see
   it, and the flyover may not add a `MutationObserver` (B3); without the event a newly mounted row would stay flat.
4. Its band source (optional): stations it already renders become bands automatically; a surface kind may register a
   `BandSource` in `BAND_SOURCES` (`lib/flyover/band-sources.ts`, Wave 0, anchored) to derive them (06's time bands:
   "Last hour", "Today", "Yesterday", "This week", "Earlier", from each row's `<time dateTime>`).

### Surfaces (O-16-1)

"Scrolling content" is a `_site` page whose main column is a list or a reading column that runs past one viewport.

| Family | Routes (patterns) | Feature | Wave |
| --- | --- | --- | --- |
| Home feed | `/` (For you, Following) | 06 | 2 |
| Posts and threads | `/u/$userid/post/$postid`, `/thread/$rootId`, `/feeds/$id`, `/series/$id` | 20 | 7 |
| People and discovery | `/u/$userid`, `/explore` (with its search; `/search` is a redirect there), `/tag/$tag`, `/c/$slug`, `/c/$slug/read/$id`, `/follows` | 21 | 7 |
| Inbox and collections | `/messages` (the inbox list: notifications and conversations; not a conversation, not requests), `/saves`, `/lists/$id`, `/history`, `/drafts`, `/qotd` | 24 | 8 |
| Reading | `/blog/$slug`, `/news`, `/news/$slug`, `/library`, `/reading`, `/site-history` | 26 | 9 |

Excluded, with reasons (`FLYOVER_EXCLUDED` holds each as data, and a test holds that no excluded pattern is enabled):

| Excluded | Why |
| --- | --- |
| Full-screen games and apps (`html.app-route`, L8) | They are not the site tier and keep their own look and their own canvases. |
| A conversation (`/messages/$conversationId`), group chat | Bottom-anchored, a composer always focused; tilting a chat you type into helps nobody. |
| Settings, account, security, wallet, store, checkout, membership | Forms and money: a control must sit exactly where the reader expects it. |
| Admin, moderation queue, analytics, developer console | Tools and data tables (D10 is open). |
| Composer and editors (compose sheet, article editor, MDX editor) | Editing surfaces. |
| Login, legal (terms, privacy, cookies, copyright), help | Top-level or reference pages where the original must be literal. |
| Catalogues of tiles (games and apps grid, store, library collections grid) | A 2D tile grid needs a slab layout of its own and a buy path; recorded as a follow-up. |
| Dialogs, sheets, menus, popovers anywhere | Overlays are chrome (P-7). |
| Island documents (`features/*/island.tsx`: Cursed Logic, Nightrail, Signal Forge, Vega, Void Breaker) | Islands never reach the site shell (`islands.test.ts`); they are games anyway. |

### Quality tiers (01 static; 25 adaptive)

Tier 3 (desktop fine pointer, `deviceMemory` ≥ 8 or unknown, `hardwareConcurrency` ≥ 8): everything, ambient at
30 Hz. Tier 2 (laptops, tablets): no ambient trails on graphs, half the formulas, cubes in one patch. Tier 1 (phones,
`saveData`, `deviceMemory` < 4): planes, floor, bands, rulers, callouts, headings, slabs' outlines only; ambient at
15 Hz, pulses only. Tier 0 (a measured overrun, 25): planes and floor only, no ambient. A family declares `minTier`;
25 moves the tier at run time from frame-time measurements (p95 over 2 s above 20 ms drops one tier; 30 s below 10 ms
raises one, never above the static ceiling), and announces nothing (it is not a state change the reader asked for).

## REF traceability

Every requirement of the reference, where it lands. **M** matched, **B** bettered, **A** adapted (with the change),
**D** dropped (with the reason).

| REF | Requirement | Feature | | How |
| --- | --- | --- | --- | --- |
| F01 | A distinct flyover presentation, entered and left without a page load | 01, 04 | M | The engine state machine and the lift / set-down. |
| F02 | Keybind `Shift + ~`, ignored in fields, dialogs, menus, modifiers, repeat, IME | 03 | A | Kept as a per-page convenience toggle with the reference's exact guards; never the default, never persisted (O-16-2, Q9). |
| F03 | A visible control, offered only on desktop fine pointers | 03 | A | The Appearance row everywhere, plus a dock toggle in the desktop margin (≥ 1280 px, fine pointer). |
| F04 | URL parameter entry on any viewport | 03 | A | `?flyover=on` / `?flyover=off` force the page state for that load (QA and links); default-on makes entry moot. |
| F05 | Exit via key, control, `Escape`, navigation | 03, 04 | A | Key and dock toggle and setting turn it off; navigation to a non-surface ends it instantly. `Escape` is **dropped** as an exit: it closes menus, dialogs and the globe everywhere on the site, and a default-on mode must not be lost to a stray Escape. |
| F06 | Five states with a polite live region | 01 | B | Eight states (adds `loading`, `paused`, `leaving`); the same polite announcements, translated. |
| F07 | Capability detection; unsupported sees the normal page | 01, 03 | B | Needs only CSS 3D transforms, so every current browser is supported; the rest see the original. |
| F08 | Runtime failure falls back for the session | 01 | M | No first frame within 3 s, an exception in a frame or a family, or a frame budget collapse (25) → original page, `failed` for the tab, announced. |
| F09 | Prefetch on intent | 01 | A | Default-on: the engine loads at idle or on the first scroll on a surface page; nothing loads on other pages or for a reader who is off. |
| F10 | On: 240 ms crossfade, 800 ms tilt, curves, rise from 35 %, chrome fade in the first third | 04 | M | The same timings and curves; the crossfade is the host layers' 240 ms opacity (the DOM never changes, so no view transition is needed). |
| F11 | Off: reversed, 320 ms crossfade, teardown, reading position kept | 04 | B | Reversed tilt, 320 ms fade of the layers; the position needs no correction because layout never changed (P-1). |
| F12 | Print gets the normal page | 01 | B | `@media print` in `flyover.css`: no teardown, no rebuild. |
| F13 | Live DOM in the scene, updated when the DOM changes | 01 | B | The scene *is* the live DOM; nothing is captured. |
| F14 | 5 H window, 64 segments, exponential curl to 80° facing the camera | 02, 05 | M | Same constants; phones gentler (Q8). Rows are rigid planes on the curve; the ribbon is 64 floor tiles. |
| F15 | Camera pitch −90° → −30°, fov 50° → 45°, focus at centre | 02 | A | Same camera; the focus row is 0.45 H on phones; plus the reading lift so the post being read is legible. |
| F16 | Key light, pool light, soft shadows, fog | 05, 07 | A | Engraving instead of lighting (P-6): shaded walls hatched toward the key light's azimuth (−41°), the pool under the reader is full-ink grid, distance is told by stepping line art from `--site-text` to `--site-text-muted` to `--site-border` between 11.3 H and 12.9 H (the reference's fog range); slab "shadows" are hatched footprints. |
| F17 | Infinite grid floor, major/minor/diagonal, following the bend | 05 | M | 6 major columns across the strip width, 10 minor per major, diagonals, fade below 6 px spacing, beyond the strip to the viewport edges. |
| F18 | Light pulses along the grid away from the camera | 05 | M | On half the major columns, seeded speeds around 495 px/s, 300 px tails; ambient. |
| F19 | Section colour bands | 05, 06 | A | Tonal bands (`--site-bg` / `--site-bg-subtle`) per station or time band, a band rule at each boundary; a bought theme's own tokens colour them. No accent exists to colour them otherwise. |
| F20 | Blocks rise into outlined, lit slabs with shadows | 07 | A | Rows lift into slabs with hairline top outlines, walls, engraved shading and hatched footprints. |
| F21 | Headings as extruded 3D text, arrival spin, pointer lean, click wave | 10 | M | Standing headings with a wireframe extrusion (stroked depth layers), spin-settle, lean, wave. |
| F22 | Buttons as tilted keycaps with press springs | 11 | M | Action words and buttons in rows stand off 22 px at 42° with 7 px walls; press spring (stiffness 900). |
| F23 | Device mock-ups tilt up | 11 | A | Pictures and videos in posts prop up 35° with a 14 px frame; a portrait picture is framed as a device. |
| F24 | A featured 3D object with ring, ticks and stubs | 11 | A | The sitewide announcement, the question of the day and the fortune lift as featured objects on a turntable drawing. |
| F25 | Rulers every 500 px with section names | 08 | M | Both strip edges, px readings, station and band names; mirrored in RTL. |
| F26 | Leader-line callouts naming each card | 08 | A | Each post is named by its author and time (never its text, so a content warning cannot leak). |
| F27 | Engineering annotations, exponential plot with numbered nodes | 13, 15 | M | x(t), y(t), z(t), θ, Δx on slabs (13); the plot with nodes 01–11 heads the surface map (15). |
| F28 | Margin formulas with live mini-plots | 14 | M | Every 700 px, alternating sides, live plots, parameter readouts; upright DM Mono, not italic. |
| F29 | Floating wireframe solids, grab and throw | 16 | M | Torus, icosahedron, trefoil, sphere, Möbius strip, helix, saddle, tesseract, plus two of ours. |
| F30 | Tumbling cubes, pause, hover light, knock | 17 | M | 5×4 patches, roll, 0.6–2.4 s pauses, hover lean, two knocks. |
| F31 | Click-to-raise a card, settle with scroll distance | 12 | A | Raise on hover dwell, keyboard focus and typing (a click on a post opens it, as on the flat page); the reading lift raises the post at the reading row. |
| F32 | Inspect overlay: hatched walls, corner dots, size and type pills | 13 | M | On raised rows: hatched walls, corner dots, `W × H` px and the type spec (`DM Sans 15/1.5 · 400`). |
| F33 | Wireframe environment models with metric dimensions, swing and knock | 18 | A | Original RMH models (arcade cabinet, record player, studio desk, bookshelf, lamp, headphones on a hook…) with dimensions in metres; swinging and knockable parts. |
| F34 | Per-section node graphs with labels, drag, springs | 15 | M | Over each station or band: a hub with its label and the band's authors as nodes; drag and spring back; particle trails. |
| F35 | The hero graph in 3D with ground rings | 15 | A | The surface map at the top: hubs are the kinds of items loaded, nodes the items, ground rings, thumbnails. |
| F36 | Mono labels and pills | 08, 13 | M | `t-meta` metrics (DM Mono 12, 400). |
| F37 | Index rail with journey lines | 09 | A | The desktop sidebar's current section fans hairlines to the stations on the strip. |
| F38 | Navigation stays usable; its backdrop hands over; hidden in the game | 09 | A | The sidebar and the globe stay and are never hidden (O-16-5); in the game the sidebar is `inert`, still drawn. |
| F39 | Run-out past the end into a platform with a page-width dimension | 19 | M | Over-scroll up to `0.7H − min(250, 0.34H)` into a platform with "page W = 640 px". |
| F40 | Mini-game at the run-out | 22 | M | Spine Run: an original game with the same mechanics, timer, grade, mute, close. |
| F41 | Pointer-to-DOM mapping | 01 | B | Native (P-2). |
| F42 | Cursor feedback per target | 01, 12 | M | `grab`, `grabbing`, `pointer` over drawings; the page's own cursors elsewhere. |
| F43 | Real Tab order and focus ring; hash links | 12 | B | Native; hash links need nothing (layout unchanged). |
| F44 | Smooth scroll: 0.75 s wheel, trackpad 0.1 s, anchors 1.2 s, off on coarse and reduced | 19 | M | Fine pointers only, while active; nested scrollers, zoom and keyboard untouched. |
| F45 | Control icon morphs square → cube with curve | 03 | M | `FlyoverIcon`, in the Appearance row and the dock toggle. |
| F46 | The control arrives after the hero with a conic reveal | 03 | A | The dock toggle arrives once the page is scrolled past the first screen, revealed by a drawn stroke (no `mask`, B2). |
| F47 | Console teaser | 23 | M | An original plot of the bend with a riding dot and a line that says where the setting is. |
| F48 | Live media keeps playing; motion stages pause until raised | 11 | A | Media is live DOM and plays by the site's existing rules; "pause until raised" is **dropped**: autoplay is already governed by the media and data-saver rules, and a second rule would contradict them. |
| F49 | Resize rebuilds without leaving the mode | 01, 02 | M | Re-measure, re-pose, re-lay margins; state kept. |
| F50 | Phones render the same scene | 02, 08, 25 | B | On by default on phones, with a gentler curl, gutter margins and tier 1. |
| N01 | On-demand rendering; nothing hidden or off-screen | 01 | M | The scheduler (P-4). |
| N02 | Lazy loading | 01 | A | At idle on a surface, never on the critical path (O-16-9). |
| N03 | Upload only the window; throttle recapture; refine after stillness | 01, 02 | A | No textures: pose only the window; re-measure at 80 ms / 1 s; keyframes rebuilt only on layout change. |
| N04 | Offscreen sections skip layout | 01 | M | `feed-card-cv` stays; posed planes are made visible. |
| N05 | Time-based motion, `dt` clamped to 1/30 s | 01 | M | `DT_MAX`. |
| N06 | Graceful failure | 01 | M | As F08. |
| N07 | No persistence | 03 | A | Reversed by the owner (O-16-2): the setting persists per account and device; the page toggle does not. |
| N08 | Accessible DOM, announced state, safe keybinds | 01, 03, 12 | B | The DOM is unchanged; the host is hidden from AT; announcements translated. |
| N09 | Reduced motion: no ambient, instant, no smooth scroll | 03 | B | Reduced motion turns the flyover off entirely, live (O-16-3). |
| N10 | Full teardown restores the exact DOM, scroll and styles | 01 | M | Every inline style the engine wrote is restored from a saved copy; a test diffs the DOM before and after. |
| N11 | Wide-gamut colour | — | D | No colour to widen: the flyover is ink in `--site-*` tokens (P-6); a bought theme keeps its own values. |
| N12 | High DPI, MSAA, texture scale | 01 | A | Canvas tiles at `devicePixelRatio`, SVG is resolution-free, the DOM is the browser's own. |
| N13 | Analytics on activation and fallback | 23 | A | Anonymous samples through the existing `/api/rum` beacon: off reasons, fallbacks, tier changes, frame times; no third party, no account id (Q10). |
| N14 | A debug surface behind a query parameter | 23 | M | `?flyover-debug`: a state panel and `window.__flyover`. |

### Visual element coverage (E1–E32)

| E | Element | Feature | | Counterpart |
| --- | --- | --- | --- | --- |
| E1 | Void | 05 | A | The sheet beyond the strip is `--site-bg` with the grid; Day is paper, Night is graphite. |
| E2 | Floor grid | 05 | M | |
| E3 | Grid pulses | 05 | M | |
| E4 | Strip | 02, 05 | B | The live DOM itself on 64 ribbon tiles. |
| E5 | Section colour bands | 05, 06 | A | Tonal bands from stations and time bands. |
| E6 | Slabs | 07 | M | |
| E7 | Standing headings | 10 | M | |
| E8 | Floating buttons | 11 | M | |
| E9 | Phone mock-ups | 11 | A | Propped pictures and videos. |
| E10 | Product object | 11 | A | Featured objects on a turntable. |
| E11 | Rulers | 08 | M | |
| E12 | Callouts | 08 | M | |
| E13 | Maths annotations | 13 | M | |
| E14 | Formulas | 14 | M | |
| E15 | Floating wireframe solids | 16 | B | Ten solids, throwable, with their name and a dimension. |
| E16 | Tumbling cubes | 17 | M | |
| E17 | Raised card | 12 | A | Reading lift, hover dwell, focus, typing. |
| E18 | Inspect overlay | 13 | M | |
| E19 | Wireframe stores | 18 | A | RMH models. |
| E20 | Section graphs | 15 | M | |
| E21 | Hero graph in 3D | 15 | A | The surface map. |
| E22 | Labels | 08, 13, 15 | M | |
| E23 | Index rail journey lines | 09 | A | From the sidebar. |
| E24 | Scroll hint | 08 | M | A double chevron drawn on the sheet below the surface's head while at the top. |
| E25 | Navigation fade | 09 | A | The sidebar stays (O-16-5); its rule becomes the scene's frame edge. |
| E26 | Run-out platform | 19 | M | |
| E27 | Game UI | 22 | M | |
| E28 | Ball | 22 | A | An original "bead": an ink node with satellites on hairlines. |
| E29 | Holes | 05, 22 | M | Funnels in the grid between stations. |
| E30 | Cursor | 01, 12 | M | |
| E31 | Selection, focus ring | 12 | B | Native, on the posed element. |
| E32 | Console art | 23 | M | |

**Count:** 32 elements: 19 matched (M), 3 bettered (B: E4, E15, E31), 10 adapted to Steel or to RMH content with a
stated counterpart (A: E1, E5, E9, E10, E17, E19, E21, E23, E25, E28), none dropped. Elements the reference lacks that
we add: the reading lift (02, 12), the typing lift (12), the surface map's live counts (15), the time bands (06), the
journey lines from a real navigation (09), the globe's kick (09), the model catalogue (18) and the solids' names and
dimensions (16). Of the 64 REF requirements: 29 matched, 10 bettered, 24 adapted, 1 dropped (N11, wide-gamut colour:
there is no colour to widen); within adapted rows, two halves are dropped with reasons (F05's `Escape` exit, F48's
pause-until-raised).

## Dependency graph

```
Wave 0 (types, constants, curves, bridge, registries, host, markers, gates' slots, namespaces)
 ├─ 01 engine-core ──┬─ 04 on-off-transitions
 ├─ 02 ribbon-camera ┤─ 05 grid-floor ──────────────┬─ 19 glide-runout ── 22 runout-game
 └─ 03 flyover-setting ─ 06 home-feed ─┬─ 15 node-graphs ──────────────┘          (22 also eats 15's nodes; the page's words, headings included, are its own)
                       │               ├─ 20 posts-threads, 21 people-discovery, 24 inbox-collections, 26 reading-surfaces
                       │               └─ 23 flyover-telemetry (needs 03's reasons)
   01+02 ─ 07 slabs ─┬─ 11 keycaps-media
                     ├─ 12 reading-lift
                     └─ 13 engineering-marks
   01+02 ─ 08 rulers-callouts, 09 globe-and-sidebar, 10 standing-headings, 14 formula-plots,
           16 wireframe-solids, 17 tumbling-cubes, 18 wireframe-models
   all families ─ 25 adaptive-quality
```

## Waves

| Wave | Slot A                 | Slot B                 | Slot C                |
| ---- | ---------------------- | ---------------------- | --------------------- |
| 1    | 01 engine-core         | 02 ribbon-camera       | 03 flyover-setting    |
| 2    | 04 on-off-transitions  | 05 grid-floor          | 06 home-feed          |
| 3    | 07 slabs               | 08 rulers-callouts     | 09 globe-and-sidebar  |
| 4    | 10 standing-headings   | 11 keycaps-media       | 12 reading-lift       |
| 5    | 13 engineering-marks   | 14 formula-plots       | 15 node-graphs        |
| 6    | 16 wireframe-solids    | 17 tumbling-cubes      | 18 wireframe-models   |
| 7    | 19 glide-runout        | 20 posts-threads       | 21 people-discovery   |
| 8    | 22 runout-game         | 23 flyover-telemetry   | 24 inbox-collections  |
| 9    | 25 adaptive-quality    | 26 reading-surfaces    | —                     |

Why this order: Wave 1 builds the three foundations in parallel against the frozen contract (01 runs on Wave 0's flat
stub geometry until 02 merges; 02 is pure maths and drivers tested on synthetic planes; 03 touches only settings,
prepaint and sync). Wave 2 makes it visible: the lift, the floor and the first real surface, so every later family is
built and screenshotted on the real home feed. Waves 3–6 add the scene and the margin families in parallel (each its
own family file, stylesheet and anchor line; none edits another's). Wave 7 adds the run-out (needed by the game) and
the first two surface families; Wave 8 the game, telemetry and the third; Wave 9 tunes quality across everything and
adds the reading surfaces, whose long prose is the heaviest scene.

**The rule the waves keep:** no two features of one wave edit the same file unless it is anchored (each under its own
Wave 0 line) or a locale JSON (union-merged; every key is prefixed by the feature's slug, so the union never collides).

## Wave 0 — scaffolding (integration commits it before Wave 1)

1. **Namespaces** (sorted place in `NAMESPACES`, `lib/i18n/config.ts`; checked free at `d047c192b`): `flyover`,
   `flyover-feed`, `flyover-game`, `flyover-marks`, `flyover-settings`. Create each `locales/en/<ns>.json` as `{}` and
   a newline. Run `lib/__tests__/i18n-catalogs.test.ts` and `lib/__tests__/i18n-config.test.ts`. Who writes which: 01, 04,
   09, 12, 19, 23, 25 → `flyover`; 03 → `flyover-settings`; 06, 20, 21, 24, 26 → `flyover-feed`; 08, 10, 11, 13, 14, 15,
   16, 17, 18 → `flyover-marks`; 22 → `flyover-game`. Keys are prefixed with the feature's slug's first word
   (`engine-`, `setting-`, `feed-`, `rulers-`, `game-` …).
2. **`lib/flyover/types.ts`** exactly as §Engine API; **`lib/flyover/constants.ts`** with every number this plan and
   the features cite (§Constants below), each with a comment naming its REF id or owner decision;
   **`lib/flyover/curves.ts`** complete with `lib/flyover/__tests__/curves.product.test.ts` (rise is 0 until t = 0.35,
   fade reaches 1 at t = 1/3, expCurl(0) = 0 and expCurl(1) = 1); **`lib/flyover/bridge.ts`** complete with
   `lib/flyover/__tests__/bridge.test.ts`.
3. **Stubs that let Wave 1 build in parallel:** `lib/flyover/geometry.ts` exporting `flatGeometry: Geometry` (identity
   matrices: the flat page) and `geometry = flatGeometry` (02 replaces the binding); `lib/flyover/engine.ts` exporting
   `startFlyover(): FlyoverHandle | null` returning `null`; `lib/flyover/eligibility.ts` exporting `resolveFlyover`
   that returns `{ on: false, reason: 'unsupported' }`; `components/flyover/boot.ts` that does nothing yet but carries
   one anchor per feature (`// s16-01 engine-core` … `// s16-26 reading-surfaces`) where each adds its stylesheet and
   labels imports;
   `components/flyover/install.ts` exporting `installFlyover(router)` that does nothing;
   `components/flyover/useFlyoverOverscan.ts` returning 0; `components/flyover/FlyoverSurface.tsx` (complete: a `div`
   with `data-flyover-surface={kind}` and its children).
4. **Registries:** `lib/flyover/band-sources.ts` with `BAND_SOURCES: Partial<Record<SurfaceKind, BandSource>> = {}`
   and the anchors `// s16-06 home-feed`, `// s16-20 posts-threads`, `// s16-21 people-discovery`,
   `// s16-24 inbox-collections`, `// s16-26 reading-surfaces`. `lib/flyover/families/index.ts` with `FAMILIES = {}` and the anchors, in feature order: `// s16-05
   grid-floor`, `// s16-07 slabs`, `// s16-08 rulers-callouts`, `// s16-09 globe-and-sidebar`, `// s16-10
   standing-headings`, `// s16-11 keycaps-media`, `// s16-13 engineering-marks`, `// s16-14 formula-plots`,
   `// s16-15 node-graphs`, `// s16-16 wireframe-solids`, `// s16-17 tumbling-cubes`, `// s16-18 wireframe-models`,
   `// s16-19 glide-runout`. `lib/flyover/surfaces.ts` with `FLYOVER_SURFACES` (every row of §Surfaces, `enabled:
   false`, `owner: 's16-NN'`, one block per surface family headed by its owner's anchor comment and separated by a
   blank line, so two features of a wave never touch adjacent lines) and `FLYOVER_EXCLUDED` (every row of the excluded
   table, with its reason), plus
   `lib/flyover/__tests__/surfaces.test.ts` (patterns parse; no excluded pattern is enabled; each enabled row names an
   owner whose feature file exists).
5. **Markup (the only change to the flat page):** `SiteShell` renders `<div data-flyover-host hidden />` directly after
   `<SkipLink />` (before `.site-shell__frame`) and `<div data-flyover-tail hidden />` after `<FabLane />` (§Layers says
   why there are two and why neither is `aria-hidden` or `inert`); `Spine` takes `flyover?: SurfaceKind` and renders `data-flyover-surface` when given. Update
   `components/shell/__tests__/shell.test.tsx` deliberately for the host (say so). `app/router.tsx` calls
   `installFlyover(router)` beside `installChrome(router)`. `HomeFeed`'s two `Spine`s (the feed's and `FeedSkeleton`'s,
   V-25) get `flyover="feed"` (the marker
   only; its `FLYOVER_SURFACES` row stays `enabled: false` until 06, so before Wave 2 the flyover runs on `/` only with
   `?flyover=on`, 03's QA override, which Wave 1 uses for its browser checks).
6. **Storage lines** in `lib/device-data/registry.ts`: `rmh-flyover` (03, in the `site-preferences` list beside
   `rmh-jelly-motion`) and a `sessionStorage` entry `rmh-flyover-failed` (01), with descriptions.
7. **Gate slots** (named, documented, scoped to the flyover; no rule is loosened for anything else):
   - `lib/__tests__/keyframes-sanctioned.test.ts`: an anchor `// --- Sprint 16 flyover (O-16-4) ---` in `SANCTIONED`;
     the plan is that no flyover sheet declares `@keyframes` (motion is the scheduler's or WAAPI's), so the anchor
     stays empty unless a feature proves a need, adding its line with a reason.
   - `lib/__tests__/raf-loop-allowlist.test.ts`: **not** touched in Wave 0 (a listed file that does not exist fails);
     01 adds `lib/flyover/scheduler.ts` with its settle proof in its own commit. No other flyover file may call
     `requestAnimationFrame`; `lib/flyover/__tests__/one-clock.test.ts` (01) scans `lib/flyover/**` and
     `components/flyover/**` for it.
   - `testing/e2e/steel-rest.mjs`: 01 adds the flyover pass (§Gates). Wave 0 adds nothing.
   - Steel: `docs/plans/2026-11-11-steel-design-implementation.md` gains a short section "Flyover (owner, 2026-12-01)"
     after §11 that states O-16-4's amendments and their scope (`lib/flyover/**`, `components/flyover/**`, only while
     `html[data-flyover-active]`), and `design.md` one line pointing to it; `CLAUDE.md` §"Design system: Steel" one
     sentence. These are documentation of the owner's decision, written by integration in Wave 0.
8. **The browser harness:** `testing/e2e/flyover.mjs` (new): it seeds a throwaway database through the integration
   suite's helpers (`docs/testing.md` §8) with 120 posts over eight days from twelve members (pictures in a third,
   links in a fifth, two polls, one content warning), signs in a member, and runs named cases (`--case <slug>`, one
   anchored `case` block per feature: `// s16-01 engine-core` … `// s16-26 reading-surfaces`), each in Day and Night, at
   1280×800 and 390×844, and once in `ar`, writing screenshots to `/home/user/wt/.s16-shots/<slug>/`. It provides three
   probes every case uses (plus `a11ySnapshot(page)`, V-11: `locator('body').ariaSnapshot()` and the CDP
   `Accessibility.getFullAXTree` roles and names, since `page.accessibility.snapshot()` is gone from Playwright 1.65; both
   taken with the `[data-flyover-host]` and `[data-flyover-tail]` subtrees removed from the comparison, because the
   tail's live region is the flyover's one intended addition to the tree): `frameTimes(page, ms)` (long-animation-frame and rAF deltas while a scripted scroll runs:
   p50, p95, max), `rest(page)` (the steel-rest instrumentation: frames pending and requested, contexts, workers,
   observers) and `compareOff(page, route)` (screenshots with the setting Off against the base branch's, pixel for
   pixel). Run with a production build (§Machine budget).
9. **Docs:** `docs/flyover.md` (new, the reference page for the feature; added to the "Reference" toctree in
   `docs/index.md`) with this plan's architecture summary and one `##` section per feature headed by its anchor
   comment `<!-- s16-NN slug -->`, each feature filling its own section.
10. Outside `docs/autonomous/sprint-16/`: `.prettierignore` gains `/docs/autonomous/sprint-16/` after sprint 15's line
   with the same comment, and `docs/autonomous/README.md` the sprint 16 row (both done by the design commit).
11. Commit Wave 0 through the gate. Touched-files type check over the new `lib/flyover/*.ts`, `components/flyover/*`,
    `components/ui/spine.tsx`, `components/shell/SiteShell.tsx`, `app/router.tsx`, `components/feed/HomeFeed.tsx`: 0
   errors. `lib/flyover/**/*.ts` joins `tsconfig.strict.json`'s `include` (the strict island only grows; `components/flyover`
   stays out, since the island also checks everything its files import and React components would pull in the site).

**Wave 0 as built (integration, 2026-12-02).** Where the code asked for a small change, Wave 0 made it and the briefs say
so: (a) `constants.ts` also names the two storage keys, `FLYOVER_KEY` and `FLYOVER_FAILED_KEY`, because the device
registry's "no dead lines" test fails a registry line no source names (03's `prefs.ts` re-exports `FLYOVER_KEY`);
(b) `surfaces.ts` also exports `parsePattern`, `matchPattern` and `surfaceFor(pathname)`, so boot (01) and eligibility
(03) share one matcher, and `FLYOVER_EXCLUDED` rows carry the route patterns each covers (`/*` = the path and below);
(c) `eligibility.ts` fixes `EligibilityInput` and stubs `readEligibilityInput`, and `startFlyover` takes optional
`{ labels }`, so 01 and 03 agree while built in parallel; (d) `boot.ts` exports `labelSources`, which each feature
pushes to under its anchor; (e) the root `CLAUDE.md` no longer has a "Design system: Steel" section, so its sentence
joined the Steel bullet of "Contracts to check before editing"; (f) the harness's case is
`{ routes, async run(h) }`, its own `harness` case checks the markers, and `--compare-off` compares against a baseline
recorded from a base-branch build with `--record-base`; it seeds through `testing/integration/lib/client.ts` (one real
sign-up, the rest SQL), not `fresh-member.ts`, which needs vitest's `inject`; (g) the touched-files type check leaves out
`app/router.tsx`, which imports the generated route tree and so the whole site (killed for memory at 6 GB); its change is
one import and one call with the same router type `installChrome` takes.

### Constants (Wave 0 writes them; features cite them by name)

`TRANSITION_MS` 800 · `FADE_IN_MS` 240 · `FADE_OUT_MS` 320 · `RISE_FROM` 0.35 · `FADE_UNTIL` 1/3 (F10) ·
`FOLD_DEG` 80 · `SHARPNESS` 6.54 · `FOLD_DEG_PHONE` 62 · `SHARPNESS_PHONE` 5.2 · `SEGMENTS` 64 · `WINDOW_ABOVE` 3 ·
`WINDOW_BELOW` 2 · `BEND_SPAN` 1.0 (F14; 2.6 until V-32) · `PITCH_FLAT` −90 · `PITCH_SET` −30.2 · `FOV_FLAT` 50 · `FOV_SET` 45 ·
`CAM_HEIGHT` 1.015 · `FOCUS` 0.5 · `FOCUS_PHONE` 0.45 (F15) · `READ_HALF` 0.22 · `READ_LIFT_DEG` 34 ·
`READ_MIN_SCALE` 0.82 (reading lift) · `INK_NEAR` 11.3 · `INK_FAR` 12.9 (F16, in H) · `GRID_MAJORS` 6 ·
`GRID_MINORS` 10 · `GRID_MIN_SPACING` 6 (E2) · `PULSE_SPEED` 495 · `PULSE_TAIL` 300 (E3) · `SLAB_LIFT` 18 ·
`SLAB_LIFT_RAISED` 34 · `TITLE_LIFT` 34 · `TITLE_FLOAT` 60 (E7) · `KEY_LIFT` 22 · `KEY_TILT_DEG` 42 · `KEY_DEPTH` 7 ·
`PRESS_STIFFNESS` 900 · `PRESS_DAMPING` 22 (E8) · `MEDIA_TILT_DEG` 35 · `MEDIA_DEPTH` 14 (E9) · `RULER_STEP` 500 (E11)
· `FORMULA_STEP` 700 · `FORMULA_OFFSET` 110 (E14) · `SOLID_STEP` 2000 · `SOLID_FLOAT` 0.11 · `SOLID_SIZE` 0.23 (E15) ·
`CUBE_PATCH` [5, 4] · `CUBE_PAUSE` [0.6, 2.4] · `CUBE_ODD` 0.12 · `CUBE_LEAN_DEG` 6 · `CUBE_KNOCKS` 2 ·
`CUBE_KNOCK` 0.35 (E16) · `RAISE_DEG` 55 · `RAISE_MS` 350 · `RAISE_SETTLE` 0.9 (E17) · `HATCH` 6 (E18) ·
`MODEL_STEP` 1.25 · `MODEL_SCALE` 0.65 (E19) · `GRAPH_STIFFNESS` 150 · `GRAPH_DAMPING` 8.5 · `GRAPH_KICK` 1.5 (E20)
· `GLIDE_WHEEL_S` 0.75 · `GLIDE_TRACKPAD_S` 0.1 · `GLIDE_ANCHOR_S` 1.2 · `TRACKPAD_EVENTS_PER_S` 50 (F44) ·
`RUNOUT_TAU` 0.8/6.93 (F39) · `DT_MAX` 1/30 (N05) · `REMEASURE_BUSY_MS` 80 · `REMEASURE_IDLE_MS` 1000 (N03) ·
`FIRST_FRAME_MS` 3000 (F08) · `PLANE_MAX_H` 0.6 · `NEAR_W` 0.05 (V-1) · `SCROLL_SAMPLES` 24 · `AMBIENT_HZ` {fine: 30, coarse: 15} ·
`AMBIENT_IDLE_MS` 20000 · `DRAG_SLOP` 8 · `GAME` {cruise 700, min 350, max 1500, accel 1200, brake 2400,
steer 4000, side 900, gravity 6500, bounce 0.6, eatNode 0.05, eatWord 0.035, maxGrow 3.5, hop 1.2} (F40).

## Shared files and who touches them

| File | Kind | Who |
| --- | --- | --- |
| `lib/flyover/types.ts`, `constants.ts`, `curves.ts`, `bridge.ts` | frozen contract | **Wave 0 only**; a change is an integration decision recorded in this plan |
| `lib/flyover/geometry.ts` | source | Wave 0 stub; 02 |
| `lib/flyover/engine.ts` | source | 01; 04 (the transition calls, W2), 12 (the pose wiring, W4), 25 (the measurement hook, W9) |
| `lib/flyover/scheduler.ts`, `layers.ts`, `margins.ts`, `hit.ts`, `ink.ts` | source | 01 |
| `lib/i18n/user-text.ts` (`USER_TEXT_RENDERERS`) | source | nobody (V-14: its scan reads `components/**/*.tsx` only; the flyover's name drawings are `lib/flyover` `.ts` files and prove direction in their own tests) |
| `lib/shortcuts/registry.ts` | source | 03 (W1), 22 (W8) |
| `lib/flyover/planes.ts` | source | 01; 26 (the prose grouping branch, W9) |
| `lib/flyover/quality.ts` | source | 01 (static tiers); 25 (measurement, W9) |
| `lib/flyover/band-sources.ts` | registry, **anchored** | 06, 20, 21, 24, 26 |
| `lib/flyover/families/index.ts` | registry, **anchored** | 05, 07, 08, 09, 10, 11, 13–19 |
| `lib/flyover/surfaces.ts` | table, one row per surface | Wave 0; 06, 20, 21, 24, 26 flip their own rows |
| `lib/flyover/eligibility.ts` | source | 03 |
| `components/flyover/install.ts`, `flyover.css`, `labels.ts` | source | 01 |
| `components/flyover/boot.ts` | source, **anchored** (one line per feature: its stylesheet and labels imports) | Wave 0 anchors; every feature with a stylesheet or labels; 23 the debug import |
| `components/flyover/<family>.css`, `components/flyover/labels-<feature>.ts` | source | each feature its own |
| `components/ui/spine.tsx`, `components/shell/SiteShell.tsx`, `app/router.tsx` | source | **Wave 0 only** |
| `components/shell/GlobeNav.tsx` (the `globe` raise and the `globe-kick` forward), `lib/globe/view.ts` (one public `kick` method) | source | 09 |
| `components/shell/MarginActions.tsx` | source | 03 (dock toggle) |
| `components/feed/HomeFeed.tsx`, `components/feed/HomeComposer.tsx` | source | Wave 0 (the `flyover="feed"` marker); 06 (`data-fly-end`, `data-fly="composer"`) |
| `components/feed/SitewideAnnouncementRow.tsx`, `components/posts-plus/QotdCard.tsx`, `components/delight/FortuneCard.tsx` | source | 11 (`data-fly="feature"`) |
| `components/ui/back-to-top.tsx` | source | 19 (the optional glide hook in `scrollPageToTop`) |
| `lib/device-data/registry.ts` | source | Wave 0 (two lines); 22 (`rmh-flyover-best`) |
| `components/feed/RMHarkActions.tsx`, `components/feed/FeedMedia.tsx` | source | 11 (one `data-fly` attribute each; no visual change) |
| `components/feed/VirtualPostList.tsx` | source | 21 (overscan while active, the `flyover` prop, `data-fly="row"`); 24 passes the prop from `QotdPage` (W8) |
| `components/feed/PostDetail.tsx`, `components/feed/ThreadView.tsx`, `components/feed/post-detail/ReplyComposer.tsx`, `components/discovery/FeedPage.tsx`, `components/posts-plus/SeriesPage.tsx` | source | 20 |
| `components/feed/profile-column/ProfilePostsPanel.tsx`, `components/feed/ExploreColumn.tsx`, `components/feed/TagColumn.tsx`, `components/communities/CommunityPlusBody.tsx`, `components/communities/HallOfFamePanel.tsx`, `components/follows/FollowManager.tsx` | source | 21 |
| `components/feed/InboxColumn.tsx`, `components/feed/NotificationsColumn.tsx`, `components/feed/MessagesColumn.tsx`, `components/saves/SavesHub.tsx`, `components/lists/ListDetailView.tsx`, `components/history/HistoryList.tsx`, `components/feed/DraftsColumn.tsx`, `components/posts-plus/QotdPage.tsx` | source | 24 |
| `components/blog/ArticleContent.tsx`, `components/reading/ArticleBody.tsx`, `components/reading/MyReadingView.tsx`, `components/news/NewsFront.tsx`, `app/routes/_site/library/index.tsx`, `components/site-history/SiteHistoryTimeline.tsx` | source | 26 |
| `lib/appearance/prefs.ts`, `prefs-schema.ts`, `account-seed.ts`, `sync-merge.ts`, `stores/themeStore.ts`, `components/Providers.tsx`, `components/settings/AppearancePanel.tsx`, `components/settings/appearance-actions.ts`, `lib/preferences/api/preferences.appearance.server.ts`, `lib/preferences/preferences.contract.ts`, `prisma/schema/profile.prisma`, `lib/prepaint/flyover.ts`, `lib/prepaint/index.ts`, `lib/shortcuts/registry.ts`, `components/site/KeyboardShortcuts.tsx` | source | 03 |
| `lib/__tests__/raf-loop-allowlist.test.ts` | gate | 01 only |
| `testing/e2e/steel-rest.mjs` | gate | 01 (flyover pass), 09 (the globe checks in that pass, W3), 25 (frame budgets) |
| `testing/e2e/flyover.mjs` | browser suite, **anchored** | Wave 0 creates the harness; each feature adds its own `case` under its anchor |
| `lib/rum.ts`, `lib/api/routes/rum.server.ts` | source | 23 |
| `components/settings/AppearancePanel.tsx` | source | 03 (the row, W1); 23 (one lazy telemetry call when the setting becomes Off, W8; V-23) |
| `scripts/check-bundle-budget.ts` | gate | nobody (25 records numbers in `summary.md`) |
| `docs/flyover.md` | docs, **anchored** | each feature its own section |
| `locales/en/flyover*.json` | union-merged | per §Wave 0 item 1 |
| `prisma/migrations/` | additive | 03 only |
| `app/routeTree.gen.ts`, `lib/api/route-table.server.ts` | generated | nobody adds a route or an endpoint this sprint |

## Machine budget and per-feature checks

4 cores and 15 GB, shared, as in sprint 15. Implementers never run `pnpm typecheck`, a whole-project `tsc`, `pnpm test`,
`pnpm dev` or `vite` dev; they run targeted vitest files, oxlint on changed files and the lint ratchets (ESLint was
replaced by oxlint on 2026-11-27, `4c3091502`), the touched-files type check (with
`lib/tf2-game/vite-env.d.ts` in its list), and the commit gate (`--fast`). **The client build is required of every
feature this sprint** (each adds or changes client chunks and the critical path must be measured):
`flock /home/user/wt/.s16-build.lock pnpm build:frontend`, alone, then
`pnpm -s exec tsx scripts/check-bundle-budget.ts`, then delete the build output. **The browser checks** need a running
production build: under the same lock, `PORT=7105 node .output/server/index.mjs` with a throwaway Postgres
(`docs/testing.md` §8) and `BASE_URL=http://localhost:7105 node testing/e2e/flyover.mjs --case <slug>` (the Wave 0
harness: seeded posts, Day/Night, 390×844 and 1280×800, `ar`, screenshots to `/home/user/wt/.s16-shots/<slug>/`, the
frame-time, rest and compare-Off probes). Before 06 flips the home feed's row, a case opens `/?flyover=on`. At most one implementer runs a browser at a time (the lock).

Per feature:

1. Targeted vitest: the feature's tests, plus the flyover gates (`lib/flyover/__tests__/*.test.ts`, the one-clock
   scan, the surfaces table), plus the site gates its files can trip: `steel-flat`, `steel-tokens`,
   `design-consistency`, `steel-rules`, `ios-edge-contract`, `arrival-coverage`, `raf-loop-allowlist`,
   `keyframes-sanctioned`, `site-infinite-animation`, `style-tiers`, `islands`, `i18n-catalogs`, `i18n-default-drift`,
   `i18n-computed-key-ratchet`, `user-text-direction`, `shortcut-registry`, `fouc-contract`, `server-stub-exports`,
   `ts-escape-hatch-ratchet`, `tsconfig-projects`, `field-names`, `native-dialog-ratchet`, `useeffect-fetch-ratchet`,
   `raw-api-fetch-ratchet`, `zod-off-hot-routes`, `test-discovery`, `components/shell/__tests__/shell.test.tsx`,
   `lib/__tests__/feed-first-paint.test.ts`, and the characterization snapshots of every component it edits.
2. oxlint on changed files (`node node_modules/oxlint/bin/oxlint -c .oxlintrc.json --quiet`, no errors) and the
   ratchets `pnpm lint:ratchet` and `pnpm a11y:ratchet` (no new warning, cycle, boundary crossing or jsx-a11y finding).
3. The touched-files type check, 0 errors.
4. The client build and the bundle budget (critical path unchanged except 01/03's named bytes; the site-tier CSS byte
   count **identical** to the base: flyover CSS is never in the site sheet).
5. The browser case: screenshots at 390 and 1280 in Day and Night and once in `ar`, the frame-time probe and the rest
   probe, attached to the report (paths), plus the same screenshots with the setting Off, which must equal the base
   branch's pixel for pixel on the feature's surfaces (`testing/e2e/flyover.mjs --compare-off`).
6. `pnpm i18n:extract`, keeping only the feature's namespace file; keys hand-added if the extractor churns.
7. `git commit` through the gate; never bypassed.

## Gates this sprint changes, honestly (O-16-4)

- **`raf-loop-allowlist`** (01): `lib/flyover/scheduler.ts`, with the settle proof: nothing is pending once input
  stops and ambient is not permitted, proven in `lib/flyover/__tests__/scheduler.test.ts` ("requests no frame at
  rest", "stops ambient after AMBIENT_IDLE_MS", "stops on hidden, offscreen, globe-open, paused"). The file's header
  says IDLE-WHEN-UNSEEN has "exactly ONE exception, the chrome globe's idle drift", and the unlisted-file message says
  the same: both are amended in the same commit to name the second, owner-sanctioned exception (O-16-4, the flyover
  scheduler's ambient clock, which also idles after `AMBIENT_IDLE_MS` without input), with the reason (V-9). No other
  file is added and no entry leaves.
- **`testing/e2e/steel-rest.mjs`** (01): the existing checks run with the setting Off (`localStorage['rmh-flyover'] =
  'off'` before load): **the original experience is held exactly as today**. A new flyover pass on `/` with the
  setting On asserts: at most one WebGL context (the globe's), no Worker, no `MutationObserver` constructed, exactly one
  `ResizeObserver` (observing the surface root and `main`) and one `IntersectionObserver` constructed by flyover code, frames requested only by the flyover
  scheduler (tagged), and **nothing pending** within 1.2 s of `window.__flyover.setAmbientIdleMs(500)` with no input,
  of `visibilitychange` to hidden, of opening the globe, and of turning the setting off. 25 adds the frame-time budget.
- **`ios-edge-contract`**: nothing changes; every flyover layer is in-flow (never fixed or sticky), and the game's HUD
  floats 16 px plus the safe area off the edges.
- **`steel-flat`, `steel-tokens`, `steel-rules`, `design-consistency`, `cosmetic-gradients`**: nothing changes; the
  flyover writes no gradient, filter, blur, mask or blend, no raw colour, no hard-coded radius (canvas colours are read
  from the tokens at run time; hatching is SVG `<pattern>` lines, not a `repeating-linear-gradient`).
- **`keyframes-sanctioned`, `site-infinite-animation`**: nothing changes unless a feature adds a `@keyframes` under the
  Wave 0 anchor with its reason; the plan is none.
- **B3 observers**: no static gate exists; the Steel amendment (Wave 0) names the flyover's one `ResizeObserver`, its one
  `IntersectionObserver` and its scheduler, and the steel-rest flyover pass counts them.
- **Tailwind scanning** (V-10): the site sheet's `@source` scan reads `lib/flyover/**` and `components/flyover/**`
  (the settings row, the dock button and `GlobeNav` import from them, so `style-tiers` forbids skipping them). A string
  literal in flyover code that happens to be a Tailwind candidate (`'absolute'`, `'hidden'`, `'grid'`, `'inset-0'`…)
  is harmless only if the utility already exists; flyover DOM uses `fly-*` class names and sets geometry through
  `style`, never through utility-shaped strings, and the B5 byte check below is the arbiter.
- **B5**: the site-tier CSS must be byte-identical after every wave; `flyover.css` and every family sheet are emitted
  with the lazy chunk. The critical path grows by `components/flyover/install.ts` (budget 700 B minified) and the
  prepaint step (budget 300 B minified), recorded in the §17 ledger by 25.

## Integration (between waves, one owner, nothing else running)

1. `git merge --no-ff autonomous/s16-<slug>` in slot order. Locale JSON conflicts: take both sides (keys are
   prefixed); `families/index.ts`, `docs/flyover.md` and `testing/e2e/flyover.mjs` are anchored.
2. `pnpm exec prisma generate` (after 03), the sliced `tsc` (sprint 14's 24 single-threaded slices), `pnpm test`,
   `pnpm test:product`.
3. `pnpm build:frontend`, the bundle budget, then the browser pass: `testing/e2e/flyover.mjs` (all cases) and
   `testing/e2e/steel-rest.mjs` against the production build, and `pnpm audit:pages --edges` on the wave's surfaces.
4. Review each diff against its specification's acceptance criteria and P-1..P-7.
5. After Wave 9: `pnpm check:consistency --base main`, `pnpm typecheck:strict` (`lib/flyover/**/*.ts` joins the strict
   island in Wave 0), the full browser pass in Day and Night at 390 and 1280 and in `ar` on
   every surface with the setting On and Off, the frame-time table (25), and `summary.md`.

## Hotspots

- `components/feed/HomeFeed.tsx` (06) is the most-loaded page on the site; 06 changes one attribute and nothing that
  renders on the server, and `lib/__tests__/feed-first-paint.test.ts` must stay green.
- `components/Providers.tsx` and `stores/themeStore.ts` (03) are on every page; 03 follows the jelly-motion pattern
  line for line.
- `components/shell/GlobeNav.tsx` and `lib/globe/view.ts` (09) are the owner's globe; 09 adds one bridge raise, one bridge forward and one
  public method (`GlobeView.kick`), nothing else.
- `components/feed/VirtualPostList.tsx` (21) is shared by profiles, tags and communities; 21 adds the overscan and must
  keep `feed-nav.test.tsx` and `ProfileColumn.characterization.test.tsx` green.

## Risks

- **Scroll and transform out of step (jitter).** With the FrameDriver, the compositor can show a scrolled frame before
  the main thread re-poses; far rows would shake. Mitigation: the ScrollDriver on Chrome and Safari (compositor-driven,
  no lag), the FrameDriver writing in the scroll event's frame, and 25's measurement; if Firefox shakes measurably,
  25 lowers its tier rather than shipping shake.
- **Phones.** Many posed layers cost GPU memory; Safari limits layer memory. Mitigation: windowing (only the 5 H
  window is posed), tier 1 on phones, canvas tiles small and few, and 25's budget (a 390×844 frame under 16 ms on a
  mid phone emulation; layer count ≤ 120).
- **Legibility and nausea.** A tilted feed could be hard to read. Mitigation: the reading lift (the post being read is
  foreshortened ≤ 18 %), the typing lift, the focus raise, and the setting one tap away with the reason it exists;
  reduced motion and Still turn it off entirely.
- **Accessibility.** Mitigation: P-2 (native DOM), the host hidden from AT, a test that the accessibility tree
  snapshot (Playwright's `locator('body').ariaSnapshot()` — `page.accessibility` no longer exists in the installed
  Playwright 1.65 — plus Chromium's CDP `Accessibility.getFullAXTree` names and roles) is identical On and Off on every surface (12), and forced colours off.
- **SSR and hydration.** Mitigation: P-1 — the server renders the flat page with two inert markers, nothing reads
  storage during render, and the engine starts after hydration at idle.
- **iOS Safari.** Mitigation: no fixed or sticky layer is added, no `theme-color`, the edge contract unchanged, and
  `pnpm audit:pages --edges` on every surface.
- **Bundle budgets.** Mitigation: everything but the installer and the prepaint step is lazy; families load per tier;
  the site sheet is untouched; the budget runs in every feature's checks.
- **The globe.** Mitigation: the globe is never covered (keep-outs, chrome above the scene), the flyover pauses while
  it is open, no second WebGL context (counted by steel-rest), and the globe's own code changes by one public method.
- **A default-on mode nobody asked to see.** Mitigation: the setting is in Appearance with a plain description, the
  desktop dock toggle, the `Shift + ~` page toggle, and telemetry of opt-outs (23) so the owner can see how many turn
  it off.

## Validation

The design pass checked every path, function, token, setting and registry these documents cite against the tree at
`d047c192b`: every path said to exist exists (a scripted pass over every backticked path in `features/` and `briefs/`),
and every path a feature creates is listed under "Create" in its brief. Names checked by reading the code:
`motionStill`, `applyJellyMotion`, `JELLY_MOTION_KEY`, `DEFAULT_JELLY_MOTION`, `appearanceComfortSchema`,
`AppearancePreference.jellyMotion`, `PREPAINT_STEPS`, `themeStep`, `accountSeedStep`, `installChrome`, `atIdle` (the
chrome installer's idle wait), `SITE_SHORTCUTS`, `findShortcutConflicts`, `NAMESPACES`, `useArrival`, `useArrivingKeys`,
`ArrivalSuspense`, `Spine`, `SpineItem`, `SpineStation`, `PageLayout`, `PageFrame`, `VirtualPostList`, `FeedRow`,
`HomeFeed`, `shouldUseStreamedPage`, `RelativeTime` (renders `<time dateTime>`), `Button` (`data-slot="button"`),
`MarginColumn`, `MarginActions`, `FabLane`, `GlobeNav` (`data-open`), `getAudioContext`, `useMediaQuery`,
`--z-floating`, `--z-hub-orb-open`, `SANCTIONED`, `ALLOW` (raf allowlist), `/api/rum` (`lib/rum.ts`,
`lib/api/routes/rum.server.ts`). Fonts are DM Sans and DM Mono (B4, 2026-11-23), not Geist as `CLAUDE.md`'s older
sentence says; every feature uses `t-meta` / `t-label` and the `--site-font-*` the type classes already read.

## Reporting

`summary.md` (integration, after Wave 9) reports per feature and in total the code lines (TS, TSX, CSS, SQL) separately
from documentation, measured with `git diff --numstat` from the Wave 0 parent to `HEAD` excluding generated files; the
critical-path bytes (entry and closure) and the site-tier CSS bytes before Wave 0 and after each wave (the §17 ledger
row "flyover"); the frame-time table (p50/p95 per surface at 1280×800 and 390×844, Chrome and WebKit, setting On); the
rest results; the accessibility-tree comparison; how many screenshots were reviewed; and the owner decisions this
sprint met.
