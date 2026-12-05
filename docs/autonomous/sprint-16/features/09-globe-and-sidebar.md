# 09 — The globe and the sidebar in the flyover

Surface: the shell on every flyover surface: the phone's docked globe, the desktop sidebar and its globe. Wave 3
(slot C). Namespace `flyover` (keys prefixed `globe-`). Family `journey`. Depends on 01, 02, 04, 05 (bands).

## User story

As a member, I want the liquid globe to stay exactly where it is and keep working while the page flies — above the
scene, never covered, turning a little as the world moves under it — and opening it to pause the flyover so the two
never compete; and on a desktop I want the sidebar's current section to be tied to the scene by fine lines to the
places on the floor where each section of the page begins.

## Requirements elicitation

- **What exists (verified):** `components/shell/GlobeNav.tsx` renders the globe (`data-open` when open,
  `aria-expanded` on its button) inside the sidebar's cell on desktop (globe-nav.css "DESKTOP") and docked 18 px off the
  bottom edge on a phone (`position: fixed`, `z-index: var(--z-floating)`, open at `--z-hub-orb-open`); its physics and
  drift are `lib/globe/view.ts` (framework-free; a docked globe already turns with the page from the scroll event:
  `this.engine.scroll(dy)`), stopping at rest and under Globe motion Still or reduced motion. The chrome renderer
  (`lib/chrome/`) owns the site's one WebGL context (B3). The sidebar is `components/shell/Sidebar.tsx`, its current
  section the ink-600 word (L4); the sections are in `components/shell/sections.ts`. 01 already raises the sidebar and
  margin column above the scene and registers coarse keep-outs.
- **Reference (traced):** REF-F37 and E23 (the index rail on the left with curved hairlines fanning from the active dot
  to the positions of section content on the strip), F38 and E25 (the navigation stays usable, its backdrop hands over
  to the scene; hidden in the game), §3.5 (DOM chrome above the scene); analysis §11.2 (the globe must stay; how they
  coexist, in order: the one fixed element above the scene; a light tie into the camera; opening the globe pauses the
  flyover).
- **Owner decisions:** O-16-5 (keep the liquid globe: present, working, never hidden, replaced or covered; the one
  fixed element above the scene; opening it pauses the flyover; the single WebGL context), the follow-up "make sure to
  keep the liquid globe".
- **Decisions:**
  - **Never covered, by construction and by test:** the globe's lane is a keep-out for every family (01's
    `keepOut`), the hud layer sits below `--z-floating`, the scene is in-flow below the chrome, and a browser check
    samples the globe's pixels with the flyover On and Off and requires them equal at rest (the globe's own drift
    paused for the comparison).
  - **Pause on open:** `GlobeNav` raises `emitFlyover('globe', { open })` when `open` changes (no observer); the engine
    pauses (`globe-open`: no frames, no ambient, the scene frozen as it was) and resumes on close. The open phone
    globe's veil already covers the page; nothing else changes. D1 (CSS or WebGL open globe) is not resolved and does not
    matter here: either way the event is the same.
  - **The kick** (validation V-7): `GlobeView` (`lib/globe/view.ts`) gains one public method `kick(dy: number)`, the
    body of its own scroll handler (`if (this.open || !this.onScreen) return; this.engine.scroll(dy); this.wake()`, so
    the same disturbance a page scroll gives, and nothing while still or reduced, which the engine already honours);
    `GlobeNav` subscribes `onFlyover('globe-kick', dy => view.kick(dy))` beside its `globe` raise. The flyover raises
    `emitFlyover('globe-kick', dy)` from `lib/flyover/globe.ts`; it never imports `lib/globe/` (no module-level handle
    to a mounted view, no globe code pulled into the flyover chunk), and before the globe is live the event is dropped. The flyover calls it when the camera's speed changes sharply: at the
    lift's start and end (a kick of `0.25 H`), on a glide's start (19), and at the run-out's release. The globe stays
    the globe; it just feels the world move.
  - **Journey lines** (desktop ≥ 1024 px): from a 4 px dot on the sidebar's 1px rule, level with the current section's
    word, curved hairlines (`--site-text-muted`, cubic Béziers) fan out across the sheet to the start of each band and
    station visible in the window, ending in a 3 px ring; the line to the band at the reading row is `--site-text`. They
    are a lying drawing plane in the `margin` layer from the sidebar's edge to the strip's edge, so they follow the bend.
  - **In the game** (22) the sidebar is `inert` and stays drawn; the globe stays usable (opening it pauses the game, as
    it pauses the flyover).

