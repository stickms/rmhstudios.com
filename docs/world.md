# The world: a page in 3D

The owner, 2026-12-05: "the explore page needs to be redone completely to match the shopify tilde-page … you get to it
by pressing tilde on the page". Shopify's fall 2026 edition turns its page into a 3D world on `~` (its "New
Dimension", WebGPU drawing the page's own HTML into a canvas). RMH's world is our own build of the same idea: our
words, our pages, three.js, no Shopify code or assets.

The first build read that mode as a ball game, which it is not. The owner asked to drop the game and to use the mode
for real: "Download chrome and drop the game and then visit the page yourself to actually interact with it". The second
build was a camera flying along a bent road. Then the owner asked to "copy that over and also look at the code". So
the edition's mode was read from its shipped scripts, as data. None of its code, assets or words are copied or
loaded, but this world now follows its mechanics and its numbers:

- **The camera does not travel.** The page lies on a sheet bent into a fixed side profile: 64 straight pieces over five
  window heights. Each piece turns `e · ramp(u)` of the way to facing a reference camera at (1.015H high, H back), where
  `ramp(u) = expm1(6.54u) / expm1(6.54)`. So the near part stays flat and the far end curls up to about 83°. Scrolling
  slides the page along the bend: what has been read climbs the wall, and what comes next arrives from under the camera.
- **Opening** takes 800 ms. The bend `e` is easeInOutCubic of the progress, and slabs and letters rise with easeOutCubic
  after 35%. The camera aims at the window's middle row. It pitches from −90° to −30.2° and moves from H/2/tan 25° to
  its resting distance, while the field of view goes from 50° to 45°. At the start it looks straight down at one sheet
  pixel per screen pixel, so the first frame is the page as it was. Closing (Escape, `~`, Back) plays the same 800 ms
  backwards.
- **Slabs** are `0.005H · (1 + 4s/H) · depth` thick, with depth a stable random 0.25–1 per block. They grow thicker the
  farther up the bend they are, so the wall reads as a city. Each has walls, an outline and a shadow thrown by a key
  light at azimuth −41° and elevation 35°. Shadowed and away-facing sides are drawn at 0.73, and the curled part
  darkens by up to 21.5%. A click hinges a panel up 55° about its bottom edge in 350 ms (quartic ease-out); it drops
  back once the page has moved 0.9H. A click on a panel with a link follows the link. Small buttons float 22px up,
  7px thick, tilted 42°.
- **Letters.** Headings stand up 90° on their lowest line, 60px off the sheet. They are extruded `34 · 0.7 · size / 120`
  px, with the face in the page's ink and the walls shaded. A glyph turns a full circle when the pointer touches it and
  kicks its neighbours, and a wave runs through all of them on opening and on any click. The page's title (its h1)
  lies flat, extruded up. The letters are stacked layers of the text drawn by the browser, so every script works;
  scripts that are not drawn one glyph per character turn as one piece.
- **The floor** follows the same bend, 49 windows wide and running on 3H past both ends, which makes the wall at the
  horizon. It is black, with a grid that scrolls with the page: minor lines every W/60, major every W/6, diagonals
  every 2·W/6, each 0.85px wide. Light pulses run up half the major columns at 495px/s ±40%, with a 300px tail. Fog
  closes to black between 11.3H and 12.9H.
- **The 2D layer** is a canvas over the 3D one, projected with the same camera every frame, and it fades in with the
  rise. It draws:
  - rulers along both sheet edges: a tick every 100 rows and a numbered one every 500;
  - the page's headings named at the start edge, out on the floor where there is room and just inside the sheet where
    there is not;
  - a label for each block at least 180px wide, on a leader line out and 38.4px up from its far corner, in 24px type
    that perspective scales (left out below 11px, where it could not be read), at most two lines, kept 8px inside the
    window, faded at the edges and left out where it would overlap another. Each letter has a halo of the ground behind
    it, and a label that runs across the sheet's edge sits on a plate of the page's ground in its ink, so no label is
    half lost on the floor;
  - curves plotted on the floor every 700 rows, 110px out from an edge, whose phase φ follows the scroll.
