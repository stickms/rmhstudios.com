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
- **Opening** follows the reader's scroll on an armed page ("Scroll bends the page" below) and takes 800 ms on the
  clock when the reader asks for it. The bend `e` is easeInOutCubic of the progress `p`; slabs rise after 35% in a
  stagger, the ones far up the bend first and the ones under the reader last (`settle` in `bend.ts`: each waits up to
  30% of the rise by its nearness, then settles with a soft ease-out about 1% over), and letters stand up with
  easeOutCubic. The floor's grid and pulses fade in between 30% and 80%, after the sheet has lifted. The camera aims at the window's middle row. It pitches from −90° to −45° (`PITCH_WIDE`) and moves from
  H/2/tan 25° to its resting distance, while the field of view narrows from 50° to 16° (`FOV_BENT`); the lens and the
  distance change together, so the view's width at that row eases from the page's to the resting one's with no zoom
  (`pose`). The resting distance is 0.85 (`NEAR`) of the distance at which the reference camera's central ray meets the
  bend, nearer than the edition's, so the posts being read are larger (below, "Readable first"), times `BENT_BACK`
  (about 2.9: a 45° lens's half tangent over the 16° one's), so the long lens frames that row as a 45° lens there would. At the start it looks straight down at one sheet pixel per screen pixel,
  over the layer's middle, the page row `collectPage` reads as `view` from the layer's middle in the window
  (`(innerHeight + layerTop) / 2`, below the editions bar), so the first frame is the page as it was; as the bend opens the camera slides sideways to
  the column's middle (`shift`), so at rest the column is centred in the layer whatever stands beside it. Closing
  (Back) plays the same 800 ms backwards.
- **Where the page and the world cross: a dip, never a cross-fade of text.** The faces' type is larger than the
  page's and set on other lines ("Readable first"), so the two sets of text are never shown together. Over the first
  6% of the bend (`FADE_TO`, `--world-in`), where the sheet is flat, the layer fades in over the page with its faces
  blank: the tiles and the sheet only, so the page's text, avatars and photos go out under them. Then, from 6% to 20%
  (`INK_TO`, `--world-ink`), as the sheet starts to move, the faces' text and pictures and the headings' letters come
  in (`faceMaterial` lays each face's texture, drawn on clear, over the face's colour by `uInk`). Closing runs the same
  backwards, and a followed link takes the world's text away first, then its blank tiles. So the first frame shown is
  the flat page under a faint blank layer, and the last before the page comes back is the flat page at the camera's
  place. Under reduced motion the 150 ms fade is the same dip (`stillFadeOf`).
- **Slabs** are `0.005H · (1 + 4s/H) · depth` thick, with depth a stable random 0.25–1 per block. They grow thicker the
  farther up the bend they are, so the wall reads as a city. Each is a tile: inset 6px from its neighbours on every side
  (`INSET`, less on a block under 50px), so posts that touch on the page have a visible gap, with 8px rounded corners
  (`RADIUS`) on its face and walls and a hairline outline in the theme's ink at 40%. It throws a shadow from a key light
  at azimuth −41° and elevation 35°. The walls are the theme's surface, shaded by the way each piece faces: shadowed
  and away-facing sides at 0.73, and the curled part darkens them by up to 21.5%. The face is never shaded, flat or
  curled, so it keeps the flat page's contrast. A click hinges a panel up 55° about its bottom edge in 350 ms (quartic ease-out); it drops
  back once the page has moved 0.9H. A click on a panel with a link follows the link, and a post's opens over the world
  ("Owner amendment, 2026-12-06: posts open over the world" below). Small buttons float 22px up,
  7px thick, tilted 42°.
- **Letters.** Headings stand up 90° on their lowest line, 60px off the sheet. They are extruded `34 · 0.7 · size / 120`
  px, with the face in the page's ink and the walls shaded. A glyph turns a full circle when the pointer touches it and
  kicks its neighbours, and a wave runs through all of them on opening and on any click but one on a tile with a link. The page's title (its h1)
  lies flat, extruded up. The letters are stacked layers of the text drawn by the browser, so every script works;
  scripts that are not drawn one glyph per character turn as one piece.
- **The floor** follows the same bend, 49 windows wide and running on 3H past both ends, which makes the wall at the
  horizon. It is a step off the page's ground toward its ink (8%, as the editions' quiet pill, `--ed-pill`), with a
  grid in the ink that scrolls with the page: minor lines every W/60, major every W/6, diagonals every 2·W/6, each
  0.85px wide. Light pulses run up half the major columns at 495px/s ±40%, with a 300px tail. Off the straight start
  (below, "The path wanders") the grid comes up from faint to plain, its major lines run with the path's heading (the
  square lattice on a stretch along or across the page, the diagonal one on a slant, crossing over as the heading
  turns), the pulses run back along the lines nearest the heading, and a soft vignette darkens the floor 9% toward the
  window's edges. Fog closes to the floor's
  colour between 11.3H and 12.9H. The edition's floor is black; ours follows the theme, since it runs on under the
  shell's sidebar (owner, 2026-12-06: "ensure they follow the theme as well"; below, "the sidebar hovers").
- **The 3D canvas** registers a redraw (`lib/render/canvas-redraw.ts`) so the idle takeover can read a frame.
- **The 2D layer** is a canvas over the 3D one, projected with the same camera every frame, and it fades in with the
  rise. Everything on it is decoration and recedes behind the posts: faint, small, in the theme's ink, and never drawn
  over a tile (each frame it takes the screen box of every tile in view, and leaves out any text that would meet one).
  It draws:
  - rulers along both edges of the ribbon the path lays (path.ts `widthAt`; the sheet's edges on the straight start) at
    28% ink: a tick every 100px of the path and a numbered one every 500, square to the edge, in 10px type at 40%. On
    the straight start the path's arcs are the page's rows, so it is a ruler of rows; past it, a ruler of distance
    along the path, all the way;
  - the page's headings named at the ribbon's start edge in 12px type, out on the floor where there is room and just
    inside the sheet where there is not and no tile is;
  - a label for each block at least 180px wide, on a leader line out and 38.4px up from its far corner, in 18px type
    that perspective scales (left out below 11px, where it could not be read), at most two lines, at most 75% ink, kept
    8px inside the layer, faded at the edges, and left out where it would overlap another label or any tile (its line's
    far half too), so a label never covers post text. Each letter has a halo of the ground behind it, and a label that
    runs across the sheet's edge sits on a plate of the page's ground, so no label is half lost on the floor. Labels
    belong to the straight start and fade as the camera tilts off it;
  - curves plotted on the floor every 700px of the path, 110px out from the ribbon's edge, whose phase φ follows the
    scroll, at 30% ink, with their formula in 15px type that perspective scales.
- **Beside the sheet**, laid along the path by arc (on the straight start, by row) so they keep the same pace whichever
  way it heads: every 2000px on alternate sides 0.145 windows out from the ribbon's edge, a wireframe solid 0.16 windows across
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
  times). The two aims pull apart, and `READ_AT` is where they meet: the body as large as it can be while a 150px post
  still shows two body lines (a higher `READ_AT` gives larger type and one line). Measured in a harness at 1280×800
  beside the sidebar, at rest: 22.5px on the face, 17.4px on screen where the posts are read, five posts at least half
  in view.
