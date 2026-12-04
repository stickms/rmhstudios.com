# 01 — The flyover engine: lifecycle, scheduler, planes, layers, margins

Surface: every flyover surface (the engine has no page of its own). Wave 1 (slot A). Namespace `flyover`. Depends on
Wave 0 only (it runs on the flat stub geometry until 02 merges). Client code; no schema, no endpoint.

## User story

As a member reading any long list on RMH Studios, I want the page to become the flyover without my doing anything,
to keep working exactly as the flat page does (links, menus, selection, keyboard, screen reader), and to fall back to
the flat page by itself if my browser cannot keep up, so that the new presentation never costs me the site.

## Requirements elicitation

- **What exists (verified):** `lib/chrome/install.ts` loads the chrome renderer at idle on pages with a chrome element
  (`installChrome(router)`, called in `app/router.tsx`); that is the pattern for a lazy, idle-loaded client engine.
  `lib/globe/view.ts` is the model of a framework-free loop that sleeps (its rest is proven in
  `lib/globe/__tests__/engine.test.ts`). The site tier creates no observer but the prefetcher's (B3) and has no rAF
  pending at rest (`testing/e2e/steel-rest.mjs`, `lib/__tests__/raf-loop-allowlist.test.ts`). The shell is markup
  only (`components/shell/SiteShell.tsx`); Wave 0 adds the empty host `<div data-flyover-host hidden>` (before the frame),
  the empty tail `<div data-flyover-tail hidden>` (after `FabLane`) and the `data-flyover-surface` marker (`components/ui/spine.tsx`, `components/flyover/FlyoverSurface.tsx`).
- **Reference (traced):** REF-F01 (a distinct presentation entered without a page load), F06 (states and a polite
  live region), F07 (capability detection), F08 (runtime failure falls back for the session), F09 (load on intent),
  F12 (print), F13 (live DOM), F41 (pointer to DOM), F42 (cursors over drawings), F49 (resize), N01 (on-demand
  frames), N02 (lazy), N03 (throttled re-measure), N04 (content-visibility), N05 (`dt` clamp), N06 (graceful
  failure), N10 (exact teardown), N12 (device pixels); E30 (cursors).
- **Owner decisions:** O-16-1 (default on), O-16-4 (the scheduler may run ambient frames while active and visible and
  must idle otherwise), O-16-5 (no second GPU context; the globe stays above), O-16-8 (everything that works flat
  works in the flyover), O-16-9 (nothing on the critical path but a tiny installer).
- **Decisions:**
  - **Real DOM, CSS 3D** (plan P-1, P-2): content rows are posed with `matrix3d`; the engine never reparents, captures
    or resizes anything, so teardown is removing what it wrote and the scroll position needs no correction.
  - **One clock** (P-4): `lib/flyover/scheduler.ts` is the only flyover file that calls `requestAnimationFrame`.
  - **The ambient idle timeout** (`AMBIENT_IDLE_MS`, 20 s): ambient motion runs while the reader is engaged and eases
    to a stop when nobody has scrolled, pointed or typed for 20 s. This reconciles O-16-4's "ambient motion is allowed
    while active and visible" with its "must idle when nothing changes": a reader who walks away leaves a still page
    and an idle CPU.
  - **Failure** is any of: no first posed frame within `FIRST_FRAME_MS` (3 s) of `startFlyover()`; an exception in the
    engine or a family's `frame`, `layout` or `mount` (a family that throws is unmounted alone first; a second throw,
    or a throw in the engine, fails the whole); a `layout` invalidation that finds the surface's planes no longer
    cover the main column. Failure tears down, writes `sessionStorage['rmh-flyover-failed'] = '1'`, sets state
    `failed`, announces "Flyover is unavailable on this page", and the installer does not load the engine again in this
    tab.
  - **States:** `unsupported`, `off`, `loading`, `entering`, `active`, `paused` (reasons `hidden`, `offscreen`,
    `globe-open`, `dialog`, `game`), `leaving`, `failed`. `entering` and `leaving` are driven by 04; until 04 merges
    the engine goes straight to `active` and back to `off`.
  - **Announcements** (polite, in the one `<output>` in the tail): "Flyover on" when it becomes active after the
    reader turned it on (setting, dock toggle, page toggle), "Flyover off" when turned off, "Flyover is unavailable
    on this page" on failure. Silent on the page-load entrance (the default is not news) and on route changes.

## Functional requirements

