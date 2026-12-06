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
  its resting distance, while the field of view goes from 50° to 45°. The resting distance is 0.85 (`NEAR`) of the
  distance at which the reference camera's central ray meets the bend, nearer than the edition's, so the posts being
  read are larger (below, "Readable first"). At the start it looks straight down at one sheet pixel per screen pixel,
  over the layer's middle, the page row `collectPage` reads as `view` from the layer's middle in the window
  (`(innerHeight + layerTop) / 2`, below the editions bar), so the first frame is the page as it was; as the bend opens the camera slides sideways to
  the column's middle (`shift`), so at rest the column is centred in the layer whatever stands beside it. Closing
  (Escape, `~`, Back) plays the same 800 ms backwards.
- **Slabs** are `0.005H · (1 + 4s/H) · depth` thick, with depth a stable random 0.25–1 per block. They grow thicker the
  farther up the bend they are, so the wall reads as a city. Each is a tile: inset 6px from its neighbours on every side
  (`INSET`, less on a block under 50px), so posts that touch on the page have a visible gap, with 8px rounded corners
  (`RADIUS`) on its face and walls and a hairline outline in the theme's ink at 40%. It throws a shadow from a key light
  at azimuth −41° and elevation 35°. The walls are the theme's surface, shaded by the way each piece faces: shadowed
  and away-facing sides at 0.73, and the curled part darkens them by up to 21.5%. The face is never shaded, flat or
  curled, so it keeps the flat page's contrast. A click hinges a panel up 55° about its bottom edge in 350 ms (quartic ease-out); it drops
  back once the page has moved 0.9H. A click on a panel with a link follows the link. Small buttons float 22px up,
  7px thick, tilted 42°.
- **Letters.** Headings stand up 90° on their lowest line, 60px off the sheet. They are extruded `34 · 0.7 · size / 120`
  px, with the face in the page's ink and the walls shaded. A glyph turns a full circle when the pointer touches it and
  kicks its neighbours, and a wave runs through all of them on opening and on any click. The page's title (its h1)
  lies flat, extruded up. The letters are stacked layers of the text drawn by the browser, so every script works;
  scripts that are not drawn one glyph per character turn as one piece.
- **The floor** follows the same bend, 49 windows wide and running on 3H past both ends, which makes the wall at the
  horizon. It is a step off the page's ground toward its ink (8%, as the editions' quiet pill, `--ed-pill`), with a
  grid in the ink that scrolls with the page: minor lines every W/60, major every W/6, diagonals every 2·W/6, each
  0.85px wide. Light pulses run up half the major columns at 495px/s ±40%, with a 300px tail. Fog closes to the floor's
  colour between 11.3H and 12.9H. The edition's floor is black; ours follows the theme, since it borders the shell's
  sidebar (owner, 2026-12-06: "ensure they follow the theme as well").
- **The 2D layer** is a canvas over the 3D one, projected with the same camera every frame, and it fades in with the
  rise. Everything on it is decoration and recedes behind the posts: faint, small, in the theme's ink, and never drawn
  over a tile (each frame it takes the screen box of every tile in view, and leaves out any text that would meet one).
  It draws:
  - rulers along both sheet edges at 28% ink: a tick every 100 rows and a numbered one every 500, in 10px type at 40%;
  - the page's headings named at the start edge in 12px type, out on the floor where there is room and just inside the
    sheet where there is not and no tile is;
  - a label for each block at least 180px wide, on a leader line out and 38.4px up from its far corner, in 18px type
    that perspective scales (left out below 11px, where it could not be read), at most two lines, at most 75% ink, kept
    8px inside the layer, faded at the edges, and left out where it would overlap another label or any tile (its line's
    far half too), so a label never covers post text. Each letter has a halo of the ground behind it, and a label that
    runs across the sheet's edge sits on a plate of the page's ground, so no label is half lost on the floor;
  - curves plotted on the floor every 700 rows, 110px out from an edge, whose phase φ follows the scroll, at 30% ink,
    with their formula in 15px type that perspective scales.
- **Beside the sheet**, every 2000 rows on alternate sides 0.145 windows out, a wireframe solid 0.16 windows across
  bobs and turns: torus, icosahedron, trefoil, sphere, Möbius strip, helix, saddle, tesseract. Patches of 5×4 cells
  each hold a cube that rolls one cell in 0.8s, then waits. They are drawn in the ink at 32%, the cells at 12%.
