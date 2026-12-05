# Flyover

Flyover is the default way to read the home feed and the site's other long scrolling pages. As a row arrives at the
bottom of the screen it rises out of the depth, steeply turned and small. As it leaves at the top it folds back into the
distance. Behind the column a constellation drifts in two layers at different speeds, and the page's name is display
type that sinks back as the page moves on. Every row that is wholly on screen is flat and fully opaque. Rows and text
move by CSS scroll-driven animations on `transform` and `opacity`, run by the browser's compositor. The 3D decoration (a
gate's constellation, Explore's starbursts) is drawn on canvas while you scroll, and never at rest.

Appearance → Motion → "Flyover: On / Off" turns it off. Reduced motion and Globe motion "Still" also turn it off. `~`
turns it off or back on for the current page view.

The Steel amendments the flyover runs under are in the plan's section "Flyover (owner, 2026-12-01)" in
[the Steel plan](plans/2026-11-11-steel-design-implementation.md). The original Sprint 16 design is in
[`docs/autonomous/sprint-16/`](autonomous/sprint-16/README.md). Its JavaScript engine, with the floor, slabs, rulers,
solids, models, formulas, graphs and the Spine Run game, was replaced on 2026-12-04 by the stylesheet described here. It
cost a 33 ms median and an 83 ms p95 scroll frame on the home feed at 1280px, because it posed 227 layers per frame and
forced layout. The stylesheet holds the 16.7 ms frame budget at the p95.

## How it works

- **The flat page is the truth.** The server renders the ordinary page. A surface's list carries `data-flyover-surface`
  (`<Spine flyover="feed">`, or the attribute by hand). Nothing else is added to the DOM, and layout never changes.
- **One stylesheet.** `components/flyover/flyover.css` is imported by `components/flyover/install.ts`, which the router
  loads (`app/router.tsx`). It is gated by `@supports (animation-timeline: view())` and
  `prefers-reduced-motion: no-preference`. Browsers without scroll-driven animations get the flat page.
- **What turns.** A row is the outermost row-like element inside a surface: a `.spine-item`, an `li`, an `article`, or
  an element marked `data-fly`. A direct child of the surface that holds no row also counts, such as a hero or a
  paragraph of an article. Nothing inside a row turns on its own. A windowed list's outer rows carry the virtualizer's
  inline translate, so its inner `data-fly="row"` box turns instead. Stations (`.spine-station`, `data-fly="station"`)
  and a surface's `h2`/`h3` only rise 48px into place.
- **Two animations, one property.** `flyover-arrive` (fill backwards) runs while the row crosses the bottom edge
  (`entry`), and `flyover-leave` (fill forwards) while it crosses the top edge (`exit`), each capped at `--fly-band`
  (260px, 170px at 640px and below) for a row taller than that. Both write `transform` with the same function list
  (`perspective() translateZ() translateY() rotateX() translateY() scale()`): the middle three hinge the row on the edge
  it shares with its on-screen neighbour, and the recession outside them pulls it toward its own centre, so a turning
  row never draws over a flat one. A row arrives from 64° and 8% opacity and leaves to 74° and 5%.
- **`view(0px)`, never `view()`.** A bare `view()` takes the root's `scroll-padding` (114px at the top) as its inset,
  which would count the rows near the top of a page as already leaving at rest.
- **The sky.** `.site-main`'s `::before` and `::after`, on a page that has a surface, paint the constellation tiles in
  `public/flyover/` (`node scripts/gen-flyover-sky.mjs` writes them) behind the column. They are as tall as the column
  and move on the root scroll timeline (`scroll(root)`), the far layer at about 30% of the page's speed and the near one
  at about 60%. No markup, no script, and the tiles load as images off the critical path. A background image cannot read
  the theme, so the ink is one grey with its own opacity, which reads on Day and Night. Under the Editions look
  (`components/shell/editions.css`) it blends onto the ground with `mix-blend-mode: screen`.
- **The ground.** Rows stand on `--site-bg` (zero specificity, so a row's hover or selected fill still wins), so the sky
  passes behind them and never behind a line of a row's text.
- **The title.** A flying page's `.page-heading .t-title` is display type (`clamp(44px, 7vw, 104px)`, tight leading and
  tracking), and `flyover-title` sinks and fades it as it leaves the top edge.
