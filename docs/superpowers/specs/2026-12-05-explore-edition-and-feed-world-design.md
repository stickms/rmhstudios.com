# Explore as the edition's web, and the feeds in 3D

Owner, 2026-12-05: "the feed should scroll in '3d' like the explore page, and the explore page should look like the
https://www.shopify.com/editions/fall2026 base page (with all the graphs/webs). basically all the other scrolling pages
should look like what the explore page does now, and the explore page looks like the web/graph." Then: "the feed like
ones should be 3D, back only that page", approach A (below), "make it look like shopify's", and option B for colour
(the page keeps the reader's theme; the web panel is the reference's navy in every theme).

## Intent

Two swaps.

1. **The feeds open in the world.** The 3D world (`components/world/`, `docs/world.md`) currently opens by itself only
   on Explore. It moves to the pages people scroll through, so reading a feed on a wide window is reading it on the bent
   sheet.
2. **Explore becomes the edition's base page.** Instead of opening in the world, Explore's landing view (no query) looks
   like the reference's normal page: a giant vertical title, a numbered section index, stat cards, and a large node-link
   web on a dark navy panel. As you scroll, the web zooms into one section's cluster at a time, and each section's
   items follow.

The reference is the page itself (captured 2026-12-05 at 1440×900; the older teardown is
`docs/autonomous/sprint-16/reference/expo-mode-analysis.md`, especially E20 and E21 for the graphs). Our build copies its
look and mechanics, never its code, fonts, images or words.

## Goals

- On a window 1024px or wider, with motion on, these routes open in the world on arrival: `/` (home feed),
  `/u/$userid` (a profile's own page, not its posts), `/c/$slug`, `/tag/$tag`, `/feeds/$id`, `/lists/$id`, `/news`
  (the index) and `/saves`. `?world` and `~` keep working everywhere they do today.
- **Back is per page.** Pressing Back, Escape or `~` in the world marks that path flat for the rest of the session, so
  it stays flat when the reader comes back to it; every other path still opens in the world. Following a link out of
  the world does not mark anything: browser Back from a post returns to the feed in the world. A page's "Open in 3D"
  button (Explore's `WorldButton`, added to these pages) brings the world back and clears the mark.
- **A feed in the world does not end after the first page.** Near the end of what is loaded, the world has the page
  load its next page and extends the sheet with the new posts, as the flat feed does, until the page has no more.
- **Explore's landing view looks like the reference's base page.** The page, the bar and the site's index keep the
  reader's colour theme (Day, Night or a bought theme), as every page does since the Editions amendment ("keep our color
  themes though"). The web panel is the reference's in every theme: a dark navy panel, blue hub marks, blue hairline
  spokes with the lit cluster's spokes tinted green, white mono labels with a superscript count ("People 24"),
  thumbnails in small outlined boxes, dots for leaves with no picture, and unlabelled "dust" dots on short spokes. The
  giant outlined section titles and the sections' cards are in the theme's ink.
- **Explore scrolls like the reference.** After the hero, each hub has a section: the web (on its navy panel) zooms into
  that hub's cluster with the hub's name as a giant outlined title, then the hub's items follow as cards. The hero's
  numbered index sticks at the start of Explore's column as the page's own rail, with a marker on the current section
  joined to it by a hairline. It sits beside the site's section index, not in its place.
- Every node in the hero web stays a real link in reading order (as `ExploreIndex` is today), so the keyboard and screen
  readers get the same index as a list, and the page renders complete with scripting off (the SVG web stands in for the
  canvas).

## Non-goals

- No 3D web on Explore (approach B below). The world is no longer Explore's default, though `~` still opens it there.
- No change to Explore's search results view, or to its tabs other than Top: a query or another tab shows what it
  shows today.
- No world on phones or narrow windows (< 1024px), as today. On a phone, Explore gets the palette, the hero and the tall
  web, and its sections stack without the zoom (see Constraints, iOS).
- Nothing of the reference's beyond its look and mechanics: no code, fonts, images, copy, store scenes or product props.
- No game at the world's run-out.

## Anti-goals (failures even if it technically works)

- A feed in the world that strands the reader after 15 posts.
- A world that opens on a page the reader already chose to read flat this session.
- An Explore landing that is blank or broken without script, or whose links the keyboard cannot reach.
- Anything that animates at rest: the web's canvas draws only while the page scrolls or the pointer moves over it.
- A slower first paint on Explore or the feeds than today: canvases and the world load off the critical path.

## Constraints

- **Design system.** The site tier follows the "Editions" section of the Steel plan
  (`docs/plans/2026-11-11-steel-design-implementation.md`), whose colours are all mixed from the theme's `--site-*`
  tokens. The web panel's navy, blue and green are the one exception, an owner amendment recorded in that plan beside
  "Editions", scoped to the web panel (the canvas, its SVG fallback and its links). They are named custom properties
  defined once in Explore's stylesheet, with the design gate's exception recorded where the gate reads exceptions, so no
  raw colour appears anywhere else. The hero stays inside the shell's grid (Explore already takes the full width with
  `NoMargin`); the shell's CSS does not change.
- **Motion.** OS reduced motion and Globe motion Still: the world never opens by itself (as today), and Explore's web
  does not zoom; each section shows its cluster still. The canvas loop needs a row in
  `lib/__tests__/raf-loop-allowlist.test.ts` with its stop condition (stops when scrolling and pointer movement stop).
- **iOS.** Nothing new is fixed or sticky flush to the top or bottom edge on `html.ios-webkit`
  (`ios-edge-contract.test.ts`). A sticky full-window canvas behind Explore's sections is wide-window only; on iOS and
  phones the sections carry their own still cluster drawings.
- **Performance.** The world's chunks are already warmed on idle (`WorldHost`). Explore's canvas loads from a ref
  callback off the critical path (as `components/flyover/canvas/stage.ts` does). The world's existing caps (blocks per
  page, face texture size, DPR) bound memory; a long feed keeps memory bounded by disposing slabs far behind the camera
  or capping the blocks held, the builder's choice.
