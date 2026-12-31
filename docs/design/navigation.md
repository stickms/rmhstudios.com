# The globe: how the site is navigated

> Owner, 2026-12-30, with a picture of a plasma tree in a glass ball: that, as the navigation, "fully animated and
> interactive and optimized". It replaces the globe of clear glass (the same day), which had replaced the dark planet
> with its drops and its moon. What stayed is the first wish (2026-12-29): the navigation "avant garde and absolutely
> mesmerizing to use", a globe.
>
> Owner, later that day: "i feel like the 'lightning' should be on the left, and clicking the globe on desktop should
> open the full screen lightning globe".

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

**On a desktop** half of the globe is always there, at the window's start edge. Its core burns at the edge itself, as if
the plasma came out of the side of the screen: the trunk runs up and down along the edge and the limbs throw inwards,
each to its knot just before its place's name. The names stand in a bow, as far out as the light throws at that height.
A tablet is that wide too, and a finger may go along the names: the one under it grows, the rows round it make room, and
letting go chooses.

**Press its glass**, anywhere that is not a name, and the ball grows out of the column until it is the window
([the whole site on it](#the-whole-site-on-it)).

**On a phone** it is one ball of 72px above the bottom edge (owner, 2026-12-29), with the menu's two strokes written
dark on its white core. Press it, or pull it up, and that same ball grows until every name stands on it, a crown on
either side of the trunk, while the page dissolves into its own ground. A finger that keeps going slides along the
names, reads the one it is on above itself, and lets go on it: open and go in one stroke. A sideways swipe on the small
ball goes to the section before or after. The account, search, settings and the way out (for a visitor the help) are on
the row at the foot, and the ball's own place holds the way back.

It is useful first. Every place is a plain link with its word, in the same order, one press away on a desktop and two on
a phone, and the names are where they stand in the server's HTML.

## The whole site on it

On a desktop the globe opens as large as the window. It is a round ball a little wider than it, so its edge is seen as
an arc at either side. The core is in the middle, the trunk goes up and the roots down.

- **The places** are on the great limbs, left and right of the trunk in the column's order, as large as their row
  allows: 61px at 1440 by 900. That is what a first look reads.
- **What lies under a place** is one line of small names below its own, each at the end of a bough of its limb: the
  games last played, the library's shelves, the studio's rooms, the services, the ventures. There are as many as fit the
  line at 15px or more, and the ones that matter most come first. The toolbox has a limb here, though it has no name in
  the column. Search, the account, settings and help stand on the roots.
- **A hand.** The limb pointed at is struck, takes its page's colour, and its boughs light with it; the limb itself can
  be pressed as its name can. Bare glass throws a bolt to the pointer, and a press on it closes. The cursor says which
  of the two a press would do, there and on the column's glass.
- **The keys.** Up and down go along one side to the roots, out and in along a limb, and over the trunk. Letters find a
  place (the great names first, then any word in them, whatever its accents) and light the way to it. Enter goes, Escape
  closes, Tab stays inside.
- **A press on a name** strikes its limb, and the ball takes the next page's colour until that page is there. Then it
  goes home to that page's column.

The column's names travel: each leaves its row, crosses the glass to its limb and comes back the same way. What has no
name in the column comes out of the limbs as the ball grows.

`lib/planet/great/` is all of it, and no page carries it. `planet.ts` asks for it on the first sign of a hand: a pointer
on the glass, a finger, the keyboard on the button. By the press the names are laid out, the second canvas has been
drawn on once, and `GET /api/planet/tree` has said what lies under the places, in the reader's language and for this
reader (a member's games, the admin pages, no coin games for one who excluded themselves). Where that is late or fails
the places are there and the rest comes in softly, or not at all.

| Part             | What it does                                                                                                      |
| ---------------- | ----------------------------------------------------------------------------------------------------------------- |
| `layout.ts`      | Where every name, limb and bough is, for any window. TypeScript alone: the server never draws this tree           |
| `walk.ts`        | Where an arrow leads and which place letters mean                                                                 |
| `great.ts`       | The ball that grows, its names and what a hand or a key does to it. It hangs on `<html>`, beside the body         |
| `great.css`      | Its looks, which come with `great.ts` as a sheet of its own                                                       |
| `tree.server.ts` | What lies under each place, with its words. A new small name goes here; every word is one the site has translated |

**How it moves.** One animation of the ball's `transform` carries the light and the names, as on a phone. The column's
ball is narrower than it is tall and the open one is round, so on the way it is a little squeezed, and each great name
has an animation of its own that takes the squeeze out and leads it from its row to its limb. They all begin in one
frame and are the compositor's. The light has the same two ends in its own thread, in shares of the ball, so a knot
stays before its name. Where one globe takes over from the other both stand in the same place with the same picture; the
great one waits there until the column's canvas has its light again.

Because it hangs on `<html>` a page can take another one's place under it and the ball never leaves the screen.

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
and two for a phone's and for a desktop's that has been opened, and the programs are checked without blocking where the
browser can say when they are done.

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

The open desktop globe has a canvas of its own, never more than 2.6 million px. While the ball is on its way all of it
is drawn, and once it stands only the part the window shows. The page's own thread pays 158 ms for the first sign of a
hand (the names are laid out, the canvas made), 141 ms for an opening and 300 ms for a closing, in many pieces with none
over 50 ms, and 2 ms in 1.5 s while it is open and nobody moves (Chromium without a graphics card, 1440 by 900,
2026-12-30). Its code and its sheet are 9.5 KB, what lies under the places 2.9 KB, and both are asked for at the first
sign of a hand. Where the light's second canvas has not had its first picture 260 ms after the press, the ball goes with
the still tree and the light comes in on the way.

State is attributes: `data-live` (the script runs), `data-open`, `data-homing` (on its way back), `data-held` (a finger
is on a name), `data-swipe` (which section a swipe would go to) and `data-was` (it came open from the page before) on
`.globe-nav`; `data-named` and `data-headed` on the name a hand is on and on the ones a move goes from and to;
`data-globe` (the light is there), `data-globe-out` (the ball is out) and `data-globe-wide` (its large canvas is on
screen) on `html`. The great globe has `data-out` (it is on the screen), `data-lit` (its light is there) and
`data-moving` on `.great`, and `data-great` on `html` while the column's own light and names stand back for it.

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

- **Without script** the names stand on the still tree, and the phone's ball and the desktop's glass are a link to
  [`/sections`](https://rmhstudios.com/sections).
- **Still** (Settings, Motion): nothing travels and nothing flickers. Every press shows its end state.
- **Forced colours**: a plain disc with a border, and the names in the system's colours.
- **Words**: 4.5:1 against the light that is behind them, in Day, Night and every theme. The light dims itself where a
  name stands, and along the line of small names under each great one. Measured on the pixels behind the letters,
  without their shadow, in Day, Night and four themes (2026-12-30): 7.7:1 at the worst in the column, 8.1:1 for the
  great names and 6:1 for the small ones, but for a spark that goes by behind one letter for a moment (2.1:1, under
  0.05% of the word). A phone's were measured the same day in seven themes: 4.9:1 at the worst in English. In Arabic a
  name there reaches up to its light, and for a moment up to 1% of one word was behind 4.5. The current place is told by
  weight as well as by its light.
- **Hands**: a phone's name has its whole half row, 50px high at 320 by 568, 47 on a phone on its side and 39 where that
  side is only 320px high: twelve names have no more room there. A tablet's rows are 33px at the least. So a finger that
  lands has 44px for the name it is on, reads it larger, and goes on along them from there.
- **Keyboard and readers**: plain links in reading order, and a limb lights for the focus as for a pointer. The ball is
  a button with `aria-expanded`, on a desktop too, where what it opens is a modal dialog with a list in a list; Tab
  stays among the names and the row at the foot, Escape closes and gives the focus back. The page under an open ball is
  `aria-hidden` and not `inert`: `inert` made every element of the page be styled again in the frame the ball sets off
  in (24 to 36 ms on Home against 0.3), and the veil and the keys already keep a hand and a Tab from it.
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

For the globe as large as the window (three trees and two columns were drawn with the real shader, and the others thrown
away; the last three of these were looked up after that choice, to check it and the keys against):

- [Plasma globe](https://en.wikipedia.org/wiki/Plasma_globe), again: seen from close by, the glass is wider than the
  view and only its sides show. So the open ball is round and a little wider than the window, and not an oval fitted
  into it.
- [Lichtenberg figure](https://en.wikipedia.org/wiki/Lichtenberg_figure): a discharge branches again and again, each
  branch like the whole and thinner. So what lies under a place hangs on boughs of its own limb, and not in a second
  menu.
- [Gielly Green](https://giellygreen.co.uk/), Awwwards: one name as large as its room carries the first look, and the
  menu's sign is two strokes. Not taken: its type, its pictures.
- [Tree view](https://www.w3.org/WAI/ARIA/apg/patterns/treeview/), WAI-ARIA practices: arrows walk a tree and typed
  letters find in it. Not taken: its roles. These are links, and a reader hears a list in a list.
