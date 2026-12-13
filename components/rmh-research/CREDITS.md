# RMH Research credits

| Asset | Source | Licence | Where |
| ----- | ------ | ------- | ----- |
| Fraunces (variable, opsz and wght, upright and italic) | Fontsource `@fontsource-variable/fraunces`, by Undercase Type | OFL-1.1 | `app/fonts/vendor/@fontsource-variable/fraunces/`; display type for the bench (2026-12 redesign) |
| Public Sans (variable wght, upright and italic) | Fontsource `@fontsource-variable/public-sans`, by the USWDS team | OFL-1.1 | `app/fonts/vendor/@fontsource-variable/public-sans/`; text and controls |
| JetBrains Mono (variable wght, Latin) | Fontsource `@fontsource-variable/jetbrains-mono`, by JetBrains | OFL-1.1 | `app/fonts/vendor/@fontsource-variable/jetbrains-mono/`; identifiers, counts, labels |
| Bench icons (search, arrows, lock, PDF, quote, bookmark and the rest) | Drawn in SVG by us on a 24px grid, 1.6px strokes; no external source | ours | `components/rmh-research/icons.tsx` |
| Domain folders, year ruler, r-index sieve bars, reach meters, the `--rr-*` palette | Drawn in CSS from live OpenAlex counts by us (2026-12 redesign); ideas and measurements from the sites in REFERENCES.md, no code or assets | ours | `components/rmh-research/rmh-research.css`, `pages/*.css`, `Folders.tsx`, `rows.tsx`, `RIndexPanel.tsx` |
| Dark walnut texture (`wood-dark.webp`, resized and recompressed) | Poly Haven "Dark Wood" (`dark_wood_diff_1k`) | CC0-1.0 | `public/rmh-research/wood-dark.webp`; unused since the 2026-12 bench redesign retired the cabinet |
| Bone paper texture (`paper-bone.webp`, resized and recompressed) | ambientCG "Paper006" (1K colour) | CC0-1.0 | `public/rmh-research/paper-bone.webp`; unused since the 2026-12 bench redesign retired the plates |
| r-index fern (`rindex-fern.webp`), academy rings, psychology blots (`blots/*.webp`), methods wax seal | Anna Atkins cyanotype (Cleveland Museum of Art, CC0); Hermann Rorschach, Inkblots 1-10 (Wikimedia Commons, public domain); a seal on a charter (Wikimedia Commons, public domain) | CC0 / public domain | `public/images/rmh-research/`, rows and recipes in its CREDITS.md |
| Psychology portraits | Wikimedia Commons, each author and licence listed on the page and in `lib/psychology/people.ts` | per item | `public/images/psychology/` |
| Folio print recipe (ink #1d1712 to vellum #f3ebdb, 1px ink frame and an 8px vellum mat, Spectral italic caption, Courier source line); the feature-leak map plate, the nine-frame contact strip and the optimization chronograph | Drawn in CSS and SVG by us (2026-12-07, chunk 2); the pictures it frames are credited in `public/images/rmh-research/CREDITS.md` | ours | `rmh-research.css` (`.folio-print`), `components/covid/CovidPage.tsx`, `components/optimization/Chronograph.tsx`, `scripts/gen-rmh-research-folio-print.mjs` |
