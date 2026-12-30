# The globe: how the site is navigated

> Owner, 2026-12-30: "keep iterating the design of the navigation/ globe/ liquiditiy some more it still looks too much
> like it was before". What went: the ball of dark water, the smoked glass, the moon, the drops, the icons, the threads
> and the night behind them. What stayed is the first wish (2026-12-29): the navigation "avant garde and absolutely
> mesmerizing to use", liquid, a globe, of four dimensions.

## The idea

One globe of **clear** glass, in the page's own colour, with the page's own [space](epoch.md) inside. The names of the
places are written on it. There is nothing else: no icons, no column, no menu to open on a desktop.

- **The names are on a sphere.** They grow toward the middle and get smaller toward the poles, along the edge of the
  ball. The place on screen is the largest and heaviest, with an accent drop on the rim beside it.
- **Point at one and it comes to you.** The glass swells under the pointer, the names swell with it as under a lens, and
  the other place's space opens inside the glass, in that place's colour. You see where you are going before you go.
- **Press it and it pours.** The colour in the glass opens over the window from under the hand
  ([the passage](epoch.md#the-passage-from-one-page-to-the-next)).

**On a desktop** the globe is always there, at the window's start edge, most of it past the edge. Its far side is the
end of the navigation column on every page, whatever the window's size.

**On a phone** it is one ball of 72px above the bottom edge, and nothing beside it (owner, 2026-12-29). Press it, or
pull it up, and it grows to nearly the width of the window with every name on it, while the page dissolves into its own
ground. A finger that keeps going slides along the names and lets go on one: open and go in a single stroke. A sideways
swipe on the small ball goes to the section before or after. The account, search and settings are on the row at the
foot, with the way back in the middle.

It is useful first. Every place is a plain link with its word, in the same order, one press away on a desktop and two on
a phone, and the names are where they stand in the server's HTML.

## How it is built

| Part                                                           | What it does                                                                                                                                          |
| -------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------- |
| `components/shell/GlobeNav.tsx`, `Sidebar.tsx`                 | The markup in React. `web-rs/crates/ui/src/shell/{globe,sidebar}.rs` draws the same, held equal by the parity test                                    |
| `lib/planet/globe/lay.ts`, `web-rs/crates/ui/src/shell/lay.rs` | Where each name stands and how large, in the globe's radius (`--y`, `--s`). The server writes it, the script moves it. `lay.json` holds the two equal |
| `components/shell/globe-nav.css`                               | The globe's size and place in every window (`--globe-r`, `--globe-x`, `--globe-y`), the still ball, the phone's open globe and the row at its foot    |
| `components/shell/site-shell.css`, THE NAMES                   | A row of the sidebar at `--y` of the radius, scaled by `--s`                                                                                          |
| `lib/planet/planet.ts`                                         | What a hand or a key means for the names; opening, closing, the pull and the slide. It has no loop                                                    |
| `lib/planet/space/worker.ts`, `globe/glass.ts`                 | The ball: springs for its place, size, skin and what is seen in it, and the drawing                                                                   |
| `lib/planet/gesture.ts`, `keys.ts`                             | What a finger or a key means                                                                                                                          |
| `lib/planet/widget.ts`                                         | The same script for a page drawn by Rust                                                                                                              |

### Why it is smooth

- **Two clocks that nothing on the page can hold up.** A worker draws the ball and the compositor moves the names. The
  page's own thread says where things go and is not needed again until the next hand.
- **They meet to the pixel.** The names move by a transition whose easing is the worker's spring, worked out
  (`lib/planet/spring.ts`), and are asked for in the same frame.
- **A name is one size of type, scaled.** The browser keeps one picture of it, so the swell costs no text drawing and no
  layout. `font-size` never moves.
- **No WebGL.** The glass is a 2D canvas: a program to compile held Firefox up at every first visit, and a page has a
  limited number of contexts. A frame of the desktop globe takes 6 to 8 ms without a graphics card, the small one
  under 2.
- **Between pages it does not stop.** The canvas and the worker stay in the document, and the names on the next page
  start from where the last page's were (`carry` in planet.ts).
- **At rest nothing is drawn.** The worker stops with the last frame.

State is attributes: `data-live` (the script runs) and `data-open` on `.globe-nav`; `data-globe` (the canvas draws the
ball), `data-globe-out` (it is on its way out or out) and `data-globe-wide` (its large canvas is on screen) on `html`.

## What it owes

- **Without script** the names stand on the ball the stylesheet draws, and the phone's globe is a link to
  [`/sections`](https://rmhstudios.com/sections). **Without a worker canvas** the same ball stays and everything works.
- **Still** (Settings, Motion): nothing travels. Every press shows its end state.
- **Words**: 4.5:1 on the glass, in Day, Night, every theme and at Explore's dusk. The current place is told by size and
  weight as well as by the drop.
- **Hands**: a name the pointer is on is never less than its own row, and stays under the pointer while the others give
  way. A finger that lands on a globe the size of a desktop's brings the name under it to 44px before it is let go. The
  phone's globe is 72px.
- **Keyboard and readers**: plain links in reading order; a name that has the focus swells as under a pointer. The
  phone's globe is a button with `aria-expanded`; Tab stays among the names and the row at the foot, Escape closes and
  gives the focus back, and the page under it is inert.
- **Safari's bars**: nothing fixed and painted touches the window's top or bottom edge
  (`lib/__tests__/ios-edge-contract.test.ts`).

Checked by `lib/planet/__tests__/`, `components/shell/__tests__/shell.test.tsx`, `testing/e2e/site-rest.mjs`,
`testing/e2e/rust-pages.mjs`, `testing/e2e/page-moves.mjs` and, frame by frame, `testing/e2e/liquid-frames.mjs`.

## References (SR1)

The sphere and its circles are [the epoch's](epoch.md#references-sr1). For the globe, ideas and measurements only:

- Benjamin Bederson's fisheye menus (UIST 2000; known work, not opened for this): a long list whose entries near the
  pointer are large and the rest still there. Changed: the entry under the pointer stays under it, which his did not.
- [luma.gl's glass material](https://luma.gl/docs/api-reference/experimental/glass-material): what glass owes, a bend, a
  dimming with depth and an edge that turns to a mirror. Drawn here as three gradients and a rim.
