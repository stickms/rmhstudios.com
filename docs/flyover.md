# Flyover

Flyover is the default way to read the home feed and the site's other long scrolling pages (Sprint 16). The page you
have read lies back on a drawn floor and curls up into a wall behind you; the post you are reading turns to face you;
posts rise into slabs; and the margins become a hairline technical drawing in the site's own ink. Everything on screen
is still the real page: links, menus, selection, the keyboard, screen readers and the liquid globe work as they do on
the flat page. Appearance → Motion → "Flyover: On / Off" turns it off, and reduced motion or Globe motion "Still" turns
it off by itself.

This is the reference page. The design is in [`docs/autonomous/sprint-16/`](autonomous/sprint-16/README.md): the owner
decisions O-16-1 to O-16-9, the feature specifications, and the plan with the architecture, the frozen engine contract
and the build order. The Steel amendments the flyover runs under are the plan's section "Flyover (owner, 2026-12-01)" in
[the Steel plan](plans/2026-11-11-steel-design-implementation.md).

## How it works

- **The flat page is the truth.** The server renders the original page with two empty, hidden markers in the shell
  (`[data-flyover-host]` before the frame, `[data-flyover-tail]` after it) and a `data-flyover-surface` attribute on a
  surface's list. The flyover is a client-side presentation of the same DOM: it never changes layout, it writes only
  `transform`, `transform-origin`, `transform-style`, `content-visibility`, `cursor`, `pointer-events` and the
  `data-fly-face` attribute, and it adds nodes only inside the host and the tail. Turning it off removes those writes;
  the scroll position never needs correcting.
- **Real DOM, native input.** Rows are posed on the bent sheet with CSS `matrix3d` transforms, so hit testing, focus
  rings, selection, context menus and the accessibility tree are the browser's own.
- **No new GPU context.** Line art is SVG and small Canvas2D tiles; the scene is the compositor's own 3D transforms. The
  globe keeps the site's one WebGL context.
- **One clock that sleeps.** `lib/flyover/scheduler.ts` is the only flyover file that calls `requestAnimationFrame`. It
  runs while something changes, or while ambient motion is permitted (active, visible, on screen, globe closed, input in
  the last 20 s); otherwise nothing is pending.
- **Everything is a plane on one bent sheet.** A row, a ribbon tile, a ruler, a callout, a formula or a wireframe
  billboard is a plane with a document anchor and a pose; `geometry.planeMatrix` poses all of them, so everything moves
  together.
- **Ink only.** Every line and fill is a `--site-*` token, so Day, Night and every bought theme come for free; depth is
  engraved (hatching), never shaded.
- **Chrome stays chrome.** The sidebar, the margin column's lists, the globe, the floating-actions pill and every
  overlay stay flat above the scene.

## Loading

1. **Pre-paint:** `html[data-flyover='off']` is stamped before the first paint when the setting is Off, the OS asks for
   reduced motion, or Globe motion is Still.
2. **Install** (`components/flyover/install.ts`, on the critical path, under 700 B): at idle or on the first scroll, on
   a page with a `[data-flyover-surface]`, it imports the lazy boot chunk.
3. **Boot** (`components/flyover/boot.ts`, lazy): checks the route's row in `FLYOVER_SURFACES` (or `?flyover=on`), loads
   the `flyover` namespace and the flyover's own stylesheet (never the site sheet), resolves eligibility and starts the
   engine.
4. **Entrance:** the page lifts into the flyover once per document (800 ms); client navigations between surfaces keep
   the scene with no transition.

## Code map

| Path                                                             | What                                                                                                                                       |
| ---------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------ |
| `lib/flyover/types.ts`, `constants.ts`, `curves.ts`, `bridge.ts` | The frozen contract: every shared type, every reference number with its REF id, the curves, the event bus between the site and the engine. |
| `lib/flyover/surfaces.ts`                                        | Which routes fly (`FLYOVER_SURFACES`) and which never do (`FLYOVER_EXCLUDED`, with reasons).                                               |
| `lib/flyover/band-sources.ts`, `lib/flyover/families/index.ts`   | Registries: band sources per surface kind, and the lazily loaded drawing families.                                                         |
| `lib/flyover/engine.ts`, `geometry.ts`, `eligibility.ts`, …      | The engine, the bend and camera, the on/off decision (see the sections below).                                                             |
| `components/flyover/`                                            | The installer, the lazy boot, the stylesheets, the labels, `FlyoverSurface`, `useFlyoverOverscan`.                                         |
| `testing/e2e/flyover.mjs`                                        | The browser harness: seeded feed, Day and Night, 390 × 844 and 1280 × 800, `ar`, screenshots, frame times, rest and compare-Off probes.    |

## Making a page a surface

Put `flyover="<kind>"` on its `Spine` (or wrap a list that is not a spine in `FlyoverSurface`) in every state the route
renders, skeleton included; flip its row in `FLYOVER_SURFACES` with a test that finds the marker; and, for a windowed
list, widen the window with `useFlyoverOverscan()` and raise `emitFlyover('invalidate')` when its rendered range
changes.

<!-- ANCHORED (plan §Shared files): one section per feature. Each feature replaces the text under its own heading and
     keeps its anchor comment and heading exactly as they are. -->

<!-- s16-01 engine-core -->

## 01. The flyover engine: lifecycle, scheduler, planes, layers, margins

`components/flyover/install.ts` (under 700 B, imports only the bridge) waits for idle or the first scroll, checks that
the page can fly, and loads `boot.ts`, which stops unless the route's row is enabled or `?flyover=on` forces it, loads
the `flyover` namespace and calls `startFlyover()`. The engine is a singleton that resolves eligibility (03) on start
and again on every `setting`, `route` and `toggle-page` event, and builds one session when the page may fly.

- **States:** `loading` until the first posed frame, then `active`; `paused` (hidden, off screen, globe open, dialog,
  game); `off` and `unsupported` with a reason; `failed`. `entering` and `leaving` are 04's.
- **Failure** is no first posed frame in 3 s, an exception in the engine, a second exception in a family (the first
  unmounts that family alone), or planes that no longer cover the column. It restores the page, announces "Flyover is
  unavailable on this page", writes `sessionStorage['rmh-flyover-failed']` and the installer never loads it again in the
  tab.
- **The frame** reads, then computes, then writes, then calls each family: every engine transform is cleared, the main
  column is partitioned into planes and measured, queued `ctx.measure(fn)` callbacks run, and only then are poses, layer
  boxes and drawing planes written. Planes within three viewport heights above and two below the scroll position are
  posed; the rest are released.
- **Ambient motion** runs only while a family wants it, the tier allows it, the engine is active, the tab is visible,
  the scene is on screen, the globe is closed and the reader's last input was under 20 s ago; it eases out over a second
  and then nothing is pending.
- **Teardown** puts back every inline style from a saved copy (the page's own values, and no stray `style=""`), removes
  every node, listener and observer, and leaves the DOM as it was. The exceptions are the live region, which stays in
  the tail for four seconds so a screen reader can finish "Flyover off", and nothing else.
- **Debug:** with `?flyover-debug` the engine defines a read-only `window.__flyover` (state, reason, tier, plane count,
  pending channels, pause reasons, descended containers that paint themselves, `setAmbientIdleMs`, `setRaise`,
  `forceFault`).
- **Files:** `lib/flyover/engine.ts`, `scheduler.ts`, `planes.ts`, `layers.ts`, `margins.ts`, `hit.ts`, `ink.ts`,
  `quality.ts`, `styles.ts`, `boot-check.ts`; `components/flyover/install.ts`, `boot.ts`, `labels.ts`, `flyover.css`,
  `useFlyoverOverscan.ts`.

<!-- s16-02 ribbon-camera -->

## 02. The ribbon and the camera

`lib/flyover/geometry.ts` is the bent sheet and the camera as pure maths (no DOM): `ribbonGeometry`, bound as `geometry`
(the flat stub stays exported as `flatGeometry`). `lib/flyover/drivers.ts` writes it: `createScrollDriver()`,
`createFrameDriver()` and `supportsScrollDriver()`.

**The sheet.** Everything is relative to the focus row (`cam.focusY`, 0.5 of the viewport height, 0.45 on phones).
Walking up the page from it, the slope is `progress · max(FOLD · expCurl(u), window(d))`, with `u` the distance in
`BEND_SPAN` viewport heights and `window` the reading window (integration; see "Integration: reading comfort" at the end
of this file — Wave 0 added a raised-cosine bump of half-width `READ_HALF` H and 34° instead). The read part lies back
and curls into a wall; the part to come leans back a little; the reading window stands the sheet square to the camera
from `READ_HALF` above the focus row down to it. `ribbonAt` returns the sheet's position (`wy`: document-aligned
distance along the floor, `wz`: height) and its slope in radians at a row. The profile is tabulated once per
`(progress, viewport height, phone)`.

**The camera.** Pitch −90° to −30.2° and field of view 50° to 45° on `easeInOutCubic(progress)`; the camera looks at the
focus point from `cam.distance`, with the focus row held at its viewport position (a lens shift), so at progress 0 every
row projects onto itself. Settled, the distance keeps the reading row at 0.94 of its width (the reference's 1.015 H
camera puts it at 0.60, which is not legible for a feed; `CAM_HEIGHT` is therefore not used, and `cam.height` is the
derived `distance · sin(pitch)`).

**One plane, one matrix.** `planeMatrix(rect, pose, cam, vp)` is a full `matrix3d` with the perspective folded in
(`transform-origin: 0 0`, no ancestor `perspective`), relative to the element's layout box, written to six significant
digits. A row is posed on the chord between the sheet's points at its top and bottom edges, so rows that touch in the
document touch on the screen (no gap, no overlap) and no row lifts off the sheet at its ends. Pose order, innermost
first: raise (a rotation about the base edge, `RAISE_DEG` at 1), yaw about the centre, stand about the base edge, lift
along the normal. At progress 0 a resting plane's matrix is the identity string. A plane with a corner at `w ≤ NEAR_W`,
or entirely more than a viewport below the bottom edge, is parked off stage (V-1): a pure translation that puts its top
edge one viewport height below the viewport; it keeps its tab stop and its place in the tree.