- **Data.** Explore's loader already returns discovery and the laid-out index (`lib/explore-index.ts`,
  `lib/explore-index.server.ts`). Stat cards show real numbers only, from what the loader has or from cheap cached
  counts (`cached()` in `lib/cached.server.ts`). No invented figures.
- **i18n and RTL.** Every new string goes through `t()` with a literal default and `pnpm i18n:extract`. Arabic mirrors
  the layout: the vertical title, the rail and the panel swap sides.

## Approaches

**Explore's web.**

- **A. Full-page 2D web (chosen).** The hero's web is drawn on one 2D canvas over the existing SVG fallback, with real
  DOM links for hubs and leaves. The sections' zoom is the same canvas, sticky behind the sections, with its camera
  (pan and scale) driven by the scroll position. It builds on Explore's current index (the model, the layout, the links)
  and matches the reference's base page, which is 2D.
- **B. A 3D web in three.js** (hubs on stems over ground rings, draggable). The most spectacular, but heavier, and the
  reference keeps that look for its `~` mode, not its base page. Not chosen.
- **C. Restyle the current small web.** The cheapest, but no zoom into each cluster on scroll, which is most of what
  makes the reference's page feel alive. Not chosen.

**The feeds in the world.** One sensible way: widen `WorldHost`'s open-on-arrival rule from Explore to the routes
above, and key the "read flat" memory by path. A per-route opt-in flag on each route was considered and set aside: the
rule is about where the world opens, and it belongs in the one place that opens it.

## Decided

- The routes above, and per-page Back for the session (owner).
- Approach A, in the reference's palette, in both Day and Night (owner).
- My calls, open to change:
  - "Landing view" is Explore with no query on the Top tab. What sits above it today stays, in the same order: the
    page's title, the search field, the tabs, saved searches, "Open in 3D" and the ask box. The page's `<h1>` stays the
    heading; the vertical title is decoration, as `xi-title` is now. On Top, the hub sections replace
    `ExploreRecommendations` and its section gates.
  - The hero, left to right on a wide window: the vertical title, then one column holding the numbered index and three
    stat cards, then the web panel filling the rest. On a phone it stacks: title, index, web (the tall layout), cards.
  - Sections come in the index's order. Each section's cards reuse what Explore already renders for that kind of thing
    (game and app art, people rows with avatar and follower count, communities, tags, books, writing, posts), restyled
    to the palette.
  - The hero web's hub count is the hub's real total where it is cheap (catalog sizes, tag counts), otherwise the number
    of leaves shown.
  - Loading more in the world: each feed marks the control that loads its next page with one attribute
    (`data-world-more`): the infinite-scroll sentinel on home and profiles, the "Load more" button on tags, custom
    feeds, lists and saves. When the camera is within about a window of the end, the world triggers that control
    (scrolls the hidden page to the sentinel, or clicks the button), waits for the column to grow, reads the blocks it
    has not seen before and appends them. "Not seen" is by element identity, not by position, because tags and
    communities render through `VirtualPostList`, which takes rows scrolled past out of the DOM. Communities and news
    load one page today, so in the world they end where the flat page ends.
  - The per-path memory and the route list are one small pure module (which paths open in the world, which are marked
    flat), tested on its own.

## Left to the builder

- Exact sizes, spacing and the palette's values, matched against the reference capture.
- The camera path for the zoom (easing, how much of a section the zoom occupies).
- How the engine appends blocks (an `extend` on the world, or a rebuild of the strip past the old end), and how it
  bounds memory on a long feed.
- Which existing components the sections reuse, and how they are restyled within the scope above.
- Tests: what the repo's testing rules ask for (`docs/testing.md`), plus a check that the per-page memory and the route
  list behave (a small pure function makes this easy).

## Verification

- Day and Night, at 390px and 1280px, and in Arabic, for Explore and for one feed page in the world.
- Explore with scripting off: hero, index and SVG web render, and every link works.
- A feed in the world scrolled past its first page: new posts arrive as slabs and the run-out moves.
- Back on a profile, then visiting another profile: the first stays flat, the second opens in the world.
- `pnpm check:consistency`, the rAF allowlist, the iOS edge contract and the design gate pass.
