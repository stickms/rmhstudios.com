# The globe: how the site is navigated

> Owner, 2026-12-30, with a picture of a plasma tree in a glass ball: that, as the navigation, "fully animated and
> interactive and optimized". It replaces the globe of clear glass (the same day), which had replaced the dark planet
> with its drops and its moon. What stayed is the first wish (2026-12-29): the navigation "avant garde and absolutely
> mesmerizing to use", a globe.

## The idea

One ball of plasma in the page's own colours, with a tree of lightning in it. The core throws a trunk up and roots down,
and every limb ends in a knot of light beside one place's name. Seven more, with no name, end at the glass. There is
nothing else: no icons and no second menu.

- **A limb is a way to a place.** The one of the page on screen burns brightest. The one you point at turns to the
  colour of the page it leads to, thickens, and its knot swells. The names stay where they are, so what you aim at never
  moves.
- **Press it and it strikes.** Light runs down the limb, and while the next page comes the whole ball turns to that
  page's colour ([the passage](epoch.md#the-passage-from-one-page-to-the-next)).
- **It is alive, and it feels a hand.** Where the glass is bare it throws one strong bolt to the pointer, as a plasma
  globe does to a finger.

**On a desktop** the globe is always there, at the window's start edge. A tablet is that wide too, and a finger may go
along the names: the one under it grows, the rows round it make room, and letting go chooses.

**On a phone** it is one ball of 72px above the bottom edge (owner, 2026-12-29), with the menu's two strokes written
dark on its white core. Press it, or pull it up, and that same ball grows until every name stands on it, a crown on
either side of the trunk, while the page dissolves into its own ground. A finger that keeps going slides along the
names, reads the one it is on above itself, and lets go on it: open and go in one stroke. A sideways swipe on the small
ball goes to the section before or after. The account, search, settings and the way out (for a visitor the help) are on
the row at the foot, and the ball's own place holds the way back.

It is useful first. Every place is a plain link with its word, in the same order, one press away on a desktop and two on
a phone, and the names are where they stand in the server's HTML.

## How it is built

| Part                                                             | What it does                                                                                                                                |
| ---------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------- |
| `lib/planet/globe/tree.ts`, `web-rs/crates/ui/src/shell/tree.rs` | The geometry: where each name stands, where its limb leaves the trunk, how a strand runs along it. Written twice, held equal by `tree.json` |
| `lib/planet/globe/still.ts`, `.../shell/still.rs`                | The still tree, as SVG from the same sums. The server sends it: it is what is seen first, and all there is where the light cannot be        |
| `components/shell/globe-nav.css`                                 | The globe's size and place in every window, its colours (`--p-*`), the still ball, the phone's open ball, the row at its foot               |
| `components/shell/site-shell.css`, THE NAMES                     | The rows of the desktop's names                                                                                                             |
| `components/shell/GlobeNav.tsx`, `Sidebar.tsx`                   | The markup in React. `web-rs/crates/ui/src/shell/{globe,sidebar}.rs` draws the same, held equal by the parity test                          |
| `lib/planet/planet.ts`                                           | What a hand or a key means: pointing, opening, the pull, the slide, the way over a page change. It has no loop                              |
| `lib/planet/globe/{light,shaders,worker}.ts`                     | The light, in WebGL, in a worker: `light.ts` moves and draws, `shaders.ts` is what it draws with, `worker.ts` is its clock                  |
| `lib/planet/globe/{pace,colour}.ts`                              | How much of it is drawn when frames come late, and how one colour turns into another: round the wheel, not through grey                     |
| `lib/planet/globe/{pose,engine,ease}.ts`, `lib/planet/inks.ts`   | What the page tells the worker (ends, never frames), the one curve they share, and the colours of this page and of the next                 |
| `lib/planet/gesture.ts`, `keys.ts`, `widget.ts`                  | What a finger or a key means, and the same script for a page drawn by Rust                                                                  |