- **Colours** all come from the reader's theme, so Day, Night and the bought themes each keep their own: the sheet is
  the page's ground (`--site-bg`), 5% toward the ink on a light theme, a tile's face and walls its surface
  (`--site-surface`), 7% toward the ink on a dark theme, so a face always stands a visible step off the sheet (Day's
  white face on its grey ground, Night's lifted face on its black one), the letters and post text its ink
  (`--site-text`), a handle and time its muted ink (`--site-text-muted`), and the floor, 14% from the ground toward the
  ink, its grid and everything drawn over it come from the ground and the ink. Faces are set in the reader's body font
  (`--site-font-body`), handles and times in the page's mono (`--site-font-mono`). They are read when the world opens and again whenever the
  root's `class`, `style` or `data-theme` changes (`retheme`): faces are redrawn and letters recoloured in place.

## Readable first

The owner, 2026-12-06: "id also like feed elements to be more readable, and more distinctly shaped … ensure pure
readability and such". The posts nearest the camera, the ones being read, are as legible as the flat page:

- **Body size.** `engine.ts` measures, once at opening, how many screen pixels a page pixel down the page takes at
  `READ_AT` (66%) of the window's height with the camera at rest. Every length in the bend scales with the window's
  height, so this is the same for any window. `faceType` (`components/world/face.ts`) turns it into the faces' body
  size: 15px (`BODY`, the page's post text) divided by that scale, never less than 15 and never more than 36 (2.4
  times): 27px on the face. The two aims pull apart, and `READ_AT` is where they meet: the body as large as it can be
  while a 150px post still shows two body lines (a higher `READ_AT` gives larger type and one line). Measured in a
  harness at 1280×800 beside the sidebar, the body renders 22.6px tall on screen on the nearest post at rest, and
  16.8, 12.7 and 10.3px on the three nearest tiles once the page has moved 500px; at 15px the third would need a body
  of about 39px, one line to a post.
- **Posts as tiles.** `faceLayout` lays a face out as the page lays a post. The avatar is round at the start edge, two
  body sizes across. Beside it is the author line: the name in bold, then the handle and time in the page's mono, muted,
  a step smaller (`WorldBlock.meta`, read by `postParts` in `collect.ts` from a feed row's `author-name`, its header's
  `t-meta` spans, or the `t-meta` line under the name on "/" (`FeedRow`), and its `t-post`). The handle and the time
  are each wrapped in first-strong isolates, and every string is drawn in the direction of its first strong letter, so
  an Arabic time never reverses a Latin handle. The body sits under the name, at the body size, as many lines as the
  face holds, the last ending in an ellipsis. Text is clamped, never shrunk. A post's own photo (`WorldBlock.image`,
  any picture in it other than the `data-slot="avatar"` one) is drawn under its body in its own shape, keeping 40% of
  the face, with the avatar in the author line. A post is always a text block, however short. A block too short for
  the author line and a body line is a row: its picture in a square at the start edge, round only for an avatar (a
  thumbnail keeps its shape), and its title at the body size; a row under two lines tall is one line with 3px of
  padding and a 1.05 line, the title at the body size or the row's inner height over 1.05, so a person's name in
  People is as large as its row allows. A picture block not much wider than tall is filled by its picture.