## Functional requirements

- FR-1 `components/shell/GlobeNav.tsx`: one `useEffect` on `open` that calls `emitFlyover('globe', { open })` from
  `@/lib/flyover/bridge` (Wave 0; < 300 B, already on the critical path through the installer), and one `useEffect`
  that subscribes `onFlyover('globe-kick', …)` and forwards to the mounted view's `kick` (unsubscribed on unmount).
- FR-2 `lib/globe/view.ts`: the public `GlobeView.kick(dy)` method; a test in `lib/globe/__tests__/kick.test.ts` that
  a kick wakes the loop once, and that it is ignored while open, off screen or still.
- FR-3 `lib/flyover/globe.ts`: subscribes to the bridge's `globe` event (pause/resume through the engine), raises
  `globe-kick` on the camera events above, and registers the precise keep-outs: phone, the docked globe's circle plus
  24 px and, when open, the whole viewport (nothing draws while open anyway); desktop, the sidebar's cell (from 01) and
  the globe's box within it.
- FR-4 `lib/flyover/families/journey.ts` (`minTier` 1, desktop only): the dot, the fan, the rings, the highlighted line;
  rebuilt on `layout` and when the focus row crosses a band boundary.
- FR-5 Register under `// s16-09 globe-and-sidebar`; stylesheet `components/flyover/journey.css`.
- FR-6 The steel-rest flyover pass (01) gains: opening the phone globe on `/` with the flyover On stops every flyover
  frame within one frame; closing resumes; exactly one WebGL context exists throughout.

## Non-functional requirements

- **The globe is untouched:** its markup, CSS, position, z-order, open and close (M4), its drift and its physics are
  unchanged; `components/shell/__tests__/shell.test.tsx` and `lib/globe/__tests__/engine.test.ts` stay green.
- **One WebGL context** on every surface with the flyover On (counted).
- **The globe's frame budget:** with the flyover active and the globe drifting, the globe's own tick stays at its
  15 Hz (7 on handhelds) and its frame work is not delayed beyond one tick (measured in the browser case).
- **iOS:** nothing new is fixed or sticky; `pnpm audit:pages --edges` on `/` passes with the flyover On.

## Testing requirements

- Main suite `lib/flyover/__tests__/globe.test.ts`: pause on `globe` open, resume on close, kick conditions, keep-outs.
- Product suite `lib/flyover/__tests__/journey.product.test.ts`: the fan's endpoints at band starts, the highlight,
  RTL (the sidebar is on the right; the fan mirrors).
- Browser (`--case globe-and-sidebar`): phone (390×844) — the docked globe's pixels equal On and Off at rest; tap opens
  it, the flyover's frames stop, the pins are inside the viewport and above everything; Escape closes it and frames
  resume; desktop (1280×800) — the sidebar and globe above the scene, the journey fan drawn; Day and Night, `ar`; one
  WebGL context.

## Acceptance criteria

- [ ] The globe is present, working and never covered on every flyover surface, phone and desktop.
- [ ] Opening the globe pauses the flyover; closing resumes it.
- [ ] The globe turns a little when the flyover's world moves, unless its motion is Still.
- [ ] The desktop sidebar's current section is tied to the floor's sections by journey lines.
- [ ] The flyover creates no WebGL context.

## Out of scope

The globe's own rendering and physics (unchanged), D1 and D3 (open), the game's use of `inert` (22).
