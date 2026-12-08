# RMH Fashion: one site scheme, "rose Pompadour" (2026-12-07)

The owner's instruction: "ensure each venture/service that we touched has a consistent design scheme overall but
distinct from the others". This replaces the premise of the page-identities spec
([2026-12-07-fashion-page-identities-design.md](2026-12-07-fashion-page-identities-design.md): a scene palette and a
display face per page). Page concepts there still hold (spotlight, walkable plan, album sheet with thickness ladder,
broadsheet with dye fan, light table with loupe, pattern-paper worksheet with chalk, three salon clocks, fitting
viewport); the grounds, faces, accent, chrome, image recipe and motion are now the site's one scheme. This file is the
SR1 record for Fashion's scheme chunk 1 (A: foundation and chrome, B: the pages).

## Programme row (programme v2, final)

| Site    | Ground                                                                        | Accent                          | Display          | Text       | Mono                                               | Material                             | Mark / ornament                   | Image recipe                                                         | Motion signature   |
| ------- | ----------------------------------------------------------------------------- | ------------------------------- | ---------------- | ---------- | -------------------------------------------------- | ------------------------------------ | --------------------------------- | -------------------------------------------------------------------- | ------------------ |
| Fashion | cool rose `#f6dfe3`; plate `#fbf5f0`; plum night `#241329` in three bands     | rose `#9e2450`; celadon `#3d6657` | Instrument Serif | Newsreader | none (Newsreader capitals and tabular figures) | paper only (pattern paper on Atelier) | running stitch, notches, grain-line arrow | full colour on a 12px sheet mount, 1px ink rule, Newsreader italic caption | the stitch draws |

Decisions from programme v2 that touch Fashion:

- The blush moved from the peachy `#f4e4dd` to a cool rose: it was too close to Ladder's salmon to read as a different
  paper; `#f6dfe3` is a blue-leaning pink, truer to rose Pompadour. Ink 14.00, meta 5.69, rose 5.88, celadon 5.12 on it.
- No mono. DM Mono left the site. Labels, nav, kickers and plate numbers are Newsreader 600 capitals at 12px, +0.12em
  (`.fx-caps`; tracking is 0 in Arabic). Figures use `tabular-nums lining-nums` (`.fx-fig`). Checked with fontTools on
  the vendored Latin woff2: Newsreader carries `tnum` and `pnum` and has no `lnum` feature, because its default figures
  are already lining. `lining-nums` is a harmless no-op and `tabular-nums` does the work.
- No gilt. Great Vibes and Archivo vendor folders stay (`covid.css`, RMH PMC use them); Italiana, Tenor Sans, Prata,
  Yeseva One, Rufina, Lustria and Urbanist were used by no other route (checked with a search first) and were deleted.

## Tokens

Grounds: `--f-blush` G1 (every page, the bar), `--f-sheet` G2 (plates, cards, tables, fields, the menu, the footer),
`--f-night` G3 and `--f-night-2` (the Index hero, the Studio stage, the Fêtes de nuit head band: `.fx-night`). G1 and G2
are close, so a sheet on blush always has a 1px ink rule.

Inks on blush: ink `#22141c` 14.00; meta `#6b5059` 5.69 (the floor for text); rose `#9e2450` 5.88; celadon `#3d6657`
5.12; rule `#8a6e78` (borders, never text). On night: text `#f6e9e4`, muted `#cdb6c0`, rose-hi `#f2a7bd`, celadon-hi
`#a9d3c1`, all above 9:1. Rose on night as text is forbidden. The twelve dyes are data and never colour text or a ground.
Every state that rose or celadon marks also carries a word or glyph ("Chosen", "Open now", "Marked", "You are here").

`--p-bg --p-ink --p-muted --p-accent --p-on-accent --p-line --p-focus` are aliases of these tokens (re-pointed by
`.fx-night`), so page sheets read the same names. `data-scene` is only a hook; the four albums set `--p-dye` only.

## Chrome (identical on every page)

