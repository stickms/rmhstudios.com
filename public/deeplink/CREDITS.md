# RMH Deeplink asset credits

| File | Source | Author | Licence | URL | Taken | What changed |
| ---- | ------ | ------ | ------- | --- | ----- | ------------ |
| `plate-lateral.webp` | Wikimedia Commons, `File:Gray726.png` (Henry Gray, Anatomy of the Human Body, 1918, plate 726) | Henry Gray | Public domain (a scan of a 1918 US publication; the Commons file page marks it public domain) | https://commons.wikimedia.org/wiki/File:Gray726.png | 2026-12-07 | Converted to greyscale, levels set so the paper is nothing and the engraving is solid, the ink moved to the alpha channel, resized to 1400 by 810 px and saved as WebP. The site prints it as a CSS and SVG mask, so the engraving takes the page's own ink colour. Built by `scripts/deeplink-assets.mjs`. |
| `plate-medial.webp` | Wikimedia Commons, `File:Gray727.png` (Henry Gray, Anatomy of the Human Body, 1918, plate 727) | Henry Gray | Public domain (as above) | https://commons.wikimedia.org/wiki/File:Gray727.png | 2026-12-07 | As above, resized to 1000 by 582 px. |
| `aluminium-512.webp` | ambientCG, Metal011 (Color map, 1K) | ambientCG | CC0 1.0 (https://docs.ambientcg.com/license/) | https://ambientcg.com/a/Metal011 | 2026-12-07 | Reduced to 512 px greyscale, a heavy blur subtracted so only the brushed grain is left, levels centred on light grey, saved as WebP. The capabilities page multiplies it over its own colour. Built by `scripts/deeplink-assets.mjs`. |
| `cajal-purkinje.webp` | Wikimedia Commons, `File:PurkinjeCell.jpg` (Instituto Cajal, Madrid) | Santiago Ramón y Cajal, 1899 | Public domain (author died 1934; published before 1929) | https://commons.wikimedia.org/wiki/File:PurkinjeCell.jpg | 2026-12-07 | The same file as `public/images/adaptive-intelligence/cajal-purkinje.webp`: cropped to the two Purkinje cells and the granule cells, greyscale, levels set so the paper is white, WebP at 432 by 684 px. Shown on the cerebellum plate. |
| `instrument-bench.webp` | Wikimedia Commons, Rigol Spectrum Analyzer DSA 1030A.jpg | Dave Clausen from Brooklyn, NY | CC BY 2.0 | https://commons.wikimedia.org/wiki/File:Rigol_Spectrum_Analyzer_DSA_1030A.jpg | 2026-12-07 | cropped, resized, levels adjusted, tritone #050c08/#2c6b45/#d4f5d9, grain 0.14, vignette; encoded as WEBP at 960 px. Recipe `deeplink-instrument-bench` |
| `methods-board.webp` | Wikimedia Commons, Microscope close-up of blown step-down regulator on laptop PCB.jpg | Profpcde | CC0 1.0 | https://commons.wikimedia.org/wiki/File:Microscope_close-up_of_blown_step-down_regulator_on_laptop_PCB.jpg | 2026-12-07 | cropped, resized, levels adjusted, tritone #02100a/#17503a/#e0a766, grain 0.1; encoded as WEBP at 1100 px. Recipe `deeplink-methods-board` |

The earlier atlas and region artwork (the three `brain-plate*.webp` files and `brain-stipple.bin`, origin not recorded)
was deleted with the pages that used it, in chunk 2.

## Type

Chunk 1 (index, glossary, charter, bibliography): DM Serif Display, Bellefair, STIX Two Text and Brygada 1918.

Chunk 2 (atlas, regions, capabilities, co-scientist), each loaded only by the route that uses it: Cardo (atlas),
Old Standard TT (regions), Antonio and Chivo Mono (capabilities index), Fira Sans (capability protocols) and Zilla
Slab (co-scientist). All are Fontsource packages vendored under `app/fonts/vendor/`, Latin subset, with the SIL Open
Font License text beside each family (Cardo, Old Standard TT, Fira Sans, Zilla Slab, Antonio and Chivo Mono are all
OFL 1.1).