- **Explore.** Explore's title fills the column (`--fly-title-size` from `components/explore/explore-index.css`: 29cqi
  for every Latin-script title, measured at 3.16 to 3.30 em, with lines for Arabic, Russian and the CJK titles, capped
  at 300px). Its map arrives lying back 42° and straightens as it comes wholly on screen (`xi-arrive`), then dives
  toward the reader as it leaves the top, growing from its bottom edge to 2.2× and fading (`xi-dive`), clipped by the
  index's box so it never widens the page. Every hub throws a burst of dust (`dustPath` in `lib/explore-index.ts`, 26
  spokes to dots, decoration only), Shopify's starbursts in the site's ink.
- **Gates.** `<SpineStation gate>` opens a section with a gate, as shopify.com/editions does between sections: a
  screen-tall passage (86svh, 72svh at 640px and below) before the heading, `aria-hidden` and `display: none` unless the
  section is on a flying page. The reader flies through a constellation in depth, drawn on the gate's canvas (below).
  The section's name, HTML, comes out of the depth as an outline and turns solid as it lands. Explore's Top tab uses
  gates on every section.
- **Canvas.** `components/flyover/canvas/stage.ts` draws two things. A gate's constellation is 420 seeded stars, each
  tied to its two nearest neighbours, that the camera crosses while the gate crosses the screen; near stars are heavy,
  far ones faint, and every ninth is a hub's square. Explore's starbursts are each hub's 30 spokes on a sphere, turning
  in depth with the scroll and lit with their cluster on hover or focus (the map's SVG dust stands in until the canvas
  draws, and without script). A component puts `ref={flyCanvas}` (`./canvas/ref.ts`) on a `<canvas data-fly-canvas>`, so
  markup-only components need no hook; the stage loads on the first one. It draws no text, only on the scroll (one frame
  loop that stops 150 ms after the last scroll event, for canvases on screen), in the CSS ink of the canvas and its
  parent, at a DPR clamped to 2. Its resolution steps down by a quarter, to half a CSS pixel at least, when two of any
  twenty frames miss 60 Hz: a GPU stays sharp, and the headless software compositor, where uploading the gate's canvas
  is the cost, steps down on desktop and holds the 16.7 ms p95.
- **Explore's index.** From 1100px Explore is laid out like Shopify's edition index: the title runs up the left edge
  (`.xi-title`, `writing-mode: sideways-lr`, sized to the column's height in `cqi`; the page heading's own title stays
  in the outline, visually hidden), the index sits in a hairline box, and the map is a deep panel. On Day the panel
  inverts: `.xi` captures both themes' inks with `light-dark()` and `.xi-map` re-scopes the `--site-*` tokens to them,
  so everything inside, focus ring included, re-inks itself.
- **Readability first.** Outside the edges a row is `transform: none` at full opacity, at rest at the top of a page too.
  A post taller than the screen turns only in its first and last `--fly-band`, so it never turns while it is being read.
  The visual harness checks that no text is turned or faded in the middle 60% of the viewport, that no turning row's
  drawn box overhangs its layout box (it overhung by 190px before the recession moved outside the hinge), contrast in
  Day and Night at 390px and 1280px and in Arabic, and that hover underlines and colour changes still hit-test on tilted
  rows.

## Off switches

| Switch                             | How                                                                                                                                                                                     |
| ---------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Setting Off, reduced motion, Still | `lib/prepaint/flyover.ts` stamps `html[data-flyover='off']` before the first paint; `lib/appearance/prefs.ts` keeps it live                                                             |
| This page view                     | `~` (`lib/shortcuts/registry.ts` → `toggleFlyoverPage` in `lib/flyover/page-toggle.ts`) stamps `html[data-flyover-page='off']`; the dock button does the same; a route change clears it |
| Full-screen apps                   | `html.app-route` never flies                                                                                                                                                            |

The page toggle announces itself with a toast (`components/flyover/announce.ts`), loaded on the first toggle.

## Adding a surface

Put `flyover="<kind>"` on the page's `<Spine>`, or `data-flyover-surface="<kind>"` on its list root, in every state the
page renders (the loading skeleton included), so rows tilt from the first paint. The kinds are in
`lib/flyover/types.ts`. The marker tests under `components/feed/__tests__/*-flyover-*.test.tsx` hold the markup.

## Budget

The rows need no script. The canvas stage is the only script ("Canvas" above). The keyframes are listed in
`lib/__tests__/keyframes-sanctioned.test.ts` with the reason "scroll timeline". `testing/e2e/steel-rest.mjs` checks
three things: the page is at rest under reduced motion, rows in the reading band are untransformed, and the scroll frame
p95 at 1280px and at 390px with 4× CPU throttling (asserted under `STEEL_REST_STRICT_FRAMES`).
