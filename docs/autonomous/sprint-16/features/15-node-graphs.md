# 15 — Node graphs over the stations, and the map at the top

Surface: every flyover surface's band starts and its head. Wave 5 (slot C). Namespace `flyover-marks` (keys prefixed
`graphs-`). Families `graphs`, `map`. Depends on 01, 02, 05, 06 (bands, time bands), 08 (labels' direction rule).

## User story

As a member flying over the feed, I want each section of the page to have a small network hovering over its start —
who posted in it, joined to the section's name — that I can pull and let spring back, and at the top of the page a map
of what the page holds — posts, games, articles — laid out in 3D with its pieces on the ground, so that the page shows
its own structure as I fly over it.

## Requirements elicitation

- **What exists (verified):** `FrameContext.bands` (06's time bands on `/`, stations elsewhere) with labels; each row
  plane's `meta.label` (author) and kind; a feed item's kind is its category (`feedKickerLabel` in
  `components/feed/kicker-labels.ts` translates categories in the `feed` namespace); 01's hit regions (`grab`/`pointer`,
  drag, swallow-the-click); the ambient clock; `geometry.project` for billboarded 3D.
- **Reference (traced):** REF-F34 and E20 (each section a node-link graph — a hub square and 8–12 dots joined by
  hairlines — hovering over the section start, casting a shadow; the hub carries a label pill; nodes can be dragged and
  spring back with stiffness 150, damping 8.5, kick 1.5 on hover; a trail of particles flows to hubs), F35 and E21 (the
  hero's network re-laid in 3D: hubs as squares on stems over ground rings, thumbnails as small cards, labels in mono;
  draggable; nodes cluster by section), F27's hero half (an exponential curve with numbered nodes 01–11 and curve
  labels 2ˣ, 3ˣ, eˣ), F36, E22.
- **Owner decisions:** O-16-6, O-16-7, O-16-4.
- **Decisions:**
  - **Station graphs:** over each band start in the window (at most 3), a hub — an 8 px square outline in
    `--site-text` — carrying the band's name in a `t-meta` label (no pill fill: a 1px outline rect, `--site-text`
    text), and one dot per distinct author in the band (up to 12; 3 px, `--site-text-muted`), placed on a seeded circle
    packing and joined to the hub by hairlines; the graph floats `0.08 H` above the sheet, its footprint hatched below
    (no shadow). Authors are named only by hovering a dot (a `t-meta` label appears; their display name, the same text
    the callouts show).
  - **Interaction:** a dot is a hit region (`pointer` cursor); dragging it pulls it (and its hairline) and releasing
    springs it back (`GRAPH_STIFFNESS` 150, `GRAPH_DAMPING` 8.5); hovering kicks it (`GRAPH_KICK` 1.5); a dot clicked
    without a drag scrolls the page to that author's first post in the band (a real, useful action: the graph is a
    table of contents). Particle trails: 4 dots per graph travel the hairlines toward the hub on the ambient clock.
  - **The map** heads the surface (above its first row, in the space of the head plane's margins and the sheet under
    the tab strip): hubs are the kinds of item loaded (posts, games, apps, articles, studies — labels from
    `feedKickerLabel`), each a 10 px square on a 24 px stem over a ground ring whose radius grows with the count;
    items are dots around their hub, those with a picture shown as a 20 × 14 px thumbnail card (the post's first image
    at its smallest variant, `loading="lazy"`, `alt=""`, inside the drawing plane); hubs cluster around a centre with a
    gentle spring drift on the ambient clock; hubs and items are draggable like the station graphs.
  - **The exponential plot** lies on the sheet beside the map: `y = eˣ` with `2ˣ` and `3ˣ` for comparison (hairlines,
    the curve names in `t-meta`), and on the `eˣ` curve the nodes `01`–`11`, each tied by a hairline to the first eleven
    rows of the page in order — the page's own first posts, numbered along an exponential.

## Functional requirements

- FR-1 `lib/flyover/families/graphs.ts` (`minTier` 2, `ambient: true`): station graphs as above; billboarded drawing
  planes (SVG) posed at the band start; hit regions per dot; springs on the physics channel; trails on ambient.
- FR-2 `lib/flyover/families/map.ts` (`minTier` 2, `ambient: true`): the map and the exponential plot, built on
  `layout` from the planes' kinds and media; thumbnails only for items whose row already shows a picture (no new image
  request beyond the variant the row would use; `data-saver` honoured: no thumbnails).
- FR-3 Click-to-scroll: a dot or item click (no drag) calls `scrollIntoView({ block: 'center' })` on the row (smooth
  only if 19's glide is active; otherwise instant), and focuses nothing (the reader is pointing, not tabbing).
- FR-4 `components/flyover/labels-graphs.ts`: `graphs-map-title` ("On this page"), the curve names are symbols and not
  translated; kind labels reuse `feedKickerLabel` (the `feed` namespace).
- FR-5 Register under `// s16-15 node-graphs`; stylesheet `components/flyover/graphs.css`; authors' names drawn with
  the same direction handling as 08's callouts (the direction of the first strong character, proven in this feature's
  product test; `lib/flyover/families/graphs.ts` is outside `user-text-direction.test.ts`'s `components/**/*.tsx` scan
  and is **not** listed in `USER_TEXT_RENDERERS`, V-14).
- FR-6 Hit regions over the strip (the station graphs' dots) rely on 01's **content wins** rule (V-20): over a row the
  row keeps the pointer; a dot is draggable where it lies over a station, the sheet between rows or a lane.

## Non-functional requirements

- **Privacy:** only what the page already shows (author names of visible posts, kinds, pictures the rows display);
  nothing is fetched.
- **Cost:** ≤ 3 station graphs and one map in the window; ≤ 60 nodes total; springs run only while moving; trails at
  `AMBIENT_HZ` only while ambient runs.
- **Hit regions never cover text;** a drag swallows its click (01).
- **Ink only;** thumbnails are the page's own images at their own colours (pictures are pictures, R3).

## Testing requirements

- Product suite `lib/flyover/__tests__/graphs.product.test.ts`: authors per band (distinct, capped), seeded packing is
  stable, spring settles, kick bound, trail positions; click-versus-drag.
- Product suite `lib/flyover/__tests__/map.product.test.ts`: hubs from kinds, ring radius by count, the 01–11 tie
  order, data-saver drops thumbnails.
- Browser (`--case node-graphs`): `/` at the top (the map and plot) and at band starts, Day and Night, 390 and 1280,
  `ar`; drag a node and release (springs back); click a node (scrolls to the post); rest after the idle timeout.

## Acceptance criteria

- [ ] Each section start has a small draggable graph of who posted in it, with its name on the hub.
- [ ] The top of the page carries a 3D map of what the page holds and an exponential plot numbering its first posts.
- [ ] Clicking a node takes the reader to that post.

## Out of scope

The game's eating of nodes: 15 publishes its nodes' document positions with `ctx.share('nodes', …)` on every
`layout`, and 22 reads them with `ctx.read('nodes')`.