- **Only what the reader reads.** A face's text leaves out controls and what is not shown (`SKIP` in `collect.ts`):
  buttons and button-styled links (a post's action row, `FeedAction`, `.feed-actions`), anything `aria-hidden`,
  `hidden` or `sr-only`, and what a row marks `data-world-skip` (FeedRow's "Read more").
- **Contrast.** The face is its colour above with its ink and muted ink, never shaded; shading is for the walls.
- **Sharpness.** A face is drawn at up to 2.5× and at most 2,048px a side (about 2.3× for a 900px post), so the larger
  type stays sharp near the camera within the same memory.

Not carried over: the edition's per-section store scenes, graph clusters and product props (theirs, not a mechanic),
its corner button (Back stays as a site button), and its live HTML-to-texture copy. A block's face is drawn here from
its title, text and picture, because the canvas element-image API is not in browsers yet.

## What it is

- **`~` on any site page** (or `?world` in the address) turns the page being read into the world. `~` again, Escape or
  **Back** closes it. Never in a full-screen game or app, nor from inside a dialog, menu or popover, and never on a
  window under 1024px: `worldAvailable` (`lib/world/open.ts`) refuses every way in there, `opensOnArrival` refuses
  `?world` there, and "Open in 3D" is hidden there (`max-lg:hidden`).
- **Where it opens by default** (`lib/world/where.ts`). `isWorldRoute` names the feed-like pages: `/`, `/u/$userid` (a
  profile's own page, not its posts), `/c/$slug`, `/tag/$tag`, `/feeds/$id`, `/lists/$id`, `/news` (the index) and
  `/saves`; a trailing slash does not matter. `opensOnArrival` opens the world on arriving at one when the window is
  1024px wide or more, motion is on (not the flyover setting, reduced motion or Globe motion Still), the page has no
  `q` search and the reader has not read that path flat. `?world` in the address opens it on any page, and `~` toggles
  it on any page, on a wide window. The owner, 2026-12-05: "the feed like ones should be 3D, back only that page".
- **Back is per page.** Back, Escape or `~` marks the path flat for the browser session, in the `rmh-world-flat`
  session key (`markFlat`, through `lib/core/persist.ts`), so the page stays flat when the reader returns to it and
  every other path still opens in the world. Following a link out of the world marks nothing (`worldClosed('follow')`),
  so browser Back from a post returns to the feed in the world. "Open in 3D" (`components/world/WorldButton.tsx`, on the
  feed pages and Explore) clears the path's mark (`clearFlat`) and brings the world back.
- **Explore** (`/explore`) no longer opens by itself, since its landing view is now the edition's page with a web
  (docs/flyover.md), but it keeps its "Open in 3D" button and `~`.
- **The world is the page.** `components/world/collect.ts` reads the main column into blocks at their real places:
  each post, picture and paragraph becomes a slab, and each heading becomes letters. A block's face shows its title,
  text and picture (a picture only when its server allows it to be read into a canvas), laid out as a post or a row
  ("Readable first" above). Only a picture with little text in a block under three times as wide as it is tall fills
  the face.
- **Beside the sidebar.** The world opens only on a window 1024px or wider, where the shell shows its left sidebar. The
  layer starts at the sidebar's inline-end edge and below the editions bar, and fills the rest of the window: no margin
  column, no right rail (owner, 2026-12-06: "we just need a left sidebar tbh"). `WorldOverlay` measures the edge from
  the boxes of `.site-sidebar` and the globe's box over the same cell (`worldStart`, `components/world/layer.ts`), on
  the right in RTL, before the first frame, again once the page's scrollbar has gone, and on every resize, since the
  frame is capped and centred (`--ed-inset`). It sets `--world-start` on the layer, which world.css uses as
  `inset-inline-start`; `--ed-bar` is its top. On iOS the bar scrolls away with the page, so there the layer is absolute
  at `--world-top` and covers it. The sidebar, the globe and the bar stay usable: only the page's column and margin
  are `inert`, and the layer is a dialog without `aria-modal`. A plain click on a link in them, or on the globe (open,
  it would sit under the world), closes the world as a follow before the router moves (`followsOut`): nothing is
  marked flat, focus stays where it went, and the new page's arrival rule decides whether the world opens there. As
  the click starts the flat page is put at the camera's place and a scroll is reported, so the router's scroll
  restoration keeps it for Back; the world closes once the click is handled, at once when nothing prevented its
  default, or when the router starts the navigation a link's handler asked for (`onBeforeNavigate`). A click whose
  handler only prevented the default, or that opens a new tab, leaves the world open. The engine sizes the world from the layer at opening and places
  the column from the layer's own edge; a resize after that follows the layer's new size in the renderer, the 2D layer
  and the camera's aspect (`fit`), and pointer picking reads the canvas's own box. A page the world does not own covers its first 7,000px (`MAX_LENGTH` in `collect.ts`, the
  default `maxLength` of `collectPage`); a world route passes `Infinity`, so a feed is read to its end as it loads
  (below).
- **When it cannot start.** A world the reader asked for (`~`, `?world`, the button) that cannot start (no WebGL, a
  failed load) shows a panel saying so. One that opened by itself on arrival closes quietly instead, marks nothing,
  and does not open by itself again while the page is loaded (`cannotStart` in `WorldHost`, in memory only: a reload
  tries again). Either way a thrown error is reported (`reportClientError`, `world:start`), except three's own "no
  usable WebGL" errors (`isNoWebGL`), which are expected on such a device; a page with nothing to lay out reports
  nothing.
- **A world chunk that fails never takes the page down.** The arrival rule opens the world only once its code has
  arrived (`warmWorld`); a failed fetch (a stale client after a deploy, a reader gone offline) opens nothing and sets
  `cannotStart`. The lazy overlay sits in a `SilentErrorBoundary` (label `world`): when it fails to load or render,
  the boundary reports it, and the world closes, `cannotStart` is set and the flat page stays usable, never the route's
  error page. A reader who asked for the world is told in a toast (the overlay's own panel is what failed); the toaster
  has its own boundary (`ToastHost`), so a toaster chunk that fails to load loses the toast and not the page. The lazy
  component is made again, so the next explicit opening asks for the chunk again, though a browser that remembers the
  failed import may fail it again until a reload.
- **Leaving puts the flat page where the camera was.** Before a link is followed out of the world, and when it closes,
  the window is scrolled at once to the place in the flat page the camera shows: the block under the camera, found
  again through the element it was read from, or the column's offset without one (`flatScrollTop` in `collect.ts`,
  the inverse of `view`). Following a link waits for the browser's scroll event first (a shell link reports one), so
  the router's scroll restoration records that place and browser Back from the post returns to it. Focus goes back without scrolling.
- **Moving.** The wheel, with 0.75s of smoothing (0.1s for a trackpad), a drag, the arrow keys (40px), Page Up and Page
  Down and space (0.875H), Home and End all slide the page. At the end, a run-out of `0.7H − min(250, 0.34H)` past the
  last row lets the page settle. A scroll hint in the layer's top-end corner, over the far end of the sheet where it
  covers no tile, goes once you move; **Back** sits in the layer's top-start corner.
- **Loading more.** A feed in the world does not end after its first page. Each feed marks the control that loads its
  next page with `data-world-more`: the scroll sentinel on home (`HomeFeed`) and profiles (`ProfilePostsPanel`), each
  only while there is more, the "Load more" button on tags, custom feeds, lists and saves (`TagColumn`, `FeedPage`,
  `ListDetailView`, `SavesHub`). When the camera is within one window height of the world's end (`WorldState.end`),
  `WorldOverlay` asks `requestMore` (`components/world/more.ts`), which presses that control in the flat page under the
  world (a button is clicked; a sentinel is scrolled into view so its observer fires) and resolves `'grew'`, `'busy'`
  or `'done'`. Rules:
  - One request at a time: nothing is asked while one is in flight.
  - Busy: a disabled or `aria-busy` button answers `'busy'` at once and is asked again after 500ms; after more than 10
    busy answers the page is treated as drained.
  - Sentinel already on screen: scrolling to it fires no new intersection, so its observer is not pressed again. The
    feeds' observers re-arm after each page, so such a feed is loading, will load by itself, or is drained (and has
    dropped the marker). `requestMore` waits `IN_VIEW_MS` = 1.5s for the column to grow, then answers `'busy'` rather
    than waiting out its 8s timeout.
  - Empty grow: when the column grew but `collectPage` (same `seen` set) finds no block the world does not hold, ask
    again after 1000ms; after 3 such empty grows the page is drained.
  - Drained (`'done'`, or either limit) stops the asking until the world reopens. On `'done'` the page is read once
    more first, so a last page that landed since the last read still reaches the world.
  - Closing aborts the pending request (`AbortSignal`), which releases its observer and timers.
  - Dedupe: a new block is kept only if its `data-feed-post` key (`WorldBlock.key`) is not already held (`newOnly`),
    and `collectPage`'s `seen` set skips an element already collected (by element identity, not position: a
    `VirtualPostList` drops and re-renders rows, so a row that scrolls out and back is a new element for the same
    post).
  - Whole lists: `VirtualPostList` (tags, communities) mounts only the rows in view on the flat page. While
    `html[data-world="open"]` it renders every row in the flow, measured but without `feed-card-cv` (its `rowMode`),
    so the world reads the whole feed and each grow gives it the new rows. The overlay reads the page only once no
    `[data-windowed]` list is left in the column (`whenAllRows`, at most 1s), and the measured heights keep the
    windowed list the page returns to on close where the world left it.
  The new blocks go to the engine's `World.extend(blocks, length)`, which builds them with `addBlock` (ids continuing the
  page's), moves the page's end, run-out and floor to `length`, and adds decor for the new length.
- **The memory bound.** Past `CAP` = 600 blocks held, `trim` (run by `World.extend` and by the 150ms state
  tick) disposes the lowest blocks (geometry, materials, textures, with the solids and cubes beside them) that are
  more than `BEHIND` = 4 windows behind the camera. The camera's lowest row is clamped to `droppedTo + 4` windows
  (`bounds`), so the view never reaches a disposed row. A pass that leaves blocks held records the camera row before
  which there is nothing more to take (`trimAt`: the lowest block left, plus `BEHIND` windows), so the tick does not
  sort the list again until the camera passes it or `extend` adds blocks. A picture that arrives after its block was
  disposed is dropped (the texture's `dispose` clears the image's `onload`), not painted or uploaded.
- **`WorldState.end`** is the last page row the camera can reach (the page's end less half a window, plus the run-out);
  it moves on as `extend` adds to the page, and `onState` reports it with `row` on a 150ms tick, not every frame.

## Files

| File                                  | Role                                                                                       |
| ------------------------------------- | ------------------------------------------------------------------------------------------ |
| `lib/world/where.ts`                  | Where the world opens by default, and the per-page flat memory (`rmh-world-flat`)           |
| `components/world/more.ts`            | `requestMore` and `newOnly`: ask the flat page for its next page, keep only new posts       |
| `components/world/WorldButton.tsx`    | "Open in 3D": clears the page's flat mark and opens the world                               |
| `lib/world/open.ts`                   | The one request event (`requestWorld`) and where the world may open (`worldAvailable`)      |
| `lib/shortcuts/registry.ts`           | `site.world`: `~`, behind the flyover toggle's guard                                       |
| `components/world/WorldHost.tsx`      | In the shell; warms the world (and Explore) when idle; opens on the event, `?world` or the arrival rule |
| `components/world/WorldOverlay.tsx`   | The layer beside the sidebar: the 3D and 2D canvases, scroll hint, Back; follows links (lazy) |
| `components/world/collect.ts`         | Page → blocks; `postParts` reads a feed row's name, handle and time, and text               |
| `components/world/face.ts`            | A face's type (`faceType`), inset and layout (`faceLayout`): the readability numbers        |
| `components/world/layer.ts`           | Where the layer starts beside the sidebar (`worldStart`), and which clicks follow out (`followsOut`) |
| `components/world/page.ts`            | The block and page types                                                                   |
| `components/world/engine.ts`          | The bend, the camera and opening, slabs, letters, floor, decor and the 2D layer (lazy)      |
| `components/world/world.css`          | The layer and its notes                                                                    |

## Rules it keeps

- The host is a few lines; the overlay, the engine and three.js are separate chunks. They are fetched once the first
  page is idle, only on a window 1024px or wider with motion on and a connection fit to speculate (`shouldSpeculate`,
  lib/network-quality.ts), and the home page preloads Explore's route (data and chunk, kept good for five minutes)
  at the same time, so the way into Explore never waits on the network (Explore does not open in the world by itself).
  Anywhere else, or on a thin link, they load when the world first opens.
- The loop runs only while the world is open and the tab is visible; closing disposes the renderer, every geometry,
  material and texture (`lib/__tests__/raf-loop-allowlist.test.ts`).
- The layer is portalled to `<body>` at the dialog band (`var(--z-dialog)`, `stacking-consistency`, `z-index-literals`); on iOS it is absolute at
  the scroll position (`--world-top`), not fixed (`ios-edge-contract`); the page's column and margin behind it are
  `inert` (the sidebar and the globe are not) and the reader cannot scroll the page. The world itself scrolls it (`requestMore` to a sentinel, instantly; closing, to the camera's place), so
  on iOS a passive scroll listener keeps `--world-top` at `window.scrollY` while the world is open, and the layer stays
  on screen.
- DPR is clamped (1.75, 1.5 on touch); a block's face is drawn at up to 2.5× and at most 2,048px a side, with up to 16×
  anisotropic filtering, so text on slabs seen at a slant stays sharp; letters are drawn at twice the page's resolution.
