# 05 — The grid floor, its bands and its pulses

Surface: every flyover surface (the sheet under and beside the content). Wave 2 (slot B). No strings (no namespace).
Families `ribbon`, `grid`, `bands`, `pulses`, `holes` in `lib/flyover/families/`. Depends on 01 and 02.

## User story

As a member flying over the feed, I want the page to rest on a drawn floor — a fine grid that runs out to the edges of
the screen, bends with the page and curls up with its wall, with quiet pulses of light running away from me along it —
so that the content sits in a world rather than in a void.

## Requirements elicitation

- **What exists (verified):** 01's `ctx.plane({ layer: 'floor' | 'under', kind: 'svg', rect, pose })`, the window
  (`WINDOW_ABOVE`, `WINDOW_BELOW`), `bands` from stations and `[data-fly-band]`, ink tokens (`ink.border`,
  `ink.muted`, `ink.text`, `ink.bg`, `ink.subtle`), the ambient clock and gating; 02's `planeMatrix` and `ribbonAt`.
- **Reference (traced):** REF-F14 (64 segments over the window), F16 (fog 11.3 H → 12.9 H, a pool of light under the
  reader), F17 (the grid: 6 major columns across the page width, 10 minor per major, diagonals through major
  crossings, lines fade where closer than ~6 px, following the bend), F18 (pulses on about half the major columns,
  bright head and 300 px fading tail, ~495 px/s each at its own seeded speed and phase, running up the page away from
  the camera; off under reduced motion), F19 (section colour bands under the content, changing at the midpoint
  between sections), F29's holes (E29, funnels in the grid for the game); E1 (the void), E2, E3, E4 (the strip), E5.
- **Owner decisions:** O-16-6 (hairline ink, `--site-*` tokens), O-16-4 (ambient motion while active and visible;
  R1: prefer hairlines to light and shadow), O-16-7 (parity or better).
- **Decisions:**
  - **The strip is 64 tiles.** `ribbon` draws the sheet under the reading column as `SEGMENTS` `div` tiles in the
    `under` layer, each `--site-bg`, each posed by `planeMatrix` at its own anchor, with the strip's two edges as 1px
    `--site-border` rules (the reference's strip edges). Content rows sit on them; between rows the sheet shows.
  - **The spine bends** (V-19): while active the spine's own flat line (`.spine::before`) is hidden by 01's sheet, and
    each strip tile carries its segment of the spine: a 1px `--site-border` line at the spine's inline offset (measured
    with `ctx.measure` from each `.spine` in the main column: its box's start edge + 4 px, from its top + 6 px to its
    bottom, mirrored in RTL as `spine.css` is), so the site's one structural signature runs down the bent sheet and
    into the wall with the posts hanging on it.
  - **The grid is SVG tiles on the floor** across the whole visible sheet width (to where the projected sheet meets the
    viewport edges, which in the far field is well beyond the document's width — plan §Margins, V-17), one tile per segment
    row, lines in `--site-border` (minor), `--site-text-muted` (major, at 1.5 px), diagonals in `--site-border`; minor
    lines are dropped where their projected spacing falls under `GRID_MIN_SPACING` (6 px).
  - **Fog becomes ink steps** (F16 adapted, P-6): within 11.3 H of the camera along the sheet, majors are
    `--site-text-muted`; from 11.3 H to 12.9 H they step to `--site-border`; beyond, only majors remain. The **pool**
    under the reader: the grid inside ±0.35 H of the focus row draws majors in `--site-text` at 1px and minors at
    `--site-text-muted` (engraved light), so the reading area is the best-lit.
  - **Bands** (F19 adapted): each band (a station's run, 06's time bands) tints the strip's tiles alternately
    `--site-bg` and `--site-bg-subtle` (`tone` 0/1) and starts with a full-width 1px `--site-text-muted` rule across
    the sheet; a bought theme's tokens colour them. The boundary is at the midpoint between the last row of one band and
    the first of the next.
  - **Pulses** (F18): on `floor(GRID_MAJORS / 2)` of the major columns (chosen by a seeded hash of the surface path), an
    SVG line segment with a `--site-text` 2px head fading in four steps to `--site-border` over `PULSE_TAIL` (300 px) —
    four strokes, not a gradient (B2) — moving up the sheet at `PULSE_SPEED` ±15 % per column, with a seeded phase. They
    move only on the ambient clock (01), so they stop with ambient.
  - **Holes** (E29, for 22): `holes.open(y, radius)` deepens the sheet into a funnel at document row `y`, centred on the
    strip (where the bead rolls): an `svg` plane in the `under` layer, **above** the strip's tiles (which would
    otherwise hide anything drawn on the floor beneath them), filled `--site-bg-subtle` inside the rim, with rings of
    decreasing radius and the strip's grid continuation bending down into it (validation V-12); nothing calls it but
    the game.

