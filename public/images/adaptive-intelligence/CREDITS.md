# Adaptive Intelligence: image credits

Pictures served by `/adaptive-intelligence`. Every file is listed with its source, author, licence, the day it was
taken and what was changed. Shelf rules: `docs/design-sources.md`.

| File | Source | Author | Licence | Link | Taken | Changes |
| --- | --- | --- | --- | --- | --- | --- |
| `cajal-purkinje.webp` | Wikimedia Commons, `File:PurkinjeCell.jpg` (Instituto Cajal, Madrid) | Santiago Ramón y Cajal, 1899 | Public domain (the Commons page carries PD-old-80-expired and the PD-Mark: the author died in 1934, and the drawing was published before 1929) | https://commons.wikimedia.org/wiki/File:PurkinjeCell.jpg | 2026-12-07 | Cropped to the two Purkinje cells and the granule cells (the museum stamp and the pencilled note cut away), converted to greyscale, levels set so the paper is white and the ink stays black (so it can be printed onto the page with `mix-blend-mode: multiply`), saved as WebP at 432 by 684 px. |

## Faces (self-hosted, `app/fonts/vendor/`, each with its own `LICENSE` and `VERSION` beside the files)

| Face | Package | Licence | Used by |
| --- | --- | --- | --- |
| Piazzolla (variable, weight, upright and italic) | `@fontsource-variable/piazzolla` 5.3.1 | OFL-1.1 | `/adaptive-intelligence` |
| Teko (variable, weight) | `@fontsource-variable/teko` 5.3.1 | OFL-1.1 | `/adaptive-intelligence/models` |
| Funnel Display (variable, weight) | `@fontsource-variable/funnel-display` 5.3.1 | OFL-1.1 | `/adaptive-intelligence/models/$model` |
| Sorts Mill Goudy (400, upright and italic, Latin only) | `@fontsource/sorts-mill-goudy` 5.3.1 | OFL-1.1 | `/adaptive-intelligence/simulations` |
| PT Mono (400, Latin only) | `@fontsource/pt-mono` 5.3.1 | OFL-1.1 | `/adaptive-intelligence/simulations/$simulation` |
| Overpass Mono (variable, weight, Latin only) | `@fontsource-variable/overpass-mono` 5.3.1 | OFL-1.1 | `/adaptive-intelligence/emulator` |
| Radley (400, upright and italic, Latin only) | `@fontsource/radley` 5.3.1 | OFL-1.1 | `/adaptive-intelligence/ledger` |
| Syncopate (400 and 700, Latin only) | `@fontsource/syncopate` 5.3.1 | Apache-2.0 (the licence text is beside the files) | `/adaptive-intelligence/compute` |
| Hanken Grotesk (variable, weight, Latin only) | `@fontsource-variable/hanken-grotesk` 5.3.1 | OFL-1.1 | `/adaptive-intelligence/method` |
| Krona One (400, Latin only) | `@fontsource/krona-one` 5.3.1 | OFL-1.1 | `/adaptive-intelligence/neuromorphic` |
| Faustina (variable, weight, upright and italic, Latin only) | `@fontsource-variable/faustina` 5.3.1 | OFL-1.1 | `/adaptive-intelligence/ethics` |
| Chonburi (400, Latin only) | `@fontsource/chonburi` 5.3.1 | OFL-1.1 | `/adaptive-intelligence/open-problems` |
| Red Hat Display (variable, weight, Latin only) | `@fontsource-variable/red-hat-display` 5.3.1 | OFL-1.1 | `/adaptive-intelligence/careers` |
| Xanh Mono (400, upright and italic, Latin only) | `@fontsource/xanh-mono` 5.3.1 | OFL-1.1 | `/adaptive-intelligence/contact` |
| IBM Plex Mono 400 | `@fontsource/ibm-plex-mono` (already vendored) | OFL-1.1 | the site's chrome and data text |
| `atkins-plate.webp` | Wikimedia Commons, Anna Atkins Cystoseira granulata.jpg | Anna Atkins | Public domain | https://commons.wikimedia.org/wiki/File:Anna_Atkins_Cystoseira_granulata.jpg | 2026-12-07 | cropped, resized, levels adjusted, duotone #0b2f7c/#f3f6ff, grain 0.03; encoded as WEBP at 1000 px. Recipe `atkins-plate` |

## Drawn in code (own work)

The decade ruler, the odometer, the oscilloscope graticules, the datasheet schematics (RC circuit, cable tree) and the
characteristic curves are SVG written for this site; the curves are computed from the equations in
`lib/adaptive-intelligence/neuro.ts`. The paper grain is an inline SVG `feTurbulence` filter. None of it is a file.
