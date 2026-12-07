# RMH Deeplink asset credits

| File | Source | Licence | Note |
| ---- | ------ | ------- | ---- |
| `brain-plate.webp` | origin not recorded | unknown | Shipped before the provenance record (SR4). Used only by the legacy atlas and region pages. |
| `brain-plate-vellum.webp` | origin not recorded | unknown | As above. |
| `brain-plate-carmine.webp` | origin not recorded | unknown | As above. |
| `brain-stipple.bin` | origin not recorded | unknown | Point data for the legacy brain tour. Read by `components/deeplink/BrainTour`. |

Chunk 1 of the redesign (the index, glossary, charter and bibliography) adds no file to this folder. Its recording
raster is computed in the browser from a seeded generator (`components/deeplink/math/raster.ts`), and its type is
self-hosted under `app/fonts/vendor/` with the SIL Open Font License text beside each family: DM Serif Display, Bellefair,
STIX Two Text and Brygada 1918.