## Functional requirements

- FR-1 `lib/flyover/families/ribbon.ts` (`minTier` 0): the strip's tiles and edge rules, and the spine's segment on
  each tile (V-19); rebuilt on `layout`, posed every
  frame with `cam.fade` driving their edge rules' appearance during the lift.
- FR-2 `lib/flyover/families/grid.ts` (`minTier` 1): tiles across the sheet's width, majors aligned to the strip's
  width / `GRID_MAJORS`, minors and diagonals, the spacing cull, the ink steps and the pool; redrawn on `layout`, on a
  tier change and when the focus moves more than 0.1 H (the pool), never per frame otherwise.
- FR-3 `lib/flyover/families/bands.ts` (`minTier` 0): tones and band rules from `FrameContext.bands`.
- FR-4 `lib/flyover/families/pulses.ts` (`minTier` 1, `ambient: true`): as above; returns `true` from `frame` while
  ambient runs.
- FR-5 `lib/flyover/families/holes.ts` (`minTier` 1): a family whose `mount` publishes its API with
  `ctx.share('holes', api)` — `api: { open(y: number, r: number): void; close(y: number): void; closeAll(): void }`
  (the type exported from the module as `HolesApi`) — so 22 reaches the mounted instance through the frozen contract
  (`ctx.read<HolesApi>('holes')`) rather than a module-level handle; `unmount` closes every hole and shares
  `undefined`. The funnel is drawn in `under` after the ribbon tiles, so it is visible on the strip (a product test
  asserts its plane is in `under` and created after the tiles, and that the API is shared on mount and withdrawn on
  unmount; V-22).
- FR-6 `components/flyover/grid-floor.css`: the tile and line classes (`.fly-tile`, `.fly-grid line`), stroke widths,
  `vector-effect: non-scaling-stroke` so hairlines stay 1px under projection.
- FR-7 Register each family under `// s16-05 grid-floor` in `families/index.ts`.

## Non-functional requirements

- **Hairlines stay hairlines:** every line is 1px on screen (non-scaling stroke) except majors in the pool (1px ink)
  and the band rules (1px); a test reads the SVG.
- **Ink only:** colours only from `ctx`'s ink (no literal colour in the source; oxlint's `local/no-raw-palette-color` passes).
- **Cost:** the grid redraws ≤ 3 times a second while scrolling (pool updates) and never at rest; ≤ 64 floor tiles and
  ≤ 64 strip tiles exist at once.
- **Pulses:** at `AMBIENT_HZ`, only while ambient is permitted; nothing moves at rest after the idle timeout.
- **Contrast:** the band tone pair keeps every text pair on the strip at 4.5:1 (both tokens are page grounds already).

## Testing requirements

- Product suite `lib/flyover/__tests__/grid.product.test.ts`: major and minor placement for strip widths 343, 640 and
  1152; the spacing cull; ink steps by distance; the pool's extent.
- Product suite `lib/flyover/__tests__/bands.product.test.ts`: midpoints, tones alternate, a single band, none.
- Product suite `lib/flyover/__tests__/pulses.product.test.ts`: seeded columns and speeds are stable per path; the four
  tail strokes' colours step to the border token; no movement with the ambient clock frozen.
- Browser (`--case grid-floor`, `/?flyover=on`): screenshots settled at the top and at 3000 px, Day and Night, 390 and
  1280, `ar`, plus a bought theme; the rest probe after the idle timeout (no frames); frame times while pulses run
  (p95 ≤ 16.7 ms at 1280).

## Acceptance criteria

- [ ] The content rests on a strip whose edges are ruled, on a grid that reaches the screen's edges and follows the
      bend into the wall.
- [ ] The reading area is the best-lit part of the floor; distance fades the grid in token steps.
- [ ] Pulses run up the floor while the reader is engaged and stop after the idle timeout.
- [ ] Bands change tone at each station and carry a rule across the floor.

## Out of scope

Slab walls and footprints (07), rulers and names on the edges (08), the game's use of holes (22).