Blush bar on every page, wordmark "RMH" (Newsreader 600 capitals) beside "Fashion" (Instrument Serif 26px), five
destinations as 44px targets, the current page in rose with a rose underline, "Book a fitting" the one rose button.
Under the bar, the rose running stitch. Menu (390): plate-paper pattern pieces, every piece hatched in rose, the current
page a solid rose piece with "You are here". Footer: care label on plate paper with an ink rule, links at 44px. Route
change: the stitch draws start to end, once. Status pages: blush, Instrument Serif title. Focus ring: 2px ink, offset
2px; rose-hi on night.

## Material, ornament, image, motion

Paper only: blush house paper, plate paper laid on it, and on the Atelier only pattern paper (`--f-pattern`,
`.fx-pattern-paper`). Edges are a 1px ink rule. Ornament: the running stitch (under page titles via `.fx-stitch-under`,
under the bar, above the footer), notches and the grain-line arrow, the outlined numeral on album sheets (stroke in the
collection's dye).

Image recipe: every found picture (Heideloff plates and the robe à la française, The Met, CC0; ambientCG silks, CC0) in
full colour on a 12px plate-paper mount inside a 1px ink rule (`.fx-mount`, `.fx-mount-frame`), Newsreader italic caption
with the credit line (`.fx-credit`). Small thumbnails use a 4px mount. No new image assets were added in this chunk; the
credit record stays `public/rmh-fashion/CREDITS.md` and the faces are in `app/fonts/CREDITS.md`.

Motion: the stitch draws (route change, under page titles, the plan's walking path, the ladder bars). One-shot, 300 to
640ms. Nothing loops at rest. Under reduced motion every stitch is drawn and every figure is in its final state.

## Per-page deltas as built

| Page         | Delta                                                                                                                                  |
| ------------ | -------------------------------------------------------------------------------------------------------------------------------------- |
| Index        | night hero ending on a rose-hi stitch; blush below; each look stands on its own plum stage so the beam still means something           |
| Collections  | blush; the plan on a plate-paper frame in a 1px rule; Instrument Serif title; Heideloff thumbnails mounted; 44px room links           |
| Album x4     | blush with plate-paper figures; the dye tints only the numeral, the silk swatch and the ladder rule; Fêtes de nuit has a night band    |
| Maison       | Instrument Serif masthead; founder's mark in italic over a rose stitch; robe on the mount; the dye fan lies flat as 6 columns on phones so every swatch is a 44px target |
| Lookbook     | ink film rebate, rose-hi numerals, a celadon ring plus the word "Marked"; silks mounted                                                |
| Atelier      | pattern paper in a 1px frame; chalk in rose, celadon for the "after" steps; sticky split only from 900px up, inline worksheets on phones |
| Appointments | plate-paper cards; chosen = rose, open = celadon, closed = meta, each with a glyph; hands sweep with a plain ease                      |
| Studio       | studio in a 1px ink frame; controls on plate paper; the stage plum night; every control a 44px target                                  |
| Status       | blush, rose stitch, Instrument Serif                                                                                                   |

## References (SR1)

- The Met fashion-plate albums (Heideloff): one figure per sheet, an engraved caption, a plate number. Took the sheet and
  the caption; the plates are CC0 pictures committed under `public/rmh-fashion/`.
- Janet Arnold, Patterns of Fashion: construction as numbers on a dot-and-cross grid. Took pattern paper and its cross;
  left the drawings.
- Dover Street Market and the Savage Beauty catalogue (McQueen): the held-back catalogue voice, one serif at large size on
  a quiet ground. Took the restraint only.
- Awwwards, Made in Evolve (https://madeinevolve.com, Fashion tag, editorial): one display serif on a quiet ground,
  tension held between type and image. Took the restraint; left layout, type and pictures.
- Awwwards, Cartier Into the Wild (Fashion tag): full-colour objects staged on a dark ground. Took the idea of a night
  stage for the pieces; left everything else.
- Sèvres rose Pompadour and celadon (1757): took the colour pair only.
- Other Programme sheets compared (Ladder, Rebar, Cars, Research): Fashion shares none of their grounds, display faces
  or accents.

## Checks run for chunk 1

Mobile audit (390 and 360): no overflow, no target under 44px, no covering fixed layer on any of the twelve addresses.
RTL (Arabic) mirrors the bar, the stitch and the figures with no overflow. Reduced motion and keyboard focus verified;
the console is clean apart from the dev server's missing database.
