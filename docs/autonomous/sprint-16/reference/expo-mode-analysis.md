# Reference analysis: Shopify Editions Fall '26 "Expo Mode"

Sprint 16 reference research. Source: `https://www.shopify.com/editions/fall2026`, fetched and run on 2026-12-01.
This document describes behaviour, structure and numbers so that the Sprint 16 designer can specify an **original**
implementation for RMH Studios. No Shopify code, shader, font or image is copied into this repository. Numbers quoted
below are observed values (configuration constants, timings, sizes), not code.

**Evidence base.**

- Static: the page HTML and the 70 JavaScript modules it loads for the feature (the engine is one 297 KB module,
  `htmlInCanvasWebGpu.client-*.js`, plus a 21 KB smooth-scroll module, a 7.5 KB entry module, a 5 KB corner button,
  an 81 KB game module and a WGSL shader for the floor grid), pretty-printed and read. The engine ships with readable
  comments in its WGSL, and a debug surface (`?game` query parameter exposes `window.__hic`) that this research used to
  read live state.
- Dynamic: the page run in Chromium 153 under Playwright at 1440×900 and at 390×844 (emulated phone), with Expo Mode on,
  captured at many scroll positions, through the on and off transitions, on hover, click, at the run-out and in the game.
- How the dynamic capture was made to work (so nobody has to rediscover it): the headless browser has the HTML-in-Canvas
  API but cannot present a WebGPU canvas (shared-image swap chains are unsupported in this container, the device is
  lost on the first present). The capture injected, before page scripts, a stand-in WebGPU canvas context that renders
  into an ordinary texture and reads it back, CPU stand-ins for `copyExternalImageToTexture` / `copyElementImageToTexture`,
  a throttle on other widgets' GPU submits, and a slowed `requestAnimationFrame` (one frame every 1.5–3 s) because the
  CPU rasteriser (SwiftShader) needs about 3 s per frame. The final composite is read from the engine's own 2D overlay
  canvas, which is exactly what the visitor sees under the site chrome. Consequence: the frames are faithful stills, but
  frame rates and memory measured here say nothing about real hardware (section 6).

All screenshots are in the scratchpad, not the repository (they are Shopify's content and this `docs/` tree is
published). Path prefix for every image below:
`/tmp/claude-0/-home-user-rmhstudios-com/475b5616-963d-5434-9a25-6c2c3668b8fb/scratchpad/ref16/shots/` (written
`SHOTS/` below). Key frames:

| Frame | What it shows |
| --- | --- |
| `SHOTS/d-normal-top.png` | The normal page at 1440×900, top. |
| `SHOTS/C-phone-normal.png` | The normal page at 390×844. |
| `SHOTS/sheet-on.png` (and `A-on-p0.00` … `A-on-p0.91.png`) | The on transition at tilt progress 0, 0.11, 0.31, 0.50, 0.70, 0.91. |
| `SHOTS/A-scroll-00000.png` | Expo Mode settled at the top: the hero as a 3D scene. |
| `SHOTS/z-1500.png` | Expo Mode at scroll 1500: bend, rulers, a standing heading, a callout, a formula, a wireframe torus. |
| `SHOTS/B-hover-card.png` | Expo Mode at scroll 4584 with the pointer over a card: slabs, callouts, maths annotations, wireframe stores, cubes. |
| `SHOTS/A-scroll-13752.png` | A section boundary: colour band change, section graph with its shadow, section label pill, dimension labels in metres. |
| `SHOTS/A-scroll-27504.png` | A tilted phone mock-up and buttons standing off the surface. |
| `SHOTS/sheet-scroll.png` | The whole page in 15 stills (0, 450, 900, 1800, 3000, then every 10% to the end). |
| `SHOTS/sheet-off.png` | The off transition (0.98 → 0.12, then the restored page). |
| `SHOTS/D-pad-page.png` | The run-out at the bottom of the page with the game's start bar, composited with the DOM chrome. |
| `SHOTS/D-play-3-page.png` | The game running (timer, mute, close; words outlined as targets). |
| `SHOTS/sheet-phone.png` | Phone: normal page, Expo Mode top, Expo Mode at 4000. |

---

## 1. Summary

