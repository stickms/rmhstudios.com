# Explore as the edition's web, and the feeds in 3D

Owner, 2026-12-05: "the feed should scroll in '3d' like the explore page, and the explore page should look like the
https://www.shopify.com/editions/fall2026 base page (with all the graphs/webs). basically all the other scrolling pages
should look like what the explore page does now, and the explore page looks like the web/graph." Then: "the feed like
ones should be 3D, back only that page", approach A (below), and "make it look like shopify's".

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
- **Back is per page.** Pressing Back (or Escape, or `~`) in the world on one of those pages keeps that page flat for
  the rest of the session; every other page still opens in the world. A second visit to the same path in the session
  stays flat. The page's own "Open in 3D" button brings it back, as Explore's does now.
- **A feed in the world does not end after the first page.** Near the end of what is loaded, the world has the page
  load its next page and extends the sheet with the new posts, as the flat feed does, until the page has no more.
- **Explore's landing view looks like the reference's base page**, in its palette, in both Day and Night: deep blue page,
  dark navy panel, blue hub marks, blue hairline spokes with the lit cluster's spokes tinted green, mono labels with a
  superscript count ("People 24"), thumbnails in small outlined boxes, dots for leaves with no picture, and unlabelled
  "dust" dots on short spokes.
- **Explore scrolls like the reference.** After the hero, each hub has a section: the web zooms into that hub's cluster
  with the hub's name as a giant outlined title, then the hub's items follow as cards. A sticky rail at the start edge
  lists the sections with a marker on the current one, joined to it by a hairline.
- Every node in the hero web stays a real link in reading order (as `ExploreIndex` is today), so the keyboard and screen
  readers get the same index as a list, and the page renders complete with scripting off (the SVG web stands in for the
  canvas).

## Non-goals

- No 3D web on Explore (approach B below). The world is no longer Explore's default, though `~` still opens it there.
- No change to Explore's search results view: a query shows results in the site's own tokens, as today.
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

- **Design system.** Steel (`docs/plans/2026-11-11-steel-design-implementation.md`) allows only the theme's tokens on
  the site tier. The edition palette is an owner amendment, recorded in that plan as an "Explore edition" section beside
  "Flyover", scoped to the Explore landing view (the components that draw it and their one stylesheet). Its colours are
  named custom properties defined once in that stylesheet, with the design gate's exception recorded where the gate
  reads exceptions, so no raw colour appears anywhere else. Outside that scope every Steel rule holds.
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
  - The search field stays at the top of Explore. Typing a query swaps the landing view for results in site tokens, as
    today.
  - The hero, left to right on a wide window: the vertical title, then one column holding the numbered index and three
    stat cards, then the web panel filling the rest. On a phone it stacks: title, index, web (the tall layout), cards.
  - Sections come in the index's order. Each section's cards reuse what Explore already renders for that kind of thing
    (game and app art, people rows with avatar and follower count, communities, tags, books, writing, posts), restyled
    to the palette.
  - The hero web's hub count is the hub's real total where it is cheap (catalog sizes, tag counts), otherwise the number
    of leaves shown.
  - Loading more in the world: when the camera is within about a window of the end and the page has more, the world
    scrolls the hidden page to its end so the page's own infinite-scroll sentinel fires. It waits for the column to
    grow, reads only the new blocks (those below the old length), and appends them. This works for every feed without
    touching each feed's code. A page with no sentinel simply has no more.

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
