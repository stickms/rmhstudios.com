# 10 — Headings stand up

Surface: every flyover surface's titles, stations and band starts. Wave 4 (slot A). Namespace `flyover-marks` (keys
prefixed `headings-`). Family `headings`. Depends on 01, 02, 04, 05 (bands), 06 (time bands).

## User story

As a member flying over the feed, I want each section's name — "Today", "Yesterday", a thread's "Replies", an
article's chapter heads — to stand up off the floor as big extruded letters drawn in ink, settling into place as they
arrive, leaning toward my pointer and rippling when I tap the floor, so that the sections of the page are landmarks I
fly past.

## Requirements elicitation

- **What exists (verified):** `SpineStation` (`components/ui/spine.tsx`) renders a real `h2.spine-station.t-label`;
  `PageLayout` renders the page `h1.t-title` in `[data-slot='page-header']`; 06 derives time bands with labels; 01's
  discovery gives `station`, `title` and `heading` planes and `bands`; `cam.rise` (04).
- **Reference (traced):** REF-F21 and E7: section titles re-set from tessellated font outlines as extruded 3D letters
  with grey sides, raised 34 px and stood up to 90°, floating 60 px, casting a shadow; the DOM text under them is
  transparent; they spin and settle with a spring on arrival, lean toward the pointer, and a click on the strip sends a
  wave through the letters.
- **Owner decisions:** O-16-6, O-16-7, O-16-4 (springs and ambient within the flyover).
- **Decisions:**
  - **Ink extrusion, not lit solids** (R2: chrome only in three places; white lit letters would read as chrome): the
    standing word is the heading's text set in the page's sans at `t-title` weight 600, scaled to 0.8 of the strip
    width at most, its front face solid `--site-text`, its depth drawn as `EXTRUDE_LAYERS` (6) stroked copies stepping
    back 2 px each in `--site-text-muted` (1px `-webkit-text-stroke`, transparent fill), joined at the corners by the
    near layer's outline — a wireframe extrusion, in the margin style. Its footprint on the sheet is a hatched
    rectangle (07's pattern) instead of a shadow.
  - **The DOM heading stays readable and stays put.** The reference blanks the DOM text and redraws it; we do not: the
    real heading remains in its row, flat on the sheet like any text (accessible, selectable, translated), and the
    standing word is a decorative copy (`aria-hidden`) standing above its place at `TITLE_FLOAT` (60 px), lifted
    `TITLE_LIFT` (34 px) and stood up to 90° × `cam.rise`. So nothing about the heading's semantics changes.
  - **Never over what is being read** (V-21): a standing word is in the `margin` layer, above every face, and stands
    up over the farther rows behind its band start, as in the reference. It may cover rows that have been read, never
    the row at the reading line or the row before it: when its projected box would meet the projected text box of
    either, it lies down (stand eases to 0 over 160 ms, the word then lying flat on the sheet before the band's first
    row) and stands again once it clears. On a phone (390 px) a word stands only in the far field (beyond 1 H above the
    focus row) and lies flat nearer.
  - **Which headings stand:** band starts (time bands, stations), the page's `h1` when it is visible (on `/` it is
    `lg:sr-only`, so on desktop the band words do the job), article `h2`s (26). At most 6 standing words in the window.
  - **Motion:** arrival — when a word enters the window it spins from −90° about its vertical axis to 0 with a spring
    (stiffness 170, damping 18; the reference's settle), on the physics channel; pointer lean — within 0.4 H of the
    pointer the word yaws up to 8° toward it (eased, 160 ms); wave — a click on the sheet (not on content, not on a
    drawing) sends a travelling sine through the letters' lift (amplitude 10 px, 600 ms); idle — none (no ambient spin).
- **Text shaping:** the copy is DOM text in a `div` plane (not canvas glyph outlines), so every script the page
  renders (Arabic joined right to left, CJK, emoji) stands up correctly; letters for the wave are split by
  `Intl.Segmenter` graphemes, and in scripts where splitting would break shaping (Arabic, Devanagari) the word waves as
  one piece.

## Functional requirements

- FR-1 `lib/flyover/families/headings.ts` (`minTier` 1; tier 0 keeps the flat DOM heading only): for each standing
  candidate in the window, a `div` drawing plane in `margin` (stand π/2 × rise, lift, float) holding the face and the
  six depth layers; a lying hatched footprint plane in `under`; reuse on `layout`.
- FR-2 Band words take their text from `Band.label` (06's labels, already translated); station and heading words
  copy the DOM text (`textContent`, trimmed, ≤ 40 graphemes, ellipsised beyond).
- FR-3 The arrival spring, the pointer lean (`ctx.on('pointer', …)`, 01's one pointer listener; no region) and the
  wave on `ctx.on('sheet-click', …)` (01 raises it for a click that hit no content and no drawing region).
- FR-4 `components/flyover/headings.css`: the stroke layers, `dir="auto"` on the copy, the page fonts by custom
  property.
- FR-5 Register under `// s16-10 standing-headings`.

## Non-functional requirements

- **Semantics unchanged:** the heading outline (`h1`, `h2`) of every surface is identical On and Off (the a11y snapshot);
  the copies are `aria-hidden` and unselectable (`user-select: none`).
- **Never over the reading rows:** in the browser case, at 20 scroll offsets on `/` at 1280 and 390, no standing
  word's pixels fall inside the text box of the row at the reading line or the row before it (V-21).
- **Legibility:** the standing word's front face is `--site-text` on whatever is behind it (the floor, `--site-bg`),
  ≥ 4.5:1; its height at the reading row is ≥ 28 px on screen at 1280 and ≥ 20 px at 390.
- **Cost:** ≤ 6 words, ≤ 7 layers each; the spring and lean run only while moving; at rest nothing is pending.
- **Ink only**; no `text-shadow` (the extrusion is strokes).

## Testing requirements

- Product suite `lib/flyover/__tests__/headings.product.test.ts`: candidate selection and the cap, grapheme split and
  the no-split scripts, the spring settles (energy below 1e-3 within 1.2 s), the lean bound, the wave's reach.
- Render test `components/flyover/__tests__/headings-copy.test.ts`: a copy is `aria-hidden`, `dir="auto"`, never
  includes nested interactive elements.
- Browser (`--case standing-headings`): `/` at band boundaries ("Today", "Yesterday"), a thread page's "Replies" once 20
  merges (skipped before), Day and Night, 390 and 1280, `ar` (Arabic band words stand up joined); arrival frames; a
  click on the floor waves the nearest word; rest after the idle timeout.

## Acceptance criteria

- [ ] Section names stand up off the floor as ink letters with a drawn extrusion and a hatched footprint.
- [ ] They settle with a spring as they arrive, lean toward the pointer and ripple on a tap of the floor.
- [ ] The real headings are untouched for readers and assistive technology.

## Out of scope

Article heading choice beyond `h2` (26), the inspector's type spec pills (13).