- **No slant.** The owner, 2026-12-06, from a desktop at about 2000×1233 on a straight stretch: the near tiles' text
  sheared like italics. A shallow camera through a wide lens made the posts' sides lean in toward the horizon (up to
  23° on a tile in view at −30.2° and 45°). The resting camera looks down at −45° through a 16° lens from farther back
  (`PITCH_WIDE`, `FOV_BENT`, `BENT_BACK`), so the post being read keeps its top edge level and its sides lean out
  evenly from its middle, and no tile's edge in view is more than about 8° off level or upright. Measured at rest after
  the opening drag: at most 6.8° at 1280×800, 4.9° at 1920×1080, 7.1° at 1024×768 and 2.4° on a phone; off the
  straight start see "The path wanders" and "Measured" below.
- **Posts as tiles.** `faceLayout` lays a face out as the page lays a post. The avatar is round at the start edge, two
  body sizes across. Beside it is the author line: the name in bold, then the handle and time in the page's mono, muted,
  a step smaller (`WorldBlock.meta`, read by `postParts` in `collect.ts` from a feed row's `author-name`, its header's
  `t-meta` spans, or the `t-meta` line under the name on "/" (`FeedRow`), and its `t-post`). The handle and the time
  are each wrapped in first-strong isolates, and every string is drawn in the direction of its first strong letter, so
  an Arabic time never reverses a Latin handle. The body sits under the name, at the body size, as many lines as the
  face holds, the last ending in an ellipsis. A post's tile always shows its text (`fitFace`): where the reader's size
  leaves no room under the name for the body's first line, or its first two when the page sets it on two or more
  (`WorldBlock.lines`, counted by `linesOf` in `collect.ts`), that tile's type steps down half a pixel at a time, set
  as usual and then tight (a 1.2 line, less padding), never below the page's own 15px; past that the body is clamped.
  A post's own photo (`WorldBlock.image`,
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

## Owner amendment, 2026-12-06: the feed starts flat, and scrolling bends it

The owner: "i want the feed to start 2d, and smoothly become 3d as the user begins to scroll as loading the initial 3d
causes a jitter", and on the keys: "no dont use those keybinds, except tilde should go to the explore page
automatically". This replaces the spec's Goals line that the feed routes "open in the world on arrival" and that
"`?world` and `~` keep working" (docs/superpowers/specs/2026-12-05-explore-edition-and-feed-world-design.md), and its
"Back, Escape or `~`": arrival opens nothing, no key opens the world, and `~` belongs to Explore (another change binds
it there). No key opens the world; `~` opens Explore over it, which first closes the world without marking the page
flat (`requestWorld('yield')` in `runExploreShortcut`, `lib/shortcuts/registry.ts`; `worldClosed('yield')`), as a
followed link marks nothing, and a feed page is armed again behind Explore. Escape is not bound by the world.

## Owner amendment, 2026-12-06: the path wanders

The owner: "i dont want thr scrolling to only go down, after a while start scrolling from the other cardinal directions
and even diagonally, randomize it as you scroll so no two experiences are the same, ensure that it remains fully
smoothly". Readability comes first: posts never turn and never overlap. The page's tiles are laid on the flat sheet
along a path before it bends (`components/world/path.ts`):

- **A straight start.** From where the world takes the page over, the path runs straight down the page through the
  bend and on for a viewport and a half past it (`start` is the take row plus `BEND_RANGE` plus half a viewport, and
  the first stretch runs one viewport straight, to `turnsAt`), and every tile before the first turn is where the page
  has it. The handoff, its first frame and scrolling back to flat are those of the straight page. Each takeover draws
  the path afresh from there.
- **Headings.** Then each stretch turns to one of the eight directions on screen, the cardinals and the diagonals,
  at most 135 degrees from the last (`MAX_TURN`), never the same again. The draw leans away from where the path has
  been (the centre of everything laid so far), so it rarely corners itself.
- **Stretch lengths.** Each stretch's straight part is 1 to 2.2 viewport heights of arc (`STRETCH_MIN`,
  `STRETCH_MAX`), shorter (0.6) where only that fits and longer (3 or 4.5) to leave a corner. Counted in viewport
  heights, so a portrait phone's stretches are as many screens long as a desktop's.
- **Turns are curves.** A turn's heading follows smootherstep, so curvature eases in from 0 and back out to 0, no
  tighter anywhere than 1.25 of the ribbon's half width (`RADIUS_MIN`, `turnLength`). The tangent always has length
  1, so the camera, which travels one pixel of arc per pixel scrolled, moves at a constant speed through every turn.
- **Tiles never turn.** A tile is the page's blocks whose rows overlap, laid whole (`makeWalk`): it keeps the page's
  own upright, its text level, whatever the path does, and only its place follows the path. Each goes on from the last
  by the shortest step along the direction of travel that clears it by a 24px gap (`GAP`, `clearing`): the two tiles'
  half heights plus the gap down or up the page, a stack; their half widths plus the gap across it, side by side; and
  on a diagonal the half heights plus the gap again, so each post steps down by its own height and sideways by as
  much, a sheared column (174px each way for two 150px posts) that keeps four to seven posts in view. Then it moves on
  along the path 8px at a time until its rectangle clears every tile laid before it by the gap, so in a turn no tile
  ever overlaps another. Scroll moves the camera along the arc, so a
  page row comes to the arc through the tiles' middles (`arcOf`, `rowAt`); load-more, trim and the flat page's place
  on closing are in page rows.
- **Never over itself.** The sheet is a ribbon along the path (`widthAt`: the window's width along the straight
  start, narrowing over a viewport to three quarters of the column). Each point of the path holds the square any tile
  laid there may cover, and a new stretch must clear every earlier one and leave two more short stretches somewhere to
  go (`viable`); headings that would collide are not drawn. Checked across 200 stretches for 50 seeds, and the tiles
  laid along them, tall picture posts included, never overlap.
- **The camera keeps the page's north up.** The camera travels along the path and looks back along it from above, so
  posts come from the side the path heads to and recede the way it came: from below on the straight start, from the
  left or right, from the top, or from a corner. It never leans off the page's north: it turns about its own axis so
  the page's north at the post being read points straight up the screen (`applyCamera`), and only the side the sheet
  recedes to turns with the path (`yaw`, the path's heading averaged over 0.4 windows either side of the posts being
  read, `YAW_SPAN`). Off the straight start it looks down at 68 degrees from 1.07 of its resting distance through a
  55-degree lens (`WANDER_PITCH`, `WANDER_NEAR`, `WANDER_FOV`; on a window 1.1 times as wide as tall, or as tall as
  wide, or more, the lens sees 0.6 as far along the window's longer side as a square window's, from farther back so
  posts read the same size, `LONG_LENS`, and the tiles toward its edges and corners stay within about 8 degrees of
  level), so the world stays 3D: the ground recedes, the slabs
  show their walls and shadows, and posts already read grow smaller toward the far side. It tilts down over a window of
  arc before the path's heading starts to change, eased by arc (`TILT_SPAN`, `calm`), and back once the path heads
  down the page again. Its lens shifts so the post being read stays where the straight page has it (`READ_AT`), moved
  a tenth of the window toward the side posts arrive from as the path heads across the page (`READ_SIDE`), and the
  picture is sheared about that post so the page's x axis there is level too: that post leans 0 degrees either way,
  and posts off to the side lean from perspective by at most about 8 (measured at 1280 by 800: 6.1 at worst, 4.4 in
  95% of frames).
  Its type on screen is 1.03 times the flat page's (the faces' type is drawn for the straight page's foreshortening,
  `faceType`). Measured in a harness at 1280 by 800 with seed 7, at least two posts are in full view in every frame
  and five in the median one; a run across the page keeps two posts side by side in full view, the read one smaller
  as it recedes. A portrait phone shows the column's width as it does on the straight page. Headings' standing
  letters lie down as the camera tilts, so they read from above.
