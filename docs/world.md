# The world: a page in 3D

The owner, 2026-12-05: "the explore page needs to be redone completely to match the shopify tilde-page … you get to it
by pressing tilde on the page". Shopify's fall 2026 edition turns its page into a 3D world on `~` (its "New
Dimension", WebGPU drawing the page's own HTML into a canvas). RMH's world is our own build of the same idea: our
words, our pages, three.js, no Shopify code or assets.

The first build read that mode as a ball game, which it is not. The owner then asked: "drop the game and then visit
the page yourself to actually interact with it". So the edition was opened in Chrome 158 (whose canvas element-image
API the mode needs) with software WebGPU, and pressing `~` and scrolling showed what it really does. The page turns
into a long sheet in its own colour, bent and rising toward the horizon over a dark floor with a grid and rings. Its
panels lie on the sheet with shadows, its headings stand up as extruded letters, and distance ticks run up both edges.
A large label with a leader line names each panel at the left. Wireframe solids and notes stand beside the road.
Entering flies from the flat page to an overview, and the wheel moves the camera along the road. That is what this
world now is.

## What it is

- **`~` on any site page** (or `?world` in the address) turns the page being read into the world. `~` again, Escape or
  **Back** closes it. Never in a full-screen game or app, nor from inside a dialog, menu or popover.
- **Explore opens in the world** on a window 1024px or wider, unless motion is off (the flyover setting, reduced motion
  or Globe motion Still) or there is a query. Back returns to Explore's search view and is remembered for the session;
  Explore's "Open in 3D" button brings the world back. (The owner chose "Both": `~` everywhere and Explore by default.)
- **The world is the page.** `components/world/collect.ts` reads the main column into blocks. Each post, picture and
  paragraph becomes a thin slab where it sits, with a shadow, its face drawn with the block's own title, text and picture
  (a picture only when its server allows it to be read into a canvas). Headings and the page's title stand up as
  extruded letters. The road covers the first 7,000px of the page.
- **The road.** The column becomes a sheet in the page's own ground colour. It bends gently sideways, its edges curl
  up a little, and its far end rises toward the horizon over a dark floor with a 200px grid and rings on either side.
  Distances are ticked every 500px up both edges. A large label with an underline names a post every 650px or so at
  the start edge, with a leader line to it. Beside the road stand wireframe solids measured in page pixels, notes on
  the road's own numbers (`page   W = 698 px`, `road   L = 3700 px`), and a chart of words per post along the first
  stretch.
- **Moving.** Opening flies from the flat page, as it was on screen, to the road at the place being read. At the
  page's top the camera stands back over the first stretch and comes down as you scroll. The wheel, a drag, the arrow
  keys, Page Up and Page Down, space, Home and End all move it along the road. Nothing is played: there is no score,
  no keys legend and no start button. A chevron hint at the bottom centre goes once you move; **Back** sits at the
  bottom left.
- **Colours.** On a light theme the road is the page's ground and the floor is that ground darkened nearly to black.
  On a dark theme the road is the ground lifted toward the ink and the floor is darker still. Lines and notes on the
  floor take the light colour, which the engine also writes to `--world-lite` for the overlay's hint and Back.

## Files

| File                                  | Role                                                                                       |
| ------------------------------------- | ------------------------------------------------------------------------------------------ |
| `lib/world/open.ts`                   | The one request event (`requestWorld`) and where the world may open (`worldAvailable`)      |
| `lib/shortcuts/registry.ts`           | `site.world`: `~`, behind the flyover toggle's guard                                       |
| `components/world/WorldHost.tsx`      | In the shell; opens on the event, `?world` or Explore's default; renders nothing otherwise |
| `components/world/WorldOverlay.tsx`   | The modal layer: canvas, scroll hint, Back (lazy)                                          |
| `components/world/collect.ts`         | Page → blocks                                                                              |
| `components/world/page.ts`            | The block and page types                                                                   |
| `components/world/engine.ts`          | three.js scene: the road, slabs, letters, floor, decor; camera and scrolling (lazy)        |
| `components/world/world.css`          | The layer and its notes                                                                    |

## Rules it keeps

- Nothing loads until the world opens: the host is a few lines; the overlay, the engine and three.js are separate chunks.
- The loop runs only while the world is open and the tab is visible; closing disposes the renderer, every geometry,
  material and texture (`lib/__tests__/raf-loop-allowlist.test.ts`).
- The layer is portalled to `<body>` at the dialog band (`var(--z-dialog)`, `stacking-consistency`, `z-index-literals`); on iOS it is absolute at
  the scroll position, not fixed (`ios-edge-contract`); the page behind is `inert` and cannot scroll.
- DPR is clamped (1.75, 1.5 on touch); a block's texture is at most 768px a side and a title's 1,600px wide.
