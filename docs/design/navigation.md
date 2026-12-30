# The planet: how the site is navigated

> Owner, 2026-12-29: "redesign how we even navigate and the left sidebar as well, make it avant garde and absolutely
> mesmerizing to use, integrate 'liquidity' as well with some form of spherical geometries (e.g. liquid globe, but if it
> were left to 'evolve' for a thousand years of iteration and design)". It replaces the pouring stem, the bulb and the
> chrome globe of Orbit and Meniscus.

> Owner, the same day: "I want the navigation to be even more awe inspiring and unique, even more globe like or
> spherical geometries maybe something 4D? I want hyperspherical geometries and liquidity", with "some realistic glass
> as well". The dark water became glass, with a sphere of four dimensions in it.

> Owner, the same day, with a picture of the open planet on a phone: "I don't like how the icons are black on black
> spheres, also can you make those tendrils in the center sphere come out to connect to each orb? Would look amazing
> ensure the animations are fluid and smooth at all frame rates and that they are 240 fps at least to support high
> refresh rate screens".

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

## The open planet: its own night, and a thread to every place

- **Every place hangs on a thread.** The twelve threads in the ball reach out through the glass, one to each place, in
  the colour they have inside. They flare where they meet a drop, as poured glass does. The middle of each is on a
  spring, so they pull out of the ball as it opens, sway while the ring turns and are drawn in again as it goes home.
  The one to the place you point at takes the accent, with a light that runs along it to the drop. A signed-in reader
  has more than twelve places: past the twelfth, two threads share a colour.
- **On a phone a thread stays off the names.** They are over and under the drops there, so a thread comes from the
  planet's side. On a desktop the names are beside the drops and the threads sweep round like the arms of a galaxy.
- **It is always night out there.** A dark of the page's own hue lies behind the open planet, and every name and mark on
  it is white, on every page and in Day too. White is made by a filter (`brightness(0) invert(1)`) and not by a colour,
  because a browser's dark-mode add-on rewrites colours: that is what turned the marks black (the owner's picture,
  matched with Dark Reader on Day). The filter reads no neighbouring pixel and costs what an opacity does. The ember is
  darkened to where white has 3:1 on it.
