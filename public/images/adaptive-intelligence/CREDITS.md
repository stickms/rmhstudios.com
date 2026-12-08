# Adaptive Intelligence: image credits

Pictures served by `/adaptive-intelligence`. Every file is listed with its source, author, licence, the day it was
taken and what was changed. Shelf rules: `docs/design-sources.md`.

| File | Source | Author | Licence | Link | Taken | Changes |
| --- | --- | --- | --- | --- | --- | --- |
| `cajal-purkinje.webp` | Wikimedia Commons, PurkinjeCell.jpg (Instituto Cajal, Madrid) | Santiago Ramón y Cajal, 1899 | Public domain | https://commons.wikimedia.org/wiki/File:PurkinjeCell.jpg | 2026-12-08 | cropped, greyscale, levels adjusted, duotone #0d2e27/#f5f7f3; encoded as WEBP at 440 px. Recipe `cajal-purkinje` |
| `atkins-plate.webp` | Wikimedia Commons, Anna Atkins Cystoseira granulata.jpg | Anna Atkins | Public domain | https://commons.wikimedia.org/wiki/File:Anna_Atkins_Cystoseira_granulata.jpg | 2026-12-08 | the one stated exception to the site's `ai-print` recipe, kept at its own colour (a cyanotype, whose Prussian blue is the subject of the open-problems page): cropped, resized, levels adjusted only; encoded as WEBP at 1000 px. Recipe `atkins-plate` |

## Faces (self-hosted, `app/fonts/vendor/`, each with its own `LICENSE` and `VERSION` beside the files)

| Face | Package | Licence | Used by |
| --- | --- | --- | --- |
| Fraunces (variable, opsz and weight, upright and italic) | `@fontsource-variable/fraunces` | OFL-1.1 | every page: titles and the wordmark |
| Literata (variable, weight, upright and italic) | `@fontsource-variable/literata` | OFL-1.1 | every page: running text |
| DM Mono 400 and 500 | `@fontsource/dm-mono` (already vendored) | OFL-1.1 | every page: data, labels, readouts |
| Hanken Grotesk (variable, weight, Latin only) | `@fontsource-variable/hanken-grotesk` 5.3.1 | OFL-1.1 | `/adaptive-intelligence/method` |
| Krona One (400, Latin only) | `@fontsource/krona-one` 5.3.1 | OFL-1.1 | `/adaptive-intelligence/neuromorphic` |
| Faustina (variable, weight, upright and italic, Latin only) | `@fontsource-variable/faustina` 5.3.1 | OFL-1.1 | `/adaptive-intelligence/ethics` |
| Chonburi (400, Latin only) | `@fontsource/chonburi` 5.3.1 | OFL-1.1 | `/adaptive-intelligence/open-problems` |
| Red Hat Display (variable, weight, Latin only) | `@fontsource-variable/red-hat-display` 5.3.1 | OFL-1.1 | `/adaptive-intelligence/careers` |
| Xanh Mono (400, upright and italic, Latin only) | `@fontsource/xanh-mono` 5.3.1 | OFL-1.1 | `/adaptive-intelligence/contact` |

## Drawn in code (own work)

The decade ruler, the odometer, the oscilloscope graticules, the datasheet schematics (RC circuit, cable tree) and the
characteristic curves are SVG written for this site; the curves are computed from the equations in
`lib/adaptive-intelligence/neuro.ts`. The chart-paper grid is CSS gradients and the spike rule is an inline SVG polyline. None of it is a file.
