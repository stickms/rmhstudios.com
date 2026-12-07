# RMH Research credits

| Asset | Source | Licence | Where |
| ----- | ------ | ------- | ----- |
| Courier Prime 400 and 700 (Latin subset) | Fontsource `@fontsource/courier-prime` | OFL-1.1 | `app/fonts/vendor/@fontsource/courier-prime/`; the site mono, loaded with the whole site (program v2) |
| Twelve field accents | Retuned historical pigments (Prussian blue, sap green, madder and so on), values ours | own work | `lib/rmh-research/palette.ts` |
| Index sky, citation river, slopegraph, call numbers, cracked seal, year ruler | Drawn in code from the catalogue; no external source | ours | `lib/rmh-research/{sky,river,slope,callnumber}.ts`, the page components |
| Dark walnut texture (`wood-dark.webp`, resized and recompressed) | Poly Haven "Dark Wood" (`dark_wood_diff_1k`) | CC0-1.0 | `public/rmh-research/wood-dark.webp`; the cabinet's case band and drawer fronts |
| Bone paper texture (`paper-bone.webp`, resized and recompressed) | ambientCG "Paper006" (1K colour) | CC0-1.0 | `public/rmh-research/paper-bone.webp`; the plate's paper and the cabinet's drawer peek |
| Treemap, tile waffle, strata strip, division textures, cabinet drawers | Drawn in code from the catalogue; no external source | ours | `lib/rmh-research/{treemap,waffle,strata}.ts`, the page components |
| Sono (variable, wght and MONO axes, Latin subset) | Fontsource `@fontsource-variable/sono` | OFL-1.1 | `app/fonts/vendor/@fontsource-variable/sono/`; r-index route only |
| Charis SIL 400, 700 and 400 italic (Latin subset) | Fontsource `@fontsource/charis-sil` | OFL-1.1 | `app/fonts/vendor/@fontsource/charis-sil/`; academy section only |
| Saira Stencil One 400 (Latin subset) | Fontsource `@fontsource/saira-stencil-one` | OFL-1.1 | `app/fonts/vendor/@fontsource/saira-stencil-one/`; methods section only |
| Roboto Flex (variable, wght and wdth axes, Latin subset) | Fontsource `@fontsource-variable/roboto-flex` | OFL-1.1 | `app/fonts/vendor/@fontsource-variable/roboto-flex/`; colophon section only |
| Gloock 400 (Latin subset) | Fontsource `@fontsource/gloock` | OFL-1.1 | `app/fonts/vendor/@fontsource/gloock/`; psychology route only |
| The twelve engraved plates (hatching, callouts), the r-index sieve, the academy's ring cross-section, the routing-slip stamps and signatures, the colophon grid | Drawn in code as diagrams (each mark stands for a number or a construction); no external source. Rings are seeded noise (`rings.ts`) | ours | `components/rmh-research/plates.tsx`, `lib/rmh-research/rings.ts`, the page components |
| r-index fern (`rindex-fern.webp`), psychology blots (`blots/*.webp`), methods wax seal | Anna Atkins cyanotype (Cleveland Museum of Art, CC0); Hermann Rorschach, Inkblots 1-10 (Wikimedia Commons, public domain); a seal on a charter (Wikimedia Commons, public domain) | CC0 / public domain | `public/images/rmh-research/`, rows and recipes in its CREDITS.md |
| Psychology portraits | Wikimedia Commons, each author and licence listed on the page and in `lib/psychology/people.ts` | per item | `public/images/psychology/` |
| Folio scheme: laid-vellum texture, folio double rule, engraved corner marks, field pigments v2 | Drawn in CSS and SVG by us (2026-12-07 scheme pass); no external source, no image file | ours | `rmh-research.css`, `ornament.tsx`, `lib/rmh-research/palette.ts` |

The older faces and plates of the later pages are recorded in their own folders.