- **Beside the sheet**, every 2000 rows on alternate sides 0.145 windows out, a wireframe solid 0.23 windows across
  bobs and turns: torus, icosahedron, trefoil, sphere, Möbius strip, helix, saddle, tesseract. Patches of 5×4 cells
  each hold a cube that rolls one cell in 0.8s, then waits.
- **Colours.** The sheet is the page's ground (`--site-bg`), and the letters and panel text are its ink, so Day and
  Night each keep their own. The floor is black, and lines and notes over it are white. A label over the sheet takes
  the ink.

Not carried over: the edition's per-section store scenes, graph clusters and product props (theirs, not a mechanic),
its corner button (Back stays as a site button), and its live HTML-to-texture copy. A block's face is drawn here from
its title, text and picture, because the canvas element-image API is not in browsers yet.

## What it is

- **`~` on any site page** (or `?world` in the address) turns the page being read into the world. `~` again, Escape or
  **Back** closes it. Never in a full-screen game or app, nor from inside a dialog, menu or popover.
- **Explore opens in the world** on a window 1024px or wider, unless motion is off (the flyover setting, reduced motion
  or Globe motion Still) or there is a query. Back returns to Explore's search view and is remembered for the session;
  Explore's "Open in 3D" button brings the world back. (The owner chose "Both": `~` everywhere and Explore by default.)
- **The world is the page.** `components/world/collect.ts` reads the main column into blocks at their real places:
  each post, picture and paragraph becomes a slab, and each heading becomes letters. A block's face shows its title,
  text and picture (a picture only when its server allows it to be read into a canvas), laid out as the page lays a
  row: the picture at the start edge in its own shape (round when it is a small square, as an avatar is) and the text
  beside it, sized to the block's height. Only a picture with little text in a block under three times as wide as it
  is tall fills the face. The world covers the first 7,000px of the page.
- **Moving.** The wheel, with 0.75s of smoothing (0.1s for a trackpad), a drag, the arrow keys (40px), Page Up and Page
  Down and space (0.875H), Home and End all slide the page. At the end, a run-out of `0.7H − min(250, 0.34H)` past the
  last row lets the page settle. A chevron hint at the bottom centre goes once you move; **Back** sits low on the start
  edge.

## Files

| File                                  | Role                                                                                       |
| ------------------------------------- | ------------------------------------------------------------------------------------------ |
| `lib/world/open.ts`                   | The one request event (`requestWorld`) and where the world may open (`worldAvailable`)      |
| `lib/shortcuts/registry.ts`           | `site.world`: `~`, behind the flyover toggle's guard                                       |
| `components/world/WorldHost.tsx`      | In the shell; warms the world (and Explore) when idle; opens on the event, `?world` or Explore's default |
| `components/world/WorldOverlay.tsx`   | The modal layer: the 3D and 2D canvases, scroll hint, Back; follows clicked links (lazy)    |
| `components/world/collect.ts`         | Page → blocks                                                                              |
| `components/world/page.ts`            | The block and page types                                                                   |
| `components/world/engine.ts`          | The bend, the camera and opening, slabs, letters, floor, decor and the 2D layer (lazy)      |
| `components/world/world.css`          | The layer and its notes                                                                    |

## Rules it keeps

- The host is a few lines; the overlay, the engine and three.js are separate chunks. They are fetched once the first
  page is idle, only on a window 1024px or wider with motion on and a connection fit to speculate (`shouldSpeculate`,
  lib/network-quality.ts), and the home page preloads Explore's route (data and chunk, kept good for five minutes)
  at the same time. So Explore opens in the world as soon as it has rendered, with no download in between, as the
  edition's does. Anywhere else, or on a thin link, they load when the world first opens.
- The loop runs only while the world is open and the tab is visible; closing disposes the renderer, every geometry,
  material and texture (`lib/__tests__/raf-loop-allowlist.test.ts`).
- The layer is portalled to `<body>` at the dialog band (`var(--z-dialog)`, `stacking-consistency`, `z-index-literals`); on iOS it is absolute at
  the scroll position, not fixed (`ios-edge-contract`); the page behind is `inert` and cannot scroll.
- DPR is clamped (1.75, 1.5 on touch); a block's face is drawn at up to 2.5× and at most 2,048px a side, with up to 16×
  anisotropic filtering, so text on slabs seen at a slant stays sharp; letters are drawn at twice the page's resolution.
