# RMH Research credits

| Asset | Source | Licence | Where |
| ----- | ------ | ------- | ----- |
| Courier Prime 400 and 700 (Latin subset) | Fontsource `@fontsource/courier-prime` | OFL-1.1 | `app/fonts/vendor/@fontsource/courier-prime/`; the site mono, loaded with the whole site (program v2) |
| Twelve field accents | Retuned historical pigments (Prussian blue, sap green, madder and so on), values ours | own work | `lib/rmh-research/palette.ts` |
| Index sky, citation river, slopegraph, call numbers, cracked seal, year ruler | Drawn in code from the catalogue; no external source | ours | `lib/rmh-research/{sky,river,slope,callnumber}.ts`, the page components |
| Dark walnut texture (`wood-dark.webp`, resized and recompressed) | Poly Haven "Dark Wood" (`dark_wood_diff_1k`) | CC0-1.0 | `public/rmh-research/wood-dark.webp`; the cabinet's case band and drawer fronts |
| Bone paper texture (`paper-bone.webp`, resized and recompressed) | ambientCG "Paper006" (1K colour) | CC0-1.0 | `public/rmh-research/paper-bone.webp`; the plate's paper and the cabinet's drawer peek |
| Treemap, tile waffle, strata strip, division textures, cabinet drawers | Drawn in code from the catalogue; no external source | ours | `lib/rmh-research/{treemap,waffle,strata}.ts`, the page components |
| The twelve engraved plates (hatching, callouts), the r-index sieve, the academy's ring cross-section, the routing-slip stamps and signatures, the colophon grid | Drawn in code as diagrams (each mark stands for a number or a construction); no external source. Rings are seeded noise (`rings.ts`) | ours | `components/rmh-research/plates.tsx`, `lib/rmh-research/rings.ts`, the page components |
| r-index fern (`rindex-fern.webp`), academy rings, psychology blots (`blots/*.webp`), methods wax seal | Anna Atkins cyanotype (Cleveland Museum of Art, CC0); Hermann Rorschach, Inkblots 1-10 (Wikimedia Commons, public domain); a seal on a charter (Wikimedia Commons, public domain) | CC0 / public domain | `public/images/rmh-research/`, rows and recipes in its CREDITS.md |
| Psychology portraits | Wikimedia Commons, each author and licence listed on the page and in `lib/psychology/people.ts` | per item | `public/images/psychology/` |
| Folio scheme: laid-vellum texture, folio double rule, engraved corner marks, field pigments v2 | Drawn in CSS and SVG by us (2026-12-07 scheme pass); no external source, no image file | ours | `rmh-research.css`, `ornament.tsx`, `lib/rmh-research/palette.ts` |

The older faces and plates of the later pages are recorded in their own folders.
| Folio print recipe (ink #1d1712 to vellum #f3ebdb, 1px ink frame and an 8px vellum mat, Spectral italic caption, Courier source line); the feature-leak map plate, the nine-frame contact strip and the optimization chronograph | Drawn in CSS and SVG by us (2026-12-07, chunk 2); the pictures it frames are credited in `public/images/rmh-research/CREDITS.md` | ours | `rmh-research.css` (`.folio-print`), `components/covid/CovidPage.tsx`, `components/optimization/Chronograph.tsx`, `scripts/gen-rmh-research-folio-print.mjs` |