- FR-1 `components/flyover/install.ts`: `installFlyover(router)` as plan §How the flyover is loaded, step 2: idle or
   first scroll; synchronous checks only (`html[data-flyover]` absent, not `html.app-route`, a
   `[data-flyover-surface]` present, `CSS.supports('transform-style: preserve-3d')`, no `rmh-flyover-failed` in
   `sessionStorage`); then `import('./boot')`. It imports nothing but `bridge.ts` (V-24: the surfaces table does not fit
   the budget, so the route-row check is boot's first step); re-checked on every router
   `onResolved`; a route change to a page that fails the checks calls the running handle's `stop()` with no
   transition (M8). Minified size ≤ 700 B (a test reads the built chunk's attribution in the budget report).
- FR-2 `components/flyover/boot.ts`: first matches the current pathname against `FLYOVER_SURFACES` and stops (loading
   nothing more) unless its row is enabled or `?flyover=on` is given (V-24); then loads the `flyover` namespace (`i18n.loadNamespaces`), builds labels with
   `components/flyover/labels.ts` (`flyoverLabels(t)`: literal keys), imports `./flyover.css`, calls
   `resolveFlyover` (03; Wave 0's stub until then) and `startFlyover({ labels })`.
- FR-3 `lib/flyover/engine.ts`: `startFlyover(opts): FlyoverHandle | null` (a singleton; a second call returns the
   running handle), the state machine above, `on('state')`, `reason()`, `togglePage()` (flips a page-only override and
   raises `toggle-page` handling from the bridge), `stop()`. Listens on the bridge for `theme` (re-read ink, redraw),
   `globe` (pause/resume, 09 raises it), `setting` (03), `route` and `invalidate`; on `visibilitychange` (pause
   `hidden`), on an `IntersectionObserver` of the host against the viewport (pause `offscreen`), on `beforeprint`
   (nothing: the stylesheet handles print), on `resize` (re-measure, re-pose, re-lay margins, REF-F49).
- FR-4 `lib/flyover/scheduler.ts`: channels, one rAF callback per frame, read → compute → write → families, `dt`
   clamp, ambient gating (active, visible, on screen, globe closed, tier allows, input within `AMBIENT_IDLE_MS`) and
   `AMBIENT_HZ` ticking, a 1 s ease-out when ambient stops, input listeners (`scroll`, `pointermove`, `keydown`,
   `touchstart`; passive) that only stamp the last-input time and request a frame. Nothing is pending when no channel
   is dirty and ambient is not permitted. Exposes test hooks (`__setNow`, `__flush`) only to tests.
- FR-5 `lib/flyover/planes.ts`: discovery as plan §The plane model (selectors, `PLANE_MAX_H`, `data-fly="none"`, the
   coverage check; an element whose painted box is empty or clipped away — `.sr-only`, an empty spacer, a sentinel — is
   skipped; an element that already carries a `transform` the engine did not write — a virtualiser's `translateY` row
   wrapper — is never a plane itself and is descended into, so the plane is its untransformed child), kinds, `meta` (label from the row's author name element or heading text, time from its first
   `<time dateTime>`, `interactive` when the row is a link or contains one), windowing, `content-visibility: visible`
   while posed, the batched read phase, the one `ResizeObserver` (surface root and `main`), the throttle
   (`REMEASURE_BUSY_MS` / `REMEASURE_IDLE_MS`), and `bands` from `.spine-station` elements and `[data-fly-band]`
   markers (06 adds derived time bands through the same marker). Writes `data-fly-face` (`'0'` / `'1'`, the plane's
   band tone) on every posed content plane and removes it when the plane leaves the window and on teardown (V-18, plan
   §The plane model: opaque faces). Reports, in the debug hook, any descended container that paints itself (a
   non-transparent background, a border, an outline, or a `::before` / `::after` with content) other than the spine's
   line, which `flyover.css` hides and 05 redraws (V-19).
- FR-6 `lib/flyover/layers.ts`: activates the host and the tail (removes `hidden`, sets `html[data-flyover-active]`),
   creates the four drawing layers in the host (each `aria-hidden="true"` and `inert`, `pointer-events: none`,
   absolutely positioned against the initial containing block at the document's height, re-written on `layout`; plan
   §Layers) and the `hud` layer and the live region in the tail (neither hidden nor inert), and `ctx.plane(spec)`
   drawing planes (`svg`, `canvas` with a `devicePixelRatio` backing store and a resize on DPR change, `div`; a `hud`
   plane is the only one that may hold real controls), all removed on teardown.
- FR-6a `ctx.measure(fn)` and `ctx.child(el, parent)` (plan §Engine API, V-5): `measure` queues `fn` into the next read
   phase while posed transforms are cleared (the same batched phase discovery uses, so it never forces an extra
   layout); `child` saves and restores the child's and the parent's inline `transform`, `transform-origin` and
   `transform-style`, sets `preserve-3d` on the parent only while at least one child is posed, refuses (returns
   `null`) when the parent's computed `overflow` is not `visible`, and releases every child on teardown and when its
   parent leaves the window.
- FR-7 `lib/flyover/margins.ts`: lanes, keep-outs, `reserve()` with priorities and no overlap, RTL mirroring, phone
   gutter and edge-band mode (plan §Margins), and lanes that reach past the document's width to where the projected
   sheet meets the viewport edge at each row (V-17; a product test: on a 390-wide phone, a lane 3 H above the reading
   row is wider than 150 px). Registers the sidebar column, the margin column's content and dock, the
   pill's lane (`.fab-lane`) and the globe as keep-outs at start (09 refines the globe's).
- FR-8 `lib/flyover/hit.ts`: hit regions, the one set of capture-phase listeners on `window` (plan §Hit regions; the
   layers stay `pointer-events: none`), cursor management (`grab`, `grabbing` while dragging, `pointer`, written on
   `<html>` only while over a region; the page's own cursor elsewhere), `DRAG_SLOP`, swallowing the click after a
   gesture, and **content wins** (V-20: regions are tested only when the event's target is outside `main#main-content`
   or inside a `station` or `title` plane; over a row, key or composer the event is left alone); raises `pointer` (move, down, up, cancel) and `sheet-click` to families (`FamilyContext.on`).
- FR-9 `lib/flyover/ink.ts`: reads `--site-text`, `--site-text-muted`, `--site-border`, `--site-bg`,
   `--site-bg-subtle` and the sans and mono font stacks from the computed style of `<html>`; re-read on `theme`.
- FR-10 `lib/flyover/quality.ts`: the static tier from `matchMedia('(pointer: coarse)')`, viewport width,
    `navigator.deviceMemory`, `hardwareConcurrency` and `connection.saveData` (plan §Quality tiers); `setTier()` for 25.
- FR-11 Families: `FAMILIES` from `families/index.ts` are imported lazily for the current tier, mounted with a
    `FamilyContext`, given `layout` on every re-measure and `frame` on every frame, unmounted on teardown or when the
    tier drops below their `minTier`.
- FR-12 **Teardown** restores every inline style the engine wrote (`transform`, `transform-origin`,
    `transform-style`, `content-visibility`, `cursor`, `pointer-events`, `will-change`) from a saved copy, removes
    `html[data-flyover-active]`, empties and hides the host, disconnects every observer and listener, cancels every
    animation and frame. The DOM after `stop()` equals the DOM before `startFlyover()` (N10).
- FR-13 `components/flyover/flyover.css` (lazy): the host, tail and layer boxes, `.site-shell` clipped
    (`overflow: clip`, never positioned and never a stacking context) while active, the sidebar cell and the margin
    column's content boxes raised above the scene painting the page's own ground and the bought theme's
    viewport-held wash (plan §Layers, V-4: no patch on a washed theme; none on `html.ios-webkit`, as `<body>`),
    the opaque faces (`:where(html[data-flyover-active] [data-fly-face='0'])` → `--site-bg`, `'1'` →
    `--site-bg-subtle`; zero specificity so a row's own fill wins; V-18), the spine's line hidden while active
    (`html[data-flyover-active] .site-main .spine::before { visibility: hidden }`; V-19),
    `@media print` (no transforms, host and tail hidden), the cursor classes. Only `--site-*` tokens, `--site-theme-wash`
    and `--z-*` values.
- FR-14 Debug hook: under `?flyover-debug` the engine assigns a read-only `window.__flyover` (state, reason, tier,
    plane count, pending channels, `setAmbientIdleMs(ms)` for the rest probe). 23 builds the panel on it.
- FR-15 `useFlyoverOverscan()` (`components/flyover/useFlyoverOverscan.ts`): returns the extra px of overscan a
    windowed list needs above the viewport while the flyover is active (`WINDOW_ABOVE · H`), 0 otherwise, from the
    bridge's `state` event; no effect when off.
- FR-16 The gates (plan §Gates): `lib/flyover/scheduler.ts` in `raf-loop-allowlist`'s `ALLOW` with its settle note;
    `lib/flyover/__tests__/one-clock.test.ts`; the flyover pass in `testing/e2e/steel-rest.mjs` with the original
    checks run with the setting Off.

## Non-functional requirements

- **Rest:** with ambient not permitted, no rAF is pending and none is requested over 1.5 s (steel-rest's window); with
  ambient permitted, frames come at `AMBIENT_HZ` only.
- **Main-thread cost per frame** (FrameDriver, 40 posed planes, all families of tier 3 mounted but idle): ≤ 4 ms at
  1280×800 on the harness machine; the read phase never interleaves with writes (no forced synchronous layout inside
  a frame: a test spies `getBoundingClientRect` and fails if it is called after the first write).
- **Observers:** exactly one `ResizeObserver` and one `IntersectionObserver` constructed by flyover code; no
  `MutationObserver`, no Worker, no WebGL or WebGPU context (counted by the steel-rest pass).
- **Critical path:** `components/flyover/install.ts` ≤ 700 B minified; nothing else of the flyover is in the entry
  closure; the site-tier CSS byte count unchanged.
- **Accessibility:** the four drawing layers are `aria-hidden="true"` and `inert`; the host and the tail are neither
  (an `aria-hidden` or `inert` ancestor cannot be undone by a descendant, so the live region and 22's buttons live in
  the tail, plan §Accessibility); no element of the page gains or loses a role, name, state or tab stop.
- **Paint order:** a browser check at 1280 in Day, Night and a bought theme with a wash: the floor and strip paint under
  every posed row, the margin drawings over the sheet and under the sidebar, the sidebar and margin boxes show no
  edge against the wash (pixel rows sampled across each raised box's border match the page ground on both sides), and
  the open globe stays above a portaled menu exactly as with the setting Off. With a row raised by hand (`setRaise` at
  1 through the debug hook) over the row behind it, no pixel of the farther row's text shows inside the raised row's
  box (opaque faces, V-18), and a row's hover fill still shows on hover (zero specificity).
- **Robustness:** `startFlyover` never throws; every family call is wrapped; storage access is wrapped in try/catch.

## Testing requirements

- Main suite `lib/flyover/__tests__/scheduler.test.ts`: idle at rest; one frame per request burst; ambient only when
  all gates hold; stops within one tick of `hidden`, `offscreen`, `globe-open`, `paused`; the 20 s idle timeout and
  the 1 s ease; `dt` clamped.
- Main suite `lib/flyover/__tests__/engine.test.ts`: the state machine (every transition, `failed` from each cause,
  the session flag), announcements (which state changes announce and which are silent), `stop()` restoring a
  synthetic DOM exactly (serialised before and after), a throwing family unmounted alone.
- Product suite `lib/flyover/__tests__/planes.product.test.ts`: the partition over synthetic trees (spine rows,
  stations, a tall container descended, `data-fly="none"`, inline text forcing a tall plane), coverage, windowing,
  bands from stations.
- Product suite `lib/flyover/__tests__/margins.product.test.ts`: reservations never overlap, priority wins, keep-outs
  respected, RTL mirrors, phone edge band.
- Product suite `lib/flyover/__tests__/hit.product.test.ts`: topmost region wins, slop, click swallowed after a drag,
  a click outside every region reaches the page untouched (no `preventDefault`), a region over a row plane is skipped
  (content wins) while one over a station or the sheet is hit (V-20).
- Main suite `lib/flyover/__tests__/layers.test.ts`: the drawing layers are `aria-hidden` and `inert`, the host and the
  tail are not, the live region and a `hud` plane are outside every hidden subtree; `child()` refuses a parent with
  `overflow: hidden` and restores both elements' inline styles exactly; `measure()` runs inside the read phase with
  transforms cleared.
- Main suite `lib/flyover/__tests__/one-clock.test.ts`: only `scheduler.ts` calls `requestAnimationFrame` under
  `lib/flyover/**` and `components/flyover/**`.
- Render test `components/flyover/__tests__/install.test.ts`: the installer's checks (each failing condition skips the
  import; `?flyover=on` overrides a disabled row; the session flag blocks).
- Browser (`testing/e2e/flyover.mjs --case engine-core`, `/?flyover=on`): the engine starts at idle; the page is posed
  (identity poses on the stub geometry until 02, real poses after); links, a post menu, text selection and Tab work;
  the rest probe passes after `setAmbientIdleMs(500)`; teardown via the page toggle leaves the DOM equal to the flat
  page's (serialised); screenshots at 390 and 1280, Day and Night, `ar`; `steel-rest.mjs` passes with both passes.

## Acceptance criteria

- [ ] On `/?flyover=on` the engine loads at idle, poses the page, and nothing in the flat page stops working.
- [ ] At rest with no input for the idle timeout, no frame is pending (steel-rest's flyover pass).
- [ ] A forced exception in a family unmounts that family alone; one in the engine returns the flat page, announces
      it, and the engine does not load again in the tab.
- [ ] Turning it off leaves a DOM identical to the flat page's, at the same scroll position.
- [ ] The installer is under 700 B and the site-tier CSS is byte-identical.

## Out of scope

The geometry (02), the transition (04), every drawing family (05, 07–19), the setting (03), adaptive tiers (25), the
debug panel and telemetry (23).
