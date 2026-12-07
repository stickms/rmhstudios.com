# RMH Datacenter: asset record

One row per file served from this folder (docs/design-sources.md, SR4 to SR7).

| File                     | Source                                                                                                                                                                                                                                        | Author and licence                                                                                                                                              | Date       | What was changed                                                                                                                                                                                                                              |
| ------------------------ | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------- | ---------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `black-marble-2048.webp` | NASA Earth Observatory, "Earth at Night / Black Marble: Flat Maps", `BlackMarble_2016_01deg.jpg` (https://science.nasa.gov/earth/earth-observatory/earth-at-night/maps/). Shelf row: NASA images and media (docs/design-sources.md section 4) | NASA Earth Observatory image by Joshua Stevens, using Suomi NPP VIIRS data from Miguel Roman, NASA GSFC. Not copyrighted in the US; NASA media guidelines apply | 2026-12-07 | Resized from 3600 x 1800 to 2048 x 1024, converted to greyscale, black level raised and contrast lifted (`linear(1.14, -26)`) so the sea is true black, encoded as WebP. The page's shader tints it sodium amber; nothing else is drawn on it |
| `index-night-wide.webp`  | Rendered by the project from `black-marble-2048.webp` through the index globe's own shader (`components/rmh-datacenter/globe/globe-effect.ts`) in a headless browser at the orbit view, 1600 x 900                                            | Original work of the project, derived from the NASA image above (public domain). The project's own licence applies to the render                                | 2026-12-07 | Screenshot of the shader at the orbit stop, cropped and encoded as WebP. It is the still poster of the same view the live globe draws. The campus labels are SVG text over it, drawn by `lib/datacenter/globe-view.ts`, not part of the file  |
| `index-night-tall.webp`  | As above, at the tall (phone) seating, 560 x 1200                                                                                                                                                                                             | As above                                                                                                                                                        | 2026-12-07 | As above                                                                                                                                                                                                                                      |

## Fonts

Self-hosted from Fontsource packages (SIL Open Font License 1.1) under `app/fonts/vendor/`, each folder with its
`LICENSE` beside it and loaded only by the route that uses it (the generated sheets `app/fonts/dc-*.css`, Latin and
Latin-ext subsets only):

| Face                  | Package                                      | Route                                |
| --------------------- | -------------------------------------------- | ------------------------------------ |
| IBM Plex Mono 400/600 | `@fontsource/ibm-plex-mono`                  | every Datacenter page (chrome)       |
| Unbounded             | `@fontsource-variable/unbounded`             | `/rmh-datacenter`                    |
| Asap Condensed        | `@fontsource/asap-condensed`                 | `/rmh-datacenter/facilities`         |
| Anybody               | `@fontsource-variable/anybody`               | `/rmh-datacenter/facilities/$campus` |
| Big Shoulders Display | `@fontsource-variable/big-shoulders-display` | `/rmh-datacenter/power`              |
| Ibarra Real Nova      | `@fontsource-variable/ibarra-real-nova`      | `/rmh-datacenter/sla`                |
| Instrument Sans       | `@fontsource-variable/instrument-sans`       | `/rmh-datacenter/network`            |
| Geologica             | `@fontsource-variable/geologica`             | `/rmh-datacenter/platform`           |
| Young Serif           | `@fontsource/young-serif`                    | `/rmh-datacenter/sustainability`     |
| Martian Mono          | `@fontsource-variable/martian-mono`          | `/rmh-datacenter/cooling`            |

## Data and code taken from the shelf

Not served from this folder, recorded here because the Datacenter pages ship them (docs/design-sources.md, SR7):

| What | Source | Licence | Where |
| ---- | ------ | ------- | ----- |
| World coastlines, 1:110m land | Natural Earth, through the `world-atlas@2.0.2` TopoJSON package (`land-110m.json`). Reduced to one SVG path by `scripts/gen-network-land.ts` | Natural Earth: public domain. world-atlas: ISC | `lib/datacenter/network-land.ts`, drawn by `/rmh-datacenter/network` |
| 2D simplex noise (GLSL) | `webgl-noise` by Ian McEwan (Ashima Arts) and Stefan Gustavson, https://github.com/stegu/webgl-noise. The notice is kept in the file header | MIT | `components/rmh-datacenter/cooling/thermal-effect.ts` |
| Qualitative line colours | Hue family of ColorBrewer "Dark2" (Cynthia Brewer, Penn State), adjusted for 4.5:1 on the ground; the Apache-2.0 notice is kept in the CSS comment | Apache-2.0 | `components/rmh-datacenter/pages/network.css` |
