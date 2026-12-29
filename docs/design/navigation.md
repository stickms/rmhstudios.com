# The planet: how the site is navigated

> Owner, 2026-12-29: "redesign how we even navigate and the left sidebar as well, make it avant garde and absolutely
> mesmerizing to use, integrate 'liquidity' as well with some form of spherical geometries (e.g. liquid globe, but if it
> were left to 'evolve' for a thousand years of iteration and design)". It replaces the pouring stem, the bulb and the
> chrome globe of Orbit and Meniscus.

> Owner, the same day: "I want the navigation to be even more awe inspiring and unique, even more globe like or
> spherical geometries maybe something 4D? I want hyperspherical geometries and liquidity", with "some realistic glass
> as well". The dark water became glass, with a sphere of four dimensions in it.

## The idea

There is no menu beside a globe any more. **The navigation is the globe**, seen from close by: one liquid ball of smoked
glass, and every place on the site is a drop of it.

- **Desktop.** The planet's limb rises along the window's start edge and the places ride on it, so the list is a curve.
  The water swells toward the pointer, and the drop under it swells with it. The place on screen is the **ember**, the
  one drop in the signal colour. Press another place and the ember runs along the limb to it.
- **The moon** hangs under the places. Press it and the planet rolls out to the middle of the window with every place in
  orbit round it; the name of the place you point at is written across the planet. Press it, the ground or Escape and it
  goes home.
