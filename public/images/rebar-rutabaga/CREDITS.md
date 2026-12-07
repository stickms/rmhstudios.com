# Rebar & Rutabaga: asset credits

| File | Source | Author | Licence | Date | What was changed |
| --- | --- | --- | --- | --- | --- |
| `hall-4096.webp`, `hall-2048.webp`, `hall-1600.webp` | [Poly Haven, Industrial Workshop Foundry (HDRI)](https://polyhaven.com/a/industrial_workshop_foundry) | Dimitrios Savva (photography), Jarod Guest (processing) | [CC0](https://polyhaven.com/license) | 2026-12-07 | Tone-mapped and graded offline with sharp (warm candle grade, exposure 0.62, vignette), resized to 4096, 2048 and 1600 px wide, re-encoded as WebP. The 1600 px WebP is the still shown before the WebGL panorama starts. |
| `cellar-vault-1600.webp` | [Poly Haven, Castle Zavelstein Cellar](https://polyhaven.com/a/castle_zavelstein_cellar) | Poly Haven contributors (named on the asset page) | [CC0](https://polyhaven.com/license) | 2026-12-07 | Cropped and graded offline with sharp (grey, cold tint applied in CSS), 1600 px wide, WebP. Cellar page. |
| `cellar-slab-512.webp` | [Poly Haven, Hangar Concrete Floor](https://polyhaven.com/a/hangar_concrete_floor) | Poly Haven contributors | [CC0](https://polyhaven.com/license) | 2026-12-07 | Greyscale, contrast stretched, 512 px, WebP. Tiles on the cellar gauge. |
| `house-slab-800.webp` | [Poly Haven, Hangar Concrete Floor](https://polyhaven.com/a/hangar_concrete_floor) | Poly Haven contributors | [CC0](https://polyhaven.com/license) | 2026-12-07 | Greyscale, contrast 2.4x, 800 px, WebP. House page, the hall slab. |
| `house-1963-800.webp` | [Poly Haven, Rebar Reinforced Concrete](https://polyhaven.com/a/rebar_reinforced_concrete) | Poly Haven contributors | [CC0](https://polyhaven.com/license) | 2026-12-07 | Greyscale, 800 px, WebP. House page, the 1963 plate. |
| `house-1998-800.webp` | [Poly Haven, Corrugated Iron](https://polyhaven.com/a/corrugated_iron) | Poly Haven contributors | [CC0](https://polyhaven.com/license) | 2026-12-07 | Greyscale, contrast 1.6x, 800 px, WebP. House page, the 1998 plate. |
| `linen-512.webp` | [Poly Haven, Rough Linen](https://polyhaven.com/a/rough_linen) | Poly Haven contributors | [CC0](https://polyhaven.com/license) | 2026-12-07 | Greyscale, normalised and lifted, 400 px, WebP. Private dining tablecloth. |
| `house-hall-then-1200.webp` | [Poly Haven, Industrial Workshop Foundry (HDRI)](https://polyhaven.com/a/industrial_workshop_foundry) | Dimitrios Savva (photography), Jarod Guest (processing) | [CC0](https://polyhaven.com/license) | 2026-12-07 | Rectilinear view cut from the 360 degree frame, duotone (iron black to bone) with grain and vignette, 1200 px wide, WebP; recipe in `scripts/rebar-images.mjs`. House page, the hall wipe: before. |
| `house-hall-now-1200.webp` | [Poly Haven, Bush Restaurant (HDRI)](https://polyhaven.com/a/bush_restaurant) | Greg Zaal | [CC0](https://polyhaven.com/license) | 2026-12-07 | Rectilinear view cut from the 360 degree frame, duotone (umber to candle), grain and vignette, 1200 px wide, WebP; recipe in `scripts/rebar-images.mjs`. House page, the hall wipe: after. |
| `app/fonts/vendor/@fontsource/barlow-condensed/` (700, Latin) | [Barlow Condensed](https://github.com/jpt/barlow) via Fontsource | Jeremy Tribby | [SIL OFL 1.1](../../../app/fonts/vendor/@fontsource/barlow-condensed/LICENSE) | 2026-12-07 | Latin subset, self-hosted, loaded only by the Visit route (`app/fonts/rebar-visit.css`). The signage board. |

The old unchecked drawings (`banquet`, `bath`, `foundry`, `juice`, `sphere` as SVG) were deleted with the velvet system; no page used them.

Drawn in code, with no files here: the calibration plate, the specimen spheres and the ledger tally marks are original
SVG made by `components/rebar-rutabaga/Plate.tsx`, `Specimen.tsx` and `BookingLedger.tsx` from seeded geometry.

Drawn in code: the Sweden and neighbour outlines in `lib/rebar-rutabaga/sweden-outline.ts` are computed offline with
d3-geo (azimuthal equidistant, centred on Verkstadsgatan) from Natural Earth public-domain country shapes and simplified;
the room plan, the Visit street diagram and pictograms, ticket rail, gauge and table layouts are original information graphics in SVG and CSS, not pictures.

Typefaces are self-hosted from `app/fonts/vendor/@fontsource-variable/` (Noto Serif Display, Kode Mono, Bricolage
Grotesque, Bitter, Gabarito, Josefin Sans, Baskervville) and from `app/fonts/vendor/@fontsource/` (Anonymous Pro, Gilda Display), all SIL OFL 1.1, with the licence texts vendored beside the font files.
