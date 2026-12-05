# 18 — Wireframe models with dimensions in metres

Surface: the margins of every flyover surface (desktop). Wave 6 (slot C). Namespace `flyover-marks` (keys prefixed
`models-`). Family `models`. Depends on 01, 02, 05.

## User story

As a member flying over the feed, I want the margins to hold line drawings of the things RMH Studios is made of — an
arcade cabinet, a record player, a studio desk, a bookshelf — standing on the floor with their dimensions in metres,
with a lamp that swings and headphones that sway when I touch them, so that the drawing belongs to this site and not
to any other.

## Requirements elicitation

- **What exists (verified):** 01's margins, canvas tiles (standing, billboard false: models stand on the sheet facing
  their own way), hit regions, physics; `ctx.format.number(n, 'meter')` (Intl unit formatting in the page's locale).
  The site's sections and apps (games, RMHMusic, RMHTube, the library, the studio) are the content these drawings
  depict; no image asset is used.
- **Reference (traced):** REF-F33 and E19 (isometric line drawings of storefronts and shop furniture — racks, kiosks, a
  "CATALOG" sign, laptops, plants — standing on the floor beside the strip at 1.25 H spacing, 0.65 scale, with dimension
  lines in metres; garments on racks swing with pendulum physics when touched; props can be knocked).
- **Owner decisions:** O-16-7 (original in design and assets), O-16-6.
- **Decisions:**
  - **Eight original models**, each a pure function returning 3D line segments in metres
    (`lib/flyover/models/catalogue.ts`): an **arcade cabinet** (1.8 m tall, its screen a grid, a joystick that can be
    knocked), a **record player** on a sideboard (a platter that turns while the page is engaged), a **studio desk**
    with two monitors and a hanging **lamp** (a pendulum), a **bookshelf** (the library; books knockable), a **camera on
    a tripod** (RMHTube), a **coat stand with headphones** (RMHMusic; the headphones swing), a **kiosk with a sign**
    reading the site's name in line letters, and a **plant** (leaves sway). No storefront, rack or "CATALOG" sign of the
    reference is reproduced.
  - **Dimensions:** every model carries two dimension lines (height and width) in metres with end ticks, values via
    `ctx.format.number(…, 'meter')` (so `ar` gets its digits and unit), in `t-meta` `--site-text-muted`.
  - **Placement:** every `MODEL_STEP · H` (1.25 H) alternating sides, at `MODEL_SCALE` (0.65) of a lane-fitting size,
    standing on the sheet (stand π/2, yaw ±25° so they read three-quarter on), desktop ≥ 1280 only (they need the
    margin's room); tier 3.
  - **Physics:** pendulums (lamp, headphones) with gravity 9.8 m/s², damping 0.6/s, set swinging by a pointer passing
    through them (impulse from pointer velocity) or a click; knockables (joystick, a book) tip by up to 25° and spring
    back (stiffness 120, damping 9); the platter turns 33⅓ rpm on the ambient clock.

## Functional requirements

- FR-1 `lib/flyover/models/catalogue.ts` (pure): eight models `{ id, segments, size: { w, h, d }, parts: { id, kind:
  'pendulum' | 'knock' | 'spin', pivot, segments }[] }`, ≤ 600 segments each.
- FR-2 `lib/flyover/families/models.ts` (`minTier` 3, `ambient: true`): placement, a standing canvas tile per model,
  projection with the anchor's scale, the dimension lines, parts' physics on the physics channel (only while moving)
  and the platter on ambient.
- FR-3 Hit regions per model (`pointer` cursor over a part that moves; none elsewhere), pointer pass-through impulses,
  click knocks; drags swallow clicks.
- FR-4 `components/flyover/labels-models.ts`: the kiosk sign's text is the site's name (not translated: a name); the
  model names exist for the debug panel only (`models-arcade`, … eight keys).
- FR-5 Register under `// s16-18 wireframe-models`; stylesheet `components/flyover/models.css`.

## Non-functional requirements

- **Cost:** ≤ 3 models in the window; a redraw ≤ 0.6 ms each; nothing at rest.
- **Original assets only:** every segment is generated in code from the catalogue's dimensions; no imported drawing.
- **Ink only;** units and digits localized.

## Testing requirements

- Product suite `lib/flyover/__tests__/models.product.test.ts`: each model's segments fit its declared size; pendulum
  period within 2 % of `2π√(L/g)`; knock spring settles; the metre formatter in `en` and `ar`.
- Browser (`--case wireframe-models`): models at 1280 and 1440, Day and Night, `ar`; brush the lamp (it swings), click
  the joystick (it tips and returns); rest after the idle timeout; absent below 1280.

## Acceptance criteria

- [ ] Original line drawings of RMH things stand in the margins with dimensions in metres.
- [ ] Their lamps and headphones swing when touched and their small parts can be knocked.

## Out of scope

Solids (16), cubes (17).
