# 07 — Posts rise into slabs

Surface: every flyover surface's rows. Wave 3 (slot A). No strings. Family `slabs` (`lib/flyover/families/slabs.ts`).
Depends on 01, 02, 04 (the rise curve), 05 (the strip it stands on).

## User story

As a member flying over the feed, I want each post to rise off the page into a solid slab with drawn edges, walls and a
footprint on the floor, so that the feed reads as a built object with depth — the way the reference turns its cards
into lit blocks — while the post itself stays exactly as readable and clickable as before.

## Requirements elicitation

- **What exists (verified):** content rows are `Plane`s with `pose.lift` (01), posed by `planeMatrix` (02); `cam.rise`
  (04) is 0 for the first 35 % of the lift; the `under` layer lies between the floor and the content, the `over`
  layer above it (01). Rows are `SpineItem`s ruled by `border-block-end: 1px solid var(--site-border)`
  (`components/ui/spine.css`).
- **Reference (traced):** REF-F20 (blocks rise into outlined, lit slabs with shadows), F16 (key light at azimuth −41°,
  elevation 35°; slab shadow), E6 (a box raised by its lift, lit top, darker sides, soft shadow down-light, a 1px white
  outline of its top edges at 0.74 alpha; the hero's side cards become a stair of slabs), §3.5 (shadows on the strip
  below raised geometry).
- **Owner decisions:** O-16-4's R1 amendment ("shadows and lighting on slabs only if needed for depth; prefer ink
  hairlines"), O-16-6, O-16-7.
- **Decisions:**
  - **No shadow is needed.** Depth is drawn as an engraving: the slab's top face is the post itself (unchanged), its
    top edges outlined by a 1px `--site-text` rule; its four walls are drawn as projected quadrilaterals filled
    `--site-bg` with 1px `--site-text-muted` vertical edges; the walls facing away from the key light (azimuth −41°,
    i.e. the end-side and the near-side walls in LTR) are **hatched** with `HATCH` (6 px) diagonal hairlines in
    `--site-border`; and its footprint on the sheet is a hatched band offset down-light by the slab's height × the
    light's cotangent — the reference's shadow, drawn as an engraver would. The R1 amendment is therefore not used, and
    the record says so.
  - **Lift:** `SLAB_LIFT` (18 px) for ordinary rows, `SLAB_LIFT_RAISED` (34 px) for the row being read and raised (12),
    scaled by `cam.rise`; stations and the composer are not slabs (they lie on the sheet); `feature` rows (11) are
    taller slabs (lift 28 px).
  - **The stair:** consecutive rows in the wall region (where the sheet's slope exceeds 45°) are drawn as a stair — each
    slab's near wall meets the next one's top edge — which is the reference's hero stair and reads as the wall being
    built of the posts.
  - **Walls are drawings, the face is the post, and every drawing is a posed plane** (plan P-5). The DOM row is posed
    at its lift (02's `pose.lift`). The visible walls are drawing planes standing on the sheet (`pose.stand = π/2`)
    along the slab's near edge and its down-light side edge, as tall as the slab's lift, filled `--site-bg` and hatched where
    shaded; the footprint is a lying drawing plane offset down-light; the top outline is a `div` plane in `under`,
    created after the walls and footprints, with the row's rectangle grown by 1px on every side, the same lift and a
    1px `--site-text` border, so the row's opaque face (01, V-18) covers its inside and only the ring around the face
    shows. So the compositor moves them with the row (02's ScrollDriver) and no slab is redrawn per frame. The far and
    up-light walls are hidden by the face and never drawn. Nothing is added to the row's own DOM.
  - **Occlusion is painter's order** (V-18): faces are opaque and paint above `under` in DOM order (far to near), so a
    slab's near wall is hidden wherever the next row stands at the same lift and shows where the next plane is lower (a
    station, the composer), its footprint shows only beside and between faces, and a nearer raised row hides the
    outlines and walls behind it. Nothing of a slab ever paints over a face; there is no `over`-layer slab drawing.

## Functional requirements

- FR-1 `lib/flyover/families/slabs.ts` (walls and footprints from tier 2, as plan §Quality tiers and the frozen
  `QualityTier` say — tier 1 has the slabs' outlines only; below that a slab keeps the lift and the top outline; review
  correction R-07a): on `layout`, pick the slab planes (kinds `row`, `feature`, and `prose` blocks taller than 24 px) and create
  or reuse their drawing planes: the top outline for every slab in the window, walls and footprint for slabs within
  ±1.5 H of the focus row (beyond, the walls are too foreshortened to read); while `cam.rise < 1` (the lift) set each
  slab's `pose.lift = lift × cam.rise` and the walls' height to match on the FrameDriver; once settled, nothing is
  redrawn until the next `layout` or raise change.
- FR-2 Hatching: an SVG `<pattern>` of 1px lines every `HATCH` px at 45° in `--site-border`, defined once per layer;
  never a CSS gradient.
- FR-3 Light: a fixed key-light direction (azimuth −41°, elevation 35°) in world space decides which walls are hatched
  and where the footprint falls; mirrored in RTL so the shading stays consistent with the mirrored layout.
- FR-4 Exported helpers for 11 and 13: `slabCorners(plane, f): { top: Projection[4]; base: Projection[4] }` and
  `slabWalls(ctx, plane, opts): { update(lift: number): void; remove(): void }` (used by 11's keycaps and 13's
  inspector walls).
- FR-5 Register under `// s16-07 slabs`; stylesheet `components/flyover/slabs.css`.

## Non-functional requirements

- **Readability:** the post's own pixels are never covered and nothing hatched shows through a face: walls,
  footprints and the 1px top outline are all in `under`, below the opaque faces (V-18); the outline is the ring just
  outside the row's border box.
- **Cost:** at most 4 drawing planes per walled slab and at most 12 walled slabs at once (≤ 60 slab planes with the
  outlines); no allocation per frame; settled, slabs cost nothing per frame (they are posed by the driver like any
  plane).
- **Rise:** nothing lifts before 280 ms of the lift; slabs reach full lift at 800 ms.
- **Ink only**, hairlines non-scaling.

## Testing requirements

- Product suite `lib/flyover/__tests__/slabs.product.test.ts`: corner projection; which walls are hatched for the key
  light in LTR and RTL; the footprint offset; the stair joint in the wall region; lift × rise.
- Browser (`--case slabs`): settled screenshots at the top, mid-feed and in the wall region, Day and Night, 390 and
  1280, `ar`, a post with a picture and a poll; frame times during a scroll (p95 within 06's budget); pixel check that
  the row's text area is identical to the row's own rendering (sampled crop compared with the element screenshot).

## Acceptance criteria

- [ ] Posts stand off the floor as slabs with drawn edges, walls and engraved shading, rising during the lift.
- [ ] Nothing the slab draws covers the post's own content.
- [ ] No shadow, gradient or translucency is used.

## Out of scope

Raising a post toward the reader (12), the inspector's pills and marks (13), keycaps (11).
