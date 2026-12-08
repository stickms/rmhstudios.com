# RMHHomes credits

| Asset | Source | Licence | Where |
| ----- | ------ | ------- | ----- |
| Familjen Grotesk (variable, Latin subset): the wordmark, headings and all text | Fontsource `@fontsource-variable/familjen-grotesk` | OFL-1.1 | `app/fonts/vendor/@fontsource-variable/familjen-grotesk/` (licence beside it); every route of the site, through `app/fonts/homes.css` |
| Sofia Sans Extra Condensed (variable, Latin subset): every price, lot number, count and big figure | Fontsource `@fontsource-variable/sofia-sans-extra-condensed` | OFL-1.1 | `app/fonts/vendor/@fontsource-variable/sofia-sans-extra-condensed/` (licence beside it); every route of the site, through `app/fonts/homes.css` |
| Paper grain | ambientCG Paper001 | CC0-1.0 | `public/homes/paper-grain.webp`, recorded in `public/homes/CREDITS.md` |
| Base map | OpenStreetMap raster tiles, credit "Map data © OpenStreetMap contributors" shown in the footer and the map's attribution | ODbL (tiles are not committed; the source was already in use by the previous map) | `components/homes/index/map-style.ts` |
| The mark, lot pins, lot-bins, price ruler, film strip, stair profile, elevation drawings, tape rows, squarified plan, plan symbols, the menu's plan glyphs, the yard sign, the key cabinet's hooks, keys and tags | Drawn in code for this site; no outside source | ours | `components/homes/`, `lib/homes/{plat,compare-sheet,stair,treemap,plan}.ts`. The plan's layout is the squarified treemap method of Bruls, Huizing and van Wijk (2000), written from the paper's description. |

Faces removed in the site scheme pass (2026-12-08, `docs/superpowers/specs/2026-12-07-homes-site-scheme.md`): Gelasio, Spline Sans, Spline Sans Mono, Kumbh Sans, Bowlby One, Hepta Slab, DM Sans as the Homes body face, and the ambientCG Cardboard001 texture. Their vendor folders and `public/homes/cardboard.webp` are deleted.
