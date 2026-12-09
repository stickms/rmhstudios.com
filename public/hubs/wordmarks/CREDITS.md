# Wordmark subsets

The face of each destination's own wordmark, cut to the glyphs of its name for the hubs (`/ventures`, `/services`) by
`scripts/subset-wordmarks.mjs`. Each is a modified version of an OFL-1.1 family: renamed, instanced and subset. The
licence text of every source is in `OFL.txt` beside this file. Source files are the Fontsource copies vendored under
`app/fonts/vendor/`. Taken 2026-12-07; the licence was read in each package's `LICENSE`.

| File | Source face | Package | Author (as in the font) | Licence | Size | Changes |
| ---- | ----------- | ------- | ----------------------- | ------- | ---- | ------- |
| `capital.woff2` | Bodoni Moda 600, optical size 48 | `@fontsource-variable/bodoni-moda` (Fontsource, from Google Fonts) | Owen Earl | OFL-1.1 | 2384 B | Static instance cut with fontTools, reduced to the glyphs of "RMH Capital", family renamed "Hub Wordmark capital", woff2 |
| `adaptive.woff2` | Fraunces Italic 600 italic, optical size 72 | `@fontsource-variable/fraunces` (Fontsource, from Google Fonts) | Undercase Type (Phaedra Charles, Flavia Zimbardi) | OFL-1.1 | 4276 B | Static instance cut with fontTools, reduced to the glyphs of "Adaptive Intelligence", family renamed "Hub Wordmark adaptive", woff2 |
| `datacenter.woff2` | IBM Plex Mono 600 | `@fontsource/ibm-plex-mono` (Fontsource, from Google Fonts) | IBM Corp. (Mike Abbink, Bold Monday) | OFL-1.1 | 1384 B | Static instance cut with fontTools, reduced to the glyphs of "RMH Datacenter", family renamed "Hub Wordmark datacenter", woff2 |
| `deeplink.woff2` | EB Garamond 600 | `@fontsource-variable/eb-garamond` (Fontsource, from Google Fonts) | Georg Duffner, Octavio Pardo | OFL-1.1 | 3664 B | Static instance cut with fontTools, reduced to the glyphs of "RMH Deeplink", family renamed "Hub Wordmark deeplink", woff2 |
| `pmc.woff2` | Archivo 800, width 100 | `@fontsource-variable/archivo` (Fontsource, from Google Fonts) | Omnibus-Type | OFL-1.1 | 1356 B | Static instance cut with fontTools, reduced to the glyphs of "RMH PMC", family renamed "Hub Wordmark pmc", woff2 |
| `elections.woff2` | Space Grotesk 700 | `@fontsource-variable/space-grotesk` (Fontsource, from Google Fonts) | Florian Karsten | OFL-1.1 | 1904 B | Static instance cut with fontTools, reduced to the glyphs of "RMH Elections", family renamed "Hub Wordmark elections", woff2 |
| `research.woff2` | Playfair Display 700 | `@fontsource-variable/playfair-display` (Fontsource, from Google Fonts) | Claus Eggers Sørensen | OFL-1.1 | 2352 B | Static instance cut with fontTools, reduced to the glyphs of "RMH Research", family renamed "Hub Wordmark research", woff2 |
| `homes.woff2` | Familjen Grotesk 700 | `@fontsource-variable/familjen-grotesk` (Fontsource, from Google Fonts) | Familjen | OFL-1.1 | 1356 B | Static instance cut with fontTools, reduced to the glyphs of "RMHHomes", family renamed "Hub Wordmark homes", woff2 |
| `ladder.woff2` | IBM Plex Sans Condensed 700 | `@fontsource/ibm-plex-sans-condensed` (Fontsource, from Google Fonts) | IBM Corp. (Mike Abbink, Bold Monday) | OFL-1.1 | 1256 B | Static instance cut with fontTools, reduced to the glyphs of "RMHLadder", family renamed "Hub Wordmark ladder", woff2 |
| `rideshare.woff2` | DM Mono 500 | `@fontsource/dm-mono` (Fontsource, from Google Fonts) | Colophon Foundry | OFL-1.1 | 1352 B | Static instance cut with fontTools, reduced to the glyphs of "RMH Rideshare", family renamed "Hub Wordmark rideshare", woff2 |
| `rebar.woff2` | Alegreya 700 | `@fontsource-variable/alegreya` (Fontsource, from Google Fonts) | Juan Pablo del Peral | OFL-1.1 | 2564 B | Static instance cut with fontTools, reduced to the glyphs of "Rebar Rutabaga", family renamed "Hub Wordmark rebar", woff2 |
| `rebar-amp.woff2` | UnifrakturMaguntia 400 | `@fontsource/unifrakturmaguntia` (Fontsource, from Google Fonts) | J. Victor Gaultney (after Peter Wiegel) | OFL-1.1 | 3360 B | Static instance cut with fontTools, reduced to the glyphs of "&", family renamed "Hub Wordmark rebar-amp", woff2 |
| `cars.woff2` | Marcellus SC 400 | `@fontsource/marcellus-sc` (Fontsource, from Google Fonts) | Astigmatic (Brian J. Bonislawsky) | OFL-1.1 | 1944 B | Static instance cut with fontTools, reduced to the glyphs of "RMH Cars", family renamed "Hub Wordmark cars", woff2 |
| `fashion.woff2` | Italiana 400 | `@fontsource/italiana` (Fontsource, from Google Fonts) | Santiago Orozco | OFL-1.1 | 1620 B | Static instance cut with fontTools, reduced to the glyphs of "RMH Fashion", family renamed "Hub Wordmark fashion", woff2 |

Total 30772 B for 14 files. The Med Schools wordmark is DM Sans 700, already loaded by the site.
