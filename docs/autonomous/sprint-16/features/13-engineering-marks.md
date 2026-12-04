# 13 — Engineering marks and the inspector

Surface: raised slabs on every flyover surface. Wave 5 (slot A). Namespace `flyover-marks` (keys prefixed `marks-`).
Families `marks`, `inspect`. Depends on 01, 02, 07 (`slabWalls`), 12 (raise).

## User story

As a member flying over the feed, I want the posts to be annotated like parts on an engineering drawing — axis
labels at their corners, an angle arc, a dimension line under each slab — and the post I am reading to open up like an
inspector's view with hatched walls and small tags giving its size and its type, so that the drawing in the margins
reaches into the content itself.

## Requirements elicitation

- **What exists (verified):** 07's `slabCorners` and `slabWalls`; 12's raise per plane (`pose.raise`); the computed
  style of a row's text (family, size, line height, weight) is readable from the DOM; the type scale is the seven `t-*`
  classes (`app/styles/steel-type.css`); `t-meta` is DM Mono 12/1.3 400.
- **Reference (traced):** REF-F27 and E13 (engineering marks on raised slabs: italic x(t), y(t), z(t) labels at slab
  corners, θ angle arcs at a corner, a Δx dimension line with end ticks under a slab's bottom edge, small tick marks, in
  grey ~11.5 px at 0.7 alpha), F32 and E18 (on raised text blocks: side walls with diagonal hatching every 6 px,
  outline, corner dots, small pills reading the block's size W × H in px and, for titles, its type spec — family,
  size/line-height · weight — coloured by the text's ink, dark text on the pill; appearing as the block grows; pills
  only when the block is large enough on screen), F36.
- **Owner decisions:** O-16-6, O-16-7.
- **Decisions:**
  - **Upright, not italic.** The reference's italic x(t) is a convention of maths typesetting; Steel has no italic in
    its seven classes and the analysis recommends none without the owner. Labels are `t-meta` upright DM Mono, which
    still reads as notation (`x(t)`, `y(t)`, `z(t)`, `θ`, `Δx`).
  - **Contrast:** labels `--site-text-muted` at 12 px (passes 4.5:1); marks `--site-border` 1px. No alpha.
  - **Which slabs:** marks on every walled slab (07) within ±1 H of the focus row, at most 8; the inspector on the one
    raised slab (raise ≥ 0.8), at most 2 at once (the reading row and a hovered or focused one).
  - **What the pills say:** `W × H px` (the row's layout size, rounded) and, for a title or heading plane, the type
    spec read from computed style: `DM Sans 28/1.1 · 600` (family's first name, `font-size`/`line-height` ratio,
    `font-weight`). The pill is an SVG rect with a 4 px radius (the Steel small radius as drawing geometry),
    `--site-text` fill and `--site-bg` text: the one ink-filled shape in the drawing, small and rare (two at most).
    Pills appear only when the slab's projected width exceeds 240 px.
  - **Numbers** use `ctx.format.number` (locale digits).

## Functional requirements

- FR-1 `lib/flyover/families/marks.ts` (`minTier` 2): per marked slab, a lying drawing plane on the sheet around its
  footprint with: `x(t)` at the near-start corner with a 12 px axis tick, `y(t)` at the far-start corner, `z(t)` up the
  near-start wall edge, a θ arc (30° sector, 14 px radius) at the near-end corner with the slab's current tilt in
  degrees (`θ 18°`), and a Δx dimension line 10 px below the near edge with end ticks and the width in px at its
  middle; all rise with `cam.rise` and fade in over 120 ms when a slab gains its marks.
- FR-2 `lib/flyover/families/inspect.ts` (`minTier` 2): for the raised slab(s): walls hatched every `HATCH` px on every
  visible side (not only the shaded ones), the top outline, a 3 px dot at each top corner, the size pill above the
  near-start corner and the type pill (titles and headings) below it; grows with `pose.raise`.
- FR-3 `components/flyover/labels-marks.ts`: `marks-size` ("{{w}} × {{h}} px"), `marks-type` ("{{family}}
  {{size}}/{{lh}} · {{weight}}"), `marks-angle` ("θ {{deg}}°"), `marks-width` ("{{w}} px"); the axis names are not
  words and are not translated.
- FR-4 Register under `// s16-13 engineering-marks`; stylesheet `components/flyover/marks.css`.

## Non-functional requirements

- **Never over text:** marks and pills lie on the sheet beside or around the slab's footprint and walls, never on the
  slab's face; a pill that would overlap a neighbouring row's text is dropped (reserved through `ctx.margins` when it
  reaches into a lane, and checked against neighbouring plane rects otherwise).
- **Cost:** ≤ 8 marked slabs, ≤ 2 inspected; created on `layout` and raise changes; settled, nothing per frame.
- **Contrast** as above; no alpha.

## Testing requirements

- Product suite `lib/flyover/__tests__/marks.product.test.ts`: placement for slabs of several sizes, the angle, the
  width label, rise and fade, the cap.
- Product suite `lib/flyover/__tests__/inspect.product.test.ts`: type spec parsing from computed-style strings
  (`"DM Sans", sans-serif`, `28px`, `30.8px`, `600` → `DM Sans 28/1.1 · 600`), pill thresholds, overlap drop.
- Browser (`--case engineering-marks`): a raised post and a raised station on `/`, Day and Night, 390 and 1280, `ar`;
  contrast; never-over-text sampling.

## Acceptance criteria

- [ ] Slabs near the reader carry axis labels, an angle arc and a dimension line.
- [ ] The raised post opens into an inspector view: hatched walls, corner dots, its size and (for headings) its type.
- [ ] Nothing covers text; every label passes 4.5:1.

## Out of scope

Formulas (14), the surface map's exponential plot (15).