**Drivers.** The ScrollDriver gives each plane one Web Animation on `transform` on the document's `ScrollTimeline`
(`rangeStart`/`rangeEnd` in px across the plane's window), so the compositor moves the scene in the scroll's own frame.
Its keyframes are written as a transform _list_, not a matrix:
`translate3d(sx,sy,0) perspective(f) translate3d(ox,oy,oz) rotateX(a) rotateZ(g) scale3d(1,s,1)`, the same map as the
matrix with the pose's own parameters as arguments. A browser interpolates a pair of lists function by function, which
stays within a pixel of the true pose between samples; it interpolates a pair of `matrix3d` values by decomposition,
which for these matrices (the perspective centre is far from the element's origin) put rows hundreds of pixels off
between keyframes in Chromium, so the matrix is only written by the FrameDriver and for the off-stage translation. A
plane gets 24 even samples, a step (two keyframes at one offset) at each off-stage boundary, and, where it can be seen,
extra samples until the interpolation (computed with the same function-by-function rule, `listCorners`) is within 0.45
px at the midpoint: about 56 keyframes for a typical row. A plane that cannot meet that, or whose `animate` throws, is
posed by the FrameDriver, and `needsFrames()` says so. The range options are length strings (`'2898px'`: a
`CSSUnitValue` is read as a percentage). It rebuilds only when the rect, pose, progress or viewport changed, or on
`invalidate()`. The FrameDriver writes the same matrix from the scheduler's frame. Both save the element's inline
`transform` and `transform-origin` and give them back on `release`. `setRaise(plane, raise, ms?)` composites the raise's
local rotation (`composite: 'add'`, created after the base so it sits on top; with `ms` the ScrollDriver tweens it on
the compositor). While `cam.progress < 1` the ScrollDriver poses everything through its FrameDriver, and builds its
animations on the first frame at `progress === 1`, so the engine can simply call the best driver.

Tests: `lib/flyover/__tests__/geometry.product.test.ts`, `drivers.product.test.ts`; browser:
`node testing/e2e/flyover.mjs --case ribbon-camera`. It checks the engine's own scene on `/?flyover=on` (rendered boxes
against the written matrices, row order, the wall at the top, native hit testing and a click on a posed row), then poses
the flat page's feed rows itself through the two drivers on `/?flyover=off`, so the engine does not pose the same rows
at the same time.

How the engine poses: 01's built-in writer (`planes.ts`) writes `geometry.planeMatrix` from the scheduler's frame, which
is the FrameDriver's matrix; handing settled planes to the ScrollDriver is 12's wiring. 04's lift drives `cam.progress`,
so the sheet bends from flat as the camera pitches.

For the engine: call `pose(planes, cam, vp)` with the planes in the window, and `release(plane)` for a plane that leaves
it; call `invalidate()` after a layout change (and re-measure the rects first); keep `overflow-x: clip` on the page
root, since a row near the camera is several times wider than the strip and a mobile browser zooms the page out to fit
overflow it is not told to clip; `needsFrames()` is the only reason the ScrollDriver wants the scheduler's `scroll`
channel. The camera keeps the reading row at `FOCUS_SCALE` (1 since integration; 0.94 before, `geometry.ts`) of its
width; the wall is placed by `BEND_SPAN` (1.0 H after the 02 review, README V-32; 0.6 H since integration, with the
reading window): the top of the screen is the wall, with its sides standing vertical. At 2.6 H it stood above the top
edge for any camera that keeps the post being read legible.

<!-- s16-03 flyover-setting -->

## 03. Flyover: On / Off, before the first paint

The setting and everything that decides whether the flyover runs.

- **Setting.** `FLYOVER_LEVELS` `on | off`, default `on` (`lib/appearance/prefs.ts`); stored in
  `localStorage['rmh-flyover']` (`off` only, absent for On) and, with "Sync appearance" on, in
  `AppearancePreference.flyover` (nullable; null is On). It follows Globe motion's path field for field: zod half,
  account seed, sync merge, store, `Providers`, Appearance row.
- **Before paint.** `lib/prepaint/flyover.ts` (after `theme`) stamps `html[data-flyover='off']` when the setting is Off,
  the OS asks for reduced motion, or `html[data-jelly-motion='still']`; present only then, and the page never requests
  the flyover chunk. `Providers` keeps it live (a `matchMedia` `change` listener) and raises `emitFlyover('setting')`.
- **Eligibility.** `resolveFlyover(input)` (`lib/flyover/eligibility.ts`) in the order: unsupported, app-route,
  not-a-surface, reduced-motion, still, forced-colors, setting, page-toggle, failed. A page override of `on`
  (`?flyover=on`, or `setPageOverride('on')`) beats only the stored Off; what the device asked for always wins.
  `?flyover=on` also treats a marked page whose surface row is not enabled yet as a surface (QA).
- **Page toggle.** `Shift + ~` (`site.flyover-page`, live only with a `[data-flyover-surface]` and no `html.app-route`;
  ignored while typing, in a dialog, menu or popover, on repeat) and the desktop dock button (a lazy chunk with
  `flyover-dock.css`, fine pointer, once scrolled past the first screen) raise `emitFlyover('toggle-page')`. They never
  change the stored setting. The engine owns the answer: it calls `setPageOverride`, re-resolves and announces with
  `setting-announce-*` labels. With the setting Off the engine is not loaded, so neither does anything.
- **Icon.** `FlyoverIcon` (`amount` 0..1: square to cube, floor line, 40-sample curve); `useFlyoverIconAmount` eases it
  in 12 steps over 600 ms on hover and focus, and follows the bridge's `transition` progress.

<!-- s16-04 on-off-transitions -->

## 04. Lifting into the flyover and setting it down

`lib/flyover/transition.ts` is the lift and the set-down: one 800 ms linear progress `t` (`TRANSITION_MS`) from the flat
page (0) to the settled flyover (1). The engine feeds `step(now)` from its one frame (the controller never asks for a
frame of its own) and builds every frame's camera from `t`: `camera(vp, easeInOutCubic(t))` for the pose, and
`cam.rise = rise(t)`, `cam.fade = fade(t)` on the linear progress, so families see nothing rise for the first 280 ms and
the chrome hand-over finish in the first third.

The four drawing layers fade as Web Animations on the layer boxes (no `@keyframes`): in over the first 240 ms of the
lift on `cubic-bezier(.33,1,.68,1)`, out over the last 320 ms of the set-down on `cubic-bezier(.65,0,.35,1)`. The fade
is a ramp in progress space (`FadeSeg`), so it reverses with the transition: a toggle during a lift or a set-down
reverses from the current progress and the current opacity (the ramp restarts from where the opacity is and squeezes the
fade-out into the set-down time left), never from 0 or 1.

States: `loading → entering → active` on a lift, `active → leaving → off` on a set-down. What lifts and what does not:

| Cause                                                       | Result                                                                      |
| ----------------------------------------------------------- | --------------------------------------------------------------------------- |
| Page load (the engine's first look)                         | lifts; waits while the last scroll is under 150 ms old, at most 1 s; silent |
| The setting turned on, `Shift + ~` on                       | lifts at once; announces "Flyover on"                                       |
| The setting turned off, `Shift + ~` off                     | sets down (800 ms), then tears down; announces "Flyover off" at the end     |
| A toggle mid-transition                                     | reverses from the current progress                                          |
| Reduced motion, Still, forced colors, unsupported           | off at once, no animation; they never reach `entering` or `leaving`         |
| Navigation between surfaces, or onto one after the entrance | the scene stays settled; no lift (M8)                                       |
| Navigation to a page that is not a surface                  | torn down at once, no set-down frame (M8)                                   |
| A pause (hidden tab, open globe) during a lift              | settles at once (no layer animation left), then `paused`                    |
| A pause (hidden tab, open globe) during a set-down          | finishes at once                                                            |

The bridge's `transition` event carries the eased camera progress each frame (0 off, 1 settled), which the dock icon
follows. Under `?flyover-debug`, `window.__flyover.seek(t, dir = 'lift')` holds the lift (or, with `'down'`, the
set-down) at `t` for the screenshot sequence: `seek(1)` is the settled flyover, `seek(null)` releases the hold and lifts
on. `startFlyover({ deps: { transitions: false } })` is the test seam that goes straight to `active` and `off`.

<!-- s16-05 grid-floor -->

## 05. The grid floor, its bands and its pulses

Five families in `lib/flyover/families/` (their shared arithmetic is `floor-math.ts`; the stylesheet is
`components/flyover/grid-floor.css`, imported by the lazy boot chunk only). Every tile is an SVG plane, so its lines
stay hairlines under projection (`vector-effect: non-scaling-stroke`), and every colour is one of the engine's five ink
tokens.

| Family   | Tier | Layer   | What                                                                                                                                                                                                                                                                                     |
| -------- | ---- | ------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `ribbon` | 0    | `under` | The strip: 64 tiles under the reading column, in the page's ground (`--site-bg`, or `--site-bg-subtle` in an odd band), the two edges ruled 1px (their opacity follows `cam.fade`), and each tile's piece of the spine (measured from `.spine`, mirrored in RTL).                        |
| `grid`   | 1    | `floor` | The lattice out to where the projected sheet meets the viewport edges: majors a sixth of the strip apart, ten minors to a major, diagonals through the crossings, minors dropped under 6 px projected spacing, ink steps by distance, the pool of light within ±0.35 H of the focus row. |
| `bands`  | 0    | `floor` | Reads `FrameContext.bands`, publishes `{ version, layout }` under `ctx.share('bands')` (the ribbon takes its tones and its piece of each rule from it), and draws the rule across the floor. A band changes at the midpoint between its last row and the next band's first.              |
| `pulses` | 1    | `floor` | Four stepped strokes (no gradient) and a head, up half the major columns (a seeded choice from the path) at 495 px/s ±15 %. Moves only on the ambient clock, so it stands still after the idle timeout.                                                                                  |
| `holes`  | 1    | `under` | Funnels for the game: `ctx.read<HolesApi>('holes')` gives `{ open(y, r), close(y), closeAll() }`; a funnel is drawn above the strip's tiles.                                                                                                                                             |

The reference's fog (11.3 H to 12.9 H) is laid over the flyover's window: the sheet's depth from the camera, in viewport
heights, is scaled so the window's far end is at 12.9 H (`FOG_PER_H`), so the steps fall inside what is drawn.

<!-- s16-06 home-feed -->

## 06. The home feed in the flyover

`/` is the first enabled surface (`FLYOVER_SURFACES`, `kind: 'feed'`): both `Spine`s in `HomeFeed` (the feed's and the
skeleton's) carry `data-flyover-surface="feed"` from the server, so the installer finds the surface even while the
skeleton shows. With the setting Off the page is the base branch's, pixel for pixel.

**What the engine sees.** The tab strip is a `row`; the `lg:sr-only` `h1` is not a plane (its painted box is empty);
`HomeComposer`'s row (all four of its renderings) carries `data-fly="composer"`; the skeleton rows are `row` planes; the
sentinel and the `defer-placeholder` paint nothing; `CaughtUpDivider` carries `data-fly="station"`. Nothing else in the
markup is new, and `data-fly-end` is never in the server HTML.

**Time bands** (`lib/flyover/bands/time-bands.ts`, registered as `BAND_SOURCES.feed`). Computed on the client only, in
the viewer's zone, from each plane's `meta.time` (the row's `<time dateTime>`): `last-hour` (under 60 minutes), `today`
(the reader's calendar day), `yesterday`, `this-week` (two to six days back), `earlier`. A band is a run of neighbouring
posts in the same bucket, read down the page, so a pinned older post splits a bucket into two bands of the same id;
planes with no time (the composer, a card between posts) fall in the band their position is in. Calendar days are
counted from the zone's day strings (`dayOf`), never in 24-hour steps, so a daylight-saving change day is still one day.
A post dated after the clock (skew) is in the last hour.

The caught-up divider is the one `station` plane on the feed. The posts above it arrived after the previous visit, so
they form one band, `since-last-visit`, ending at the divider; the time buckets begin under it. Band names come from
`feed-band-<id>` keys in `flyover-feed` (`components/flyover/labels-feed.ts`); `boot.ts` hands them to the engine as
`ctx.labels` and to `setTimeBandLabels`, which is how `Band.label` is already translated when a family reads it.

**Live behaviour** needs no code of its own: a post prepended by SSE, a page appended by the sentinel, a tab switch, the
deferred rest of a page switch and a lazy card mounting each change the column's size, which 01's `ResizeObserver` turns
into one throttled re-measure; new rows are posed in the next frame and keep their M9 arrival fade.

**The run-out hook** (19 reads it): the feed's `Spine` carries `data-fly-end` once the store reports
`hasMore === false`, set after hydration by `HomeFeed` and never on the server.

**Browser case**: `node testing/e2e/flyover.mjs --case home-feed` (and `--compare-off`): the matrix signed in, signed
out, both tabs, the next page, a live post, the caught-up divider, frame time and rest, the accessibility tree and Tab
order On and Off.

<!-- s16-07 slabs -->

## 07. Posts rise into slabs

`lib/flyover/families/slabs.ts` (family `slabs`, tier 0; stylesheet `components/flyover/slabs.css`, no strings). A post
is a slab: its face is the DOM row, lifted by `pose.lift` (18 px, a `feature` row 28, the row being raised easing to 34)
times `cam.rise`, so nothing lifts for the first 280 ms of the transition and everything is up at 800 ms. Everything
else of the slab is one drawing plane in the `under` layer, posed by the engine at the row's rectangle: the plane is a
3D context (`transform-style: preserve-3d`) holding

- the **top outline**: a 1px `--site-text` ring one pixel outside the row's border box, translated to the lift (every
  tier; created after the walls and kept last in the layer, far to near, so a nearer slab's drawings cover a farther
  one's and the ribbon's tiles are always under them; the order is re-checked only when the slabs change or the layer
  gains or loses a node, so a family that moves its own plane to the end, as 05's holes do, never trades places with the
  slabs frame after frame);
- the **walls** and the footprint (tier 2 and above, as the plan's tiers say: tier 1, phones, has the outlines only; for
  the 12 slabs nearest the reading row within 1.5 H): `near`, `far` and the side walls a camera can see, each a `div`
  stood on the sheet by a `matrix3d` on its own element, the lift tall, filled `--site-bg` with 1px `--site-text-muted`
  vertical edges. A wall is `backface-visibility: hidden` and its front is its outward side, so the browser shows the
  walls the camera sees and drops the rest, with no script on scroll;
- the **hatching**: the walls that face away from the key light (azimuth −41°, elevation 35°; near and right in LTR,
  near and left in RTL) carry an SVG `<pattern>` overlay of 1px `--site-border` lines every `HATCH` (6 px), defined once
  per layer and turned the other way in RTL; and
- the **footprint**: the hull of the slab and itself shifted down-light by its height times cot(35°), hatched, on the
  sheet.

There is no shadow, gradient or translucency (the R1 amendment is not used). All drawings are below every opaque face
(V-18), so nothing covers a post. Settled, a frame compares a few scalars and writes nothing.

For 11 and 13: `slabWalls(ctx, { rect }, { lift, rtl, camX, outline? })` returns `{ update(lift), remove() }`, and
`slabCorners(plane, f)` returns the projected `{ top, base }` corners; the pure helpers (`lightFor`, `isShaded`,
`footprintOffset`, `footprintHull`, `wallMatrix`, `slabLift`, `liftNow`, `visibleFace`) are exported too. Budget: one
plane per slab, at most 60, at most 12 with walls. Browser case: `testing/e2e/flyover.mjs --case slabs`.

<!-- s16-08 rulers-callouts -->

## 08. Rulers, section names, callouts and the scroll hint

Three margin families in `lib/flyover/families/` (strings in `flyover-marks`, keys `rulers-…`; ink and type in
`components/flyover/rulers.css`, in `--site-*` tokens only):

- **`rulers`** (tier 1): a ruler down each edge of the reading column, ticks every 50 px, a reading every `RULER_STEP`
  (500 px, counted from the surface's top; `0` reads "Top") through `ctx.format.number`, and at each band's start the
  band's name in place of the reading. It is made of 250 px lying planes, because a plane is rigid and the sheet bends:
  each chunk follows the curve at its own anchor. Chunks reserve a margin slot (priority 90, so they hug the strip); a
  chunk that gets none draws nothing. A chunk that carries a band's name asks for room for the whole name (up to 160
  px). On a phone: a reading every 1000 px set along the ruler in the gutter, and ticks that grow inward from the slot's
  outer edge, because the phone's lane (gutter plus edge band) puts the slot's inner edge within a few px of the text.
  Every mark family also checks its projected box against the chrome on the screen (`mark-guard.ts`: the engine's
  keep-outs plus the margin column's lists) and hides what would land under it.
- **`callouts`** (tier 1): each post is named out to the margin: a 3 px ring at the row's outer corner, a leader at 30°,
  and an underline carrying the author's display name and the post's age. Only `Plane.meta.label` and `meta.time` are
  read, never the post's text, so a content warning, a muted word or a locked post cannot leak. Posts alternate sides; a
  refused slot tries the other side, then waits for the next layout; consecutive posts by one author fan from one label.
  Names are member text: each is drawn with the direction of its first strong character. A phone names the post at the
  reading row and the next, set down the edge band. Labels rise with `cam.rise`. Posts within one viewport above and one
  and a half below are named; the slot goes back when a row leaves.
- **`scroll-hint`** (tier 0): a double chevron beside the first row while `scrollY` is under a quarter viewport, fading
  with scroll. Decorative. Where the only room left beside the first row lies under chrome on the screen (signed in at
  1280 px the lane next to the strip is the ruler's and the rest projects into the margin lists) it is not drawn.

Browser check: `node testing/e2e/flyover.mjs --case rulers-callouts` (contrast in Day, Night and two bought themes, no
mark on a page text box or in the sidebar or margin column, callout names only authors').

<!-- s16-09 globe-and-sidebar -->

## 09. The globe and the sidebar in the flyover

The liquid globe stays: the one fixed element above the scene, never covered, never hidden, and the site's only WebGL
context. The flyover's half of that is `lib/flyover/globe.ts` (framework-free; it never imports `lib/globe/`), mounted
by the `journey` family so it runs on a phone as well as a desktop.

- **Pause on open.** `GlobeNav` raises the bridge's `globe` event with a boolean (`true` open) whenever `open` changes.
  The engine pauses (`globe-open`: no frame, no timer, the scene frozen as it was) and resumes on close. Closing also
  raises `invalidate`, so the engine re-samples the keep-outs and the whole-viewport keep-out of the open globe never
  outlives it.
- **Keep-out `globe-lane`** (P-7): phone, the docked globe's box plus 24 px; desktop, its box (the sidebar's cell is the
  engine's own keep-out); open, the whole viewport.
- **The kick.** On a sharp change of the camera's speed (the bridge's `transition` leaving settled for a progress near
  flat, which is the lift beginning, or arriving at settled; not the set-down) the flyover raises `globe-kick` with
  `0.25 H`; `GlobeNav` forwards it to `GlobeView.kick(dy)`, the scroll handler's disturbance (`engine.scroll(dy)` and a
  wake), ignored while the globe is open or off screen, and while Globe motion is Still or the device asks for reduced
  motion. Before the globe is live the event is dropped. A feature that moves the camera sharply (19's glide and run-out
  release) calls `kickGlobe(dy)` from `lib/flyover/globe.ts`.
- **Journey lines** (`families/journey.ts`, tier 1, desktop only): from a 4 px dot on the sidebar's rule, level with the
  current section's word, cubic hairlines fan across the lane `ctx.margins.reserve` grants (priority 0, so any other
  family wins the lane) to the start of every band and station in the viewport (at most 12, the nearest the reading
  row), each ending in a 3 px ring; the line to the band at the reading row is the ink, the rest the muted ink. They are
  drawn on 256 px tiles of the sheet in the `margin` layer (one `viewBox` of document coordinates per tile, the same
  path data on each), so they follow the bend; the dot's document row is found by inverting `geometry.project`, so it
  stays level with the word wherever the sheet is seen. Right-to-left mirrors. Nothing is drawn on a phone or when no
  section is current.

<!-- s16-10 standing-headings -->

## 10. Headings stand up

`lib/flyover/families/headings.ts` (family `headings`, tier 1; stylesheet `components/flyover/headings.css`; no strings
of its own: a word is the text of a band's label or of a heading already on the page). A section's name stands up off
the sheet as a decorative copy, at most 6 at a time: every band's label (06's time bands, stations, `data-fly-band`),
the page `h1` when it has a box, and an article's `h2`, taken in the window (0.5 H above the viewport to 1 H below, a
little more for one already standing) and nearest the reading row first. The real heading stays in its row, unchanged,
so the heading outline is the same On and Off.

A word is one `div` plane in the `margin` layer, `aria-hidden`, `user-select: none`, `dir="auto"`, centred on the strip
and set at 56 px (48 on a phone), smaller to fit 0.8 of the strip, in the page's sans at 600 and 40 graphemes at most.
It is the face (solid `--site-text` with a ground-coloured 3px outline painted under the fill, so it reads over what
stands behind it) and six hollow copies behind it (`-webkit-text-stroke` 1px `--site-text-muted`, `translateZ` −2 px
each; at tier 1, three copies −4 px apart, as deep and three fewer composited layers per word), all in one `preserve-3d`
context. Its footprint is a hatched hull in the `under` layer, the word's base thrown down-light by `TITLE_LIFT` (07's
`footprintHull`, `.fly-hatch-line`). The plane stands by `pose.stand` and floats by `TITLE_FLOAT`, both times
`cam.rise`; `stand` is `π/2 − φ` (`uprightStand`), where `φ` is the sheet's slope at the word, so the word is upright in
the world and not laid over backward where the far sheet has curled up.

Motion, all local to the word (the engine's `yaw` turns a plane about its own normal, which for a standing word is a
roll): the **arrival**, a spring (170, 18) from a quarter turn behind about the word's vertical axis, on the physics
channel and starting once the scene has risen; the **lean**, up to 8° toward a fine pointer within 0.4 H, eased over 160
ms; the **wave** on `sheet-click`, a one-period sine travelling out from the clicked letter through the letters' lift
(10 px, 600 ms; letters are `Intl.Segmenter` graphemes, kept in one piece for Arabic, Indic scripts and a word of more
than 20 graphemes). At rest nothing is pending and nothing is written.

Never over what is being read (V-21): when a word's projected box would meet the row at the reading line or the row
before it (20 px of slack) the word lies down, its stand easing to 0 in 160 ms and its opacity with it, because a flat
word would lie over the previous section's last rows; it stands again once it clears. On a phone a word stands only in
the far field: its base at least 0.2 H above the reading line on the screen (the specification's "1 H above the focus
row" is off the top of the screen on a phone). Browser case: `testing/e2e/flyover.mjs --case standing-headings`.

<!-- s16-11 keycaps-media -->

## 11. Keycaps, propped pictures and featured objects

Three families (`keycaps` tier 2, `media` tier 1, `featured` tier 1, ambient only while it draws a turntable) and one
shared module, `plates.ts`. A button inside a row (`[data-slot='button']`, or a button or link in a post's action group,
`data-fly="key"`), a post's picture (`data-fly="media"`, the root of `FeedMedia`) and the three special cards
(`data-fly="feature"` with `data-fly-feature="announcement" | "qotd"`) are marked in the components, with no other
change to their markup.

**Plates.** A key or a picture is posed as a plate through `ctx.child(el, row)`: lifted `KEY_LIFT` and tilted
`KEY_TILT_DEG` (a picture: lift 0, `MEDIA_TILT_DEG`) about its bottom edge toward the camera, scaled by the camera's
rise (`tiltMatrix`, no perspective: the row's matrix projects). Its edge is a drawing plane in the `over` layer (not
`under`: the row's own opaque face would cover it) posed with the same lift and stand, with the four walls of a slab
(`wallMatrix`, `isShaded` from 07) as thick as the plate (`KEY_DEPTH`, `MEDIA_DEPTH`), hatched on the shaded side. A
portrait picture (height at least 1.6 times width) also gets a device frame: an inset hairline at 2 % with an 18 %
radius, on the drawing only. A plate stands off only as far as it can without its top edge rising, on screen, over what
its row holds above it (a post's last line of text): `propShare` finds by bisection the share of the wanted lift, stand
and thickness that fits, so a wide picture, which the full 35 degrees would raise over the text and, near the bottom of
the screen, grow past its row by perspective, leans a few degrees, and a key under a line of text lifts a few pixels. At
most 12 keys and 6 pictures in the window, nearest the focus row first; rescanned (in the read phase) when the window's
rows or the focus row change, at most every 200 ms. A row whose overflow is not visible, or a box between the element
and its row that groups its subtree (overflow, opacity, filter, clip-path, containment, blend, mask), keeps the element
flat.

**The 3D context.** `ctx.child` writes `transform-style: preserve-3d` on the row while a child of it is posed. A face
nested deeper (a button in a group in a body in the row) is flattened by any box between, so the engine also writes it
on each box between the posed element and its row, counted per box (a group holding four keys keeps it until the last
one is released), saved and restored like every other engine write (V-5). Only boxes above a posed key or picture get
it, and only while it is posed; no stylesheet rule does this (an earlier `:has()` chain in `keycaps.css` matched every
posed row and was removed in review).

**Press.** `pointerdown` on a key sinks it to the row on a spring (stiffness `PRESS_STIFFNESS`, damping
`2 · PRESS_DAMPING`, an envelope of e^(-22 t)); `pointerup` or `pointercancel` lets it back with a small overshoot.
Frames are asked for only while it moves. The click is the button's own: the face moves under the pointer as it sinks,
so the key takes a pointer capture on `pointerdown`, which keeps the release (and so the click) on it.

**Featured.** Each card (at most 3, nearest the reading row) sits on a turntable drawn in `under`: a dashed ring (6 4)
of 0.6 of the card's diagonal, 36 degree ticks (long every 30), turning 2 degrees a second with the ambient clock (the
family asks for that clock only while a turntable is drawn: its `ambient` is a getter the engine reads again after every
frame, so a page with no card has nothing pending at rest), and three stubs to `t-meta` labels (the kind, the answer
count of a question card or else the lift, and the ring's diameter) in margin slots reserved through the engine, so
nothing meets a keep-out; the drawing is clipped to the reading strip plus the slots it was granted. 07 already lifts a
`feature` 28 px. The specification's third card, the fortune, was removed from the site (#1958), so it has no marker,
kind or label.

Strings: `flyover-marks`, keys `keycaps-feature-announcement`, `-qotd`, `-answers`
(`components/flyover/labels-keycaps.ts`). Browser case: `testing/e2e/flyover.mjs --case keycaps-media`.

<!-- s16-12 reading-lift -->

## 12. The post you read faces you: reading lift and input parity

`lib/flyover/pose.ts` decides which row faces the reader. Four sources combine by `max`:

- **Reading.** The geometry's reading lift tilts whatever is at the reading row; it is part of the sheet's shape and
  needs nothing here.
- **Hover dwell.** On a fine pointer, a row (post, feature or prose block) the pointer rests on for 300 ms rises to 1
  over `RAISE_MS`. A touch never raises by hover, and neither does a pinch-zoomed page.
- **Focus.** A row holding `:focus-visible` focus (Tab, the feed keys) faces the reader in the next frame. A click that
  only focuses a control raises nothing: a click on a post opens it, and the flyover never touches a click.
- **Typing.** Focus in an editable element (`isTypingTarget`'s rule, repeated in `pose.ts` as `isEditable` so the
  engine's chunk does not pull the shortcut registry's chunk onto the critical path) raises its row to 1 and holds the
  camera's focus row on the box as it was when typing began, so the box does not move under the caret. Ambient motion is
  suspended while typing and while the page is pinch-zoomed. Releasing on `focusout` hands the camera back.

A raised row settles: linearly over `RAISE_SETTLE` (0.9) of a viewport height of scrolling away from where it rose (a
scroll that reveals a control focus has just moved to, within 500 ms, is the page's and does not count), when another
row raises (the newest of hover and focus wins), and over `RAISE_MS` when focus and pointer leave. A row being typed in
does not settle with scroll. The engine's frame writes `plane.pose.raise`, so the slabs (07) ease their lift from it;
the engine poses every plane through `planeMatrix`, which is the FrameDriver, so the typing hold needs no driver
hand-over. A focused row outside the posed window is added to it for that frame, and one that is not a plane yet (a
windowed list mounting it) triggers a re-measure.

Parity is proved, not coded (`testing/e2e/flyover.mjs --case reading-lift`): the 40-stop Tab walk, the accessibility
tree, every content element's `cursor`, a post's selected text, the context menu on a link, `window.find` a post 3000 px
down and 200 % zoom are the same with the flyover On and Off. Debug hook (`?flyover-debug`): `__flyover.raised`,
`__flyover.holdY`, `__flyover.typing`.

<!-- s16-13 engineering-marks -->

## 13. Engineering marks and the inspector

Two tier-2 families, `lib/flyover/families/marks.ts` and `inspect.ts`; strings are `marks-…` in the `flyover-marks`
namespace (`components/flyover/labels-marks.ts`), the stylesheet `components/flyover/marks.css`. Everything is notation
in upright mono (`t-meta`), `--site-border` marks and `--site-text-muted` names, no alpha, no italics.

- **Marks.** The (at most 8) slabs within one viewport height of the reading row carry the three axes (`x(t)` at the
  near start corner, `y(t)` at the far one, `z(t)` up from the near one, each a 12 px tick and a name) and, at the end
  edge, a 30 degree sector of 14 px with the slab's tilt (the sheet's angle under it plus the raise's turn) beside it.
  Both lie in margin-lane slots of their own (priority 40, between the journey and the rulers); when the start lane is
  closed (at 1280 px the sidebar meets the strip) the axes stand in the end lane beyond the angle, and a slab with no
  lane at all, or a phone's gutter, is left without them. A dimension line 10 px below the near edge, with end ticks and
  the width in px at its middle, lies on the sheet in the `under` layer, below every posed face: between two contiguous
  rows the next one stands over it, so it shows where a gap opens (a raised row, a band's edge, the run-out). They fade
  in over 120 ms and come up with `cam.rise`; settled, a frame compares a few numbers.
- **Inspector.** A row (or title, heading, station) raised to 0.8 or more, at most two, gets one `under` plane of walls
  that follow the turned-up face (near wall at the near edge, far wall where the far edge now is, side walls between),
  hatched every `HATCH` px on every side the camera can see, the 1px top outline and a 3 px dot at each corner, turned
  with the face. It is kept above the slabs' own walls and under every face. Two ink-filled tags (size `W × H px`, and
  for titles, headings and stations the type spec read from computed style, `DM Sans 28/1.1 · 600`) sit stacked above
  the near corner in a lane slot (priority 45), only when the top is wider than 240 px on the screen, and are dropped
  when they would meet another row. They fade in over 120 ms when they appear and are then whole: never a share of the
  raise, which can settle part way with scroll and would leave the ink tag translucent at rest. The assemblies keep the
  end of the `under` layer by comparing its tail and re-appending only when it is not theirs, so two of them, or they
  and 07's slabs, never trade places every frame.

<!-- s16-14 formula-plots -->

## 14. Formulas with live plots

`families/formulas.ts` (ambient; `minTier` 1) over the pure `formulas/catalogue.ts`.

- **Twelve formulas**, each `{ id, text, param, sample }`: the reference's six forms with our own parameters (damped
  cosine, sine, Gaussian, sigmoid, a cubic, a Fourier sum) and six of the flyover's own (the bend itself, the reading
  lift's raised cosine, the keycap's press spring, a Lissajous pair, a logistic cobweb, a rose). The formula is upright
  mono `t-meta` set as text with Unicode maths, always left to right even in `ar`.
- **Placement**: one every `FORMULA_STEP` (700 px) from 360 px under the strip's top, alternating sides,
  `FORMULA_OFFSET` px out from the strip's edge (a request of that width plus the mark; the mark sits at its outer end),
  margin priority 30 (callouts 50, rulers 90); a mark that gets no slot, or whose projected box meets chrome, draws
  nothing. Tier 3 every 700 px; tiers 2 and 1 every 1400 px; a phone one per 1400 px in the edge band at any tier; the
  inspector from tier 2 on a desktop; tier 0 none. One rule for every device, so a tier-1 laptop draws what a tier-1
  phone draws (the spec's "one formula per 1400 px, tier 1"; FR-2's `minTier` 2 would have left phones, which are tier
  1, with none). At most 8 live.
- **The plot**: a 96 x 40 canvas tile (device-pixel backing store, the engine's) with a 4 x 2 hairline grid in
  `ink.border` and the curve (at most 96 points) in `ink.text`, redrawn only for a mark on the screen and only when its
  parameter moved. The parameter is a function of the plot clock `time + scrollY / 150`: the ambient clock (frozen when
  ambient stops) and the scroll both move it, so a still reader sees the plots stop and a scrolling reader with ambient
  motion off still sees them change, with no jump when ambient starts or stops. Neighbours are offset along their
  clocks.
- **Readouts**: the parameter beside the plot (`φ 4.79`, two decimals, the page's locale digits through `Intl` with the
  document's language: `ctx.format.number` rounds to one decimal). The inspector pair (`Y = 12.0°`, `exp(2.65) ≈ 14.2`)
  sits in the margin beside the reading row (desktop only) with a plot of the bend and a cross at the probe: the probe
  is the lower edge of the row after the reading row, as a share of `BEND_SPAN` viewport heights, through the bend's own
  curve. Their two templates are the only labels (`formulas-readout-angle`, `formulas-readout-exp`).

Browser check: `node testing/e2e/flyover.mjs --case formula-plots`.

<!-- s16-15 node-graphs -->

## 15. Node graphs over the stations, and the map at the top

Two families (tier 2, ambient) share `families/graph-math.ts` (the spring, the seeded packing, the drag maths, the
plot's numbers and the one list of nodes both publish). Both ask for room in the margin lanes (`ctx.margins.reserve`, so
P-7: none where the lane says no, none on a phone) and draw into SVG planes lifted above the sheet by `pose.lift`, with
the footprint hatched on the sheet below in the `under` layer (SVG `<pattern>` lines, no shadow). Their styles are in
`components/flyover/graphs.css`, their strings in `labels-graphs.ts` (`graphs-…`, namespace `flyover-marks`).

- **Station graphs** (`families/graphs.ts`, margin priority 60). Over each band start in the window (at most three, the
  nearest the middle of the viewport) a hub (an 8 px outlined square carrying the band's name in a 1px outline rect) and
  one 3 px dot per distinct author of the band's posts (up to twelve, the text of the row's `data-slot="author-name"`,
  which `FeedRow` puts on the name's `bdi`; a row without the marker is not a person's post), on a seeded best-candidate
  packing keyed on the band's id, joined to the hub by hairlines. The plane floats `0.08 H` above the sheet with the
  camera's rise. A dot is a hit region (`pullRegion`, cursor `pointer`): dragging pulls it (the pointer's screen step is
  turned into a plane step through the local jacobian of `geometry.project`), releasing springs it back
  (`GRAPH_STIFFNESS` 150, `GRAPH_DAMPING` 8.5, integrated in 1/240 s steps), a hover kicks it (`GRAPH_KICK` 1.5) and
  names the author in a `t-meta` tag in the author's own direction. A click that moved no more than `DRAG_SLOP` scrolls
  the page to the author's first post in the band (`window.scrollTo` on the row's flat document box, instant unless 19
  shares `'glide'` with `active()`), and focuses nothing. Four dots travel the hairlines toward the hub on the ambient
  clock only. No graph on a phone (its lanes are a gutter).
- **The map and the plot** (`families/map.ts`, priorities 62 and 61). Hubs are the kinds of row the page holds (a
  person's post, or the kicker a card prints), at most five, each a 10 px square on a 24 px stem over a hatched ground
  ring whose radius grows with the count (`ringRadius`), items (at most sixteen) around it, a row that shows a picture
  as a 20 x 14 px card of that row's own image address (no new request; none under `navigator.connection.saveData`).
  Hubs drift a few px on the ambient clock; hubs and items are pulled like the graphs' dots (an item's spring follows
  its hub's). The stem is drawn in the lifted plane from the hub to where the ring's centre is seen (`stemOffset`). The
  plot lies on the sheet beside it: `y = eˣ` with `2ˣ` and `3ˣ`, and on `eˣ` the nodes 01-11, each tied in the `under`
  layer to the first eleven rows in page order.
- **Where they are seen (1280).** The sidebar is a column from top to bottom and the margin column's search and lists
  fill its first 280 px, so the lanes' first choice (hugging the strip at the requested row) is often under chrome. Each
  drawing therefore searches for room (`seat` in `graph-math.ts`): a list of asks on the margin column's side (`end`)
  first, then the sidebar's; each granted slot is kept only if its projection, grown upward by what the drawing's lift
  reaches (`liftedCover`), keeps clear of chrome (08's `mark-guard`) and lies whole on the screen, and every refused
  slot is given back. A graph asks at the band start, then 150 px further down the band, 150 px above it and 300 px
  down, at 150 and 120 px, each room taller than its box by the rows the lift is seen over (the box is the room's lower
  part), so another drawing never sits under a floating graph. The map and the plot are seated together (`seatHead`):
  down the head in 80 px steps, the first map size and row for which a plot fits beside it or further down, else each
  alone. A drawing whose room later meets chrome (the dock, the lists) or was lost to a higher priority looks again, at
  most once per `RESEAT_PX` (48 px) of scroll or new chrome sample, and is hidden while there is none. At the top of `/`
  the map and the plot stand in the margin column below "Who to follow"; a graph is seen beside each band start once it
  is near the reading row.
- **For the game** both publish their nodes with `ctx.share('nodes', { version, nodes })` (`SharedNode`: `id`, document
  `x`, `y`, `r`, `kind` of `hub`, `author` or `item`) on every layout; the share holds both families' nodes.
- **Budget.** At most three graphs of thirteen nodes and a map of twenty-one: under the sixty nodes of the
  specification. `frame()` asks for the next frame only while a spring moves or a node is held. The trails and the hubs'
  drift are functions of the ambient clock (`FrameContext.time`) added on top of the springs, so they move on the
  scheduler's ambient ticks alone and cost no physics frame; each family's `ambient` is a getter that is true only while
  it has a drawing on the screen, so a page (or a scroll position) without one leaves nothing pending, and after the
  idle timeout nothing of either is pending at all (R5, B3).

<!-- s16-16 wireframe-solids -->

## 16. Wireframe solids you can throw

One family in `lib/flyover/families/solids.ts` (`solids`; it mounts from tier 1 because a phone is tier 1, and draws on
tier 2 and up or on a phone; strings in `flyover-marks`, keys `solids-…`; the sheet marks' type and ink in
`components/flyover/solids.css`, `--site-*` tokens only). The meshes (`lib/flyover/solids/meshes.ts`) and the motion
(`lib/flyover/solids/dynamics.ts`) are pure and tested in node.

- **Ten solids**, each a vertex and edge list of at most 400 edges fitted to a unit ball: torus, icosahedron, trefoil
  knot, sphere, Möbius strip, helix, saddle, tesseract, Klein bottle and the spine bead (a sphere of 24 meridians
  threaded on a vertical line). A column carries them in that order: the first, 1.4 times larger, beside the head, then
  one every `SOLID_STEP` (2000 px; a phone's every 4000 px), on the side opposite the nearest formula, at most four
  live. Each asks the margin lanes for a slot at priority 20, below the formulas (30), as wide as a tile of 1.5 times
  the solid (`SOLID_SIZE · H` across); a solid that gets none, whose slot is narrower than the smallest worth drawing
  (48 px; a phone's 30 px) or whose slot meets chrome on the screen looks for other room (15's `seat`: its own side,
  then the other, at its place and half or a whole slot down or half a slot up, at most once per 48 px of scroll), and
  is not drawn while it has none.
- **Three things per solid.** A square canvas tile in the `margin` layer faces the camera (the plane's stand is the
  quarter turn less the sheet's slope and the camera's pitch, its middle `SOLID_FLOAT · H` above the sheet) and holds
  the mesh: rotated, projected with a local perspective from the anchor's own depth, the edges sorted by depth, the far
  ones in the muted ink and the near ones in the ink, 1 px (1.5 px while held). A lying SVG in the `under` layer holds
  the hatched footprint (an SVG `<pattern>`, no shadow), the leader and the label: the name (a translated string) and
  one dimension line of symbols and numbers formatted for the page's locale, such as `R 1 · r 0.4`. A hit region over
  the solid gives the `grab` cursor, `grabbing` while held.
- **Motion.** It turns at 12 degrees a second of the ambient clock about a tilted axis. Held, it follows the pointer by
  the globe's trackball (`lib/trackball.ts`); let go while the pointer is still moving, it is thrown: an extra spin and
  a slide at half the pointer's speed, both decaying at 1.6 a second until only the idle turn is left, the slide
  rebounding off the edges of the tile's free room so a throw never leaves its slot. The click that ends a drag is
  swallowed by the hit layer. A frame redraws a solid only when the clock turned it, a hand or a throw moved it or its
  size, ink or held state changed, and asks for the next one only while a throw is still moving: at rest nothing is
  pending. A solid off the screen is not drawn, and the family's `ambient` is a getter, true only while a solid is drawn
  on the screen or a throw is moving, so a page with none in view leaves the ambient clock to others (R5).
- **Phones.** A phone's lane is the 18 px gutter and the 24 px edge band, narrower than the 30 px smallest solid at the
  rows a solid stands on, so a phone usually shows none; the specification allows that ("size capped at the edge band's
  room or skipped"). On a touch screen a drag that starts on a solid pans the page (the hit layer claims the pointer but
  writes no `touch-action`), so grabbing is a fine-pointer gesture.

Browser check: `node testing/e2e/flyover.mjs --case wireframe-solids` (several solids at 1280, one at 390, Day, Night
and `ar`; grab, spin and throw one; the swallowed click; settling and rest; the cost of a redraw, with and without the
family).

<!-- s16-17 tumbling-cubes -->

## 17. Tumbling cubes

`families/cubes.ts` (ambient; `minTier` 2, so none on a phone). No strings, no namespace; `components/flyover/cubes.css`
holds only `contain` for the tile.

- **Patches**: 5 x 4 cells (`CUBE_PATCH`), a cube's edge the strip's width over 30 (at least 10 px), eight cubes in each
  (two in five cells). One patch per 2.5 viewport heights down the strip, on the end side except every third (start); at
  most three in the window (at most 24 cubes). A patch is one lying canvas tile in the margin layer, asked for at margin
  priority 10 (above only the journey's lane at 0) 28 px out from the strip; the end side first, then `either`, then the
  same 0.35 and 0.7 viewport heights up and down the sheet, nearest first (`SHIFTS_H`: a formula or a mark took the row,
  or the margin column's pinned dock sat on it when the lanes were last measured), then nothing (a patch that gets no
  lane, or whose projected box meets chrome, the dock included, is hidden).
- **Roll**: a quarter turn about the leading bottom edge over 280 ms with an ease-in-out, then a pause uniform over
  `CUBE_PAUSE` (0.6 to 2.4 s) and one in `CUBE_ODD` (12 %) 2.5 times as long, then a roll in a random free direction;
  never out of the patch and never into a cell held by another cube (a rolling cube holds its source and its target
  until it lands). The simulation is in cell units and steps with the frame's `dt`; an idle cube moves only while
  `ambient` is true, so the patches stop with the ambient clock. Seeded from the surface's path and the patch's index,
  so the same page shows the same patches.
- **Picture**: the patch is yawed 20 and pitched 52 degrees; edges are 1 px, the front ones `ink.muted`, the three
  hidden ones `ink.border`; a patch farther than 6 viewport heights from the reading row is all `ink.border` (the
  reference's 0.3 alpha as a token step). Four strokes at most per patch; redrawn only when a cube moved, the hover
  changed, the ink changed or the tile moved.
- **Hover**: one hit region per patch (cursor `pointer`); the cube nearest the pointer (within 0.75 cell) draws in
  `ink.text` over muted back edges and leans `CUBE_LEAN_DEG` (6) toward the pointer, easing in over about 0.1 s.
- **Knock**: a press in a patch (the region claims it: the page never receives the `pointerdown` or the `click` that
  follows, and that click is not a sheet click) knocks every cube within two cells: a shove of `CUBE_KNOCK` (0.35) cell
  away from the pointer that dies away over about 0.12 s, and up to `CUBE_KNOCKS` (2) rolls that way (the axis it is
  farther from the pointer along), at once, ignoring the pause and the ambient clock. The farthest cube goes first; a
  cube whose way is held by one that is rolling off waits for it. A cube that is mid-roll lands first.

Browser check: `node testing/e2e/flyover.mjs --case tumbling-cubes`.

<!-- s16-18 wireframe-models -->

## 18. Wireframe models with dimensions in metres

`families/models.ts` (`minTier` 3; `ambient` is a getter, true only while a record player is drawn on the screen) over
the pure `models/catalogue.ts`.

- **Eight original models**, each `{ id, segments, size: { w, h, d }, parts }` in metres (x right, y up, z toward the
  viewer, standing on y = 0, at most 600 segments): an arcade cabinet (1.8 m; its joystick tips), a record player on a
  sideboard (the platter turns), a studio desk with two monitors and a hanging lamp (a pendulum), a bookshelf (two books
  tip), a camera on a tripod, a coat stand with headphones (a pendulum), a kiosk whose sign is the site's name in line
  letters, and a plant (four drooping leaves sway). Every segment is generated from the numbers in the file; no drawing
  is imported or traced.
- **Placement**: each lane holds one model every `MODEL_STEP` (1.25) viewport heights, the two lanes staggered by half a
  step (`MODEL_PITCH`), so along the page a model stands every 0.625 H on alternating sides, from `FIRST_OFFSET` (0.55
  H) under the strip's top (review: at 1.25 H along the page a model was drawn at about a quarter of scroll stops at
  1280 px, since a model is seen only while its feet are in the far field above the reading row). At most three stand in
  the window (1.6 H above the top of the screen to 0.9 H below, a little wider for one already standing), the three
  nearest `STAGE` (0.1 H above the screen's top), where the turned-away sheet shows them. Margin priority 25 (formulas
  30, journey 0). A model asks for its own lane, then whichever has room, at its own row and then 0.15 H down, 0.15 H up
  and 0.3 H down the page (the lane beside the strip is shared with the callouts, marks, formulas, graphs, solids and
  cubes), and takes a tile as narrow as 40 % of the 340 px it asks for. Where the whole lane would reach past the
  screen's edge (the sheet near the reader is seen larger), the tile narrows by fixed steps (80 %, 64 %, 50 %, never
  under 130 px), hugging the strip; where its feet meet chrome as the eye sees it, or no width fits, it turns to the
  other lane (and keeps asking for that one first: at 1280 px the sidebar stands in the start lane's far field); failing
  that it draws nothing and asks again after 40 px of scrolling. Desktop at 1280 px and over, tier 3; a phone or a
  narrower window draws none (the specification's placement, "desktop ≥ 1280 only").
- **The tile**: one canvas in the `margin` layer, stood up by the engine (`pose.stand` is `π/2` less the sheet's slope
  at the model's feet, times the camera's rise), with its own projection inside: yawed 25 degrees toward the strip and
  looked down on by 12 degrees, drawn as one-pixel hairlines in the engine's ink. Every model is drawn at one scale,
  `MODEL_SCALE` (0.65) of what would fill the lane's width. Two dimension lines (height on the lane's outer side, width
  under the feet) with end ticks, their values through `ctx.format.number(…, 'meter')` in `t-meta` mono, muted ink.
- **Motion**: pendulums swing under gravity 9.8 m/s² over their length with damping 0.6/s (period within 2 % of
  `2π√(L/g)`); a knockable part tips by up to 25 degrees on a spring (stiffness 120, damping 9) and returns; the platter
  turns at 33 1/3 rpm on the ambient clock. The swing and the spring move by real time: while a part moves the family
  keeps its own clock from `FrameContext.now` (capped at 0.5 s a frame, in 1/240 s sub-steps), not the engine's `dt`,
  which is clamped to 1/30 s and would run them in slow motion on a box drawing fewer frames than that (22's run does
  the same). A knock settles in 1.2 s; a swing in 13 to 19 s of real time (the specification's damping, 0.6/s). A
  pointer passing through a part pushes it by its own speed; a click on it (a hit region, cursor `pointer`) knocks it. A
  model redraws only when its picture changed, `frame` returns true only while a part moves, and `ambient` is false when
  no record player is on the screen: nothing is pending at rest.
- **Labels**: the eight model names (`models-arcade` … `models-plant`, namespace `flyover-marks`) are set on each canvas
  as `data-fly-name` only; the sign is a name and is not translated.

Browser check: `node testing/e2e/flyover.mjs --case wireframe-models`.

<!-- s16-19 glide-runout -->

## 19. Glide and the run-out

`glide.ts` and `runout.ts` (pure logic and the page wiring), `families/runout.ts` (the one family that mounts both, at
`minTier` 0), `components/flyover/runout.css`, `labels-runout.ts` (keys `runout-page-width`, `runout-end`).

- **Glide** acts only while the flyover is `active`, for a fine pointer, for a wheel with no modifier (a Ctrl or ⌘ wheel
  is the browser's zoom), when the wheel's target has no scrollable ancestor below the document (a code block, a menu, a
  map scrolls natively) and not over a dialog, menu or listbox. It never takes the keyboard, the scrollbar, touch, find,
  `scrollIntoView` or a programmatic scroll, and a glide ends the moment one of them, a pointer press, a key, a focus
  change, a dialog or a pause happens (an external scroll is detected as the position moving off the last write). It
  writes `window.scrollTo({ behavior: 'instant' })` once a frame (the page sets `scroll-behavior: smooth`, which would
  otherwise take every write over); the ScrollDriver follows the native scroll. The non-passive `wheel` listener exists
  only while the flyover is `active` on a fine pointer (it is removed while entering, leaving or paused).
- **Only notches glide; a trackpad is native** (review, departing from REF-F44, which glides a trackpad in 0.1 s). A
  trackpad, a Magic Mouse or any pixel-precise input already scrolls smoothly on the compositor with the system's own
  momentum: easing it again adds latency to the first event and fights the inertia. `isNotch` tells a notch from the
  event itself: `deltaMode` 1 or 2 (Firefox; the mode is read before any delta, because Firefox reports lines only to a
  page that asks for the mode first), or a legacy `wheelDeltaY` in whole ticks of 120 that is not the `-3 × deltaY` a
  pixel-precise device reports (Chromium, WebKit). Every other event, and the rest of its gesture (until a 300 ms
  pause), is left to the browser; a glide such an event interrupts ends where it stands. When in doubt, native.
- **Times**: a notch eases in 0.75 s with `min(1, 1.001 - 2^(-10t))` and successive notches add to the target; ten
  notches at 50 a second or faster (nine gaps over the time they spanned: a free-spinning wheel) glide in 0.1 s; a pause
  of 300 ms starts the count again; "Back to top" glides `clamp(scrollY / 8000, 1.2, 3)` s through the cancelable window
  event `rmh:scroll-to-top` (`SCROLL_TOP_EVENT`) that `scrollPageToTop` in `components/ui/back-to-top.tsx` raises before
  it scrolls (an event, not an import: the boot chunk importing the component split it into a lazy chunk of its own and
  added an entry to the entry's preload map); with nobody listening, or the glide not active, it is the browser's smooth
  `scrollTo` exactly as before.
- **In-page hash links are the browser's** (review, departing from FR-1's hash glide). The site already scrolls them
  smoothly (`scroll-behavior: smooth` on the root, then the router's own `scrollIntoView` for the new entry). Taking the
  click and gliding cost the fragment navigation's `:target` (the reading footnotes' highlight), `hashchange` and
  history entry; running the navigation at the click let the router's scroll take the move from the glide; running it on
  arrival still moved the page afterwards (130 px in a browser probe). The browser's own path lands on the target (the
  browser case checks it to 3 px). So the glide adds no click listener at all.
- **The `glide` share** (read by 15's click-to-scroll): `active()` is whether the glide may run now (active, fine
  pointer, no dialog) and `to(y)` glides to a document y with the in-page curve, so 15's move is the glide's own and any
  wheel, key or press ends it like any other.
- **The run-out** is a real spacer, `0.7 H - min(250, 0.34 H)` px (310 at H = 800, 340.8 at 844, 380 at 900), a `div` in
  the tail after the frame. It opens when `[data-fly-end]` is on the page and the page's end (the tail's top) is within
  one viewport below the window, eases toward its height with the reference's time constant `0.8 / 6.93` s, lets go when
  the end is more than 1.5 viewports away, and is removed with the scroll clamped on teardown. Each change of more than
  8 px raises the bridge's `invalidate`, so the engine measures the longer document. The over-scroll's release (the
  window leaving the spacer after having been 8 px into it) raises a `globe-kick`.
- **The platform** is drawn only while the spacer is open: a dimension line across the strip's width with end ticks and
  the label `page W = {{w}} px` (the strip's rounded width through `ctx.format.number`), two hatched wings (each as wide
  as it can be, of `WING_TRIMS`, without meeting chrome as seen from the end of the run-out: at 1280 px the strip's
  start edge is the sidebar's, so a full wing always met it and none was ever drawn before the review), a pad (a slab
  with walls and a ring at its top, `SLAB_LIFT` high) as deep as `0.5 H` or the room the run-out has, and a resting bead
  (an ink node with satellites on hairlines) on the pad's start side. All of it is an engraving in posed planes
  (`under`, the bead in `over`), faded in with the spacer. `runout.onPad(mount)` hands feature 22 `{ plane, hud, ctx }`:
  the pad's top face, a `div` in the tail's `hud` layer posed with it (the only place a real button may go) and the
  context.

Browser check: `node testing/e2e/flyover.mjs --case glide-runout`.

<!-- s16-20 posts-threads -->

## 20. Posts and threads in the flyover

Four rows of `FLYOVER_SURFACES` are enabled, owned by `s16-20`: a post's page (`/u/$userid/post/$postid`), a thread
(`/thread/$rootId`) and a series (`/series/$id`) are `kind: 'thread'`; a custom feed (`/feeds/$id`) is `kind: 'feed'`.
With the setting Off every one is the base branch's page, pixel for pixel.

**Markers (the only new markup).** `PostDetail`, `ThreadView` and `SeriesPage` give their `Spine` `flyover="thread"`,
`FeedPage` `flyover="feed"`. The marker is on every state the route renders (V-25): `PostDetail`'s loading box and its
loaded root `div` (React keeps that one `div` across the swap), and the skeleton `div` of `FeedPage` and `SeriesPage`,
which the loaded `Spine` replaces. No wrapper element is added, so the page Off is the base branch's DOM. A replaced
root is followed by the engine (an IntersectionObserver entry for a target that left the document makes it observe the
current root again), and the engine loads only after the root route's hydration commit (`flyoverHydrated()`), so it
never appends its layers to a shell React has not hydrated (#418 re-rendered the shell and left the engine paused
`offscreen` on about 1 cold load in 12). `ReplyComposer`'s row, signed in and signed out, carries `data-fly="composer"`.
Each list sets `data-fly-end` once it has nothing more to load, through `useFlyoverEnd`
(`components/flyover/useFlyoverEnd.ts`): `undefined` in the server HTML and the first client render, `''` after
hydration. It is built on `useSyncExternalStore`, not `useState`, so `PostDetail`'s characterization suite, which seeds
`useState` by position, is not shifted. The post page ends when its replies have loaded, a thread and a series when they
render, a custom feed when its last page came back without a cursor.

**Bands** (`lib/flyover/bands/thread-bands.ts`, `BAND_SOURCES.thread`; names `posts-band-<id>` in `flyover-feed`, loaded
by `labels-posts.ts`, handed to `setPostsBandLabels` at boot). The source reads each plane's element, so it is one
function for the three pages:

- A post page (`.post-page`): _Post_ is the opened post (the first article); _Replies_ starts at the reply field (the
  first reply when there is none; a deleted post has neither) and runs to the _Hidden replies_ disclosure (the
  non-article row holding `button[aria-expanded][aria-controls]`), which opens the third band; the related-posts station
  (a station plane, or a wrapper plane holding one) closes them and the engine makes that band itself.
- A thread: one band per author turn (the author's name in the row: the marked name on a feed row, else the name inside
  the profile link of a post card) when two or more authors take turns, else the home feed's time bands. A row with no
  author name stays in the turn it falls in.
- A series: the parts are `SpineStation`s. The part's wrapper `div` is one plane holding the station and its post, so
  the source names a band after the station inside each such plane; a station that is a plane of its own is the
  engine's.

**The opened post** is the page's first row, so the camera's focus (the top of the page) is on it and it is raised at
once; no scroll is performed. **Nested replies** need no code: the engine's partition already poses a nested spine's
items inside their parent's plane when the parent is short and as planes of their own when it is not. **The reply
field** is a `composer` plane, so 12's typing hold applies.

**Browser case**: `node testing/e2e/flyover.mjs --case posts-threads` (and `--compare-off`). The case creates its
fixtures with fixed ids (a post with 200 replies, a short post, two threads, a custom feed, a series) on first run, so
run it once before `--compare-off`. It covers the matrix on the long post, the opened post, replying with the composer,
a nested reply, each other surface, the end hook, signed out, frame time and rest, and the accessibility tree and Tab
order On and Off.

<!-- s16-21 people-discovery -->

## 21. People and discovery in the flyover

Six rows of `FLYOVER_SURFACES` are enabled, owner `s16-21`: `/u/$userid` and `/follows` (`profile`), and `/explore`,
`/tag/$tag`, `/c/$slug` and `/c/$slug/read/$id` (`discovery`). `/search` is a redirect to `/explore` and is not a row.
With the setting Off every one of them is the base branch's page, pixel for pixel.

**Markers** go on a root that exists in every state the route renders (V-25: the installer may check while a spinner or
skeleton shows), so none of them depends on a list having rows:

| Surface                                       | Where `data-flyover-surface` is                                                   |
| --------------------------------------------- | --------------------------------------------------------------------------------- |
| Profile (posts and likes tabs)                | `ProfilePostsPanel`'s root `div`, `profile`                                       |
| Explore (discovery, search skeleton, results) | `ExploreColumn`'s root `div`, `discovery`                                         |
| Tag                                           | `TagColumn`'s root `div`, `discovery`                                             |
| Community (every tab)                         | `CommunityPlusBody`'s root `div`, `discovery`; `HallOfFamePanel`'s list as well   |
| Read-along                                    | `ReadAlongPage`'s root `div`, `discovery`                                         |
| Follows                                       | `FollowManager`'s root `div`, `profile` (an attribute on the root, not a wrapper) |

`data-fly-end` (19 reads it) is set after hydration by `useFlyoverEnd` (`components/flyover/useFlyoverEnd.ts`), on the
profile panel, a tag, Explore once a search has answered, and follows, when the list has rows and no next page. A
community has no page count in its body, so it has none.

**The windowed list.** `VirtualPostList` reads `useFlyoverOverscan()` (0 whenever the flyover is off) and passes the
virtualizer a `rangeExtractor` (`components/feed/virtual-range.ts`, `flyoverRange`): the library's own range, plus every
row above it whose extent reaches that many px above the top of the viewport. Rows keep their `translateY` wrapper and
the inner card box carries `data-fly="row"`, the plane. While the flyover is active an effect keyed on the mounted keys
raises `emitFlyover('invalidate')` when the set changes (V-8: a row mounting inside the fixed-height box changes no size
01's `ResizeObserver` watches). Off, the effect does nothing and the list is the old one plus one attribute per row.
`feed-nav` registration and `pendingFocusId` are untouched.

**Bands** (`lib/flyover/bands/people-bands.ts`, registered under `discovery` and `profile`). `discovery` is 06's time
bands for a list of posts (a tag, a community), and nothing where the page stands its own stations (Explore's result
groups): the stations are the bands then, and the two never overlap. `profile` derives nothing for a profile (its period
`SpineStation`s are the bands, drawn by the engine); `/follows` sorted by name marks each row `data-fly-letter` and one
band is a run of rows under the same letter, named by `people-band-letter` (`components/flyover/labels-people.ts`).

**Browser case**: `node testing/e2e/flyover.mjs --case people-discovery` (and `--compare-off`). It seeds its own
300-post tag, a community and a read-along, opens every surface in the matrix, flies down the long tag in fast jumps and
checks the band the scene shows has no gap and no flat row, walks it with `j` and `k`, checks the run-out hook, the
letter bands, frame times (On and Off), rest, and the accessibility tree and Tab order On and Off.

<!-- s16-22 runout-game -->

## 22. The run-out game: Spine Run

At the end of a list the run-out pad (19) offers a start button. Spine Run rolls the resting bead back up the page,
eating the words and graph nodes it passes, hopping the funnels (05's holes) and falling into the ones it does not
clear.

- Code: `lib/flyover/game/` (framework-free: `physics`, `score`, `world`, `audio`, `keys`, `run`, `sim`, `session`,
  `family`) and `components/flyover/game/` (the start bar, HUD, touch controls and finish card). The `game` family is a
  stub that only listens for `runout.onPad`; the session and the React half are lazy chunks that load on the first pad.
- Controls: space hops, arrows or WASD steer and change speed, Escape ends the run. On a coarse pointer the touch
  controls are four 44 px buttons. The shortcuts are registered lazily under the scope `game:spine-run` (not in the
  seeded registry, which would add to the critical path).
- While playing: `html[data-fly-playing]`, the page (main, sidebar, margin) is inert, native scrolling is blocked and
  the camera follows the bead. The globe stays usable; opening it pauses the run and closing it resumes. The engine's
  `game` pause reason is deliberately not used, so the engine stays active.
- Real time: the run keeps its own clock from `FrameContext.now` (the engine's `dt` is clamped to 1/30 s), so a slow box
  draws fewer frames but the bead, the timer and the par run at their real pace (`MAX_FRAME_S`, 0.5 s, is the most one
  frame carries). Each frame's time is walked in slices of at most the bead's radius, so a long frame still eats every
  word on the way and meets every hole (`travel` in `sim.ts`).
- The camera is the window's scroll (the engine poses every content plane from it). The game never scrolls inside a
  frame: a `scrollTo` there needs layout after every pose the frame wrote, a whole-document style recalc on a long feed.
  It hands the scroll to a `MessageChannel` task that runs once the frame has rendered (layout clean), leading the bead
  by the distance it rolled in the frame; the next frame reads the scroll and poses everything from it. Word boxes are
  measured flat (`ctx.measure`, which clears every pose for that frame) in few, large batches: one only when a row the
  bead will reach within the look-ahead is still unmeasured, and then every unmeasured row of the engine's window ahead.
- Holes are 05's funnels at the band boundaries (`FrameContext.bands`: stations, `data-fly-band` markers and the
  surface's band source, 06's time bands on the home feed), opened two views ahead of the bead.
- Score: nodes 0.4, words 0.4, jumps 0.2 (renormalised when a part has no denominator), scaled by a time factor in [0.5,
  1], graded A++ to D-. The best finish time per surface kind is kept under `rmh-flyover-best` (device-data registry).
- Sound: a deterministic synthesised loop plus four effects on the shared AudioContext, created only by the press. Mute
  is remembered for the session.
- Rest: nothing schedules a frame at the pad or after a run is closed; during a run the engine's scheduler is the only
  clock.
- The bead keeps the resting bead's 6 px radius (it takes the resting bead's place) and carries ten satellites,
  multiplying to twenty as it grows. From tier 2 a hairline trail follows it (the last 0.8 view heights of its path, at
  most 120 points); tier 1 drops the trail.
- Browser case: `node testing/e2e/flyover.mjs --case runout-game`.

<!-- s16-23 flyover-telemetry -->

## 23. Flyover telemetry, the console note and the debug view

Files: `lib/flyover/telemetry.ts` (the samples, the beacon, the console note), `lib/flyover/debug.ts` (the debug model),
`components/flyover/DebugPanel.tsx` + `debug.css` (the panel), `components/flyover/labels-telemetry.ts`; the schema is
`MetricSchema` in `lib/api/routes/rum.server.ts`. Browser case: `node testing/e2e/flyover.mjs --case flyover-telemetry`.

**What is collected, and why.** The default is On (O-16-1), so the owner needs to know how many readers turn it off and
why, how often it falls back and how fast it runs, without tracking anyone. Each page view sends at most one anonymous
`FLYOVER` sample of each kind to the existing `POST /api/rum` (`sendRumSample` in `lib/rum.ts`, `sendBeacon`):

| `flyover.event` | When                                                                   | `flyover.reason`                                                                    | `value` (ms)                                          |
| --------------- | ---------------------------------------------------------------------- | ----------------------------------------------------------------------------------- | ----------------------------------------------------- |
| `active`        | after 10 s of the flyover's frames, or when the page is hidden or left | none                                                                                | p95 of the frames' main-thread cost over those frames |
| `off`           | the flyover is off for a choice a reader or device made                | `unsupported`, `reduced-motion`, `still`, `forced-colors`, `page-toggle`, `setting` | 0                                                     |
| `fallback`      | the flyover failed and the page went back to flat                      | `first-frame`, `engine-error`, `family-error`, `coverage`, `budget`                 | 0                                                     |
| `tier`          | the quality tier moved after the `active` sample went out              | none                                                                                | the p95 above                                         |

Every sample also carries `flyover.tier` (0 to 3, where known) and `flyover.driver` (`frame`: the engine poses by frame
today), `path` reduced to its first segment (`/feed`, never `/feed/<id>`), and what every beacon carries (the trace id
and the bucketed device context of `lib/rum.ts`). No account id, handle or URL; no timing finer than a whole
millisecond; nothing at all while `navigator.doNotTrack` is `1`, though the data is anonymous. A page where the flyover
is off because the route is not a surface, or that is `data-flyover='off'` from the first paint (the setting Off, the OS
asking for reduced motion, Globe motion Still), sends nothing: the installer never loads the engine there. So
`reduced-motion` and `still` are counted only when they change while the flyover runs; the samples do not say how many
readers browse with reduced motion on. `off:setting` is the member's change itself: the Appearance row sends it once,
from `/settings/appearance`, where the engine never loads (a lazy `reportSettingOff()`), once per page view however
often the value is changed.

**Nothing schedules anything.** The telemetry listens to the bridge's `state` event and to the engine's measured frames
(`onFlyoverFrame`, the frame cost the governor already takes), so a page at rest costs nothing; "after 10 s" means the
first frame after 10 s. `flyoverStatus()` reads the state, the off reason, the fallback cause and the tier.

**Reading the samples.** The server logs each as a structured `[rum:metric]` line beside the vitals, with
`name":"FLYOVER"`, `value`, `route` (the first-segment label) and `flyover: { event, reason, tier, driver }`; the log
pipeline's usual p75 and p95 by route class apply to `value` of the `active` events. Unknown reasons are logged as
`other`; there is no table, no endpoint and no retention beyond the logs'.

**The console note.** Once per tab (`sessionStorage` `rmh-flyover-note`), at idle, while the flyover is active, the
console prints an image (the bend curve with a dot riding it, SMIL inside the image, still under Globe motion Still) and
"This page is the Flyover. Turn it off in Settings, Appearance, or press Shift + ~ for this page." An off page prints
nothing.

**The debug panel.** `?flyover-debug` (which also installs `window.__flyover`) loads the panel chunk, a Steel overlay in
the bottom start corner, 16 px (plus the safe area) off the edges: state, reason, tier over ceiling, driver, plane
count, mounted families, pending channels, frame p50 and p95; a "Seek transition" slider (04's `seek`), an "Ambient
idle" field (`setAmbientIdleMs`) and an "Outlines" toggle that outlines every plane as painted and every margin
reservation (granted solid, denied dashed in the danger token) over the page. It refreshes on state changes and on the
engine's frames, at most every 120 ms, and never without the parameter. Under the hook: `__flyover.families` and
`__flyover.outlines`.

<!-- s16-24 inbox-collections -->

## 24. The inbox and your collections in the flyover

Six surfaces, owner `s16-24`: `/messages` (the index only: notifications and conversations; kind `inbox`), `/saves`,
`/lists/$id`, `/history`, `/drafts` and `/qotd` (kind `collection`). A conversation (`/messages/$conversationId`), the
message requests (`/messages/requests`) and group chats stay flat: `FLYOVER_EXCLUDED` lists them and `surfaces.test.ts`
proves no enabled pattern matches them.

- **Markers.** `data-flyover-surface` sits on each list's own root element (no wrapper `div`), in every state the route
  renders, loading included. `data-fly-end` is written by `useFlyoverEnd` once the list has no more and the page has
  hydrated (never in the server markup). `components/feed/__tests__/inbox-flyover-markers.test.tsx` renders each root.
- **Row time.** A row that shows no `<time>` carries its instant as a `data-fly-time` attribute (`flyoverTime()` in
  `components/flyover/useFlyoverEnd.ts`, an ISO string), never an element: the flat page gains no node, so its
  `:last-child` and `space-y` selectors, its DOM and its accessibility tree are the base's with the setting Off. The
  engine reads a plane's own `<time dateTime>` first and otherwise the nearest `data-fly-time` (`metaOf` in
  `lib/flyover/planes.ts`) as its `meta.time`. History rows already render `RelativeTime`.
- **Bands.** `inbox` uses 06's `timeBands`. `collection` uses `collectionBands`: time bands, or, where a container
  carries `data-fly-bands="month"` (the QOTD archive's "Past questions" list), `monthBands`: one band per calendar month
  in UTC (a question's day is a calendar day), named by the page's date formatter ("November 2026"), with
  `inbox-band-month` as the fallback word if the formatter throws.
- **Unread** rows keep their dot and weight; the flyover marks nothing as read or unread.
- **Case.** `testing/e2e/flyover.mjs --case inbox-collections` seeds 200 notifications (the three newest unread), 11
  conversations (two unread), 40 saves, 32 history rows, 14 drafts and a list for the seeded member, then runs the
  matrix on each surface, opens a conversation and the requests page (flat), compares the accessibility tree On and Off,
  and measures frames and rest (past the ambient window) on a 200-notification inbox. Run it once before
  `--compare-off --record-base`: the seed must exist first. Its rows belong to the harness's seeded member, so a reseed
  by another run on the same DB deletes them mid-run: on a shared box give it a private DB (`createdb -T s16 s16inbox`)
  and an `S16_SHOTS` of its own. The case takes `navigator.setAppBadge` away in its contexts: a headless Chromium page
  crashes once the service worker gets `RMH_BADGE_SET` (`public/sw.js`), which the shell's `TabBadge` sends whenever the
  member has anything unread (flyover On or Off), and without the API `setAppBadgeCount` returns before it posts.

<!-- s16-25 adaptive-quality -->

## 25. Adaptive quality and the performance budget

The tier a device gets from what it reports (`staticTier`) is a ceiling. `lib/flyover/quality.ts` moves the live tier
below it from measurement, through the engine's `setTier`, so every family (those merged later too) is governed by its
own `minTier` with no per-family code.

**What is measured.** The engine times each settled frame from the scheduler callback's start to the end of the family
loop (`onFrame`; the first frame, the lift and set-down, and any frame that ran a layout pass — a re-measure, a family
mounted by its module arriving or by a tier change — are one-off costs and are not counted) and hands the number to the
governor (`createGovernor`). Where the long-animation-frame API exists, long frames are counted too (`longFrame`), but
only those one of the engine's measured frames ran inside: a long frame of the page's own while the flyover rests (a
route render, hydration) is not the flyover's to pay for. The governor keeps a 2 s sliding window of active frames; it
is read once it holds 4 frames over 1 s (a slow device draws few), and its p95 is never the window's single slowest
frame (under 20 frames it reads the second slowest).

**The rules.**

- A window with p95 over 20 ms, or more than 3 long frames over 50 ms, drops one tier and clears the window, so the next
  drop needs fresh evidence at the new tier: a drop takes about 1 s of sustained overrun and never more than 2 s. Drops
  are silent (the live region says nothing).
- 30 s of calm (p95 under 10 ms), counted over active frames only (rest between gestures earns nothing), raises one
  tier, never above the static ceiling. A drop within 60 s of a raise doubles the next wait (up to 8x), so a device on
  the edge settles instead of churning.
- At tier 0 (the bent page and the floor), p95 over 33 ms held for 5 s is a fallback: the engine takes the flyover down
  through its failure path with cause `budget` (announced as "Flyover is unavailable on this page"; the tab's failed
  flag is set, so the page does not restart it). A device between 20 and 33 ms at tier 0 keeps flying.
- A pause (hidden tab, open globe, a dialog, the game) and any tier change, a hand-set one included, clear the window.

**What a tier caps.** `MAX_POSED`: 60 posed planes at tiers 0 and 1 (a phone), 120 above, the planes nearest the
viewport centre kept (`capPlanes`). Ambient motion runs at 15 Hz on a phone or at tier 1 and 30 Hz otherwise, and not at
all at tier 0 (the scheduler's `tierAllows`).

**Canvas tiles (REF-N03).** A family that draws canvas tiles asks `ctx.read<{ tileDpr(): number }>('quality')`:
`tileDpr()` is 1 while the camera moves faster than 1800 px/s and `min(devicePixelRatio, 2)` otherwise, and 150 ms after
the camera stops the engine fires `layout` once so the tiles are redrawn at full resolution. The engine does this only
after a family has asked, and holds one timer only while the camera is moving.

**The driver probe.** `chooseDriver(supported, current, { scrollP95, frameP95 })` is the decision (ScrollDriver unless
its scroll frames measured worse than the FrameDriver's in a 3 s probe, then the FrameDriver for the tab). The engine
poses planes directly with `planeMatrix` today (the FrameDriver's work), so nothing is wired to it yet; wire it where
the engine adopts `createScrollDriver`.

**Numbers for the panel and telemetry.** `flyoverQualityStats()` returns
`{ tier, ceiling, frames, p50, p95, max, long, span, cause, drops, raises }` (the last window's; after a fallback, the
window it fell on, with `cause: 'budget'`). With `?flyover-debug`, `window.__flyover.quality` carries the same and
`__flyover.setTier(n)` moves the tier by hand.

**Budgets** (the harness machine, production build): scroll p95 16.7 ms at 1280x800 (tier 3) and 20 ms at 390x844 with
4x CPU throttle (tier 1); the lift 16.7 / 22 ms; at most 120 posed planes at 1280 and 60 at 390; heap growth after 5
minutes of scrolling at most 10 MB; nothing pending at rest on every enabled surface. `testing/e2e/steel-rest.mjs`
reports them (`STEEL_REST_STRICT_FRAMES=1` asserts the frame times; rest is always asserted) and
`testing/e2e/flyover.mjs --case adaptive-quality` measures every tier, a forced 8x slow device, the per-surface rest and
the heap (`S16_SOAK_MS=300000` for the five-minute soak, `S16_STRICT_BUDGET=1` to fail on a budget).

<!-- s16-26 reading-surfaces -->

## 26. Articles, news and the library in the flyover

The reading family: a blog article (`/blog/$slug`), the news front and a news article (`/news`, `/news/$slug`), the
library index (`/library`, which also holds "my reading"; `/reading` redirects there) and the site's history
(`/site-history`). All six rows are enabled in `lib/flyover/surfaces.ts` (owner `s16-26`), kind `reading`. None is an
island document (`lib/flyover/__tests__/reading-routes.test.ts` scans the island manifests); a signed-out reader whose
Log is served by the reading island never reaches the site shell, so the flyover does not run there.

**Markers.** `data-flyover-surface="reading"` sits on an element the page already renders, never a wrapper:
`ArticleBody`'s `.rf-article` body (blog and editorial news), both `<section>`s of the news front, `MyReadingView`'s
root, the library's `.lib` root and `<Spine flyover="reading">` on the site history. `data-fly-end` comes from
`components/flyover/useFlyoverEnd.ts` (`useSyncExternalStore`, so it is absent in the server markup and the first client
render and hydration matches); every one of these pages is complete once it has hydrated. A wire news article has no
`ArticleBody`: its excerpt `<section>` in `app/routes/_site/news/$slug.tsx` carries the marker instead.

**Prose planes** (`lib/flyover/planes.ts`, the `reading` branch of `partition`). The plane set reads the surface kind
from the page; on a `reading` surface a paragraph, list, quote, definition list and details block is a `prose` plane, a
list item of a list too tall for one plane is one, and a figure, a code block and a table are one plane of their own up
to a viewport tall (`PROSE_ATOM_MAX_H`), descended beyond it. A wrapper that holds nothing but prose blocks and fits
`PLANE_MAX_H` is one `prose` plane; a taller one is descended. A plane is exactly one element, so a run of short
paragraphs that share no wrapper stays one plane each: the engine never reparents (P-1), and windowing keeps the posed
count inside the 120 / 60 budget. Headings keep their kinds (`h2.spine-station` is a station, `h3` a heading, `h1` the
title), so nothing is ever merged across a heading, a figure or a code block. Selection and find are the page's own: the
DOM is untouched.

**Bands** (`lib/flyover/bands/section-bands.ts`, registered for `reading` in `band-sources.ts`). An article's `h2` and a
month on the site history are stations, so the engine already makes their bands; this source adds only the opening (the
prose above the first station and inside the same surface, so not the page header's contents list; named by
`reading-band-intro`, "Introduction"). A page with no stations (the news front, the library, "my reading") is divided at
its `h2` headings, each band running to the next `h2` and the last to the foot of the last plane. The site history's
sections are months, not years: a year band would sit on top of its months.

**Strings.** `components/flyover/labels-reading.ts` (namespace `flyover-feed`, key `reading-band-intro`).

**Browser case.** `node testing/e2e/flyover.mjs --case reading-surfaces` seeds a 12 000-word article (40 sections, 12
figures, lists, quotes, code, a footnote), an editorial news story and a wire front, then checks each surface at 390 and
1280, Day and Night, and `ar`; selection across three paragraphs against Off; a table-of-contents link; `window.find`
near the end; frame times and the rest probe on the long article; the accessibility tree On and Off. `--compare-off`
holds the five routes pixel-identical with the setting Off.

<!-- s16-integration reading-comfort -->

## Integration: reading comfort

26's review measured the reading row at 13.3–14.3 px line boxes On against 21 px Off (about 34 % vertical
foreshortening, against the spec's 18 %), 16 px text at about 10.5 px at 390, and prose below the reading row magnified
past both screen edges. 12's `READ_MIN_SCALE` (0.82) against the ~0.59 measured in the engine was the same fault. The
root was in 02's sheet, not in 12's lift: a rigid plane is posed on the chord between its top and bottom ends, and the
Wave 0 reading lift was a raised-cosine bump 0.22 H wide, so a paragraph taller than the bump averaged the lift away;
and the part still to come ran toward the camera, so it was magnified (1.38 at 1280, 1.42 at 390).

The sheet is now (`geometry.ts` `slope`, `constants.ts`):

- **The reading window.** From `READ_HALF` (0.2 H) above the focus row down to it, the sheet stands square to the
  settled camera (`READ_LIFT_DEG` = 90 + `PITCH_SET` = 59.8°), so the row being read is drawn at its natural size
  whatever its height, and `FOCUS_SCALE` is 1 (the line length is unchanged).
- **Above it** the read part lies back into the floor over `READ_TAPER` (0.25 H) and curls into the wall (`BEND_SPAN`
  0.6 H), so the reference's valley and wall remain: the row at the top of the screen, scrolled, stands at 0.80 of
  upright at 1280 and 0.72 at 390 (02's rig asks 0.6).
- **Below it** the part still to come leans back by `READ_LEAN_DEG` (25°) over `READ_NEAR_SPAN` (0.5 H): never toward
  the camera, so nothing on screen is magnified (largest horizontal scale 1.000).

Measured with the engine's own `planeMapInto` (`geometry.product.test.ts` "legibility at the reading row", every plane
24 px to 0.6 H tall at every position across the focus line): the worst vertical scale at the focus line is 0.896 at
1280 and 0.897 at 390 (was 0.551), the worst horizontal 0.972 (was 0.918), planes up to 0.3 H at 0.97 or better; so 16
px prose stands at 14.3 px or more at 390, and `READ_MIN_SCALE` (0.82) holds in the engine. The browser pass checks the
same in line boxes (`testing/e2e/flyover.mjs --case reading-comfort`, On against Off). 12's reading lift still raises
the row being read; the window under it is now square.

<!-- s16-integration unwired -->

## Integration: what stays unwired, and why

- **The ScrollDriver (02) and `chooseDriver` (25).** The engine poses every plane itself (`planes.ts` writes
  `geometry.planeMatrix` from the scheduler's frame, which is the FrameDriver's matrix), so `createScrollDriver`,
  `createFrameDriver` and `chooseDriver` have no caller. Adopting the ScrollDriver moves posing onto the compositor's
  scroll timeline: the engine would hand settled planes to it and take them back for the lift, the set-down, a tier
  change, a pause and the teardown, and the governor would have to measure scroll frames it no longer runs. That is not
  a small or safe change at integration, so it is left as intended future work: both modules keep their product tests
  (`drivers.product.test.ts`, `quality.product.test.ts`), and wiring `chooseDriver` belongs to the change that adopts
  `createScrollDriver`.
- **Canvas-tile refine (25).** The engine side is wired (`quality.tileDpr()`, the settle timer, the one `layout` after
  the camera stops), but no family asks for it yet: the canvas families (models, solids, cubes, plots) size their
  backing stores from `devicePixelRatio` when they draw. Each would read `ctx.read('quality').tileDpr()` and redraw on
  the settle `layout`; that is four families' drawing code, each with its own screenshots, so it is recorded rather than
  done at integration. Until then the refine holds no timer (it arms only after a family asks).
- **The debug panel samples once per document load (23).** `?flyover-debug` reads the engine at load; after a
  client-side navigation to another surface it does not start a new telemetry sample. Decision: kept. The panel is a
  developer tool, and telemetry counts one activation per load by design (a second sample per navigation would count
  readers twice). The panel now hides while a modal dialog is open (`debug.css`), and the stats no longer read a p95
  below the p50 (`windowP95` of a one-frame window is that frame).

## Integration: decisions made at the join

- **Hover raise is 25 degrees, not 55.** In the square reading window a row raised 55 degrees on hover shrank from 117
  px to 55 px tall and left the pointer, so the hover dropped, the row settled back, the pointer was over it again, and
  it flickered without ever coming to rest. `RAISE_DEG` in `lib/flyover/constants.ts` is 25, which keeps the row under
  the pointer. The product tests for `lib/flyover` and `components/flyover` pass with it.
- **Surface boxes do not take clicks.** A transparent `.spine` box (`position: relative`, later in the document) sat
  over the posed "For you" and "Following" tabs and took their clicks. `flyover.css` sets `pointer-events: none` on
  every `[data-flyover-surface]` that is not a `data-fly-face` or `data-fly="none"` element, and `auto` back on those
  faces and anything inside them.
- **Margin arbitration at 1280.** The sidebar's rule sits about 41 px from the strip at 1280. The rulers (priority 90,
  28 px at least) take it, so the journey lane (priority 0, 16 px at least) gets nothing and the fan is not drawn there;
  it is drawn at 1440 and wider, and wherever the gutter is 44 px or more. This is the arbitration working as written,
  not a missing feature. Giving the lane room would mean narrower rulers at 1280, an owner call.
- **The budget raise was given back.** The sprint had raised `entryRaw` and `criticalPathRaw` in
  `scripts/check-bundle-budget.ts` by 1,700 B; the script is main's again and the built page passes on main's lines.
- **Fonts.** `CLAUDE.md` names Geist and the site renders DM Sans; the line about the reading size in section 26 follows
  the site. Not changed here.