- **The night has one level and one clock** (owner, 2026-12-29: "remove the background "flashes" as it opens and
  closes"). What the canvas lays, the veil under it and the window's edges are all written from it in the frame that is
  drawn (`nightfall` in planet.ts). They used to fade each by itself: filmed frame by frame, the page went to its light
  ground before the dark was there, and the strip beside it changed in one step.
- **On iOS** nothing fixed may be painted at the window's edges, so the canvas's night fades out 16px short of them and
  the veil is a sheet on the page itself, as long as it is, that scrolls with it. Past the page is the root's own
  colour, which goes in twelve steps because each one paints the window; on a computer whose scrollbar takes room it
  goes in six, and where nothing is past the page not at all.
- **It goes home spinning down** (owner, the same day: "a closing navigation animation (maybe a spin down?)"). The ring
  turns on the way it was turning, with its drops and its threads, winds in to the ball and runs down while the page is
  already back; the ball turns on in its place for a moment longer. It is worked out from the time that has passed
  (`whirl`, `winding`), so it is the same at 60 and at 240 frames a second, and takes a little over half a second. The
  page under it answers from the first frame.

- **A name goes with its orb** (owner, 2026-12-30: "labels on the left pop in after the animation instead of actually
  following the orbs"). On a desktop the sidebar's own names ride out on their drops until the ones in orbit are up, and
  on the way home they are on their drops from the second frame, white while it is night and in the page's ink after it.
  Nothing takes their place at the end. What stands on no drop (the brand, a group's name, a page's index) is there
  again as the ring winds in.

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
- **Every thread has its colour from where it lies on the sphere**, with the theme's four colours at four corners: gold,
  rose, sea and night blue in Day and Night, and a bought theme's own in that theme (`--planet-dye-1` to `-4`, made
  clear enough for glass). The lit one has the reader's accent. The colour is never the only sign: the ember, the weight
  and the label say it too.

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
| `lib/planet/shader.ts`, `painter.ts`           | The picture: the distance to every drop, blended by a smooth minimum into one outline, and the glass and the hypersphere in it. Then the threads, under the glass and over it                                |
| `lib/planet/stem.ts`, `stem-fit.ts`            | Which rows fit                                                                                                                                                                                               |
| `lib/planet/gesture.ts`, `keys.ts`             | What a finger or a key means                                                                                                                                                                                 |
| `lib/planet/widget.ts`                         | The same script for a page drawn by Rust: named by the bridge and loaded on every such page, one with no other script included                                                                               |

Both editions run the one script, so the navigation cannot differ between a React page and a Rust one. It goes to Rust
when React goes.

### Time, and the next page

- **The water is the same at any frame rate.** A spring's own equation is solved for the length of the frame, not added
  up in steps, so 60, 120, 144, 240 and 360 frames a second show the same movement to a millionth of a pixel (a test
  holds it). What pushes on what is looked at 240 times a second. A slow screen shows fewer pictures of the movement and
  never a slower one. A stall longer than a tenth of a second is not made up for: the water goes on from where it was
  seen. The time between frames is steadied, because Firefox and Safari round it to a millisecond, which shows as a
  tremble (`Beat` in `water.ts`).
- **Between pages drawn by Rust the water never stops** (owner, 2026-12-30: "it needs to be seamless!"). The document
  stays ([page moves](../web-rs.md#page-moves)), and the planet hands its canvas, its compiled programs, the pace it
  found and every drop with its speed to the next page (`Hand` in planet.ts). Nothing is made again.
- **A page that loads whole takes the water over.** On leaving, the page writes every body of water with its speed to
  session storage (`rmh-planet`, good for five seconds), whatever caused the move: a place, a link in a page, Back. The
  next page's first frame is the one this page would have drawn next. Where the planet was ready within 50 ms on the
  last page, the first paint waits for it (`blocking="render"`, `lib/prepaint/planet.ts`). Elsewhere the first paint
  shows the still planet with the ember where it was, and the canvas goes on from there.
- **The page comes first.** Unless the last page's planet was that quick, the canvas starts after this page has been
  shown, and the graphics card's program is compiled beside the page and not in its way. The still planet stands there
  meanwhile and the water waits with it. Drawn in software, the glass's first frame would otherwise have doubled the
  time to the first paint (300 ms to 600 ms, measured in Chromium without a graphics card).
- **It draws at the display's own rate.** `Beat` finds that rate out (up to 360 a second) and hands it to the next page.
  As long as it costs no more than a third of the sharpness, a machine that misses it draws fewer pixels until it keeps
  up; past that, 60 a second is the aim. A phone's browser has the last word: Safari on iPhone gives most pages 60.
- **A frame lays nothing out.** Places move by `translate` and grow by `scale`, a style is written only where it
  changed, and there is one layer a place. The threads are ribbons (40 pieces each) and not worked out for every pixel.
  While the planet is out only the 40px cells its balls and their light reach are drawn, about 45% of a 1440 by 900
  window.
- **Nothing stops the page** (owner, 2026-12-30: "theres still a lot of lag especially when navigating or using the
  liquid elements on firefox"). Firefox was profiled, and these are what held it up:
  - _Another size of canvas._ Every browser stops to make the new surface, up to 24 ms in Firefox. The canvas grows
    once, on the press, and shrinks once everything is at rest (`data-planet-wide`). A machine that falls behind draws
    fewer pixels beside the canvas and has the graphics card stretch them (`share` in painter.ts).
  - _Asking where home is._ The frame was restyled twice to ask it, 20 ms at the press and again at the landing. It is
    where it was last seen.
  - _The compiler._ Firefox cannot say whether a program is compiled (`KHR_parallel_shader_compile`) and waits for it
    when asked. A fence behind the work says so without a wait.
  - _Inherited properties._ `--heat` and `--grow` restyled every line of every icon in the sidebar in every frame. The
    script writes `scale` and `translate` on the two parts that use them, to a tenth of a pixel.
- **It never trails the page.** Safari's toolbar and Android's address bar move the bottom of the window during a
  scroll. The stylesheet alone moves the moon's box and the canvas with it, and the water inside is carried along by
  exactly as much, never by its springs: a spring there drew the globe behind its own button. A page that is held up
  draws an older roll, in the right place.
- **A hand is followed at once.** The moon under a finger has a spring twelve times as stiff, the ring turns with the
  finger one to one and goes on at the speed it was let go.

State is attributes, and the script owns them: `data-live` (it runs) and `data-open` (the menu is open) on `.globe-nav`;
`data-planet-wet` (the canvas draws the water), `data-planet-out` (the planet is away from home) and `data-planet-wide`
(the canvas is the window, until everything is at rest) on `.site-shell__frame`; `data-planet-night` (the page's ground
is dark) on `html`; `data-yield` on a row that gave way.

## What it owes

- **Without WebGL** the drops and the planet are circles drawn by the stylesheet, the planet and the moon in the same
  four glasses, and everything works. Firefox without a display runs this way.
- **Without script** the links stand on the still limb and the moon is a link to
  [`/sections`](https://rmhstudios.com/sections).
- **Still** (Settings, Motion): nothing travels. Every press shows its end state in one frame.
- **Words**: 4.5:1 on the page, on the water and on the planet's night, in Day, Night, every theme and at Explore's dusk
  (`data-dusk`). Without the canvas a name in orbit brings a dark pill of its own. The place on screen has weight and a
  label as well as the ember's colour.
- **Hands and readers**: 36px rows for a fine pointer, 44px for a coarse one, 72px for the phone's globe. The moon is a
  button with `aria-expanded`; the arrow keys go round the orbit, Escape closes and gives focus back. While the menu is
  open the page under it is inert.
- **Safari's bars**: at rest nothing fixed touches the window's top or bottom edge, and the canvas while the planet is
  out stays 16px off both on iOS (`lib/__tests__/ios-edge-contract.test.ts`).
- **Cost**: nothing while nothing moves. The loop stops itself once every spring is at rest and while the tab is hidden;
  only the open planet turns on. A ray takes at most 26 steps in the glass, 16 on a machine that falls behind. In motion
  it is one draw of a strip about 300px wide, or of the window while open (at most 2.4 million pixels), with fewer
  pixels on a machine that falls behind, more again once it keeps up, and one full frame when it comes to rest. A frame
  reads the page's layout once and before it writes. The script is about 17 KB compressed.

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
