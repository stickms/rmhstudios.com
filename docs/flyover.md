# Flyover

Flyover is the default way to read the home feed and the site's other long scrolling pages, as shopify.com/editions
reads: the rows stay flat while the reader flies through a graph in depth behind them, with leader lines from the
section index to the panels level with it. Section headings rise into place, gates fly through a constellation between
sections, and the page's name is display type that sinks back as the page moves on. Rows and text move by CSS
scroll-driven animations on `transform` and `opacity`, run by the browser's compositor. The 3D decoration (the sky and a
gate's constellation) is drawn on canvas while you scroll, and never moves at rest.

Rows turned in and out of the depth at the screen's edges until 2026-12-05, when the owner asked for the 3D to be more
like Shopify's ("its still not 'perfect' like the 3d effect isnt like shopifys enough"); Shopify's panels never turn.

Appearance → Motion → "Flyover: On / Off" turns it off. Reduced motion and Globe motion "Still" also turn it off. The
dock button turns it off or back on for the current page view. (`~` did too until 2026-12-05, then opened the page in
3D; since 2026-12-06 it opens [Explore over the page](#explore-over-any-page), and no key opens the world,
[docs/world.md](world.md).)

The flyover was approved by the owner on 2026-12-01 as an amendment to Steel, which has since been retired; the record
is the section "Flyover (owner, 2026-12-01)" in
[the archived Steel plan](archive/2026/plans/2026-11-11-steel-design-implementation.md). What it ships today is in
[design-language.md](design-language.md) section 11. The original Sprint 16 design is in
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
- **What rises.** Stations (`.spine-station`, `data-fly="station"`) and a surface's `h2`/`h3` rise 48px into place
  (`flyover-rise`).
- **The floor.** Rows (a `.spine-item`, an `li`, an `article`, an element marked `data-fly`) lie back below the fold,
  the way shopify.com/editions bends its page into a floor that runs toward a horizon (owner, 2026-12-05: "make it so
  3d we forget whats real and whats fake"). `flyover-floor` turns a row on its top edge, up to -64deg (-50deg on a
  phone) in a 1100px (800px) perspective, pushed back 90px, scaled to 94% and at 55% opacity, while its top travels
  from the window's foot to 70% of its height (`animation-range: cover 0px cover 30vh`). From the fold up a row is flat
  and opaque, so nothing turns while it is read (`testing/e2e/site-rest.mjs` checks the 30% to 70% band). Shopify draws
  its floor with WebGPU, rendering the page into a canvas; this is the same pose in CSS on the compositor.
- **`view(0px)`, never `view()`.** A bare `view()` takes the root's `scroll-padding` (114px at the top) as its inset,
  which would count an element near the top of a page as already leaving at rest.
- **The sky's tiles.** Where the sky canvas does not run (phones, iOS), `.site-main`'s `::before` and `::after`, on a page that has a surface, paint the constellation tiles in
  `public/flyover/` (`node scripts/gen-flyover-sky.mjs` writes them) behind the column. They are as tall as the column
  and move on the root scroll timeline (`scroll(root)`), the far layer at about 30% of the page's speed and the near one
  at about 60%. No markup, no script, and the tiles load as images off the critical path. A background image cannot read
  the theme, so the ink is one grey with its own opacity, which reads on Day and Night.
- **The ground.** Rows stand on `--site-bg` (zero specificity, so a row's hover or selected fill still wins), so the sky
  passes behind them and never behind a line of a row's text.
- **The title.** A flying page's `.page-heading .t-title` is display type (`clamp(44px, 7vw, 104px)`, tight leading and
  tracking), and `flyover-title` sinks and fades it as it leaves the top edge.
- **Explore.** Explore's landing view is the edition's hero (`components/explore/ExploreIndex.tsx`,
  `explore-index.css`): the page's name set sideways up the hero from 1024px (across its top on a phone, sized per
  language), the numbered index and the stat cards, and the map on the edition's navy panel. The flyover does not move
  it: the hero lies flat, as the reference's does, and has no scroll animation of its own. Every hub throws a burst of
  dust (`dustPath` in `lib/explore-index.ts`, 14 spokes to dots, decoration only) in the map's SVG. The flyover's canvas
  does not draw on the map; the web's own canvas (`data-xw-canvas`) is Explore's. With a mouse, where motion is on, the
  map's nodes can be dragged: the web reacts as springs and returns to its layout, and the loop is idle at rest again
  once it has settled.