Expo Mode (in code also "New Dimension", in the console teaser "Growth Mode") is a hidden, opt-in presentation mode of
the Fall '26 Editions page. Pressing `Shift + ~` (or the small cube button that docks in the bottom-left corner once the
visitor scrolls past the hero, or opening the page with `?expo-mode`) turns the long scrolling page into a 3D flyover:
the real, live DOM of the page is laid out inside a `<canvas layoutsubtree>` (Chrome's experimental HTML-in-Canvas API),
captured into a WebGPU texture, and drawn onto a long ribbon (the "strip") that lies on a dark floor and curls
exponentially upward into a wall in the distance, seen by a camera pitched 30° down. Scrolling the page moves the camera
along the ribbon. Every block of the page becomes geometry: cards rise into lit slabs with outlined edges and soft
shadows, headings stand up as extruded white letters, buttons float as tilted keycaps, phone mock-ups tilt up, and each
section's background colour becomes a band of the ribbon. The black space either side of the ribbon is filled with a
monochrome, hairline "engineering drawing": pixel rulers with section names, leader-line callouts naming each card,
formulas with live mini-plots, wireframe mathematical solids, wireframe storefront models with dimension lines in metres,
tumbling wireframe cubes, x(t)/y(t)/z(t)/Δx/θ annotations, an infinite grid floor with light pulses running along it,
and per-section node graphs hovering over the ribbon. Everything stays real: links, buttons, text selection and focus
still work because the engine moves the hidden DOM under the pointer. At the bottom of the page a run-out turns into a
platform where a mini-game starts (a ball rolls up the whole page, eating words and nodes and jumping holes). Escape,
the corner button or the keybind again reverses the 800 ms transition and restores the ordinary page at the same reading
position. It runs only in a desktop Chrome with HTML-in-Canvas and WebGPU element upload; everywhere else the entry point
is not shown at all.

---

## 2. Activation and lifecycle

### 2.1 Entry points

| Entry | Detail | Evidence |
| --- | --- | --- |
| Keybind | `keydown` on `window`: `e.key === "~"` or `e.code === "Backquote"`; ignored when `e.repeat`, `e.metaKey`, `Ctrl` or `Alt` (except AltGraph), `isComposing`, `defaultPrevented`, or when the event path contains an input, textarea, select, contenteditable, dialog, `[role=dialog|menu|listbox|combobox]`, `[aria-modal=true]` or `[popover]`. The key toggles (on if off, off if on). `preventDefault()` when it acts. | Entry module, key handler |
| Corner button | `.html-in-canvas-corner-dock`: `position: fixed; bottom: 24px; left: 10px; z-index: 50`, shown only at the `lg` breakpoint **and** `pointer: fine` (`hidden global-lg:pointer-fine:block`). A 32px-high round button, white icon, label tooltip "Expo Mode" (off) / "Back" (on). | `HtmlInCanvasCornerButton`, CSS |
| URL | `?expo-mode` (any value) enters on load (entry method "url"). Works on any viewport, including a phone (verified at 390×844: state `active`, the corner dock `display: none`). | Entry module; `SHOTS/sheet-phone.png` |
| Console teaser | On load (idle callback, 5 s timeout) the console prints an animated SVG plot of y = eˣ with a riding dot (static ASCII art under Safari or reduced motion) and "There's more to this page than meets the eye. Press Shift + ~ to switch on Growth Mode." plus the `?expo-mode` link; when unsupported, "Open it in the latest Chrome on desktop, then press Shift + ~". | `logConsoleArt.client` |
| Escape | While on: `Escape` (not inside the form/dialog selector above) exits. | Entry module |
| Navigation | A `navigate` event to a different pathname exits (teardown before leaving). Same-page hash navigations are intercepted and scrolled correctly inside the flyover. | Entry module, engine |

### 2.2 States

`unsupported` → (nothing rendered: no corner button, no live region text) · `ready` ("Expo Mode off") · `entering` ·
`active` ("Expo Mode on") · `failed` ("Expo Mode unavailable"; corner button removed). The state is mirrored in a
visually hidden `<output aria-live="polite" data-html-in-canvas-entry data-state=…>`; it announces `active`, `failed`
and, after the first exit, `ready`. It is silent in the initial `ready` state.

**Supported** = all of: `HTMLCanvasElement.prototype.requestPaint` exists; `WebGL2RenderingContext.prototype.texElementImage2D`
is not the old 6-argument form; `navigator.gpu` exists; `GPUQueue` has `copyElementImageToTexture` or
`drawElementImageToTexture`. Device size, `pointer` and `prefers-reduced-motion` are **not** part of support: reduced
motion still allows Expo Mode (it only removes motion inside it, section 7), and the URL works on a phone.

**Failed** (falls back to the normal page and hides the button for the session) when: no WebGPU adapter; the device is
lost or reports an uncaptured error; the canvas never paints within 3,000 ms of being sized ("no first paint"); the
floor-grid device fails (the grid alone is dropped, the mode continues); any exception during set-up or a frame.

**Persistence:** none. Nothing is written to `localStorage` or cookies; every page load starts off (unless `?expo-mode`).
An analytics event fires on activation with the entry method (`shortcut`, `button`, `url`) and on fallback with the reason.

### 2.3 Prefetch

Hovering or keyboard-focusing the corner button prefetches the 297 KB engine and the three title fonts (pre-tessellated
glyph outlines for the 3D headings, fetched as JSON `.bin` files: a mono, a grotesk and a Japanese face, only for
families actually in use on the page). Nothing heavy loads until intent.

### 2.4 On transition (measured and from code)

1. **View transition (crossfade):** `document.startViewTransition` with types `html-in-canvas` and `html-in-canvas-in`.
   On entry the root crossfades in **240 ms, `cubic-bezier(.33,1,.68,1)`**. Skipped under reduced motion.
2. **DOM hand-over:** the page wrapper (`#home-html-in-canvas`) gets a shadow root containing a sticky container with two
   canvases (the WebGPU "city" canvas, `position: sticky; top: 0`, `layoutsubtree`, holding a `drawable` div with a slot
   for the real page DOM; and a 2D overlay canvas stacked on it with `pointer-events: none`), plus a third, offscreen
   WebGPU canvas for the floor grid. `html` gets `data-f26-canvas`, `data-f26-canvas-drawn`; the wrapper gets
   `data-html-in-canvas-drawn`. CSS then: page background black, `color-scheme: dark`; DOM text of headings becomes
   transparent (they are redrawn as 3D titles); the hero's sticky layers, the section rail and decorative live layers are
   hidden; motion stages inside cards are paused until a card is "risen".
3. **Tilt animation:** a Web Animation of **800 ms, linear**, whose progress `t` drives the whole scene. Derived curves:
   - camera/bend progress `e = easeInOutCubic(t)`;
   - "rise" (slabs, headings, buttons, annotations growing out of the page) `= easeOutCubic(remap(t, 0.35 → 1))`, i.e.
     nothing rises during the first 35% (280 ms), then everything rises over 520 ms;
   - "fade" (the nav and page chrome handing over to the scene) `= min(1, 3t)`: the site navigation's backdrop and
     underline fade out during the first third (CSS variable `--html-in-canvas-flat` from 1 to 0, nav transition 0.4 s).
   - Frames in `SHOTS/sheet-on.png`: at 0.11 the page is flat and full-bleed; at 0.31 it has shrunk slightly and the
     black void shows at both sides; at 0.50 the page is visibly tilted back, the vertical logotype has lifted into an
     extruded 3D word, the cards have become raised slabs, and a wireframe cube is entering top-left; at 0.70–1.0 the bend
     forms, the far part curls up, rulers and annotations fade in, the hero graph's dark panel dissolves into the section
     blue and its nodes become a 3D graph.
4. **Live region** announces "Expo Mode on" when the animation finishes; the corner tooltip text switches to "Back" with
   a glyph-scramble ("button-count") effect.
5. The texture is captured at scale 2 while progress < 0.2 (sharp while the page is still near full size), then at
   1.25 device-pixel scale (1.0 while the camera is moving), refined after 150 ms of stillness.

### 2.5 Off transition and teardown

Same 800 ms animation played in reverse (playback rate −1; `SHOTS/sheet-off.png`), then a view transition of
**320 ms `cubic-bezier(.65,0,.35,1)`** crossfades back to the DOM page. Teardown: every listener, observer, timer, GPU
device and texture is released; the shadow root is replaced with a bare slot; attributes removed; the page is marked
`data-html-in-canvas-settling` for two frames so CSS transitions do not fire; and the **scroll position is corrected** so
the same content stays under the reader (observed: 2500 → 2154 because the flyover adds 100vh above the first section,
the code subtracts it). `beforeprint` tears the scene down and `afterprint` rebuilds it (printing gets the normal page).

### 2.6 The corner button (visual)

- A 24×24 SVG line icon (1px stroke, round caps) that morphs continuously with a 0–1 amount: at 0 a flat square; as the
  amount rises the square extrudes into an isometric cube (rotation up to 24° about x and 30° about y, cube depth grows
  from 19 to 13 units), back edges drawn at 35% opacity, a floor "shadow" line, and inside it an exponential curve
  (`(e^(3.2x) − 1)/(e^3.2 − 1)`, 40 samples) ending in a 1px dot. Hover or focus-visible drives the amount to 1 at
  1/600 per ms (600 ms full sweep); leaving drives it back. While the scene transition runs, the icon follows the real
  transition progress.
- Arrival: hidden until the visitor scrolls past the hero (a scroll-driven `hero-menu` animation shared with the desktop
  navigation, `data-arrived` set at ≥ 0.5). It arrives with opacity 0.35 s and a slide of 1.5rem over 0.7 s on
  `cubic-bezier(.83,0,.17,1)`, the button narrows from a stretched pill (165% width) to a circle, and the icon is revealed
  by a conic mask sweeping 360° in 0.45 s after a 0.55 s delay. Leaving: 0.2–0.25 s.
- Tooltip: mono white text to the right, clipped open from the left (`clip-path` inset 100% → 0) and sliding 0.5rem in
  0.35 s `cubic-bezier(.16,1,.3,1)` with an 80 ms hover delay; shown permanently while on.
- Focus: `outline 2px white, offset 4px`.

---

## 3. Scene and camera model

### 3.1 Units and world

Everything is in CSS pixels of the page. The strip is the page's content width `W` (the full viewport width; the
wrapper's left/right offsets are padding inside the texture) and its length is the document. Only a window of the page
is geometry at any time: **(1 + 4) viewport heights** (`below = 4`) starting at the current scroll position, split into
**64 segments** (`ds = 5H / 64`). Content above the window is not drawn; the camera follows the scroll.

### 3.2 The bend (the defining shape)

Each of the 64 segments has an angle. Walking from the reader's position away from the camera, segment *i*'s angle is
`progress × curve((i + 0.5)/64) × lerp(80°, facing, 1)` where `curve(u) = (e^(6.54u) − 1)/(e^6.54 − 1)`: an
**exponential** ramp, nearly flat near the reader and curling steeply at the far end up to 80° and toward facing the
camera ("fold 80, face 1, sharpness 6.54"). The result is a ribbon lying on the floor in the foreground that sweeps up
into a near-vertical wall in the distance, like a skate ramp or a page lifted at its far edge, so the content still to
come stands up in front of the reader as a readable wall while the content being read lies at a comfortable angle. The
same shape is used everywhere: the 3D layout, picking, text placement and every annotation are projected through it.

### 3.3 Camera

- Projection: perspective; near plane 4 px, far 400,000 px; 24-bit depth.
- Field of view lerps from **50°** (flat, start) to **45°** (settled).
- Pitch lerps from **−90°** (looking straight at the page: identical to the flat page) to **−30.2°**.
- Camera height `1.015 H` above the floor, set back as far as needed to see the fold (`back = −1`, clamped so the
  bottom of the frustum meets the floor), and its distance lerps from `(H/2)/tan(25°)` (the distance at which the flat
  page fills the screen exactly) to the distance where the pitched view ray meets the bent strip.
- The focus row (the page row under the centre of the screen) is `scrollY + H/2`; the camera's (y, z) follows the bend at
  that row. Scrolling therefore slides the camera along the ribbon with no damping of its own; smoothing comes from the
  smooth-scroll layer (3.6).
- Parallax is intrinsic: annotations in the margins are placed on the floor plane beside the strip or floating above it,
  so they move at the strip's apparent speed where they are near and slower where they are far.

### 3.4 Lighting, shadows, fog

A key light at azimuth −41°, elevation 35°, strength 0.55, no ambient; a "pool" light 0.99 H above the focus row
(strength 0.26) that brightens the area under the reader; a shadow map of the strip seen from the key light, so slabs,
standing titles, buttons and floating objects cast soft shadows onto the ribbon (slab shadow 0.73). Linear fog from
**11.3 H to 12.9 H**. The floor material is matte (roughness 0.82, metalness 0), sRGB/P3 aware. Background `#000`.

### 3.5 Layers of depth (z-order, back to front)

1. Black background.
2. Floor grid with pulses (separate WebGPU device, composited first).
3. Strip (page texture on the bent mesh), with section colour bands under the texture.
4. Shadows on the strip.
5. Raised geometry: slabs, standing titles, buttons, phone mock-ups, product 3D object, section graphs.
6. GPU line/point overlay: outlines, hatch, rulers' ticks, maths, wireframe objects, cubes, stores.
7. 2D overlay text (labels, formulas, pills), drawn into the overlay canvas after the GPU image.
8. DOM chrome: site navigation (fades), section index rail, game UI, corner button (z 50).

### 3.6 Scroll coupling

The page keeps real document scrolling (scrollbar, keyboard, anchors). A Lenis-based smooth scroll (v1.3.23) is active
whenever the pointer is fine and reduced motion is off: wheel → eased to target in **0.75 s** with easing
`min(1, 1.001 − 2^(−10t))`; a trackpad is detected (≥ 50 wheel events per second over 10 events) and gets **0.1 s**;
in-page hash links glide **1.2 s easeInOutCubic**; "scroll to top" links glide `clamp(scrollY / 8000, 1.2, 3)` s. While
Expo Mode is on, the normal page's smooth scroll stops and the engine runs its own instance. There is no snapping.

### 3.7 Run-out (end of page)

At the end of the document the strip ends in a platform. Scrolling past the end (wheel, `Space`, `PageDown`, `End`,
`ArrowDown`) does not stop at the limit: up to `0.7H − min(250, 0.34H)` px of "over" (380 px at 900 px tall) is added,
eased with a time constant of `0.8 s / 6.93`, and the camera keeps moving to frame the platform and the game pad. Scrolling
back up releases it.

---

## 4. Visual element inventory

Colours are the reference's; the RMH mapping is in section 11. "Ink" below means the annotation white
(`rgb(208,208,208)` for line art, pure white for labels) on black.

| # | Element | Looks like | Where | Moves / driven by | Code location |
| --- | --- | --- | --- | --- | --- |
| E1 | Void | Flat black `#000` page background; `color-scheme: dark`. | Behind everything. | Static. | CSS `html[data-f26-canvas-drawn]` |
| E2 | Floor grid ("inception grid") | Thin grey lines on black: 6 major columns across the page width, 10 minor lines per major (minor weight 0.0096, major 0.0288, diagonal 0.008 of a line unit, 0.85 px base width), plus diagonals through major crossings; lines fade where they would be closer than ~6 px. Lit by the key and pool lights, fogged with distance. Follows the bend, so its lines curve up with the wall at the far end (`SHOTS/raw-canvas-1.png`). | Under and around the strip, to the horizon. | Scrolls with the strip. Fades in with `fade`. | Grid WGSL, `Fo` class |
| E3 | Grid pulses | On about half the major columns a bright head with a fading tail (300 px long, brightness 0.4) runs **up the page, away from the camera**, each column at its own seeded speed around 495 px/s and phase. | On the floor grid. | Time (continuous). Off under reduced motion. | Grid WGSL "pulses" |
| E4 | Strip | The page itself, as a texture on the 64-segment bent ribbon, full width, at 1.25× device pixels. Live: canvases and videos inside the page are re-patched into the texture each frame they change. | Centre, foreground to horizon. | Scroll (camera), transition (bend amount). | `Ei` page texture, mesh WGSL |
| E5 | Section colour bands | Each section's colour fills the ribbon behind its content: blue `#051DAA`, purple `#7000A9`, pink `#B2005B`, orange `#B03400`, green `#00632E`, slate `#0F0F0F` (P3 variants where supported); bands change at the midpoint between sections. While the flat page is still showing, the blend of section background layers is used instead. | Under the page texture. | Scroll. | `data-html-in-canvas-colour`, `setPageColours` |
| E6 | Slabs | Every card/block becomes a box raised off the ribbon by its "lift", with lit top, darker sides, soft shadow down-light, and a **1px white outline** of its top edges at 0.74 alpha (`SHOTS/B-hover-card.png`). The hero's side cards become a stair of slabs. | On the strip. | Rise (transition); a clicked card tilts up (E17). | `G0` block measure, `outlines` layer |
| E7 | Standing headings | Section titles (and the hero logotype) are re-set from tessellated font outlines as **extruded white 3D letters** with grey sides, raised 34 px (title class at 0.7) and stood up to 90°, floating 60 px, casting a shadow on the ribbon (`SHOTS/z-1500.png`: "Agentic"). The DOM text under them is transparent. They spin/settle with a spring when they arrive, lean toward the pointer, and a click on the strip sends a **wave** through the letters. | Above their place on the strip. | Rise, pointer, click, time. | `setTitles`, `spinTitles`, `pointTitles`, `waveTitle`, `rollTitles` |
| E8 | Floating buttons | Every pill button ("Read help doc", "Read what's new") stands off the surface 22 px, tilted 42°, 7 px thick, with a shadow: a keycap. Pressing one pushes it down with a spring (stiffness 900, damping e^(−22 t)). | On cards. | Rise, pointer press. | `buttons` layer, `j0.press` |
| E9 | Phone mock-ups | Images recognised as phones tilt up 35° with 14 px depth, rounded corner 0.18, inset 0.02 (`SHOTS/A-scroll-27504.png`). | In cards. | Rise. | `K.phone` |
| E10 | Product object | The merch 3D product canvas is lifted out as real geometry with a dashed ring, ticks and connector "stubs" drawn around it on the floor. | Its card. | Rise, time. | `X0`, `K0` |
| E11 | Rulers | At both strip edges, small tick marks between labels and a label every **500 px** ("500", "1000", … "46500") in grey 12 px, alpha 0.53, following the bend; at each section start the section's name ("Agentic", "Merchandising") replaces a tick label on both sides. | Strip edges, both sides. | Scroll. | `rulers` layer, `Z0` |
| E12 | Callouts | For each card title: a white leader line from a small circle on the card's corner, angled out to the margin, then a horizontal underline under the **card title in white, roughly 15–17 px, semibold** (measured from frames) ("Shop skill for any agent", "Your business details in AI channels"). Left cards call left, right cards call right. Several leaders can fan from one cluster. | Margins either side. | Rise × alpha 1; scroll. | `callouts`, `sh` |
| E13 | Maths annotations | Engineering marks on raised slabs: italic `x(t)`, `y(t)`, `z(t)` axis labels at slab corners, `θ` angle arcs at a corner, `Δx` dimension line with end ticks under a slab's bottom edge, small tick marks, in grey ~11.5 px at 0.7 alpha. In the hero, a plotted **exponential curve** with numbered nodes 01–11 and curve labels `2ˣ`, `3ˣ`, `eˣ`. | On and beside slabs. | Rise; scroll. | `maths` layer |
| E14 | Formulas | Every ~700 px down the page, alternating sides 110 px out from the strip: a formula in italic mono ("y = e^(−x) cos(ωx + φ)", "y = sin(2πx + φ)", "y = e^(−(x−μ)²/σ²)", "σ(x) = 1 / (1 + e^(−kx))", "y = x³ − x · cos φ", "y = Σ sin((2k+1)x) / (2k+1)") with a **live mini-plot** of that function beside it and a parameter readout ("φ 4.79") that changes over time. Also inspector readouts like "Y = 12.0°", "exp(2.10) ≈ 8.2", "θ 30°". | Margins. | Time (φ animates), scroll. | `formulas` layer |
| E15 | Floating wireframe solids | Every ~2000 px, a white wireframe object floating 0.11 H above the floor in the margin, size 0.23 H, slowly turning, with a shadow: torus, icosahedron, trefoil knot, sphere, Möbius strip, helix, saddle, tesseract (cube-in-cube). The hero has a larger one top-left. | Margins. | Time (turn), pointer: **grab, drag, throw** with spin; cursor `grab` / `grabbing`. | `floats` layer, `Gf` |
| E16 | Tumbling cubes | Small wireframe cubes (size about 1/30 of the strip width) in patches of 5×4 cells in the margins: each rolls one cell, pauses 0.6–2.4 s, rolls again; 12% odd pauses; light up when hovered (lean 6°); a click **knocks** them (2 knocks, strength 0.35). Hidden at 0.3 alpha when far. | Margins (right side mostly). | Time, pointer, click; cursor `pointer`. | `cubes` layer, `xc` |
| E17 | Raised card ("tilt") | Clicking any non-interactive block raises the whole card toward the viewer by up to 55° over 350 ms, un-pausing its motion stage; it settles back as the reader scrolls 0.9 viewport away or clicks another. | On the strip. | Click, scroll. | `j0.raise`, `K.tilt` |
| E18 | Inspect overlay | On raised text blocks: side walls drawn with **diagonal hatching every 6 px**, outline, corner dots, and small **pills** reading the block's size `W × H` in px and, for titles, its type spec (family `size/line-height · weight`), coloured by the text's ink, dark text on the pill. Appears as the block grows; pills appear only when the block is large enough on screen. | On text blocks. | Rise, scale on screen. | `inspect` layer, `O0` |
| E19 | Wireframe stores | Isometric line drawings of storefronts and shop furniture (racks, kiosks, a "CATALOG" sign, laptops, plants) standing on the floor beside the strip at 1.25 H spacing, 0.65 scale, with **dimension lines in metres** ("1.4 m", "0.8 m", "1.8 m"). Garments on racks swing with pendulum physics when touched; props can be knocked. | Margins. | Scroll; pointer (swing, knock, drag). | `stores` layer, `U1` |
| E20 | Section graphs | Each section has a small node-link graph (hub square + 8–12 dots joined by hairlines, white on the section colour) hovering over the section start, casting a shadow; the hub carries a label pill (blue pill "Merchandising", mono 12 px). Nodes can be dragged and spring back (stiffness 150, damping 8.5, kick 1.5 on hover); a trail of particles flows to hubs. | Over the strip at section starts. | Scroll, time, pointer. | `graph` layer, `dh` |
| E21 | Hero graph in 3D | The hero's 2D network graph (11 category hubs with product thumbnails) is re-laid as 3D: hubs as squares on stems, each hub over a **ground ring** circle, thumbnails as small cards, labels "05 Retail" in mono; the dark panel behind it dissolves into the section colour. Draggable; nodes cluster/huddle by section. | Hero. | Rise, time, pointer. | `Y` (hero), `graph.expo/cluster/ground` |
| E22 | Labels | Mono 12–24 px labels: hub names, section pills, scene labels, "page  W = 1,440 px" dimension label at the run-out. | Various. | Scroll. | `labels`, `Bu` |
| E23 | Index rail journey lines | The DOM section index on the left (Agentic … Developer, active one white with a filled dot) stays as DOM; from the active dot **curved hairlines** fan out to the positions of section content on the strip. | Left edge (DOM + overlay). | Scroll. | `journey` module, `D-pad-page.png` |
| E24 | Scroll hint | A double chevron "⌄⌄" on the strip below the hero while at the top. | Hero foot. | Static. | Page markup in texture |
| E25 | Navigation fade | The fixed site navigation keeps its links but its backdrop and underline fade to nothing (`--html-in-canvas-flat` 0). In the game it hides entirely. | Top. | Transition. | CSS |
| E26 | Run-out platform | The strip ends; a dimension line spans the page width with "page  W = 1,440 px"; a raised pad with side wings; the ball resting on it (`SHOTS/B-overscroll.png`). | End. | Over-scroll. | game module |
| E27 | Game UI | A perspective-projected (`matrix3d`) control bar lying on the pad: "hop / space", "steer / ← → A D", "faster / ↑ W scroll up", a white **start ↑** key in the middle, "brake / ↓ S scroll down", "speed / v ≥ 350 px/s", "to the finish / ↑ 45,722 px". During play: a timer "0:00.2" top-left, square mute and close buttons top-right, words in the text outlined in pink as targets, the finish card with grade and breakdown. | Run-out and whole page. | Game. | `index-*.js` game |
| E28 | Ball | A cluster of a white node with 10–12 satellite dots on hairlines, 72 px radius at the start, growing as it eats. | Game. | Physics. | game |
| E29 | Holes | In the game, gaps between a section's last card and the next heading open as **funnels in the grid** ("rubber sheet" wells), radius 2.5× the ball. | Game. | Game. | grid WGSL "holes" |
| E30 | Cursor | `grab` over floats, `grabbing` while dragging, `pointer` over cubes, graph nodes and draggable hero nodes, the DOM's own cursor elsewhere (links stay `pointer`). | Canvas. | Pointer. | `Je()` |
| E31 | Text selection, focus ring | Drawn by the browser inside the texture (real DOM), so they appear on the 3D strip at the right place. | Strip. | Pointer, keyboard. | HTML-in-Canvas |
| E32 | Console art | Animated SVG of y = eˣ with a panning grid and riding dot, caption "Fall '26 Edition | Exponential". | DevTools. | Time. | `logConsoleArt` |

---

## 5. Interaction model

- **Scrolling.** Native document scroll drives everything (wheel, trackpad, scrollbar, keyboard, touch). Wheel and
  trackpad are smoothed (3.6). At the end, the run-out over-scroll (3.7). No scroll-jacking elsewhere, no snapping, no
  inertia added beyond the smoothing.
- **Pointer to DOM.** On `pointermove/down/over` the engine asks the GPU which strip point is under the pointer (a pick
  pass rendering block ids, read back asynchronously, cached per pixel and scene version, debounced 60 ms), then moves the
  hidden `drawable` DOM with a `translate` so that the same DOM point sits exactly under the pointer. The browser then
  does real hit-testing: hover styles, `:hover` underlines, link clicks and text selection work on the real elements. Where the pointer is over the void, DOM pointer events are turned off.
- **Clicks.** On links and buttons: native. On non-interactive blocks: raise the card (E17). Anywhere on the strip: a
  wave through the standing titles. On a float: grab and throw. On a cube: knock. On a store prop/garment: swing or knock.
  On a graph node: drag with a spring back. A gesture that grabbed something swallows the following click.
- **Press feedback.** `pointerdown` on a link or button presses its keycap (E8), released on `pointerup`.
- **Keyboard.** Tab order is the DOM order (the page is real DOM); the focus ring renders in the texture. Hash links are
  intercepted and scrolled to the right place inside the flyover, focusing the target without scrolling. `Escape` exits.
  `~` toggles. In the run-out, `Space`/`PageDown` (0.875 H), `ArrowDown` (40 px) and `End` extend the over-scroll. In the
  game: `↑/W` faster (also scroll up), `↓/S` brake (also scroll down), `←/→/A/D` steer, `Space` hop.
- **Forms and dialogs.** The keybinds are ignored inside inputs, editable content, dialogs, menus and popovers; dialogs
  and popovers stop the smooth scroll; opening a dialog restarts it after.
- **Game.** "start ↑" (button or `↑`) begins play: the page becomes inert, the nav hides, the ball rolls **up** the page
  from the bottom (cruise 700 px/s, min 350, max 1500, accelerate 1200, brake 2400, steer 4000 px/s², side limit 900,
  gravity 6500, bounce 0.6). It grows by eating graph nodes (5%) and words (3.5%, up to 3.5×, capped at a third of the
  view height); holes between sections must be jumped (hop 1.2, boost jump to 200 px/s and 10 px for 1 s); falling in
  ends the run ("Fell in a hole"). Reaching the top ends with a time, a grade from A++ (≥ 0.56) to D− and a breakdown
  ("{nodes} nodes + {words} words + {jumps} for jumps"), "again" and "close". Music at 30% volume with mute. Focus is
  returned to the element focused before play.

---

## 6. Rendering technology and performance

- **Technology.** WebGPU for the strip, geometry, outlines, text atlas and picking (one device, 4× MSAA, depth 24-bit,
  shadow map, mip-mapped page texture); a second WebGPU device for the floor grid; Chrome's HTML-in-Canvas for capturing
  the live DOM into a GPU texture (`copyElementImageToTexture`) whenever it repaints (`paint` event after
  `requestPaint()`); one 2D canvas for the final composite (it clears to the background, draws the grid canvas, draws
  ruler/label text, draws the WebGPU canvas, then draws callouts and game labels on top). Three canvases, two GPU
  devices.
- **Frame loop.** One shared `requestAnimationFrame` loop that **stops when nothing changes**: it redraws only when the
  scroll moved, the transition is running, a hover/drag/physics object is moving, a graph or title is animating, the page
  texture changed, or ambient effects (pulses, formulas, floats) are on. With reduced motion, ambient time is frozen and
  the loop idles at rest. Hidden tab (`visibilitychange`) and off-screen wrapper (`IntersectionObserver` with 50% root
  margin) stop drawing.
- **Texture management.** Only the visible window (5 H) is uploaded; regions are re-uploaded no more often than every
  80 ms while things change (1 s when idle); sections more than one away from the view get `content-visibility: hidden`
  with their measured intrinsic height so layout stays cheap; live canvases and videos are patched individually.
- **Observers.** A `MutationObserver` on the page (attributes, children, text), capture listeners for animation,
  transition, pointer, focus, input, load, error, scroll, toggle events, `selectionchange` and font loading, a
  `ResizeObserver` on the canvas (device-pixel box) and the page, an `IntersectionObserver`: all to know when to recapture.
- **Asset loading.** Nothing loads before intent: the engine (297 KB), grid shader, mesh shader and title fonts are
  fetched on corner-button hover/focus or on activation; the game module (81 KB) loads on activation; debug only with
  `?game`.
- **Measured here** (SwiftShader CPU rasteriser, not representative): first full scene ~2.8 s per frame; mip-map pass
  ~0.6 s; page texture 1440 × (5 × 900) at 1.25×. On real GPUs the design target is evidently 60 fps (all motion is
  time-based with `dt` clamped to 1/30 s). Memory was not measurable in this environment; by construction the main cost
  is the page texture (about 1800 × 5625 RGBA ≈ 40 MB plus mips) and the MSAA targets.

---

## 7. Accessibility and reduced motion

What the reference does:

- The content stays the real DOM: screen readers, find-in-page, selection, Tab order and links behave as normal.
- State changes are announced in a polite live region ("Expo Mode on/off/unavailable").
- Keybinds are suppressed in fields, dialogs and menus; `Escape` exits; the corner button is a real `<button>` with an
  `aria-label` that switches between "Expo Mode" and "Back", and a visible focus ring.
- `prefers-reduced-motion: reduce`: the entry still works, but the view transitions are skipped, the 800 ms tilt finishes
  instantly, ambient time is frozen (no pulses, no turning solids, no formula animation, no title spin or wave, no
  pointer nudges), springs snap (button press, raise), smooth scrolling is off, the corner icon morph is instant and
  the console art is static. (A capture under emulated reduced motion crashed the renderer in this container; the
  behaviour above is read from the code.)
- `pointer: coarse` turns smooth scroll off; the corner button is not offered on touch devices.

Gaps:

- No setting, no persistence, and discovery is a keybind or a console message.
- When Expo Mode is on, everything visual is canvas: Windows High Contrast / forced colours, user stylesheets, zoom
  reflow and text spacing overrides are not reflected the same way; contrast of grey annotations on black (grey ~208 at
  0.5–0.7 alpha) is below 4.5:1 for the small ruler and maths text.
- Reduced motion still allows a full-screen 3D flyover with large scroll-coupled motion (the camera moves along a curved
  path); only the ambient motion stops.
- The game makes the page `inert` with only a canvas and a few buttons; nothing is announced while it runs.
- Decorative annotations (formulas, dimensions) are not exposed to assistive technology, correctly, but the hero graph's
  interactive nodes have no keyboard path in 3D.

---

## 8. Responsive behaviour

- **Desktop (≥ the `lg` breakpoint, fine pointer):** the full experience with the corner button.
- **Phone (390×844, emulated):** not offered (no button, no keyboard), but `?expo-mode` runs it: the strip is the 390 px
  page, the camera is the same, so the ribbon is a narrow tall band with very wide margins of void; rulers, callouts and
  annotations still draw and overlap the strip more (`SHOTS/sheet-phone.png`). Smooth scroll is off (coarse pointer).
- **Tablet:** follows the same rule as desktop/phone by breakpoint and pointer type.
- **Resize:** a `ResizeObserver` rebuilds geometry, section measurements, texture size and the game layout; the canvas
  backing store follows `devicePixelRatio`; the run-out end is recomputed; nothing resets the mode.
- **Off-screen / hidden tab:** drawing stops, resumes on return.

---

## 9. "Margin wireframe style": interpretation

**What the reference shows.** The reference's strongest visual idea, besides the bend, is what happens in the margins:
the black space left and right of the content becomes a technical drawing in thin white lines. Rulers with pixel
readings run down both edges, every card is named by a leader line out into the margin, slabs carry engineering
dimensions (x(t), y(t), z(t), Δx, θ), formulas with tiny live plots hang in the margin, and wireframe objects (solids,
storefronts with metric dimension lines, tumbling cubes) stand in it. The content is solid and coloured; the margins
are line art. Slab edges are outlined in the same hairline. There is no other wireframe or blueprint treatment on the
normal page.

**Our layout.** Steel L2: on desktop a sidebar of 220 px, the content column, and a 320 px **margin** column (L6: a
search field and at most two short lists, nothing a card), columns divided by 1px rules; under 1280 px no margin (L3);
phone one column (L1). The structural signature is the spine, a 1px vertical line with dots. Steel's identity is
hairline rules, one ink and no accent, which is already close to the reference's annotation language.

**Interpretations, ranked:**

1. **(Recommended) The margins of the flyover are a hairline technical drawing in Steel ink.** In flyover mode, the
   space beside the flown-over feed (the sidebar and margin columns of L2, and the gutters on a phone) carries the
   reference's annotation family, re-drawn as Steel 1px rules in `--site-text` / `--site-text-muted` on `--site-bg`:
   rulers along the content edges, leader-line callouts naming posts, dimension marks, formula plots, wireframe objects.
   The content stays solid. Evidence: the owner names "margin" (our L2/L6 column is literally called the margin), the
   reference's distinctive treatment lives exactly in the margins, and Steel's own vocabulary (1px rules, no fills, mono
   `t-meta` labels) is a wireframe vocabulary; R1 forbids the gradients and glows a different reading would need.
2. **The flown-over content itself is drawn as wireframe** (posts as outlined slabs with hairline edges and no fills,
   like the reference's slab outlines E6 and inspect hatching E18). Evidence: the reference outlines every raised slab;
   Steel R3 "rules before boxes" maps naturally to outlines. Weaker because the reference keeps content solid and
   readable, and fully outlined text blocks would hurt reading.
3. **The existing L6 margin column is restyled as a wireframe panel** (its search and lists as outlined, annotated
   drawings that travel with the scene). Evidence: only the word "margin". Weak: the margin column is small and the
   reference's annotations are not a panel.
4. **A UX "wireframe" (grey boxes, skeleton blocks).** No evidence in the reference; contradicts "at least as
   interesting visually".

---

## 10. Requirements catalogue

Each requirement cites its evidence (section or element number above). "Reference" requirements describe the reference;
section 11 says how each maps to RMH Studios.

### Functional

- **REF-F01** A distinct flyover presentation of a long scrolling page, entered and left without a page load (§1, §2).
- **REF-F02** Entry via keybind `Shift + ~` / Backquote, ignored in fields, dialogs, menus and popovers, with modifiers, on repeat or during IME composition (§2.1).
- **REF-F03** Entry via a visible control (corner button) offered only where the mode is supported and the pointer is fine at desktop width (§2.1, §2.6).
- **REF-F04** Entry via a URL parameter, working on any viewport (§2.1, §8).
- **REF-F05** Exit via the same key, the control ("Back"), `Escape`, or navigating to another path (§2.1).
- **REF-F06** Five states (unsupported, ready, entering, active, failed) with a polite live-region announcement (§2.2).
- **REF-F07** Capability detection; unsupported browsers see no entry point and the normal page (§2.2).
- **REF-F08** Runtime failure (device loss, errors, no first paint in 3 s) falls back to the normal page and removes the entry for the session (§2.2).
- **REF-F09** Prefetch of the renderer and fonts on intent (hover/focus of the control) (§2.3).
- **REF-F10** On transition: 240 ms crossfade, then an 800 ms progress-driven tilt; bend/camera on easeInOutCubic; rise from 35% on easeOutCubic; chrome fades over the first third (§2.4).
- **REF-F11** Off transition: the same animation reversed, a 320 ms crossfade, full teardown, reading position preserved (§2.5).
- **REF-F12** Print gets the normal page (teardown on `beforeprint`, rebuild on `afterprint`) (§2.5).
- **REF-F13** The content is the live DOM rendered into the scene; it updates when the DOM changes (§1, §6).
- **REF-F14** The strip: the page width, 5 viewport heights of geometry, 64 segments, bent by an exponential curl to ~80° at the far end facing the camera (§3.1, §3.2).
- **REF-F15** Camera: perspective, pitch −90° → −30°, fov 50° → 45°, focus row at the viewport centre, following the scroll (§3.3).
- **REF-F16** Lighting with a key light, a pool light under the reader, soft shadows and distance fog (§3.4).
- **REF-F17** Infinite grid floor with major/minor/diagonal lines following the bend (E2).
- **REF-F18** Light pulses running along grid columns away from the camera (E3).
- **REF-F19** Section colour bands under the content (E5).
- **REF-F20** Blocks rise into outlined, lit slabs with shadows (E6).
- **REF-F21** Headings stand up as extruded 3D text with arrival spin, pointer lean and a click wave (E7).
- **REF-F22** Buttons float as tilted keycaps with press springs (E8).
- **REF-F23** Phone/device mock-ups tilt up in 3D (E9).
- **REF-F24** A featured 3D object with ring, ticks and connector stubs (E10).
- **REF-F25** Rulers with px readings every 500 px and section names on both content edges (E11).
- **REF-F26** Leader-line callouts naming each card in the margin (E12).
- **REF-F27** Engineering annotations on slabs: axis labels, angle arcs, Δx dimension lines, an exponential plot with numbered nodes (E13).
- **REF-F28** Margin formulas with live mini-plots and time-varying parameters (E14).
- **REF-F29** Floating wireframe mathematical solids, grabbable and throwable (E15).
- **REF-F30** Tumbling wireframe cubes that pause, light on hover and can be knocked (E16).
- **REF-F31** Click-to-raise a card, settling back with scroll distance (E17).
- **REF-F32** Inspect overlay: hatched side walls, corner dots, size and type-spec pills (E18).
- **REF-F33** Wireframe environment models in the margins with metric dimension lines and swinging/knockable parts (E19).
- **REF-F34** Per-section node graphs hovering over the content with labels, shadows, drag and springs (E20).
- **REF-F35** The hero's graph rebuilt in 3D with ground rings and clustering (E21).
- **REF-F36** Labels and pills in mono type (E22).
- **REF-F37** Section index rail with curved journey lines to the content (E23).
- **REF-F38** The site navigation stays usable but its backdrop hands over to the scene; hidden in the game (E25).
- **REF-F39** Run-out at the end: over-scroll past the end into a platform with a page-width dimension (§3.7, E26).
- **REF-F40** A mini-game at the run-out (start bar, physics ball, growth by eating content, holes, timer, grade, mute, close) (§5, E27–E29).
- **REF-F41** Pointer-to-DOM mapping so hover, click and selection work on the real elements (§5).
- **REF-F42** Cursor feedback per target (grab, grabbing, pointer) (E30).
- **REF-F43** Keyboard: real Tab order and focus ring in the scene; hash links resolved inside the flyover (§5).
- **REF-F44** Smooth scroll: 0.75 s expo-out wheel easing, trackpad detection to 0.1 s, 1.2 s anchor glides, disabled on coarse pointer and reduced motion (§3.6).
- **REF-F45** The corner control's icon morphs from a square into a cube with an exponential curve on hover and with the transition; its label tooltip clips in (§2.6).
- **REF-F46** The control arrives only after the hero, with a conic reveal (§2.6).
- **REF-F47** Console teaser with an animated plot and instructions (E32).
- **REF-F48** Live media inside the content (canvases, videos) keep playing in the scene; card motion stages pause until raised (§2.4, §6).
- **REF-F49** Resize rebuilds everything without leaving the mode (§8).
- **REF-F50** Phone viewports render the same scene when entered by URL (§8).

### Non-functional

- **REF-N01** On-demand rendering: the frame loop stops when nothing changes; no work in a hidden tab or off-screen (§6).
- **REF-N02** Lazy loading: nothing of the mode loads before intent (§2.3, §6).
- **REF-N03** Upload only the visible window; throttle recapture (80 ms busy, 1 s idle); refine resolution after 150 ms of stillness (§2.4, §6).
- **REF-N04** Offscreen sections skip layout with `content-visibility` and measured intrinsic sizes (§6).
- **REF-N05** Time-based motion with `dt` clamped to 1/30 s (§6).
- **REF-N06** Graceful failure to the normal page on any error (§2.2).
- **REF-N07** No persistence; the mode is per page load (§2.2).
- **REF-N08** Content remains accessible DOM; state announced; keybinds safe around fields (§7).
- **REF-N09** Reduced motion: no ambient animation, instant transitions, no smooth scroll, springs snap (§7).
- **REF-N10** Full teardown restores the exact pre-entry DOM, scroll position and styles (§2.5).
- **REF-N11** Wide-gamut colour where supported (P3 section colours, HDR canvas when available) (E5, §6).
- **REF-N12** High DPI: backing store at `devicePixelRatio`, 4× MSAA, texture at 1.25× device pixels (§6).
- **REF-N13** Analytics on activation (entry method) and on fallback (reason) (§2.2).
- **REF-N14** A debug surface behind a query parameter (§ evidence base).

---

## 11. Differences for RMH Studios

### 11.1 What the owner asked for, against the reference

| Reference | RMH Studios |
| --- | --- |
| Opt-in by keybind, URL or a hidden corner button; off on every load. | **On by default**, opt-out via a setting (Appearance), persisted per account and per device; the reference's keybind can remain as a secondary toggle for the current page only. |
| One page (the Editions page). | The home feed **and every scrolling surface** on the `_site` tier (feed, explore, profile, article, game pages, inbox lists…). Full-screen games and apps (L8) are not scrolling content surfaces in this sense and stay as they are (recommended; open question Q2). |
| Reduced motion does not disable the mode, only its ambient motion. | **Reduced motion opts out completely**: the OS `prefers-reduced-motion: reduce` and the site's own reduced-motion preference both return the original experience (no flyover at all). Note CLAUDE.md: the retired reduced-motion *setting* must not return and M7 is the one reduced-motion rule; the designer must reconcile "a site setting" with M7, most simply as a "Flyover: On / Off" setting in Appearance next to "Globe motion: On / Still" (open question Q1). |
| Discovered via console and keybind. | Visible and explained: it is the default; the setting says what it is. |
| "At least as interesting visually." | Every element E1–E32 needs an RMH counterpart or a stated replacement; the game (E26–E29) becomes an RMH-flavoured run-out (open question Q6). |

### 11.2 Owner requirement: keep the liquid globe

**The site's navigation globe (the chrome globe in `lib/globe/`, `lib/chrome/`, `components/shell/`, running on
`lib/dough.ts`, `lib/fluid.ts` and `lib/trackball.ts`) must stay present and working in flyover mode: not hidden, not
replaced, not covered.**

Conflict with the reference: the reference hands its chrome over to the scene (the navigation's backdrop fades to
nothing, the navigation hides entirely during the game, the page becomes a full-bleed canvas with `z-index` layers up to
50 for its own controls). Copied literally, the flyover canvas would cover the globe on a phone (where the globe is the
only fixed element, docked 18 px off the bottom edge) and would compete with it on desktop (globe at the bottom of the
sidebar, G10).

How they should coexist (recommended, in order):

1. **The globe is the one fixed element above the scene.** The flyover is a layer *beneath* the shell chrome: on
   desktop it occupies the content column plus the margins (the sidebar with the globe stays a DOM column with its 1px
   rule); on a phone it sits under the docked globe, which keeps its position, its z-order above the scene, its idle
   drift and its open/close behaviour. Nothing in the flyover (game UI, callouts, labels) may be drawn in the globe's lane.
2. **Tie the globe into the camera, lightly.** The globe already reads input physics (trackball, fluid); the flyover can
   feed it the camera's motion as a disturbance (for example a small lean or a ripple when the camera's pitch or speed
   changes, or the open globe's veil dimming the flyover scene), so it feels part of the world without leaving its
   place. This is optional polish and must respect the globe's own "Globe motion: Still" setting.
3. **Opening the globe pauses the flyover** (the scene stops redrawing under the open globe's veil), and closing it
   resumes, so both never animate at once.

**Single WebGL context (B3).** The globe already owns the site tier's one WebGL context (the chrome renderer). The
reference needs **two WebGPU devices and three canvases** (§6). Options for the designer: (a) render the flyover in
**DOM/CSS 3D** (`perspective`, `transform-style: preserve-3d`, per-post planes and SVG line art) with no new context at
all, which also keeps everything real DOM for accessibility and works in every browser; (b) share the existing chrome
renderer's context for the scene (one context, two scenes), which couples two features and risks the globe's frame
budget; (c) an owner exception to B3 for a WebGPU flyover. Recommendation: (a), with (b) studied only for the floor grid
and pulses if CSS cannot reach the look. HTML-in-Canvas is experimental and Chrome-only (the reference is "unavailable"
everywhere else), so it cannot be the basis of a default-on feature for every browser.

### 11.3 Conflicts with our stack and the Steel rules

| Reference approach | Conflict | Direction for the designer |
| --- | --- | --- |
| HTML-in-Canvas + WebGPU, Chrome desktop only. | A default must work in Safari (iOS and macOS), Firefox and Chrome; SSR pages must render complete with scripting off (§9 of the plan). | Progressive enhancement: the SSR page is the flat feed (the "original experience"); the flyover is applied client-side after hydration on top of the same DOM; unsupported or failing → stay flat. |
| Black void, section colours, white extruded letters, glows of the grid, soft shadows, fog. | R1 flat first (no gradient, blur, glow, shadow or translucency outside the three chrome elements); T4 only two shadows exist; R2 chrome only in three places (extruded white letters with lit sides would read as chrome); no accent colour. | Re-draw the scene in Steel: `--site-bg` ground (Day and Night editions), `--site-border` hairline grid, `--site-text` ink line art, no fog (fade by `--site-text-muted` steps or by line density), no cast shadows (a 1px offset rule as the "shadow" if needed), titles as flat ink planes. Needs owner rulings where the reference's look cannot be met (open question Q3). |
| Motion: 800 ms transition, ambient pulses, turning solids, animated formulas, tumbling cubes. | R5 nothing moves at rest; motion ends within 360 ms (section 11); the globe's drift is the one ambient motion; B3 no rAF pending at rest. | Scroll- and input-driven motion only; the on/off transition ≤ 360 ms (or an owner exception); ambient effects either removed or advanced by scroll distance instead of time; the frame loop idles at rest (as the reference already does when nothing changes). Owner ruling needed for any ambient effect (Q4). |
| Smooth scroll (Lenis). | Not part of Steel; scroll-jacking harms iOS. | Keep native scrolling; the camera follows `scrollY` directly. |
| `position: sticky` full-viewport canvas, fixed corner dock at the bottom edge. | iOS 26 Safari bars: no full-viewport fixed decoration, nothing pinned flush to top/bottom (`ios-edge-contract.test.ts`); the phone has one fixed element (the globe). | The scene layer must not be an edge-pinned fixed layer on `html.ios-webkit`; use transforms on in-flow content, or hide the flyover's fixed layer on iOS and test with `pnpm audit:pages`. No corner dock (the setting replaces it). |
| Observers (`MutationObserver`, decorative `ResizeObserver`), workers. | B3 bans them on the site tier except the prefetcher. | Owner exception or a design that needs none (CSS 3D with geometry derived from layout at scroll time). |
| Canvas-drawn text and focus. | K10 focus ring, A1 4.5:1 contrast, forced colours, `ar` RTL. | Keep text in DOM; annotation text through `t()` and the `t-meta`/`t-label` classes at full-contrast tokens; mirror margins and rulers in RTL. |
| Mono labels, italic formulas, letterspaced pills. | Type is the seven `t-*` classes; weights 400/500/600; no letterspaced capitals; Geist / Geist Mono only. | Labels in `t-meta` (Geist Mono 12), callouts in `t-label`, formulas in Geist Mono (no italics unless the owner agrees). |
| A game at the end. | The site already has 18 games; a feed run-out game must not ship on every scrolling page. | Recommend the run-out only on the home feed's end-of-feed, behind its own control (Q6). |

---

## 12. Open questions for the owner (with recommended defaults)

- **Q1. The opt-out setting and M7.** CLAUDE.md says the retired reduced-motion setting must not return and M7 is the one
  reduced-motion rule. *Recommended default:* a new Appearance row "Flyover: On / Off" (default On), plus automatic opt-out
  under OS `prefers-reduced-motion: reduce`; the existing "Globe motion: Still" also implies Flyover Off.
- **Q2. Which surfaces.** *Recommended:* every `_site` page whose main column scrolls past one viewport (feed, explore,
  profile, post, article, inbox, settings lists); not full-screen games/apps (L8), not dialogs, not the composer.
- **Q3. Steel exceptions for the look.** The reference relies on a black void, colour bands, lit 3D letters and shadows.
  *Recommended:* no exception; build it in Steel ink line art on `--site-bg` in both editions, flat planes, no shadows, and
  let the line-art margins carry the "visually interesting" requirement.
- **Q4. Ambient motion.** R5 forbids motion at rest. *Recommended:* drive every ambient effect (pulses, turning solids,
  formula parameters, cube tumbles) by scroll distance and input, so the scene is still when the reader is still; no
  exception.
- **Q5. Transition length.** Reference 800 ms (+ 240 ms crossfade) vs the 360 ms motion ceiling. *Recommended:* 360 ms
  for the on/off transition on the settings toggle; on page load the flyover is already on (no transition at all).
- **Q6. The game.** *Recommended:* keep a run-out at the end of the home feed as a small, optional "fly to the top"
  ride (scroll back to the top through the feed), without scoring, holes or music; the full game is out of scope.
- **Q7. Rendering technology and B3.** *Recommended:* DOM/CSS 3D plus SVG line art, no new WebGL/WebGPU context; the globe
  keeps the one context.
- **Q8. Phone.** The reference only offers the mode on desktop. *Recommended:* on by default on phones too (the owner
  said every scrolling surface), with a gentler bend and the margins reduced to the 18px gutters plus annotations that
  overlay the content edges, and the docked globe untouched above it.
- **Q9. Discovery and the keybind.** *Recommended:* keep `Shift + ~` as a per-page toggle (announced), never overriding
  the setting's persisted value.
- **Q10. Analytics.** The reference logs activation and fallback reasons. *Recommended:* log opt-out and fallback reasons
  through the existing analytics path, no new third party.