- **The ground stays the world's.** Off the straight start the sheet gives way to the floor (it fades as the camera
  tilts), so there is no ribbon cut against the floor: the posts lie on the themed floor and its grid, whose major
  lines follow the heading, under a soft vignette. The rulers keep marking the ribbon's edges as distance along the
  path, and the plots, wireframe solids and rolling cubes keep coming along the path at the straight start's pace
  (laid by arc, out past the ribbon's edges, clear of the tiles). The labels on leader lines belong to the
  straight start and fade as it tilts.
  A close (Back) from a winding part
  straightens the page round the camera's row as the bend comes undone (`wf`), so its last frame is the flat page
  there.
- **Seeded per visit.** The path is drawn lazily from a seed (`mulberry32`, lib/core/rng), so scrolling back retraces it exactly and
  scrolling on repeats it; the overlay takes a fresh seed for each visit from `crypto.getRandomValues`, held in memory
  only. Tests and the harness take a fixed one.

## Owner amendment, 2026-12-06: phones and tablets

The owner: "ensure the 3d works fully on mobile". This supersedes "never on a window under 1024px" ("What it is",
`worldAvailable`, `asksOnArrival`, "Open in 3D"'s `max-lg:hidden`): the world opens at every width, on the same routes,
by the same arming rule.

- **Who gets it** (`deviceCarries`, `armsOnArrival`, lib/world/where.ts). Every width. These readers stay flat quietly,
  as when building fails: reduced motion and Globe motion Still; no WebGL or a failed context; `navigator.deviceMemory`
  of 2 or less where it is reported; `navigator.connection.saveData`; a `MAX_TEXTURE_SIZE` under 2,048, a face's
  largest side (`worldRenderer` throws `UNFIT`, which is not reported). `?world` and "Open in 3D" are asked for, so memory
  and data saving do not stop them. "Open in 3D" shows at every width, in the column's flow at its top, 44px tall on a
  touch screen, clear of the editions bar and the docked globe.
- **Touch** (WorldOverlay, `touch.ts`). The page scrolls natively until the bend starts. A gesture is undecided until
  the finger has gone 10px (`TAP_SLOP`) from where it went down, so a tap's jitter never takes over; then one finger
  moving the page down takes it over. One that starts up the screen on an armed page is claimed from 4px
  (`CLAIM_SLOP`): its moves are cancelled from there, under every browser's own scroll slop (Android's is about 8dp),
  so the browser never starts a native scroll first, after which no move could be cancelled; nothing is shown until
  10px. A claim asks what showing asks (`claimable`: armed, the touch on the page, and the column's height the one the
  world was built for, `columnFresh`; a stale height starts a rebuild and is not claimed), and only a clearly vertical
  start (more than twice as far up as across) inside no sideways-scrolling rail (`inRail`: an ancestor with
  `overflow-x` auto or scroll that is wider inside than out) is claimed; one that starts down or sideways never is. A
  claimed touch the world then refuses (it turned sideways, or `show` said no) is the hand's (`TouchTakeover`): the
  page scrolls by the finger for the rest of the gesture and flings on release with the same decay (`flingPage`), so
  no gesture is dropped. A claimed touch that ends inside the 10px without a takeover is a tap: its cancelled moves
  may stop the browser's click, so the closest link or button under it is clicked once (`.click()`); this needs a
  check on a real iPhone and Android phone, which the harness's CDP touch cannot stand in for. Once taken over, the
  rest of the gesture drives the bend through the same track and spring as the wheel. A second finger never takes
  over, and a page the reader has pinch-zoomed (`visualViewport.scale` over
  1.01) is never taken over: it scrolls and pans natively, since the world would show a magnified part of itself and
  could not be zoomed out. Once shown, every one-finger gesture that starts on the layer is the world's (the bend,
  then the wandering path) once it has gone 10px, so a tap does not nudge it. A release flings on: its velocity is a least-squares slope over the last 100 ms (none after a 60 ms rest), and it
  decays exponentially with a 325 ms time constant (`FLING_TAU`), stopping under 40 px/s; any new touch, a second
  finger's too, catches it at once, and a touch or a pen that caught it (or the page still gliding) is never a tap, as
  a touch that stops native scrolling's momentum is not; a mouse's click always follows, however recently the wheel or
  a trackpad's inertia moved the page (`pressCaught`). A cancelled touch lets go with no fling. The hand's state (held, the
  velocity, the fling, when input last came) is one object, `Gesture`, which the engine's frame asks to carry a fling
  on and whether a bend stopped inside the fade may settle; while a finger holds the world it never does. A fling or a drag back up through the bend un-bends it and hands back to the flat page at the camera's row,
  like the wheel: the fling is spent at flat (the track never goes below it), so it lands once and never bounces, and
  the rest of a drag that crossed the hand-back scrolls the flat page by hand. A tap is a touch that stayed within
  10px (`TAP_SLOP`) of where it started all the way through and under 500 ms: it follows a tile's link (lift, then
  fade); a drag (even one that comes back to where it started), a long-press or a cancelled touch never taps. The
  frame the world first shows is drawn where the flat page was, however far the finger has gone since. A second finger
  drops the gesture: the browser zooms the flat page as ever, and over the world (`touch-action: none`) a pinch does
  nothing. Of the touch listeners only the move and end ones are not passive (the end's cancels a claimed tap's own
  click, so it is not doubled); the move's is on only while the world is shown or an armed page is ready to take a
  touch (never while the world is being built, so a scroll's start never waits behind building), and it cancels only
  a cancelable event. A takeover clears any text selection on the flat page. A pen that sends touch events
  (Apple Pencil) moves the world through them only, once; the engine moves the world for a pen only where none come. The layer has `overscroll-behavior: none` (no pull-to-refresh or glow), no text selection and no
  callout.
- **iOS Safari and Android Chrome.** On `html.ios-webkit` the layer stays absolute at `--world-top` (no layer fixed
  flush to an edge); Back and the hint keep clear of the safe areas and of the editions bar, which scrolls with the page
  there and may stand over the layer's top (`--world-clear`). The renderer follows the layer and `visualViewport` once
  they have been still for 150 ms on a touch screen, so a toolbar showing or hiding is one resize, not a storm. A
  window that turns (a touch screen's width changes, or any window goes from portrait to landscape or back) hides the
  world at once, puts the flat page at the same post and the same part
  of it (`flatScrollTop` with the posts' new heights), builds the world for the new width, and a reader who was in it
  goes back in on the clock; a second turn while that build is under way builds it again for the newest width first. A
  desktop window resized within its orientation keeps its world, which fits its view to the new size; the flat end of
  the camera frames the layer at its size now and over the column where it is now (`columnLeft`), so the first frame
  and the hand-back still match the page exactly after a resize; a window grown wider than the sheet widens the sheet
  to match. A close or a
  link's departure under way when the window turns, or the context is lost, still finishes (the page is marked, or the
  link followed). `webglcontextlost` hides the world at once with the flat page at the camera's post, quietly, and
  nothing is armed or built until `webglcontextrestored`, which builds it again. The overlay listens for both on the
  canvas for as long as it is mounted, so a context lost between a world's disposal and the next one's renderer (a
  rebuild's first steps) is still restored, and the build stops and starts again once it is. Backgrounded, the loop only pauses;
  coming back to a lost context goes flat.
- **Budgets** (`budget.ts`). The pixel ratio is the device's, at most 2 on a touch screen (1.75 with a mouse), and steps
  down by a quarter, to 1 at the lowest, after 30 frames in a row that were slow, counting again 10 frames after each
  step. A frame is slow when its own work is over 24 ms (the loop's time on the main thread, not the time between
  frames, so a loop held at 30 Hz by a battery saver is not slow), or when the GPU lags (`GpuWatch`): WebGL hands the
  drawing to another thread or process, so a fill-bound phone's loop stays light while its frames come late. With
  `EXT_disjoint_timer_query_webgl2` each frame's drawing is timed on the GPU and read back frames later, a frame over
  24 ms slow; without it a fence after each frame's drawing is checked at the start of the next with a zero timeout,
  never a wait. The verdict has three states, slow, fast or unknown, and unknown neither counts toward the run of slow
  frames nor ends it. A timer reading is slow over 24 ms and fast under, and frames with no reading back yet are
  unknown; the disjoint flag is read every frame and, when set, drops every query in flight as unknown; at most 8
  queries are in flight. A fence the GPU has reached is fast, one still unreached once it is 24 ms old (checked on
  later frames) is slow, and a younger one waits; at most 3 are in flight, the oldest dropped as unknown. So a phone
  drawing at 50 to 55 fps never steps down, and a GPU taking 30 ms a frame does. With neither, only the loop's own
  time counts. A step is made
  at the start of the frame after the one that decided it, before anything is drawn (a resize clears the canvas), and
  the loop never stops at rest on a frame that stepped or with a step to make. The camera's near plane is a tenth of
  its distance (`NEAR_PLANE`), so the long lens's camera, about three times as far back, keeps depth as fine. A face's texture is 2,048 a side; a GPU whose textures are smaller cannot carry the world.
  A touch screen holds 240 blocks and 3 windows behind (600 and 4 with a mouse) and builds in 4 ms slices (8). The
  context, the renderer, the reading of the theme and the layer's size (`measureWorld`) and the world are each made in
  a task of their own, laying the page's rects on the path is the first slice after it (it grows with the page read),
  decoration is made a slice at a time, and the shaders are compiled an object at a time.
- **At rest** (owner, 2026-12-06), on every device: a shown world's loop stops once nothing has moved for a second (no
  input, the camera at its target, no spring, fling, tilt, lift or turn, no bend left inside the fade, and the flat page
  under the layer settled), at any bend: one wheel notch or a short drag leaves it partway, and it rests there too. Over that
  second the decoration's own motion (the floor's pulses, the solids turning and bobbing, the rolling cubes) eases to
  a stop on its own clock, so the stop shows nothing; it is frozen while the loop is stopped. Any input or change (a
  touch, a scroll, a resize, a picture arriving, a block built) wakes the loop from where it stopped, so nothing jumps,
  and the decoration eases back in over half a second. `REST_STOPS` in engine.ts turns this off (the loop runs, and the
  decoration moves, for as long as the world is shown). On the flat page nothing runs at all.
- **Readable on a phone.** A tall window (its aspect from square to 1.8, `tallOf`) looks down more steeply (−50° at
  1.8 and more, from −45°) from a little farther back (1.15 of the resting distance, from 0.85), so the posts are less
  foreshortened and the nearest stays inside the window's width; on a touch screen the faces are set for a 17px body on
  screen where the posts are read (`BODY_TOUCH`, the feed's `.spine-item .t-post`), rounded up. Where a post is nearly
  the window's width (a tall window, or a column over 80% of it) the path never runs straight east or west (path.ts
  `across`), and on a diagonal the view centres the post being read across the window, panning to the next over the gap
  between them (the reading place does not move toward the side, `READ_SIDE`, there). Off the straight start a tall
  window's camera comes in to 0.83 of the wide wandering distance (`WANDER_TALL`), so posts read as large there as on
  the straight start. No sidebar offset under 1024px.
- **Measured** in the harness (headless Chromium, software WebGL, touch sent over CDP) at 390 by 844, 412 by 915, 768
  by 1024 and 1024 by 768, Day and Night: the first frame shown and the last frame of a close are the flat page
  exactly; a fling back up lands on the flat page at the camera's row once (no bounce); a tap follows its post and a
  drag that comes back never taps; nothing runs on the flat page. After a fling settles the loop stops about a second
  (60 frames) after the last movement, the last frames before it differing from it by nothing, and a touch that wakes
  it changes nothing on screen. While wandering the body reads 17.1 to 19px on screen on a phone, 17.3px at the
  median on a tablet upright and 16.8px on one on its side. Once the camera has tilted over, the tiles other than the
  one read slant (an edge off level or upright) at most 5.8° on a phone, 7.6° at 768 by 1024 and 7.3° at 1024 by 768
  (12.4° and 12° through a 55° lens across), and the one read at most 5.4°. At 4x CPU throttle at 390 by 844, a frame's own work takes 11 to 16 ms at the median and 22 to
  66 ms at the 95th percentile on the CPU (runs in this container vary that much). At 1280 by 800 with a mouse: one wheel notch leaves the bend partway and
  the loop stops there 85 frames (1.4 s) later; a click on a post while the page still glides from the wheel follows
  it; after the window is resized, the first frame shown and the frame Back hands back on are the flat page exactly.
- **Open: the post being read on a phone.** The brief asks that it always be wholly in view. Through a turn on a phone
  it is in about 92% of the frames of a fling: on a diagonal posts are about 310px wide and about 280px apart across,
  so while the view pans from one to the next neither fits in a 390px window.
- **Open: the renderer at arrival.** The brief asks that arrival have no task of 50 ms or more at 4x CPU throttle. Three's
  `WebGLRenderer` constructor (its setup of the context's capabilities and state) is one call that cannot be split, and
  measured 46 to 89 ms at 4x at 390 by 844 (about 12 to 15 ms unthrottled). The other pieces of arrival are each in a
  task of their own: making the context 15 to 37 ms, reading the theme and the layer 6 to 9 ms, and each slice of
  building after it under 45 ms. `createWorld` is 36 to 40 ms at 4x, no longer growing with the page (laying its rects
  is the first slice); what remains in it is laying the bend out (about 5 ms) and making the floor, the sheet and their
  materials (10 to 13 ms), which the frame's code shares with the rest, so it stays one task, about 10 ms under 50.

## Owner amendment, 2026-12-06: the sidebar hovers

The owner, with a screenshot of the world at about 2000 by 1233: "make the sidebar in 3D blend in better, keep text
readable still though (maybe make it 'hover' in 3D as well". The shell's sidebar was a flat slab with a hard edge at
`--world-start`, where the floor, grid, rulers and decor stopped dead, and the sky's lines and nodes behind it had
nothing to do with the floor. Now there is one world, and the sidebar hovers over it:

- **One floor.** The layer is mounted in the shell (layer.ts `SHELL`), not the body, and its two canvases run on past
  its start edge, under the sidebar, to the window's edge (world.css: `--world-start` wider, on the right in RTL). The
  camera frames the layer exactly as before (`SW` by `SH`); only the picture is widened onto the whole canvas (`draw` in
  engine.ts premultiplies the projection by `x' = a x + b w` for the render alone), so the posts, the reading place and
  the camera's framing stay beside the sidebar, while the floor and its grid go on under it. The rulers, the labels'
  plates and the decor beside the path keep the sheet's `half`, laid about the column as before, and show under the
  slab only where they already reached. As the page straightens out on a close, the sheet's mesh alone runs on under
  the sidebar (`halfOn`), so the floor never shows there as the slab goes. The 2D layer draws in the layer's view, shifted into
  the wider canvas (`VX`); picking reads the layer's box. A resize follows both boxes (`fit`), and one measure (`reShift`) lays the sheet again for
  the column's new place and the canvas's new run under the sidebar. Under 1024px there is no sidebar: the canvas is
  the layer (`--world-start` is 0), and none of this section applies.
- **The sidebar stands over the layer**: `--z-topbar` over the layer's `--z-dialog` in the shell's one stacking context
  (`.site-shell` isolates). It is raised for as long as the layer is mounted (`.site-shell:has(> .world)`), armed out
  of sight too, so the change of layering never lands on the bend's first frame. For as long, the editions bar shares
  the layer's band and comes first: stacked over the canvas, an opaque bar made Chromium drop the canvas's last rows
  (17px at 1280 by 800). The raised cell is the page's height from the frame's top, so it would lie over the bar's
  start and take its clicks: the cell is `pointer-events: none` and only its words' box (`.site-sidebar__inner`, sticky
  under the bar) takes the pointer (`components/world/__tests__/stacking.test.ts`). The sidebar's and the bar's words,
  links, globe and focus are as they were: only the page's column and margin are `inert`. For as long, the column and
  margin are each a stacking context of their own (`isolation: isolate`), so a fixed layer inside the page (the
  reading ruler, at `--z-topbar`) never paints over the world; dialogs, sheets, toasts and menus are the body's and
  still do.
- **A slab.** While the world is shown the sidebar is a square panel (Editions: panels are square) 6px inside the index's
  cell on either side and at its end, 10px under the bar (the cell itself is `--ed-inset` in from the window past
  1680px, with bare floor between): the ground at 92% (`color-mix`) over the floor, blurred 12px
  (`backdrop-filter`; no gate counts it since Steel's flat rule was retired the same day), with a hairline, and a soft shadow
  thrown on the floor along the tiles' key light (down and to the left, 9.4px by 10.8px at full height, 16px soft) at
  the tiles' shadow's 27% black. The slab is a sticky box of its own before the words (the words' box clips its
  overflow), so the words never move, turn or blur: no perspective is applied. Measured: the index's muted words hold
  4.51:1 in Day over pure black and 5.29:1 in Night over pure white, so in Day and Night no floor, tile or picture
  under the slab takes any word under 4.5:1. A bought theme only promises its muted words 3:1 on its own ground (`lintThemeContrast`,
  lib/themes/tokens.ts); the slab keeps that ground at 92%, so its words read about as they do on that theme's flat
  page, and 4.5:1 is not promised there.
- **It follows the bend.** The engine sets `--world-hover` on the sidebar (`WorldOptions.beside`): the eased bend `e`,
  or the world's fade with no bend (reduced motion, Still), and 0 as a followed link takes the world away; and
  `--world-lift`, how far the shadow has moved out, the same but 1 in Still, where the slab only fades and nothing
  slides. The slab is
  whole by a third of the way (`opacity: min(1, 3 × hover)`) and its shadow's offset follows all of the lift, so the sidebar
  lifts off as the page bends and settles as it unbends, and the floor never shows under the words before the slab is
  there to hold them at 4.5:1 (a slab that faded in with the bend left Day's muted words at 4.0:1 a third of the way). Flat,
  the property is removed: the first frame differs from the flat page only by the world's own dip (measured in the
  harness: at most 8 of 255 anywhere, the same as before this change, 4 under the sidebar), and the hand-back is the
  flat page exactly. No new loop: it is written from the engine's frame.
- **The sidebar's flat decoration goes**: the sky's lines and nodes behind it are under the world's canvas, so they go
  as the layer fades in and come back as it fades out. The globe stays over both, usable.

## Owner amendment, 2026-12-06: posts open over the world

The owner: "opening a post should open it 'over' the feed since going to a new page disables the 3D effect". Until
then a tile's link was followed out of the world (the tile lifted, the world faded, the router went to the post), so
the world was gone and Back found the feed flat. Now, while the world is shown, on every device, a tile whose link is a
post's (`/u/<user>/post/<id>`, `postOf` in `components/world/post-panel.ts`) opens that post in a panel over the world.
The flat page keeps normal navigation, and a tile with any other link is followed out as before.

- **The address is the post's.** There is no `/p/<id>` route, so the panel uses the post's canonical
  `/u/<user>/post/<id>`. Opening writes an entry with the post's own address, so it can be copied and shared,
  and a reload or a shared link opens the post page. The entry is written past the router, with the browser's own
  `pushState`, as Explore's modal writes its entry, and every step across the panel's entries is claimed before the
  router hears it (`lib/explore-pop-guard.ts`, `setWorldPostPopHandler`). Chosen over TanStack Router's route masking
  because a mask moves the router's location: every world route would take a search param, the feed's route would
  match again (its loaders and its windowed lists with it) and the world's host would read a new page. With the
  native entry the router never navigates, so the page under the world, and the world, never unmount, reload or
  rebuild while a post is open. Each entry carries only a fresh router key (so the router never takes it for the page
  under it), the router's index one past the entry under it, its depth and the page under it (`postEntry`). A Back off
  the entries that has not landed in 600 ms is handled as Explore's modal handles it: a link followed then replaces
  the entry still on screen. A navigation the panel did not make (a toast's link) lets the panel go where it is.
- **Closing.** Back, Escape, the panel's close button and a press on the dimmed world outside it close it (the last
  three step back off every entry at once, `close`). The world is then exactly where it was: the same camera, path and
  seed, no opening replayed, and the lifted tile settles back over the 350 ms it rose in (`components/world/lift.ts`).
  Forward onto an entry over the page on screen opens its post again; onto one the world cannot take (it went flat),
  the router loads the post page.
- **Inside the panel** is the post page's own component (`PostDetail`, with its thread, replies, reply field and
  actions). A link to another post replaces the panel's post on an entry of its own, so Back steps back through them
  and Back off the first closes the panel. Every way a post surface opens a post (a card's click, `o`, Enter, a quoted
  original, a comment button) goes through one helper, `usePostNavigate` (components/feed/post-open.tsx), which the
  panel answers by showing the post in place. Deleting the post, or blocking or muting its author, from its menu closes
  the panel off every entry (no page is navigated to), then the feed under the world drops the post or the author's
  posts and the world drops their tiles (`World.drop`). A post that cannot load or render (its chunk failed) shows an
  error inside the panel, with Try again and Close; the world is untouched. Any other link (a profile, a tag, a community) closes the panel first, then
  leaves the world as a tile's link does (its tile still lifted), so the history holds the page and then the link.
- **The panel.** The tile lifts toward the camera as before; the panel rises 24px into place and fades in over 220 ms,
  eased, as the world dims a little behind it (the dialog's scrim at 45% of the ground, not its usual 80%); under
  reduced motion or Globe motion Still it only fades. It is opaque, square and on the page's own ground, in the post
  page's type. From 640px it is a column at the feed's width (648px and its padding) centred in the world, clear of
  the shell's sidebar, 16px under the editions bar and above the window's foot, clear of the side and bottom safe
  areas (a phone or tablet on its side); on a phone it is a full-height sheet
  8px under the editions bar, floated off every edge by the safe areas (and `--vv-follow` on iOS), so nothing is flush
  to the top or bottom edge on `html.ios-webkit`. Only its body scrolls (`WorldPost.tsx`, `world.css`). The sidebar
  raised over the world (`--z-topbar`) stays in view over the scrim on purpose, the shell beside the world as ever: the
  scrim and the panel keep `--z-dialog`, so a dialog over the post still stacks over it, and while a post is open the
  sidebar's words do not take the pointer, so a press there closes the post as any press outside it does. The globe's
  dock stays live on purpose: a press on it closes the post, then the globe opens over the world.
- **The world while open** takes no input: `World.hold` turns away the wheel, touch, keys and pointer (the overlay also
  leaves touches alone, and swallows the click a touch or a pen's tap sends after it opened a post, so it never lands
  in the panel), stops a fling and a glide where the camera is, freezes the decoration where it is, asks for no more posts, and stops the loop
  as soon as the tile has lifted. A window that turns while a post is open is laid out again once it closes.
- **Focus and keys.** The panel is a dialog (`aria-modal`, named "Post by" its author: the tile's title until the
  route's loader names the author), with the dialog primitive's focus trap; focus goes to the panel itself on opening
  and, on closing, to a visually hidden link for the tile it came from, in the world's layer (Enter on it opens the post
  again). Escape is the dialog's alone. Signing in from the panel's reply field returns to the post. `~` inside the panel
  (not in a dialog over it) follows the Explore modal's rules: it asks the world to close
  the post (`requestWorld('explore')`, lib/shortcuts/registry.ts), and once the post's entries are stepped back off the
  world yields and Explore opens over the page.
- **The data** is the post route's: its loader through the router's preload (`preloadRoute`, cached as a hover
  preload is, so the page loads warm later and a reload is the normal page), which gives the author and the post's
  size for the loading shape, and the body and replies `PostDetail` reads, started at once (`prefetchPostDetail`).
  While the post's chunk loads the panel shows the post page's loading shape (`ArrivalSuspense`), never a blank panel.
- **Measured** in the harness (headless Chromium, software WebGL, the post page stood in by a long thread) at 1280 by
  800 with the mouse and at 390 by 844 by touch, Day and Night: the world's frame after Back, and after Escape, differs
  from the frame before the tap by 0 in every channel; its loop stops when the tile has lifted and runs no frame while
  the panel scrolls or the wheel and the page keys are pressed over it; Back from a second post opened inside the panel
  returns to the first, and Back again closes it on the feed's address.

## Scroll bends the page

- **Armed, not open.** A feed page arrives flat (`armsOnArrival`, `lib/world/where.ts`). Once it has painted and gone
  idle, `WorldHost` fetches the world's code and mounts the overlay out of sight (`visibility: hidden`); the overlay
  reads the page (`collectPage`), waits for the next idle moment, makes the renderer, and the engine builds every block,
  uploads every face and compiles the shaders in slices of at most 8 ms while the main thread is idle (`SLICE_MS`,
  `World.ready`, `compileAsync`). Nothing is shown and nothing animates. Making the renderer is the longest piece: on a
  phone at 4x CPU throttle it is over 50 ms ("Open: the renderer at arrival", above).
  If building fails the page stays flat, quietly. A page that changes under an armed world (pictures arriving, a feed's
  first page) is read and built again once it has been still for 400 ms; one that changes while it is being built is
  built again as soon as that build is done; and a first scroll that finds the column's height changed since the
  last read builds it again first and lets that scroll move the flat page. One with nothing to lay out yet waits for
  its column to change. After a load-more the column's height is the world's again, so scrolling back to flat after
  one rebuilds nothing.
- **The reader's first scroll down takes it over**, at the window's place: the wheel or trackpad, Arrow Down, Page
  Down, Space and End (`wheelDown`, `keyScroll` in `layer.ts`), a touch moving the page down, or the scrollbar (which
  opens on the clock where it went). Only on the page itself: never in a field, a dialog, a menu, a box that scrolls on
  its own, or while a modal is open. Scrolling up, and anything else, scrolls the flat page as ever. The rules that
  arm a page (any width, `worldWide`; motion on: not reduced motion, the flyover setting or Globe motion Still) are
  asked again at every first scroll (`armableNow`, `lib/world/open.ts`, where the width rule is written once): a page
  whose motion went off while armed scrolls flat.
- **One track** (`components/world/bend.ts`). Scroll input moves along one track, in px from where the world took
  over: the first `BEND_RANGE` = 500 px bend the page from flat to full (`bendOf`), and the page starts to move over
  the bend's last 40% (`MOVE_FROM`), its speed easing in as the bend eases out, then one for one (`rowOf`). The bend
  follows the track on a critically damped spring (`spring`), which trails a trackpad or finger by about 2/70 s (under
  two frames) and a wheel's notches or a key by about 2/30 s. Scrolling up retraces the track: the page glides back to
  where it was taken, the bend comes undone, and at flat the world is hidden and its loop stops, with the flat page put
  at the camera's place as the two cross (`onNearFlat`, `onFlat`, `flatScrollTop`). Scrolling back to flat marks
  nothing, so scrolling down again bends it again, with nothing to rebuild. A reader who stops inside the fade (its
  first `FADE_TO`, 30px, where the world is a see-through layer of blank tiles over the inert page) is not left
  there: after 250 ms without input (`SETTLE_IDLE_MS`) the bend goes back to flat from under half the fade and on
  to the full bend from there (`settleDelta`).
- **No jump.** The page's scrollbar goes only once the world is shown, and where it took room (a classic scrollbar,
  `data-world-gutter`) its gutter stays (`scrollbar-gutter: stable`), so the column and the shell beside the layer do not
  move. Measured in the harness: the first frame shown differs from the flat page by at most 1 of 255 in any channel,
  the last frame of scrolling back and of Back is the flat page exactly, and the largest change from one frame to the
  next comes in the middle of the bend, where the motion is fastest, never at the handover.
- **Following a link** (a tile whose link is not a post's, which opens over the world instead, or a link in the shell): the clicked tile lifts toward the camera (0.06 window heights
  over 350 ms) as the page it links to comes in under the world, and the world fades out over that page in 320 ms
  (`World.depart`). The host keeps the departing overlay until then, beside the new page's own armed one.

## What it is

- **`?world` in the address, or "Open in 3D"**, opens the world on the clock on any site page. **Back** closes it,
  and so does scrolling back up through the bend. Opened on the clock, the page did not move as it bent, so the bend
  comes undone with the page standing still and the flat page comes back at the row it opened at (`rowOf` with
  `glide` off). No key opens it; `~` opens Explore over it, which first closes it without marking the page flat.
  Never in a full-screen game or app, and at every width (owner amendment below, "phones and tablets"; it supersedes
  "never on a window under 1024px": `worldWide` in `lib/world/open.ts` is the one width rule). Under reduced motion or Globe motion
  Still an explicit opening has no bend: the world fades in over 150 ms, and Back fades it out, and no page is armed.
- **Where it is armed by default** (`lib/world/where.ts`). `isWorldRoute` names the feed-like pages: `/`, `/u/$userid` (a
  profile's own page, not its posts), `/c/$slug`, `/tag/$tag`, `/feeds/$id`, `/lists/$id`, `/news` (the index) and
  `/saves`; a trailing slash does not matter. `armsOnArrival` arms one at any width on a device that can carry it (`deviceCarries`), motion
  is on (not the flyover setting, reduced motion or Globe motion Still), the page has no `q` search and the reader has
  not read that path flat. The owner, 2026-12-05: "the feed like ones should be 3D, back only that page".
- **Back is per page.** Back marks the path flat for the browser session, in the `rmh-world-flat` session key
  (`markFlat`, through `lib/core/persist.ts`), so the page stays flat when the reader returns to it and every other
  path is still armed. Scrolling back to flat and following a link out of the world mark nothing
  (`worldClosed('follow')`), so browser Back from a post returns to the feed flat and armed. "Open in 3D"
  (`components/world/WorldButton.tsx`, on Explore and at the top of every feed page's column, `HomeFeed` and
  `PageLayout`) opens the world on the clock; it clears the path's mark (`clearFlat`) first, so a feed page read flat
  is armed again.
- **Explore** (`/explore`) is not armed, since its landing view is now the edition's page with a web
  (docs/flyover.md), but it keeps its "Open in 3D" button.
- **The world is the page.** `components/world/collect.ts` reads the main column into blocks at their real places:
  each post, picture and paragraph becomes a slab, and each heading becomes letters. A block's face shows its title,
  text and picture (a picture only when its server allows it to be read into a canvas), laid out as a post or a row
  ("Readable first" above). Only a picture with little text in a block under three times as wide as it is tall fills
  the face.
- **Beside the sidebar.** From 1024px the shell shows its left sidebar (`SIDEBAR_SHOWN`, layer.ts); narrower, the layer
  takes the window's full width below the editions bar and the docked globe floats over it. Beside the sidebar, the
  layer starts at the sidebar's inline-end edge and below the editions bar, and fills the rest of the window: no margin
  column, no right rail (owner, 2026-12-06: "we just need a left sidebar tbh"). `WorldOverlay` measures the edge from
  the boxes of `.site-sidebar` and the globe's box over the same cell (`worldStart`, `components/world/layer.ts`), on
  the right in RTL, before the first frame, again once the page's scrollbar has gone, and on every resize, since the
  frame is capped and centred (`--ed-inset`). It sets `--world-start` on the layer, which world.css uses as
  `inset-inline-start`; `--ed-bar` is its top. Its canvases run on by as much under the sidebar, which hovers over the
  floor there ("Owner amendment, 2026-12-06: the sidebar hovers"). On iOS the bar scrolls away with the page, so there the layer is absolute
  at `--world-top` and covers it. The sidebar, the globe and the bar stay usable: only the page's column and margin
  are `inert`, and the layer is a dialog without `aria-modal`. A plain click on a link in them, or on the globe (open,
  it would sit under the world), closes the world as a follow before the router moves (`followsOut`): nothing is
  marked flat, focus stays where it went, and the new page's arrival rule decides whether the world opens there. As
  the click starts the flat page is put at the camera's place and a scroll is reported, so the router's scroll
  restoration keeps it for Back; the world closes once the click is handled, at once when nothing prevented its
  default, or when the router starts the navigation a link's handler asked for (`onBeforeNavigate`). A click whose
  handler only prevented the default, or that opens a new tab, leaves the world open. The engine sizes the world from the layer at opening and places
  the column from the layer's own edge; a resize after that follows the layer's new size in the renderer, the 2D layer,
  the camera's aspect and its flat end (`fit`, `columnLeft`), and pointer picking reads the canvas's own box. A page the world does not own covers its first 7,000px (`MAX_LENGTH` in `collect.ts`, the
  default `maxLength` of `collectPage`); a world route passes `Infinity`, so a feed is read to its end as it loads
  (below).
- **When it cannot start.** A world the reader asked for (`?world`, the button) that cannot start (no WebGL, a
  failed load or build) shows a panel saying so. An armed one steps aside quietly instead, marks nothing, and no page
  is armed again while the page is loaded (`cannotStart` in `WorldHost`, in memory only: a reload tries again). Either way a thrown error is reported (`reportClientError`, `world:start`), except three's own "no
  usable WebGL" errors (`isNoWebGL`), which are expected on such a device; a page with nothing to lay out reports
  nothing.
- **A world chunk that fails never takes the page down.** The arrival rule arms the page only once the world's code
  has arrived (`warmWorld`); a failed fetch (a stale client after a deploy, a reader gone offline) arms nothing and
  sets `cannotStart`. The lazy overlay sits in a `SilentErrorBoundary` (label `world`): when it fails to load or render,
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
  Down and space (0.875H), Home and End all move along the track ("Scroll bends the page"): once the bend is full they
  slide the page, and Home goes back to where the bend is full. The world moves only with a key pressed on its layer
  (Back, the canvas) or on the page's body, never one in the sidebar, the editions bar, a dialog or a field beside it,
  and never twice with the key that took an armed page over (`keyInWorld`, `layer.ts`). At the end, a run-out of `0.7H − min(250, 0.34H)` past the
  last row lets the page settle. A scroll hint ("Swipe to move along the page" on a touch screen) in the layer's top-end corner, over the far end of the sheet where it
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
  - Closing, and scrolling back to flat, abort the pending request (`AbortSignal`), which releases its observer and
    timers; nothing it brings is taken in.
  - Dedupe: a new block is kept only if its `data-feed-post` key (`WorldBlock.key`) is not already held (`newOnly`),
    and `collectPage`'s `seen` set skips an element already collected (by element identity, not position: a
    `VirtualPostList` drops and re-renders rows, so a row that scrolls out and back is a new element for the same
    post).
  - Whole lists: `VirtualPostList` (tags, communities) mounts only the rows in view on the flat page. While
    `html[data-world="open"]` it renders every row in the flow, measured but without `feed-card-cv` (its `rowMode`),
    so the world reads the whole feed and each grow gives it the new rows. An explicit opening reads the page only once
    no `[data-windowed]` list is left in the column (`whenAllRows`, at most 1s). An armed page is read as it is,
    windowed, its rows above the window only estimated (a Back to a deep feed, End or a scrollbar jump while flat
    leaves them unmeasured); once shown, the lists lay every row out at its real height, and in the first frame after
    they have (`settleRows`, from the engine's `onFrame`, at most 1s), before it paints, the window is scrolled by how
    far the row nearest the reader moved, so the flat page under the still see-through layer does not jump, and the
    move is kept (`shift`): rows read later come that much higher, to where the world has their neighbours, and a row
    above the first list row the armed read held is left out (`rebaseRows`, `collect.ts`), so no two read rows land
    on each other. The measured heights keep the windowed list the page returns to on close where the world left it,
    and a change of the column's height in the second after the world goes back to flat is the lists going back to
    their window, not a change to read again.
  The new blocks go to the engine's `World.extend(blocks, length)`, which builds them with `addBlock` (ids continuing the
  page's), moves the page's end, run-out and floor to `length`, and adds decor for the new length.
- **An armed page holds memory before it opens.** Built out of sight, an armed world holds a WebGL context, every
  block's face texture and the compiled shaders for as long as the page stays armed, whether or not the reader ever
  scrolls into it; they go when the overlay unmounts (another page, Back, a world that cannot start).
- **The walk is laid near the camera.** Taking the page over lays the tiles from a window above the take row to 12
  windows past it (`LAY_ABOVE`, `LAY_AHEAD` in `path.ts`), and on as the camera goes, so the path is drawn only that
  far; a take after a long read costs the rows near it, not the whole read. Nothing past what is laid is drawn. Tiles
  added after the last are laid without laying the rest again, and the path finds the stretch at an arc by halving
  (`calm`). At rest the bend's meshes are not laid again: only when the camera, the bend, the rise or the walk changed,
  or for a panel hinging or a tile lifting.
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
| `lib/world/where.ts`                  | Where pages arrive armed (`armsOnArrival`), `?world` (`asksOnArrival`), and the per-page flat memory (`rmh-world-flat`) |
| `components/world/path.ts`            | The wandering path: its stretches, turns and seed, the ribbon's width, and the tiles laid along it |
| `components/world/touch.ts`           | A finger: the tap threshold, the release velocity and the fling (`Velocity`, `Fling`)        |
| `components/world/lift.ts`            | A tapped tile's lift toward the camera, and its settling back when a post over the world closes |
| `components/world/post-panel.ts`      | A post open over the world: its history entries, Back and Forward across them (`createPostPanel`), `postOf` |
| `components/world/WorldPost.tsx`      | The panel: the post page's `PostDetail` in a dialog over the dimmed world, with the route's data |
| `components/world/budget.ts`          | What a device may spend: pixel ratio, texture cap, the window of posts, idle slices, portrait framing |
| `components/world/bend.ts`            | Scroll's one track (`bendOf`, `rowOf`), the bend's spring, the cross-fade and each tile's staggered rise |
| `components/world/more.ts`            | `requestMore` and `newOnly`: ask the flat page for its next page, keep only new posts       |
| `components/world/WorldButton.tsx`    | "Open in 3D": clears the page's flat mark and opens the world                               |
| `lib/world/open.ts`                   | The one request event (`requestWorld`), where the world may open (`worldAvailable`, `worldWide`) and whether an armed page may bend now (`armableNow`) |
| `components/world/WorldHost.tsx`      | In the shell; warms the world (and Explore) when idle; arms feed pages, opens on the event or `?world`; keeps a departing overlay |
| `components/world/WorldOverlay.tsx`   | The layer beside the sidebar: builds out of sight, takes the first scroll down, the canvases, scroll hint, Back; follows links (lazy) |
| `components/world/collect.ts`         | Page → blocks; `postParts` reads a feed row's name, handle and time, and text               |
| `components/world/face.ts`            | A face's type (`faceType`), inset and layout (`faceLayout`): the readability numbers        |
| `components/world/layer.ts`           | Where the layer starts beside the sidebar (`worldStart`), which clicks follow out (`followsOut`), which keys and wheels bend an armed page (`keyScroll`, `wheelDown`), which keys move the shown world (`keyInWorld`) |
| `components/world/page.ts`            | The block and page types                                                                   |
| `components/world/engine.ts`          | The bend, the camera and opening, slabs, letters, floor, decor and the 2D layer (lazy)      |
| `components/world/world.css`          | The layer and its notes, its canvases under the sidebar, and the sidebar's slab over the floor |

## Rules it keeps

- The host is a few lines; the overlay, the engine and three.js are separate chunks. They are fetched once the first
  page is idle, only on a device that can carry the world, with motion on and a connection fit to speculate (`shouldSpeculate`,
  lib/network-quality.ts), and the home page preloads Explore's route (data and chunk, kept good for five minutes)
  at the same time, so the way into Explore never waits on the network (Explore does not open in the world by itself).
  Anywhere else, or on a thin link, they load when the world first opens. An armed page fetches them anyway, once idle.
- The loop runs only while the world is shown and the tab is visible: never while it is armed out of sight, and it
  stops when scrolling brings the page back flat; unmounting disposes the renderer, every geometry, material and
  texture (`lib/__tests__/raf-loop-allowlist.test.ts`).
- The layer is portalled into the shell (`.site-shell`, the body outside one) at the dialog band (`var(--z-dialog)`, `stacking-consistency`, `z-index-literals`).
  The shell isolates, so there 50 orders it only among the shell's own layers (the bar, the raised sidebar, the
  page's column and margin): in the body's order the whole shell, and the world with it, is under every body-level
  layer, menus at `--z-menu` (40) included, though the tokens (tokens-themes.css §5.6) take the dialog band as the
  body's. On iOS it is absolute at
  the scroll position (`--world-top`), not fixed (`ios-edge-contract`); the page's column and margin behind it are
  `inert` (the sidebar and the globe are not) and the reader cannot scroll the page. The world itself scrolls it (`requestMore` to a sentinel, instantly; closing, to the camera's place), so
  on iOS a passive scroll listener keeps `--world-top` at `window.scrollY` while the world is open, and the layer stays
  on screen.
- DPR is clamped (1.75 with a mouse, 2 on touch, stepping down when frames run long: "Budgets" below); a block's face is drawn at up to 2.5× and at most 2,048px a side (less where `MAX_TEXTURE_SIZE` is smaller), with up to 16×
  anisotropic filtering, so text on slabs seen at a slant stays sharp; letters are drawn at twice the page's resolution.