- **Phone.** One globe above the bottom edge and nothing beside it (owner, 2026-12-29: "The mobile nav should just have
  the one globe at the bottom and also ensure it follows scrolling properly without lagging"). Press it, or pull it up,
  and the planet comes out with every place; a swipe across it steps to the section before or after. It rolls with the
  page as the page is scrolled, one way and the other, and comes to rest with it.
- **A short window or a long index.** Places give way from the last one up, and each one goes into the moon. A "More"
  row stands where they were and opens the planet, which always has all of them. Feed and the place on screen stay.

It is useful first. Every place has its word beside it at rest, takes one press as before, and is in the same order. The
liquid is what those links stand on, never something to wait for or to find them behind.

## The hypersphere in the glass

In the ball turns a sphere of four dimensions. What is seen is Hopf's picture of it: twelve circles, every two of them
linked, that fill the sphere between them. Each is a thread of stained glass and stands for a place on the site; **the
lit one is the place on screen**. It goes out and another takes the light when you go somewhere.

- **It turns in the fourth dimension.** A ball of glass can only roll. This one also turns through itself: threads
  swell, open out through the skin and come back in on the other side. Scrolling turns it, a press gives it a push that
  runs out, and the open planet turns on for as long as you are choosing (not on a machine that falls behind, and not
  under Still).
- **It is on the phone's one globe, on the moon and on the open planet.** The limb is too close to show whole threads:
  there you see the tori they lie on, one inside the other, as ropes of glass sweeping round the edge.
- **Every thread has its colour from where it lies on the sphere**: gold, rose, sea and night blue at four corners. The
  lit one has the reader's accent. The colour is never the only sign: the ember, the weight and the label say it too.

**The glass is worked out, not filtered.** `backdrop-filter` with a bend works in one browser only, and no canvas may
read the page. So a ray is bent into the ball and out of it by glass's own index, the page's colour is dimmed by the
length of glass it crossed (Beer and Lambert's law), the edge turns to a mirror by Schlick's formula and shows a window,
and the light the ball gathers falls on the page beside it. The same in Chromium, Firefox and Safari.
`lib/planet/shader.ts` says how each step is done.

## How it is built

The links are plain links in the server's HTML, and the stylesheet alone puts them in their places. The script moves
what is already there.

| Part                                           | What it does                                                                                                                                                                                                 |
| ---------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| `components/shell/GlobeNav.tsx`, `Sidebar.tsx` | The markup in React. `web-rs/crates/ui/src/shell/{globe,sidebar}.rs` draws the same, held equal by the parity test                                                                                           |
| `components/shell/site-shell.css`, THE LIMB    | The sidebar's rows on the circle: a float with `shape-outside: circle()` that the lines of links flow round. Rows stay ordinary boxes, so nothing between the float and a link may be a flex, a grid or clip |
| `components/shell/globe-nav.css`               | The planet, its moon, the places in orbit and the veil, all at rest and in every state. The circle's three numbers (`--planet-r`, `--planet-reach`, `--planet-y`) are here and both sheets use them          |
| `lib/planet/planet.ts`                         | The driver: where every drop is heading, the pointer and the keyboard, opening and closing, and the loop                                                                                                     |
| `lib/planet/water.ts`                          | The drops' springs and the skin, a string of points that carries a wave along the limb                                                                                                                       |
| `lib/planet/shader.ts`, `painter.ts`           | The picture: the distance to every drop, blended by a smooth minimum into one outline, and the glass and the hypersphere in it. One triangle, one draw                                                       |
| `lib/planet/stem.ts`, `stem-fit.ts`            | Which rows fit                                                                                                                                                                                               |
| `lib/planet/gesture.ts`, `keys.ts`             | What a finger or a key means                                                                                                                                                                                 |
| `lib/planet/widget.ts`                         | The same script for a page drawn by Rust: named by the bridge and loaded on every such page, one with no other script included                                                                               |

Both editions run the one script, so the navigation cannot differ between a React page and a Rust one. It goes to Rust
when React goes.

### Time, and the next page

- **The water is the same at any frame rate.** A frame is stepped in pieces of at most 1/120 s, so a slow screen shows
  fewer pictures of the same movement and never a slower one. A stall longer than a tenth of a second is not made up
  for: the water goes on from where it was seen. The time between frames is steadied, because Firefox and Safari round
  it to a millisecond, which shows as a tremble (`Beat` in `water.ts`).
- **A page that loads whole takes the water over.** On leaving, the page writes every body of water with its speed to
  session storage (`rmh-planet`, good for five seconds), whatever caused the move: a place, a link in a page, Back. The
  next page's first frame is the one this page would have drawn next. Where the planet was ready within 50 ms on the
  last page, the first paint waits for it (`blocking="render"`, `lib/prepaint/planet.ts`). Elsewhere the first paint
  shows the still planet with the ember where it was, and the canvas goes on from there.
- **The page comes first.** Unless the last page's planet was that quick, the canvas starts after this page has been
  shown, and the graphics card's program is compiled beside the page and not in its way. The still planet stands there
  meanwhile and the water waits with it. Drawn in software, the glass's first frame would otherwise have doubled the
  time to the first paint (300 ms to 600 ms, measured in Chromium without a graphics card).
- **It never trails the page.** Safari's toolbar and Android's address bar move the bottom of the window during a
  scroll. The stylesheet alone moves the moon's box and the canvas with it, and the water inside is carried along by
  exactly as much, never by its springs: a spring there drew the globe behind its own button. A page that is held up
  draws an older roll, in the right place.
- **A hand is followed at once.** The moon under a finger has a spring twelve times as stiff, the ring turns with the
  finger one to one and goes on at the speed it was let go.

State is attributes, and the script owns them: `data-live` (it runs) and `data-open` (the menu is open) on `.globe-nav`;
`data-planet-wet` (the canvas draws the water) and `data-planet-out` (the planet is away from home) on
`.site-shell__frame`; `data-yield` on a row that gave way.

## What it owes

- **Without WebGL** the drops and the planet are circles drawn by the stylesheet, the planet and the moon in the same
  four glasses, and everything works. Firefox without a display runs this way.
- **Without script** the links stand on the still limb and the moon is a link to
  [`/sections`](https://rmhstudios.com/sections).
- **Still** (Settings, Motion): nothing travels. Every press shows its end state in one frame.
- **Words**: 4.5:1 on the page, on the water and on the veil, in Day, Night, every theme and at Explore's dusk
  (`data-dusk`). The place on screen has weight and a label as well as the ember's colour.
- **Hands and readers**: 36px rows for a fine pointer, 44px for a coarse one, 72px for the phone's globe. The moon is a
  button with `aria-expanded`; the arrow keys go round the orbit, Escape closes and gives focus back. While the menu is
  open the page under it is inert.
- **Safari's bars**: at rest nothing fixed touches the window's top or bottom edge, and the canvas while the planet is
  out stays 16px off both on iOS (`lib/__tests__/ios-edge-contract.test.ts`).
- **Cost**: nothing while nothing moves. The loop stops itself once every spring is at rest and while the tab is hidden;
  only the open planet turns on. A ray takes at most 26 steps in the glass, 16 on a machine that falls behind. In motion
  it is one draw of a strip about 300px wide, or of the window while open (at most 2.4 million pixels), with fewer
  pixels on a machine that falls behind, more again once it keeps up, and one full frame when it comes to rest. A frame
  reads the page's layout once and before it writes. The script is about 14 KB compressed.

Checked by `components/shell/__tests__/shell.test.tsx`, `lib/planet/__tests__/`, `testing/e2e/site-rest.mjs`,
`testing/e2e/rust-pages.mjs` and, frame by frame, `testing/e2e/liquid-frames.mjs`.

## References (SR1)

For the glass and the hypersphere (2026-12-29), read in search results and not opened in full:

- [The Hopf fibration](https://en.wikipedia.org/wiki/Hopf_fibration): took the picture, a stereographic projection in
  which every fibre is a circle and every two are linked.
- [luma.gl's glass material](https://luma.gl/docs/api-reference/experimental/glass-material): took the list of what
  glass owes: a bend on the way in and on the way out, Beer and Lambert's dimming, Schlick's edge.
- [Screen-space refraction, GameDev.net](https://gamedev.net/shaderlab/52-screen-space-refraction/): not taken. It bends
  a picture of what is behind, which a page does not give to a canvas.

For the planet:

Ideas and measurements only; the shader, the springs and the layout are our own.

- [Yichen Xie's portfolio](https://yichenxie.com/) and
  [his account of it on Codrops](https://tympanus.net/codrops/2026/10/06/yichen-xie-portfolio/): took one full-window
  triangle in which up to 32 shapes are one surface by a smooth minimum, and a pixel-density cap of two. Not taken: its
  glass, its drifting at rest.
- [Codrops, underwater navigation](https://tympanus.net/codrops/?p=39952): took the menu's items as things floating in a
  medium that reacts to the hand. Not taken: the distortion of the words, which cost their legibility.
- [Metaballs and WebGL, Jamie Wong](https://jamie-wong.com/2016/07/06/metaballs-and-webgl): took the drops as an array
  of centre and radius read by every pixel.
- Shopify's Live Globe 2026 and Multiuser Fluid (both on Awwwards, looked at in their previews only): took a planet as
  the whole of a screen's furniture, and water that answers a pointer with a wave.