Everything in the geometry is a share of the ball's half width and half height, so one layout serves the desktop, the
tall ball of a phone and the wide one of a phone on its side. A right-to-left page has the picture mirrored.

### Why it is WebGL now

The glass was a 2D canvas on purpose: a program to compile held Firefox up at every first visit. Two things have
changed. Lightning is a few hundred soft strands laid on each other, which a graphics card does in one pass and a 2D
canvas does stroke by stroke with a blur. And the still tree is in the document, so nothing waits for a program any
more: the light takes over when it is ready, from the same picture. It is WebGL 1, one context for the desktop's ball
and two for a phone's, and the programs are checked without blocking where the browser can say when they are done.

### Why it is smooth

- **On a phone one element moves.** The canvas and the names are inside `.globe-nav__ball`, laid out where it is open,
  and one animation of its `transform` carries both, on the compositor. They cannot part, and a busy page cannot hold
  them up. The worker is told the same curve, and draws the strands as wide as they should look.
- **The ball sets off when the browser shows it.** How long the frame takes in which it opens nobody knows: with a start
  time given ahead, a phone that was slow to paint showed it first at half its size, and after a page change nearly
  home. So the compositor starts it. On the way out the tree opens before its ball has grown, because the small one's
  white core would be a flash at half the size. On the way home the worker is told when the ball left (`ready`), and
  goes by a guess where the page is too busy to say. It joins a movement at any point of it, and one that slept through
  all of it still ends at the end.
- **A desktop's names and their limbs leave together.** They are in two threads and do not share an element, so both get
  one start time, 34 ms ahead.
- **The still tree covers for the light.** It lies over the light and fades out once three frames are on the screen. It
  is what opens while there is no light yet, and what comes back where the light is late.
- **Two canvases.** The small ball's is drawn at a small ball's size. The open one's has its own, made and warmed up
  before the light is shown at all. No canvas changes size while it can be seen, because browsers do not show the frame
  after that in time: a window that is being drawn to another size changes how much of the canvas is used.
- **The colours of a page are known before it comes.** `inks.ts` reads them from the stylesheet for the place that was
  pressed, so the ball and the space turn together.
- **Between pages it does not stop.** The canvases and the worker stay in the document.

### What it costs, and how it gives way

The page's own thread does nothing by the frame: 74 ms of 2 s while a pointer goes over every name, where the glass took
141 ms (Chromium, 2026-12-30). The light is the worker's and the graphics card's. It gives way in this order:

1. Fewer pixels when its frames come late, down to half, and more again when they do not. Late is measured against the
   screen's own beat, so 30 a second on a phone that saves its battery is not late. An opening begins with three
   quarters.
2. Every other frame where the fewest pixels are not few enough, and after 25 s without a hand.
3. Under a page that scrolls the phone's ball holds its light still, and so does a desktop's where frames are dear;
   elsewhere that one draws every other frame meanwhile. Under a dialog both hold still.
4. Where that is still too much it draws only while something is under way, and a minute later tries again.
5. Where that is too much as well, or there is no WebGL in a worker, the still tree stands and the names work as they
   do.
6. In a hidden tab and out of the window nothing is drawn. Under Still it is drawn once when something has changed. If
   the context is lost the still tree is back at once, and the light when the browser gives it back.

Those figures are from a machine without a graphics card, where all of it is drawn by the processor. The cost on a
phone's own chip, and Safari's, have to be measured on a phone.

In bytes: a page carries the column's still tree and the small ball's, about 8 KB more than the page with the glass had.
The open ball's is drawn by the script, and only where the light cannot be.

State is attributes: `data-live` (the script runs), `data-open`, `data-homing` (on its way back), `data-held` (a finger
is on a name), `data-swipe` (which section a swipe would go to) and `data-was` (it came open from the page before) on
`.globe-nav`; `data-named` and `data-headed` on the name a hand is on and on the ones a move goes from and to;
`data-globe` (the light is there), `data-globe-out` (the ball is out) and `data-globe-wide` (its large canvas is on
screen) on `html`.

