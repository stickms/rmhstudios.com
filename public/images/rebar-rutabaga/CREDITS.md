# Rebar & Rutabaga: asset credits

| File | Source | Author | Licence | Date | What was changed |
| --- | --- | --- | --- | --- | --- |
| `hall-4096.webp`, `hall-2048.webp`, `hall-1600.webp` | [Poly Haven, Industrial Workshop Foundry (HDRI)](https://polyhaven.com/a/industrial_workshop_foundry) | Dimitrios Savva (photography), Jarod Guest (processing) | [CC0](https://polyhaven.com/license) | 2026-12-07 | Silver recipe in `scripts/rebar-images.mjs` (luminance, black point 4%, gamma 0.9, mapped from steel #161220 to #d9d3c7), resized to 4096, 2048 and 1600 px wide, re-encoded as WebP. The 1600 px WebP is the still shown before the WebGL panorama starts. |
| `cellar-vault-1600.webp` | [Poly Haven, Castle Zavelstein Cellar](https://polyhaven.com/a/castle_zavelstein_cellar) | Poly Haven contributors (named on the asset page) | [CC0](https://polyhaven.com/license) | 2026-12-07 | Cropped (vault view) and run through the silver recipe in `scripts/rebar-images.mjs`, 1600 px wide, WebP. Cellar page. |
| `cellar-slab-512.webp` | [Poly Haven, Hangar Concrete Floor](https://polyhaven.com/a/hangar_concrete_floor) | Poly Haven contributors | [CC0](https://polyhaven.com/license) | 2026-12-07 | Silver recipe in `scripts/rebar-images.mjs`, 512 px, WebP. Tiles on the cellar gauge. |
| `house-slab-800.webp` | [Poly Haven, Industrial Workshop Foundry (HDRI)](https://polyhaven.com/a/industrial_workshop_foundry) | Dimitrios Savva (photography), Jarod Guest (processing) | [CC0](https://polyhaven.com/license) | 2026-12-08 | Rectilinear view of the floor cut from the 360 degree frame, silver recipe (no grain), 800 px, WebP; recipe in `scripts/rebar-images.mjs`. House page, the hall slab. |
| `house-1963-800.webp` | [Poly Haven, Rebar Reinforced Concrete](https://polyhaven.com/a/rebar_reinforced_concrete) | Poly Haven contributors | [CC0](https://polyhaven.com/license) | 2026-12-07 | Silver recipe in `scripts/rebar-images.mjs`, 800 px, WebP. House page, the 1963 plate. |
| `house-1998-800.webp` | [Poly Haven, Industrial Workshop Foundry (HDRI)](https://polyhaven.com/a/industrial_workshop_foundry) | Dimitrios Savva (photography), Jarod Guest (processing) | [CC0](https://polyhaven.com/license) | 2026-12-08 | Second rectilinear view (the crane and the open door) cut from the 360 degree frame, silver recipe (no grain), 800 px, WebP; recipe in `scripts/rebar-images.mjs`. House page, the 1998 plate. |
| `house-hall-then-1200.webp` | [Poly Haven, Industrial Workshop Foundry (HDRI)](https://polyhaven.com/a/industrial_workshop_foundry) | Dimitrios Savva (photography), Jarod Guest (processing) | [CC0](https://polyhaven.com/license) | 2026-12-07 | Rectilinear view cut from the 360 degree frame, silver recipe (no grain) (no vignette), 1200 px wide, WebP; recipe in `scripts/rebar-images.mjs`. House page, the hall wipe: before. |
| `house-hall-now-1200.webp` | [Poly Haven, Events Hall Interior (HDRI)](https://polyhaven.com/a/events_hall_interior) | Dimitrios Savva (photography), Jarod Guest (processing) | [CC0](https://polyhaven.com/license) | 2026-12-08 | Rectilinear view cut from the 360 degree frame, silver recipe (no grain, no vignette, no warm grade), 1200 px wide, WebP; recipe in `scripts/rebar-images.mjs`. House page, the hall wipe: after. |

The old unchecked drawings (`banquet`, `bath`, `foundry`, `juice`, `sphere` as SVG) were deleted with the velvet system; no page used them.

Drawn in code, with no files here: the calibration plate, the specimen spheres and the ledger tally marks are original
SVG made by `components/rebar-rutabaga/Plate.tsx`, `Specimen.tsx` and `BookingLedger.tsx` from seeded geometry.

Drawn in code: the Sweden and neighbour outlines in `lib/rebar-rutabaga/sweden-outline.ts` are computed offline with
d3-geo (azimuthal equidistant, centred on Verkstadsgatan) from Natural Earth public-domain country shapes and simplified;
the room plan, the Visit street diagram and pictograms, ticket rail, gauge and table layouts are original information graphics in SVG and CSS, not pictures.

Typefaces are self-hosted from `app/fonts/vendor/@fontsource-variable/` (Besley, Alegreya and DM Mono; the per-page faces were retired by the site scheme), all SIL OFL 1.1, with the licence texts vendored beside the font files.
