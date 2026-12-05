# The world: a page in 3D

The owner, 2026-12-05: "the explore page needs to be redone completely to match the shopify tilde-page … you get to it
by pressing tilde on the page". Shopify's fall 2026 edition turns its page into a 3D world on `~` (its "New
Dimension", WebGPU drawing the page's own HTML into a canvas) with a ball game played up it. RMH's world is our own
build of the same idea: our words, our pages, three.js, no Shopify code or assets.

## What it is

- **`~` on any site page** (or `?world` in the address) turns the page being read into the world. `~` again, Escape or
  **Back** closes it. Never in a full-screen game or app, nor from inside a dialog, menu or popover.
- **Explore opens in the world** on a window 1024px or wider, unless motion is off (the flyover setting, reduced motion
  or Globe motion Still) or there is a query. Back returns to Explore's search view and is remembered for the session;
  Explore's "Open in 3D" button brings the world back. (The owner chose "Both": `~` everywhere and Explore by default.)
- **The world is the page.** `components/world/collect.ts` reads the main column into blocks: each post, heading,
  picture and paragraph becomes a slab where it sits, its face drawn with the block's own title, text and picture (a
  picture only when its server allows it to be read into a canvas). The theme colours it: the page's ground is the
  space, its ink the lines. The track covers the first 7,000px of the page.
- **The game.** A ball starts below the last block and climbs the page to its top. ← → or A D steer, ↑ W or scrolling up
  speeds up, ↓ S or scrolling down brakes, space hops; on touch, hold either side to steer, swipe up or down for speed,
  tap to hop. Holes end the run; a pad before each heading boosts and throws the ball; headings are ramps; picture
  blocks push sideways; the finale pad before the top throws it over the finish. Points are nodes (10), words rolled
  over (1 each) and jumps (25); a finished run gets a grade from its share of the course's points. Labels in the world
  give the numbers in the edition's mono style: `hole   r = 34 px`, `boost   jump / v → 900 px/s   z ↑ 85 px`.

## Files

| File                                  | Role                                                                                       |
| ------------------------------------- | ------------------------------------------------------------------------------------------ |
| `lib/world/open.ts`                   | The one request event (`requestWorld`) and where the world may open (`worldAvailable`)      |
| `lib/shortcuts/registry.ts`           | `site.world`: `~`, behind the flyover toggle's guard                                       |
| `components/world/WorldHost.tsx`      | In the shell; opens on the event, `?world` or Explore's default; renders nothing otherwise |
| `components/world/WorldOverlay.tsx`   | The modal layer: canvas, heads-up display, start, result, Back (lazy)                      |
| `components/world/collect.ts`         | Page → blocks                                                                              |
| `components/world/course.ts`          | Blocks → course (seeded by the page's title), and the physics step; no renderer           |
| `components/world/engine.ts`          | three.js scene, fixed-step loop, camera, input (lazy, with three.js)                       |
| `components/world/world.css`          | The layer and its notes                                                                    |

## Rules it keeps

- Nothing loads until the world opens: the host is a few lines; the overlay, the engine and three.js are separate chunks.
- The loop runs only while the world is open and the tab is visible; closing disposes the renderer, every geometry,
  material and texture (`lib/__tests__/raf-loop-allowlist.test.ts`).
- The layer is portalled to `<body>` at the dialog band (`var(--z-dialog)`, `stacking-consistency`, `z-index-literals`); on iOS it is absolute at
  the scroll position, not fixed (`ios-edge-contract`); the page behind is `inert` and cannot scroll.
- DPR is clamped (1.75, 1.5 on touch); textures are at most 512px a side.
