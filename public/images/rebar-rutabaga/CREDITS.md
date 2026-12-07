# Rebar & Rutabaga: asset credits

| File | Source | Author | Licence | Date | What was changed |
| --- | --- | --- | --- | --- | --- |
| `hall-4096.webp`, `hall-2048.webp`, `hall-1600.webp` | [Poly Haven, Industrial Workshop Foundry (HDRI)](https://polyhaven.com/a/industrial_workshop_foundry) | Dimitrios Savva (photography), Jarod Guest (processing) | [CC0](https://polyhaven.com/license) | 2026-12-07 | Tone-mapped and graded offline with sharp (warm candle grade, exposure 0.62, vignette), resized to 4096, 2048 and 1600 px wide, re-encoded as WebP (the 4096 and 2048 files were AVIF until 2026-12-07, converted at WebP q60). The 1600 px WebP is the still shown before the WebGL panorama starts. |
| `banquet.svg`, `bath.svg`, `foundry.svg`, `juice.svg`, `sphere.svg` | The project's own vector drawings | RMH Studios | Project's own | before 2026-12-07 | Not re-checked in this pass. Nobody has checked these five older files against a source; treat them as unchecked. |

Drawn in code, with no files here: the calibration plate, the specimen spheres and the ledger tally marks are original
SVG made by `components/rebar-rutabaga/Plate.tsx`, `Specimen.tsx` and `BookingLedger.tsx` from seeded geometry.

Typefaces are self-hosted from `app/fonts/vendor/@fontsource-variable/` (Noto Serif Display, Kode Mono, Bricolage
Grotesque, Bitter), all SIL OFL 1.1, with the licence texts vendored beside the font files.