- **Gates.** `<SpineStation gate>` opens a section with a gate, as shopify.com/editions does between sections: a
  screen-tall passage (86svh, 72svh at 640px and below) before the heading, `aria-hidden` and `display: none` unless the
  section is on a flying page. The reader flies through a constellation in depth, drawn on the gate's canvas (below).
  The section's name, HTML, comes out of the depth as an outline and turns solid as it lands. Explore's Top tab uses
  gates on every section.
- **Canvas.** `components/flyover/canvas/stage.ts` draws two things. The sky (`<canvas class="ed-sky">` in
  `SiteShell`, fixed behind the frame from 1024px; never on iOS, where a fixed full-window layer tints Safari's bars) is
  30 hubs, each throwing 6 to 14 spokes to a hollow square or a dot, with a long line to its nearest hub, in a box 3200
  deep that repeats along the camera's path; the camera flies 0.85px into it per pixel scrolled and orbits slowly, near
  nodes bright and far ones faint. The sky is then cut away behind the page's words: every box in the main column that
  carries text or a picture (headings, paragraphs, list items, panels, the rules primitives, buttons, fields, images),
  the margin's notes and the index's words, each 6px wider all round, so on every page a line stops short of text and
  shows only in the gaps and margins. Over that, from the dot of the current section in the index, leader lines run to
  the nearest bullets within 30% of the window's height of it (at most four, never two on one line), fainter with
  distance: a feed panel's own bullet, or, on any other page, a 5px hollow square the sky draws 14px before the start
  of a rules group or row, a station or an `h1`/`h2`. The main column's boxes are found again only after its DOM
  changes (a MutationObserver marks them stale). A gate's
  constellation is 420 seeded stars, each tied to its two nearest neighbours, that the camera crosses while the gate
  crosses the screen. A component puts `ref={flyCanvas}` (`./canvas/ref.ts`) on a `<canvas data-fly-canvas>`, so markup-only components need
  no hook; the stage loads on the first one. It draws no text, only on the scroll (one frame loop that stops 150 ms after
  the last scroll event, for canvases on screen), in the CSS ink of the canvas, at a DPR clamped to 2. Its
  resolution steps down by a quarter, to half a CSS pixel at least, when two of any twenty frames miss 60 Hz: a GPU stays
  sharp, and the headless software compositor steps down on desktop and holds the 16.7 ms p95.
- **Explore's hero.** From 1024px the hero is the edition's base page: the title runs up the start edge (`.xi-title`,
  `writing-mode: sideways-lr`, sized from the hero's width in `cqw` per language; the page heading's own title stays in
  the outline, visually hidden, while the hero shows), the index and the stat cards are the theme's panels, and the map
  is the edition's navy panel in every theme (the `--xw-*` palette in `explore-index.css`), which re-scopes the
  `--site-*` tokens inside it, so everything there, focus ring included, re-inks itself.
- **Readability first.** Rows never move, and stand on the page's ground or a panel, so the sky passes behind them and
  never behind a line of text. The visual harness checks contrast in Day and Night at 390px and 1280px and in Arabic.

## Explore over any page

`~` opens Explore's landing view as a modal over whatever site page is being read, at every width, and `~` again closes
it (owner, 2026-12-06: "maybe tilde can open an explore 'modal'"). So do Escape, the close button and browser Back.
Closing leaves the reader exactly where they were: the page underneath was never navigated, so its scroll, its focus
(handed back to what had it) and its data are as they were. On `/explore` itself `~` does nothing.

| Part     | Where                                                                                                                                                                                                                                                                                                                                                                                                                                         |
| -------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Key      | `site.explore` in `lib/shortcuts/registry.ts`: global, ignored with Ctrl, Cmd or Alt held, inside another dialog or menu, in full-screen apps, while the router is between pages and while a Back off the modal is on its way. Ignored while typing, except in the modal's own search field (`whileTyping`), where it closes the modal. Pressed while the 3D world is open, it closes the world and opens Explore                             |
| Address  | `lib/explore-modal.ts`. Opening writes a history entry for the same page with `?explore` added, past the router (`History.prototype.pushState`), so the address can be shared and Back closes it. An address that arrives with `?explore` loses it to `lib/explore-pop-guard.ts` (the browser's own `replaceState`, before the router exists or hears the step), and the modal opens over the page once it is on screen: no loader runs again |
| History  | `components/explore/explore-modal-controller.ts`, driven by `ExploreModalHost.tsx` (mounted with the shell's overlays), claims the Back and Forward across that entry through the guard, a listener `app/router.tsx` puts on the window before the router's. Following a link from the modal steps back, then navigates; a Back that never lands within 600 ms has the link replace the modal's entry                                         |
| Contents | `components/explore/ExploreModal.tsx`, a lazy chunk (warmed once the page is idle): the hero (`ExploreIndex`, whose rows lead to `/explore#explore-<hub>`) under a search field that goes to `/explore?q=…`, and an "Open Explore" link. Sections and zoom stay on the page. Until the chunk lands, the host shows the sheet's own box with "Opening Explore" (`explore-modal-frame.css`, which places both)                                  |
| Data     | `GET /api/explore/map` (`exploreMapApi` in `lib/discovery/explore.contract.ts`, `loadExploreIndex` in `lib/explore-index.server.ts`), fetched when the modal opens and kept five minutes (`explore-map-cache.ts`); private, per viewer. No page load asks for it                                                                                                                                                                              |
| Look     | `.surface-overlay` in the reader's theme, the web in its navy. A phone gets a full-height sheet floated off every edge (safe areas, `--vv-follow` at the foot); from 640px a centred sheet up to 1240px wide. The 160 ms fade is off for reduced motion and Still. The scroll lock adds no padding where the root keeps its scrollbar gutter, so the page does not move sideways                                                              |

Why not a search param read by the router: the routes whose `loaderDeps` are their whole search (`/news`, the ladder's
lists) would treat `?explore` as a new match and load again, and every `useSearch()` on the page would re-render.

## Off switches

| Switch                             | How                                                                                                                                                                                     |
| ---------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Setting Off, reduced motion, Still | `lib/prepaint/flyover.ts` stamps `html[data-flyover='off']` before the first paint; `lib/appearance/prefs.ts` keeps it live                                                             |
| This page view                     | The dock button (`toggleFlyoverPage` in `lib/flyover/page-toggle.ts`) stamps `html[data-flyover-page='off']`; a route change clears it. `~` opens Explore instead (below)               |
| Full-screen apps                   | `html.app-route` never flies                                                                                                                                                            |

The page toggle announces itself with a toast (`components/flyover/announce.ts`), loaded on the first toggle.

## Adding a surface

Put `flyover="<kind>"` on the page's `<Spine>`, or `data-flyover-surface="<kind>"` on its list root, in every state the
page renders (the loading skeleton included), so the surface flies from the first paint. The kinds are in
`lib/flyover/types.ts`. The marker tests under `components/feed/__tests__/*-flyover-*.test.tsx` hold the markup.

## Budget

The canvas stage is the only script ("Canvas" above). The keyframes are listed in
`lib/__tests__/keyframes-sanctioned.test.ts` with the reason "scroll timeline". `testing/e2e/site-rest.mjs` checks
three things: the page is at rest under reduced motion, rows in the reading band are flat and opaque, and the scroll frame
p95 at 1280px and at 390px with 4× CPU throttling (asserted under `SITE_REST_STRICT_FRAMES`).