## Adding a place

- It goes in `SIDEBAR_NAV` in `lib/sidebar-nav.ts` and in `PLACES` in `web-rs/crates/ui/src/nav.rs`, in the same order,
  and in a group of each (`NAV_CLUSTERS`, `SIDEBAR_GROUPS`). Its id goes in `SIDEBAR_NAV_IDS` in `lib/home-widgets.ts`:
  a member's saved sidebar names places by id, so an id never changes.
- The tree has limbs for 16 places (`MOST` in `lib/planet/globe/tree.ts`).
- Its colour comes from its page's set. A place whose address is not a set's name goes in `NEAR` in
  `lib/planet/space/sets.ts`.
- A change to the geometry is written in both `tree` files and both `still` files, and `tree.json` is brought to what
  they give. Nothing writes that file: `lib/planet/__tests__/globe.test.ts` prints what TypeScript gives where it
  differs, and the test in `tree.rs` holds Rust to the same text.

## What it owes

- **Without script** the names stand on the still tree, and the phone's ball is a link to
  [`/sections`](https://rmhstudios.com/sections).
- **Still** (Settings, Motion): nothing travels and nothing flickers. Every press shows its end state.
- **Forced colours**: a plain disc with a border, and the names in the system's colours.
- **Words**: 4.5:1 against the light that is behind them, in Day, Night and every theme. The light dims itself where a
  name stands. Measured on the pixels behind the letters, without their shadow, in Day, Night and seven themes
  (2026-12-30): 10.4:1 at the worst on a desktop, 4.9:1 on a phone in English. In Arabic a name reaches up to its light,
  and for a moment up to 1% of one word was behind 4.5. The current place is told by weight as well as by its light.
- **Hands**: a phone's name has its whole half row, 50px high at 320 by 568, 47 on a phone on its side and 39 where that
  side is only 320px high: twelve names have no more room there. A tablet's rows are 33px at the least. So a finger that
  lands has 44px for the name it is on, reads it larger, and goes on along them from there.
- **Keyboard and readers**: plain links in reading order, and a limb lights for the focus as for a pointer. The phone's
  ball is a button with `aria-expanded`; Tab stays among the names and the row at the foot, Escape closes and gives the
  focus back. The page under an open ball is `aria-hidden` and not `inert`: `inert` made every element of the page be
  styled again in the frame the ball sets off in (24 to 36 ms on Home against 0.3), and the veil and the keys already
  keep a hand and a Tab from it.
- **Safari's bars**: nothing fixed and painted touches the window's top or bottom edge
  (`lib/__tests__/ios-edge-contract.test.ts`).

Checked by `lib/planet/__tests__/`, `components/shell/__tests__/shell.test.tsx`, `testing/e2e/site-rest.mjs`,
`testing/e2e/rust-pages.mjs`, `testing/e2e/page-moves.mjs` and, frame by frame, `testing/e2e/liquid-frames.mjs`.

## References (SR1)

Ideas and observations only. The geometry, the shaders and the pictures are our own, and no asset was added.

- The picture the owner sent, a plasma tree in a glass ball by [Core Concepts](https://coreconcepts.design): one trunk
  with a crown and roots, white heat in the middle and colour at the ends. Not taken: the picture itself, or its layout.
- [Plasma globe](https://en.wikipedia.org/wiki/Plasma_globe): the strands end in small "flowers" at the glass, and a
  finger on it makes one strand brighter. Those are the knots at the names, the limb that lights and the bolt.
- [Plasma: the fourth state](https://scienceinschool.org/article/2016/plasma-fourth-state/), Science in School: near a
  hand the streamers join into one that follows it. So bare glass answers with one bolt and not with several.
- [Shopify Live Globe 2026](https://bfcm.shopify.com/2026), from the Awwwards shelf: a globe as the page's main control
  that is readable because the light on it is sparse and the ball under it dark. Not taken: its map, its look, its game.
