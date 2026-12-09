# RMH Cars + Rideshare: page identities design (2026-12-07)

> Superseded in part by [the Cars site scheme](2026-12-07-cars-site-scheme.md): the page metaphors here stand, but the per-page grounds, faces and palettes of this document are replaced by one coach-house scheme across every page and both apps.

Scope: `app/routes/rmh-cars.tsx`, `app/routes/rmh-cars/**`, `components/rmh-cars/**`, `components/rideshare/**`, `lib/rideshare/**`.
Inputs read: `design.md`, `docs/design-sources.md`, the brief, the code, and screenshots of the running base
(`/tmp/claude-0/s/499345330735/scratchpad/shots/cars/base/`; the tiled `-sheet-` PNGs failed in `contact.mjs` on this machine, so the
per-page captures at 1280 and 390 were read one by one).

## 0. Inventory

| # | Template | URLs | Component today | Public |
|---|---|---|---|---|
| 1 | index | `/rmh-cars` | `HomePage` | sitemap |
| 2 | models index | `/rmh-cars/models` | `ShowroomPage` (turntable + picker, bays, line-up) | sitemap |
| 3 | model (param `$model`) | `/rmh-cars/models/{x,comfort,black,green,xl,bike,heli}` (allow-list `MODEL_SLUGS`; the brief lists bike, black, comfort, green, heli, x, xl) | `ModelPage` | sitemap |
| 4 | fares | `/rmh-cars/fares` (via `$page`) | `FaresPage` + `FareEstimator` | sitemap |
| 5 | heritage | `/rmh-cars/heritage` | `HeritagePage` (`PinnedChapters`, `CoachHouseHalls`, lexicon) | sitemap |
| 6 | ownership | `/rmh-cars/ownership` | `OwnershipPage` | sitemap |
| 7 | safety | `/rmh-cars/safety` | `SafetyPage` | sitemap |
| 8 | rideshare | `/rmh-cars/rideshare` | `RidesharePage` (classes, how a trip runs, estimator) | sitemap |
| 9 | ride app | `/rmh-cars/ride` | `RidePage` (604 lines) + `components/rideshare/*` (map, class picker, chat, tip, rating, history) | auth-gated, not in sitemap |
| 10 | drive app | `/rmh-cars/drive` | `DrivePage` (568 lines) + earnings, payout, location share | auth-gated, not in sitemap |
| chrome | layout, nav, footer, menu, wipe, 404, error | `app/routes/rmh-cars.tsx`, `Layout`, `shared.tsx`, `StatusPage` | all routes |

Routing facts that bound the design: the five editorial pages share one route record `$page` (keep it, entry-bundle cost); `ride`/`drive`
are full-screen apps behind sign-in (an unauthenticated visitor sees the sign-in notice in `AppFrame`); `RideMap` is react-map-gl + MapLibre
over OpenStreetMap raster tiles (OSM is ODbL: already in use, unchanged); the 3D hull comes from `lib/rideshare/cars.ts` (`CAR_BODIES`,
data-only silhouettes), drawn by `LiquidCarStage` (three.js, lazy) and `CoachSilhouette` (SVG).

## 1. What repeats today

From the base screenshots: every page opens with the same framed hero (claret panel, gilt corner flourishes, crown at the top edge, a
kicker in letterspaced small-caps, a huge Marcellus SC title), the same two wheel drawings behind it, the same dotted gilt frieze under
it, then `rmhc-frame` boxes with corner ornaments for every block, claret-to-black gradient ground on every page, and the same closing band.
Heritage (pinned chapters), fares (pinned chapters), model, showroom and ownership differ in content but share the grammar (framed box,
kicker, title, lede, gilt button) and the one palette (claret + gilt + cream). Tested at thumbnail size, index, fares, heritage and model
are mistakable. Kill: the framed hero, `FrameOrnament` corners, wheel backdrop, `AcanthusFrieze`, `ClosingBand`, `PageHero`/`SectionHead` as
page-level components, the all-pages claret gradient. Keep as chrome only: crown mark, Marcellus SC wordmark, gilt hairline.

## 2. Brand thread (what stays shared, and why)

The visitor must know they are in the Royal Mews of RMH Cars on every page, including ones whose ground is white or motorway-blue. The
thread is chrome and nothing else:

- **Wordmark and crown.** The existing crown glyph plus "RMH Cars" in Marcellus SC (already self-hosted and preloaded). Marcellus SC is
  used for the wordmark, the footer directory headings and the 404, never as a page display face.
- **The coach-black bar and gilt hairline.** A 56px (64px at 390) top bar, always `#0b0809` with a 1px gilt `#d4af5a` hairline under it, on
  every page, in every page palette (text `#f2e9d8` on it is 16.55:1; gilt on it 9.57:1). It is the one constant colour on the site.
  The nav items (Showroom, Rideshare, Tariff, Safety, Ownership, Heritage; Ride and Drive as two buttons) stay; the active item gets an
  underline AND `aria-current="page"` (not colour alone). Below 900px the bar holds "Menu".
- **Menu overlay = a coach door.** The existing `PageWipe` is reduced to a 240ms two-leaf door slide in the chrome colour (still path: an
  instant cut). The menu is a full-height list of the same links, each shown with the model silhouette of its page (for Showroom the
  seven names with epithets).
- **Footer = a livery board.** A coach-black strip: seven model names with epithets in one line (wraps at 390), the tariff in one line, the
  "design study" disclosure sentence (kept), the hairline, back link to RMH Studios. Same content as now, no frame, no frieze.
- **404/error = "The door is closed".** One coach door, shut, drawn in SVG in chrome colours; a keyhole; buttons "Back to the yard" and
  "Request a ride". Error variant: the door ajar with the message and the retry. Only place a gilt frame survives, because it is chrome.
- **Scoped palettes (mechanism).** Every page root is `<div class="rmhc-pg" data-pg="fares">`; `rmh-cars.css` defines
  `.rmhc-pg[data-pg="fares"] { --pg-bg; --pg-ink; --pg-muted; --pg-accent; --pg-line; --pg-accent-ink }`, and a single `@theme inline`
  binding maps `--color-pg-*` to those variables, so classes read `bg-pg-bg text-pg-ink`. Chrome reads `--chrome-*` only (fixed). Model
  pages override the group per `data-model="x|comfort|…"` on the same root. No colour in a class string (`local/no-raw-palette-color`).
  The group replaces `.rmhc-root`'s forced dark lacquer; the site ignores Day/Night today and keeps ignoring it (documented: each page
  carries its own ground, and its contrast is pinned by its own test, see Risks).
- **Voice.** Unchanged: the coach-house register of the existing copy; every string stays a literal `t()` default under `c-rmh-cars`.

## 3. References (SR1)

Site as a whole:

- [Maserati MC20 by MediaMonks, Awwwards SOTD](https://webbyawards.com/crafted-with-code/maserati-mc20): took the pacing idea of one hero object lit differently chapter to chapter, and that the object, not the chrome, carries the page. Left its WebGL scenes, audio, copy and any car model; ours is the project's own hull data.
- [Hispano Suiza Cars, homepage scroll](https://www.awwwards.com/inspiration/homepage-scroll-hispano-suiza-cars): took the idea of a heritage marque using sideways travel on the home page and a very restrained chrome. Left its layouts, type and photography.
- [London Transport Museum, "London by Design"](https://ltmuseum.co.uk/visit/museum-guide/london-design): took the lesson that a transport brand holds together through a few fixed things (roundel, map, one alphabet) while each poster is its own picture; this is the brand-thread rule above. Left its roundel, Johnston lettering and posters.
- [Hoverstat.es](https://www.hoverstat.es): browsed for unconventional navigation; no single page copied.

Per template (non-web where it fits):

- Index: [Hispano Suiza Cars homepage scroll](https://www.awwwards.com/inspiration/homepage-scroll-hispano-suiza-cars) (sideways spine, see above); and gas-lit street photography of London mews (no source image used): took the idea of lamp-light as the only illumination and a pointer as the lantern. Left any photograph.
- Models index: ISO 5457 drafting sheets and the [Smithsonian ship-plan sheets](https://www.si.edu/openaccess) (title block, grid references A-G, dimension lines): took the sheet furniture (border, zone letters, title block, dimension arrows). Left the plans themselves.
- Model: [Library of Congress "Free to Use" circus and theatre bills](https://www.loc.gov/free-to-use/) and Victorian coach-builders' plates: took one big fat-face name on a flat colour field with a small engraved plate. Left their pictures and wording.
- Fares: [the taximeter](https://en.wikipedia.org/wiki/Taximeter) and thermal till rolls: took the 7-segment fare readout and the long narrow receipt strip with a perforated end. Left any manufacturer's trade dress.
- Heritage: [The Pudding visual essays](https://pudding.cool) (one long scroll with a single drawn line carrying the story) and the [Museum of London homepage timeline](https://torchbox.com/work/museum-london/): took the single continuous line that the reader follows and the date-first labelling. Left their charts and code.
- Ownership: the UK vehicle service-history book and [Logbook (vehicle)](https://en.wikipedia.org/wiki/Logbook_(vehicle)): took the stamped boxes per interval, a signature line, perforated tear-off slips. Left the DVLA/V5 layout and trade dress.
- Safety: [UK road-sign design, Kinneir and Calvert, the Transport typeface](https://en.wikipedia.org/wiki/Transport_(typeface)) and motorway gantries: took blue panels with white legends, a border line, a direction arrow, three panels in sequence. Left the Transport typeface and official sign artwork.
- Rideshare: [Harry Beck's Tube diagram](https://en.wikipedia.org/wiki/Tube_map): took 45-degree-only routing, ticks for stations, one line per class. Left TfL's map, roundel and Johnston.
- Ride app: [Interface In Game](https://interfaceingame.com) navigation screens (route-first, one sheet of controls over the map): took the single bottom sheet over a map with big numerals. Left any game's art.
- Drive app: [glass cockpit displays](https://en.wikipedia.org/wiki/Glass_cockpit) and Airbus's B612 legibility brief: took the cockpit idea (few big numerals, a status annunciator row, phosphor on black). Left any avionics vendor's layout.

## 4. Shelf assets and fonts (all brought in and recorded, never hot-linked)

Fonts are Fontsource, OFL-1.1, self-hosted through `pnpm fonts:generate`/`fonts:vendor`, `font-display: optional` like the existing `rmh-cars.css`,
with the OFL text beside them. Checked against `app/fonts/*.css`: none of these is used by another venture site (the current list is Alegreya,
Archivo, Bodoni Moda, Cinzel, Cormorant, EB Garamond, Fraunces, Great Vibes, IBM Plex, IM Fell, Italiana, JetBrains, Lora, Marcellus, Newsreader,
Patrick Hand, Pinyon, Playfair, Press Start 2P, Rozha One, Source Serif 4, Space Grotesk/Mono, Spectral, Unifraktur). Checked on the npm registry on
2026-12-07: all `OFL-1.1`. Other agents choosing in parallel could collide: re-grep `app/fonts/` before committing each face.

| Page | Face | Package | Weights/files | Notes |
|---|---|---|---|---|
| index | Instrument Serif (400, 400 italic) | `@fontsource/instrument-serif` | 2 latin woff2, ~30 KB | |
| models index | Barlow Condensed (500, 700) | `@fontsource/barlow-condensed` | 2 latin, ~35 KB | |
| model | Abril Fatface (400) | `@fontsource/abril-fatface` | 1 latin, ~20 KB | |
| fares | Cutive Mono (400) | `@fontsource/cutive-mono` | 1 latin, ~15 KB | the 7-segment digits are drawn SVG, no font |
| heritage | Libre Caslon Display (400) | `@fontsource/libre-caslon-display` | 1 latin, ~25 KB | |
| ownership | Alfa Slab One (400) | `@fontsource/alfa-slab-one` | 1 latin, ~25 KB | |
| safety | Atkinson Hyperlegible (400, 700) | `@fontsource/atkinson-hyperlegible` | 2 latin, ~40 KB | body and display |
| rideshare | Unbounded (variable subset, 500-800) | `@fontsource/unbounded` | 1 latin, ~35 KB | |
| ride app | DM Sans + DM Mono (the app tier's own, already shipped) | n/a | n/a | no new file |
| drive app | B612 Mono (400, 700) | `@fontsource/b612-mono` | 2 latin, ~45 KB | Airbus cockpit legibility face |

Body text on all editorial pages stays Lora (already loaded and preloaded) for continuity; the apps use their app text.
Each face loads only with its route (`head().links` on the page's own route file where it has one, or via the `$page` record's `head` keyed
by slug: `fontsCss` per page file, `font-display: optional`, one preload for the display face). Marcellus + Marcellus SC stay for chrome.

Pictures and textures (record rows go in a new `public/images/rmh-cars/CREDITS.md`; the folder already holds 5 unrecorded JPGs, so its row in
`asset-provenance-baseline.json` is lowered when the record lands, and the record says those five are the project's own generated renders, with
the generator named once the author confirms):

| Asset | Source (shelf row) | Item | Licence | Used by | Why |
|---|---|---|---|---|---|
| Hansom cab photograph | The Met Open Access, CC0 (`ship`) | [Hansom Cab #3904, Brewster & Co., 1884, object 379359](https://www.metmuseum.org/art/collection/search/379359), image `DP881330.jpg` | CC0 (Met marks Public Domain: re-check on the item page the day it is taken) | heritage (hackney), model x | The hansom is the London hackney |
| Brougham photograph | Met | [Brougham #3301, Brewster & Co., 1877, object 378294](https://www.metmuseum.org/art/collection/search/378294), `DP879465.jpg` | CC0 | heritage, model comfort | the brougham itself |
| Landau photograph | Met | [Landau #923, Brewster & Co., object 379658](https://www.metmuseum.org/art/collection/search/379658), `DP877590.jpg` | CC0 | heritage, model black | the landau itself |
| Wagonette photograph | Met | [Wagonette #379, Brewster & Co., object 380007](https://www.metmuseum.org/art/collection/search/380007), `DP878901.jpg` | CC0 | heritage, model xl | benches in rows, as a char-a-bancs (stated as "the nearest body in the Met's collection" in the caption) |
| Balloon ascent | Met | [Knob depicting a balloon ascent, ca. 1783, object 191564](https://www.metmuseum.org/art/collection/search/191564), `DP-16194-053.jpg` | CC0 | heritage, model heli | a 1783 balloon of the Montgolfier moment, contemporary |
| Draisine print | Library of Congress Free to Use (`per item`) | [A match between a race horse, and a hobby horse, etching, 1818-21, item 2014649017](https://www.loc.gov/pictures/item/2014649017/), "No known restrictions on publication" | PD | heritage, model bike | a real draisine in a contemporary print (replaces the Daumier "My bicycle!" lithograph, whose picture is an allegory of Peace on a cannon, review 2026-12-07) |
| Bersey electric cab | Wikimedia Commons (`per item`) | [File: Bersey Electric Cab (1896).jpg](https://commons.wikimedia.org/wiki/File:Bersey_Electric_Cab_(1896).jpg), tagged Public domain | PD (read the file page on the day; if it reads otherwise, fall back to [File: Bersey cab.png](https://commons.wikimedia.org/wiki/File:Bersey_cab.png), also tagged PD; the CC BY-SA 4.0 Science Museum photographs are `ask` and are not used) | heritage, model green | the Hummingbird itself |
| Draisine | Wikimedia Commons | [File: Draisine or Laufmaschine, c. 1820, Heidelberg](https://commons.wikimedia.org/wiki/File:Draisine_or_Laufmaschine,_c._1820_-_Kurpf%C3%A4lzisches_Museum_der_Stadt_Heidelberg_-_Heidelberg,_Germany_-_DSC01526.jpg), tagged Public domain | PD (re-read) | model bike, heritage (optional second image) | the actual dandy horse |
| Brick wall texture | Poly Haven (`ship`) | [Brick Wall 001](https://polyhaven.com/a/brick_wall_001), Rob Tuytel (processing) and Dimitrios Savva (photography) | CC0 | index (yard wall) | the mews wall; re-encode to a 768px JPEG q70, about 90 KB |
| Cobblestone | Poly Haven | [Cobblestone Floor 01](https://polyhaven.com/a/cobblestone_floor_01), Rob Tuytel | CC0 | index (yard floor strip) | 1k diffuse is 459 KB: ship a 512px q65 crop, about 70 KB |
| Studio HDRI | Poly Haven | [Studio Small 08](https://polyhaven.com/a/studio_small_08) (name exists in the API) | CC0 | model (lit turntable, optional) | softbox light for the lacquer pass; 1k `.hdr` to a 256px PMREM at runtime, or skip and use two directional lights if the bytes are not worth it |

Every Met and Commons image is processed through `pnpm images:variants` (two widths, AVIF/WebP as the pipeline does), tone-mapped per page
with CSS (`mix-blend-mode`/`filter` on the picture, not a re-edited file), and gets a row: file, source, author (Brewster & Co. photograph /
Daumier / unknown), licence, link, date taken, changes. Total picture weight added to the site is about 0.9 MB across routes, each route
loading only its own (index 160 KB, models 0, model 70 KB per instance, heritage 360 KB lazily by chapter).

No other assets: everything else (door, silhouettes, wheel, receipt, signs, map, meter digits, stamps) is drawn in SVG/CSS by the engineer, recorded as
"original" in `CREDITS.md` only if it ships as a file.

## 5. Page designs

Palette contrast numbers are WCAG 2.1 ratios computed with a script (`/tmp/claude-0/s/499345330735/scratchpad/cr.py`). Text pairs are listed
foreground on background. Control boundaries use the accent or ink at 3:1 or better on the page ground. `--pg-*` names below are the scoped variables.

### 5.1 Index `/rmh-cars`

**Concept.** The mews at dusk: a yard wall with seven coach-house doors in a row, and your pointer is the lantern.

**Layout grammar.** Horizontal scroller (poster-width wall). A pinned section whose vertical scroll translates a 7-door-wide wall sideways
(GSAP ScrollTrigger scrub, like `Procession` today). Order: an opening panel (name, one line, the two actions), the seven doors, a closing
panel with the tariff line and the three promises as a single plaque. Below 900px or reduced motion: the wall becomes a vertical list of doors,
each full width, no pinning.

**Palette** (`data-pg="index"`): ground `#0f0c14`, wall wash `#2a1d22`, ink `#f1e8d6`, muted `#b8aebf`, lamp `#f6c667`.
Pairs: ink on ground 15.93:1; muted on ground 9.09:1; lamp on ground 12.18:1; ground on lamp (button text) 12.18:1; ink on wall wash 13.30:1.
Button boundary (lamp on ground) 12.18:1.

**Typography.** Instrument Serif. Title "RMH Cars" 168px at 1280 (`clamp(96px, 14vw, 200px)`), line height 0.9, tracking -0.02em, italic for the
tagline. Door numbers I to VII in DM Mono 12px. Door names Instrument Serif 40px; epithets Lora italic 16px. New sizes are steps added to the scale,
not arbitrary values.

**Signature element: "The lantern".** The wall is the Brick Wall 001 texture, darkened with a CSS multiply layer to 0.12 luminance. A
radial lamp (a CSS mask `radial-gradient` at `--lx --ly`, radius 260px, driven by pointer or, on touch, by the horizontal scroll position and the door
in focus) reveals the brick and the door lacquer. Each door is an SVG panel (recessed panel, gilt line) containing that model's side elevation from
`CoachSilhouette` (data: `CarBodySpec`, drawn at fleet scale so the bike is small and the helicopter is not on the ground) standing in its door, with
the metres length written under it from `bodyDimensions`. Door is a link to `/rmh-cars/models/$slug`; hover or focus opens the door 30 degrees (CSS
transform on the leaf, `transform-origin` on the inline-start edge) and shows the epithet. Built with: CSS mask + one `pointermove` handler (rAF throttled,
stops when the pointer leaves, the tab hides, or the section is off screen), GSAP ScrollTrigger for the sideways travel, SVG for doors. No WebGL.

**Motion and still path.** Sideways travel scrubs with scroll (0.4s smoothing); lamp follows the pointer; doors ease open 240ms. Still path
(`motionStill()` and `prefers-reduced-motion`): no pin, vertical stack, wall fully lit (no mask), doors drawn open-state neutral, everything
readable. The old `LiquidReveal`, `Tunnel`, `Cylinder`, `Flythrough`, `MomentumField` effects are dropped from this page (their code stays in
`venture-fx`; a page used 6 of them, which is what made it read as a catalogue of effects).

**Assets.** Instrument Serif; Brick Wall 001 and Cobblestone Floor 01 (Poly Haven, CC0, rows in `public/images/rmh-cars/CREDITS.md`); no other.

**Must keep.** The nav links to showroom, ride and drive; "Request a ride" and "Tour the showroom" CTAs; the two-houses explanation (showroom,
yard); the fleet procession at one scale with names, epithets, links; the tariff in one line from `FARE_RATES` with min and class range; the three
promises (chat closes itself, report within `RIDE_REPORT_WINDOW_DAYS` days, a block works both ways) with the link to safety; the lineage list linking
heritage; the closing "The coach is at the door." with both CTAs; `head()` with `buildMeta`/`buildCanonical` and the `section` `cars` card.

**Cost.** Entry: nothing new. Route chunk: GSAP ScrollTrigger (already in the site's lazy chunk for the current page), ~160 KB pictures, ~30 KB font, no three.js.
Frame time target under 4 ms scripting per frame on a 4x-throttled mid phone.

### 5.2 Models index `/rmh-cars/models`

**Concept.** A coachbuilder's drawing office: seven bodies on one sheet at one scale, with a title block, that you can sort and measure.

**Layout grammar.** Specimen sheet / catalogue grid on drafting paper: A-G column letters and 1-4 row numbers on a bordered sheet, bodies
placed by a chosen axis. A control strip at the top (a `Tabs` strip from `components/ui`) sorts the seven by Length, Seats, Pickup, Fare multiplier;
a toggle "Overlay at one scale" stacks all seven on a common ground line. A title block (bottom-right) names the selected body and its figures. The turntable
is kept as "Model room": the selected body in 3D inside the sheet's lower band, not as the page's hero.

**Palette** (`data-pg="models"`): paper `#e6edf3`, ink `#12284d`, muted `#4a5f7a`, blue-line `#1c4fd1`, grid `#bccbdb` (decorative only).
Pairs: ink on paper 12.37:1; muted on paper 5.54:1; blue-line on paper 5.75:1. Control boundary blue-line on paper 5.75:1 (above 3:1).

**Typography.** Barlow Condensed 700, uppercase, 56px page title ("THE SHOWROOM"), 28px body names, 13px zone letters, tracking +0.04em; dimensions in DM Mono 12px.
Epithets in Lora italic 15px.

**Signature element: "The sorting sheet".** The seven `CoachSilhouette` elevations are drawn on one SVG sheet (viewBox in metres x 40 so one scale is
true), each with dimension lines (length, height, wheelbase: from `bodyDimensions`). Choosing a sort axis re-lays the sheet: bodies FLIP to their new cells
(GSAP Flip, 500ms), dimension lines redraw (stroke-dashoffset), and a ruler along the bottom shows the axis (metres, seats, minutes, x multiplier). "Overlay"
collapses all seven onto a ground line with transparency so the reader sees the family resemblance, which is the page's whole point (one hull, seven bodies).
Data: `useModels()` (`CarBodySpec`, `RideClassInfo`).

**Motion and still path.** FLIP and line draw only on user action; no ambient loop. Still: the new order applies instantly and lines are drawn.
Keyboard: sort tabs are the `Tabs` pattern; each body is a link with a name, "RMH-Comfort, 5.12 m, 4 seats, view the model".

**Assets.** Barlow Condensed; nothing pictorial (the sheet is the picture). The 3D room uses the existing hull stage, re-inked in blue-line.

**Must keep.** The picker of seven with the 3D turntable and its drag/ripple/rotate controls and fallback silhouette; every body's link to its model page;
the scale line-up; `description` for assistive tech of the stage; the one-hull explanation text; `head()` and card.

**Cost.** three.js stays in the lazy turntable chunk (unchanged); GSAP Flip is a plugin of the already-loaded GSAP (about 12 KB).

### 5.3 Model `/rmh-cars/models/$model`

**Concept.** The body's own motor-show poster: its livery fills the page, its name set like a coach-bill, with the carriage it descends from pinned beside it.

**Layout grammar.** Split-screen poster: left 58% a flat livery colour field with the name stacked at poster size and the maker's plate; right 42% a
sticky pane that holds the 3D body on top and the ancestor photograph below, scrolling the draught, the tariff and the neighbours past it. At 390 it
is a single poster column: name, 3D, ancestor, figures.

**Palette per instance** (scoped `data-model`, from each model's `livery` string). Text pairs on the field:

| Model | Field | Ink | Ink contrast | Plate/accent | Accent contrast |
|---|---|---|---|---|---|
| x (scarlet over black) | `#b3201d` | `#fff4ea` | 6.17:1 | `#ffd9cc` | 5.11:1 |
| comfort (claret, gilt line) | `#6b1426` | `#f8e9ec` | 10.19:1 | `#e9c3cb` | 7.49:1 |
| black (coach black, double gilt) | `#121110` | `#f0e6cc` | 15.18:1 | gilt `#d4af5a` | 9.05:1 |
| green (coachwork green, gilt waistline) | `#1d5a3b` | `#eef5ea` | 7.33:1 | `#cfe4d1` | 6.08:1 |
| xl (scarlet and ivory) | ivory `#efe7d2` | `#2a0f0f` | 14.51:1 | scarlet `#a3201d` | 6.12:1 |
| bike (gilt frame, scarlet guards) | gilt `#d9a93a` | `#2b1a05` | 7.73:1 | scarlet `#6e1510` | 5.45:1 |
| heli (coach black, gilt rotor band) | `#14171c` | `#efe6d0` | 14.46:1 | gilt `#d4af5a` | 8.62:1 |

(The bike scarlet is darkened from the first try, `#8e1d18`, which computed 4.14:1 and failed.) A test in `lib/rmh-cars/__tests__` asserts these pairs.

**Typography.** Abril Fatface for the name, 14vw capped at 220px, line height 0.88, stacked by hyphen ("RMH" over "COMFORT"); epithet in Lora italic 28px; plate text in
DM Mono 12px caps. Figures in a definition list, DM Mono 14px.

**Signature element: "The maker's plate and the ghost".** (1) An engraved brass-look plate (SVG, text, gilt stroke on the livery field: no gradients needed) with the model name, the
metres length, seats, drivetrain, livery. (2) The ancestor photograph sits behind the 3D body as a ghost (opacity 0.18, `mix-blend-mode: luminosity`, positioned so the carriage and
the car share a ground line), and scrolling cross-fades it: scroll drives a 0 to 1 slider that moves the ghost's opacity from 0.6 to 0 while the wireframe goes from 20% to 100%:
the car literally replaces its ancestor. Built with the existing `LiquidCarStage` (lazy three.js, wireframe re-inked in the accent) + one `<img>` + a scroll-linked CSS
variable (GSAP ScrollTrigger scrub on a single property). Data: `CarBodySpec`, `bodyDimensions`, `modelCopy().ancestor/ancestry/livery`, `SAMPLE_TRIPS` through `fareBreakdown`.

**Per-instance variation (the param route).** Colour from the table above. Image per model: x hansom, comfort brougham, black landau, green Bersey cab, xl wagonette, bike Draisine, heli balloon knob.
Layout variants by body: heli flips the poster vertically (name set vertical on the inline-start edge, 3D pane taller, a sky-gradient-free flat field), bike uses a narrow poster
(name at 11vw, more air) and the draisine photograph, xl uses a wide plate with three rows of seat marks (data: seats), black has a double-line border drawn as two SVG rects. Each variant is a data flag
on a constant per slug (`POSTER_VARIANT`), not a copy of the component.

**Motion and still path.** Scroll cross-fade only; the 3D turntable auto-rotates only while on screen and the tab is visible, and has Pause. Still: no cross-fade, the ancestor sits beside the car
at full opacity, the 3D shows a fixed three-quarter pose (or the SVG silhouette if no WebGL or `lib/low-end.ts`).

**Assets.** Abril Fatface; the per-model Met/Commons picture from section 4 (rows); optional Studio Small 08.

**Must keep.** All dimension fields (length, width, height or mast height, wheelbase or skid spacing, wheel diameter, rotor diameter), seats, typical pickup, fare multiplier, drivetrain, livery;
the three-trip fare table through the live tariff with caption; the "Descended from" ancestry; previous/next door links; Book {name} and Drive {name} actions; per-model `head()` from `MODEL_HEAD`;
`beforeLoad` allow-list.

**Cost.** Per instance: 70 KB picture + 20 KB font + lazy three.js chunk shared with showroom.

### 5.4 Fares `/rmh-cars/fares`

**Concept.** A taxi meter that prints its receipt: the tariff is one sum, shown as the sum itself, and your trip is added up line by line on paper.

**Layout grammar.** Ledger-first, instrument above: a graphite desk with, centred, a 7-segment fare display and below it one long cream receipt strip (a 420px column; it is the page).
The strip holds the five terms (flag-fall, distance, time, class, minimum), the board of every class x three trips, the payout ledger and the tips note, in that order. The whole page
is one column on a desk: no sections side by side.

**Palette** (`data-pg="fares"`): desk `#202124`, paper `#f6f4ee`, ink `#1a1a18`, muted `#5d5a52`, stamp red `#b3261e`, desk text `#e8e6df`.
Pairs: ink on paper 15.85:1; muted on paper 6.26:1; stamp red on paper 5.94:1; desk text on desk 12.89:1; paper on desk (the display's digits) 14.64:1.
Control boundary stamp red on paper 5.94:1.

**Typography.** Cutive Mono 17px on the paper (the receipt), amounts right-aligned with tab leaders (`.....`) in CSS. The page title is not a headline: it is the receipt header "RMH CARS HIRE TARIFF"
in Cutive Mono 20px with a rule. The only big type is the 7-segment display.

**Signature element: "The meter".** A live 7-segment readout drawn in SVG (digit shapes from a segment table, 7 polygons each, unlit segments at 8% opacity so the structure is visible). Inputs: three
`Slider`s (kilometres 1 to 40, minutes 1 to 90, class from the seven) and a "Reset to 8 km, 18 min" button. The readout, the receipt's lines and a totals row are all computed by
`fareBreakdown` (existing `lib/rideshare/geo`), so it is the real tariff. Changing a slider prints new receipt lines (line-by-line reveal, 120ms each), with the term name beside each line. The
`FareEstimator` functionality folds into this (the estimator becomes the sliders). State is not by colour: the minimum-fare floor shows the label "MINIMUM APPLIED" and a stamp glyph.

**Motion and still path.** Digits tick on input (50ms flip per digit, no loop); strip paper unrolls 360ms on first view. Still: instant values, strip fully printed. Keyboard: sliders are the kit's `Slider`; the display
has `aria-live="polite"` text equivalent "Fare $14.22".

**Assets.** Cutive Mono; none. The paper's perforation and tear edge are CSS (`mask` with radial gradients). Recorded: none to record (no file).

**Must keep.** The sum "($2.50 + $1.20 a km + $0.22 a minute) x the class, never less than $4.00" (values from `FARE_RATES`); all five terms with their explanations; the class x three trips table with
caption; the payout ledger (fare, RMH fee %, insurance %, tip passed on, driver takes home, minimum note, from `PAYOUT_RATES`/`PAYOUT_EXAMPLE`); the tips section; the CTA to request a ride and the estimator link;
`PAGE_HEAD.fares`.

**Cost.** Pure SVG/DOM, ~6 KB script, 15 KB font. No canvas.

### 5.5 Heritage `/rmh-cars/heritage`

**Concept.** One road, drawn from 1600 to now, along which the seven ancestors stand like milestones.

**Layout grammar.** Timeline, vertical, a single drawn route: an SVG path (hand-set 45-degree-and-curve line, `stroke-dasharray` driven by scroll) runs down the page's inline-start third; each ancestor is
a milestone beside it: a date plate, the Met/Commons photograph, the name, the ancestry paragraph, and "Became RMH-X" link. Between milestones, the line narrows and widens (road to lane to path) and a small
vehicle glyph (the `CoachSilhouette` of the body that the milestone became) travels the line as you scroll. The lexicon ("Words the coach-house left behind") is the final milestone, set as marginal glosses.

**Palette** (`data-pg="heritage"`): parchment `#e8dcc0`, ink `#2a2016`, faded ink `#6b5a42`, oxblood `#8a2f14`.
Pairs: ink on parchment 11.72:1; faded ink on parchment 4.87:1; oxblood on parchment 6.18:1. Control boundary oxblood on parchment 6.18:1.

**Typography.** Libre Caslon Display 400. Milestone titles 64px, line height 1, set with the date in huge numerals behind (160px, `ink` at 6% decoration, aria-hidden; the real date is text at 20px small-caps via `font-variant-caps`). Body Lora 17px/1.65.
No drop cap (it was the old page's trademark): the first words of each paragraph are set in small caps.

**Signature element: "The long road".** SVG route path + a moving vehicle glyph, length computed from the milestone offsets (`getTotalLength`), progress = scroll (ScrollTrigger scrub, one trigger for the whole
page, milestones as markers). Photographs are halftoned by CSS (`mix-blend-mode: multiply` on parchment, `filter: grayscale(1) contrast(1.15)`, with a tint layer) so mixed sources look like one printing. Data:
`LINEAGE` (slug + mark), `modelCopy().ancestor/ancestry`, `getCarBody`, which supply the date order and glyphs.

**Motion and still path.** Scroll draws the road and moves the glyph; milestone plates rise 12px as they enter. Still: the road is fully drawn, glyphs are parked at each milestone, all content visible, no ScrollTrigger.

**Assets.** Libre Caslon Display; the seven pictures of section 4 (hansom, landau, balloon knob, Draisine/Daumier, brougham, Bersey, wagonette). Rows required for each, with the note "high-contrast halftone applied in CSS".

**Must keep.** The seven ancestors in date order (1600s, 1700s, 1783, 1817, 1838, 1897, 1910s) with name, ancestry text, link to the model; the intro on what a mews was; the "coach-house halls" content
now merged into the milestones (verify what `CoachHouseHalls` renders before removal and keep its text); the lexicon entries; the closing line and the two links; `PAGE_HEAD.heritage`.

**Cost.** ~360 KB pictures lazily (`loading="lazy"`, `decoding="async"`, responsive variants), 25 KB font, one ScrollTrigger.

### 5.6 Ownership `/rmh-cars/ownership`

**Concept.** The service book for a car that works for the Mews: stamps, slips, signatures.

**Layout grammar.** Booklet / form-first: a two-page spread on desktop (a left "application" page and a right "service record" page) with three tear-off slips; it reads as a tabbed workbook (kit `Tabs`:
"The application", "Which class", "Once approved", "The care calendar"), each tab one page of the book. At 390 one page at a time with the same tabs. No pinned scroll: the page's depth is in its tabs.

**Palette** (`data-pg="ownership"`): enamel green `#123326`, cream `#f3ead3`, sage `#b9cdbf`, signal orange `#ff8a3d`.
Pairs: cream on green 11.47:1; sage on green 8.22:1; orange on green 5.86:1; green on orange (stamp ink) 5.86:1. Control boundary orange on green 5.86:1.

**Typography.** Alfa Slab One for the title ("KEEPING A COACH") at 96px, 0.92 leading, uppercase, and for numbers on the stamps; Lora body 17px; forms in DM Mono 13px. Tab labels Alfa Slab One 18px.

**Signature element: "The stamp book".** The care calendar is a grid of intervals (as on the current page: its entries come from the content and are kept) as boxes, each box stamping in when the tab opens (a rotated
SVG stamp, 6 degrees off axis, `transform: scale(1.4)->1` 160ms, ink-bleed via an SVG `feTurbulence` filter on 12 boxes, no filter on low-end). Second instrument: the class match is an interactive
card sorter: toggle seats (2, 4, 6) and powertrain, and the matching classes in `RIDE_CLASSES` light up with the fare multiplier and the pickup ETA (data: `RideClassInfo`). State shown by a tick glyph plus
"Fits" text, not by colour alone.

**Motion and still path.** Stamps land once per tab view; the sorter animates 200ms. Still: all stamps placed, sorter highlights instantly, no filter.

**Assets.** Alfa Slab One; none.

**Must keep.** What we ask about the car (the application list); the class-match table with seats, multiplier, ETA from the catalogue; "Once approved" driver dashboard explanation; the care calendar; the link to
drive; `PAGE_HEAD.ownership`.

**Cost.** ~8 KB script, 25 KB font; feature-detect the turbulence filter (`filter-cost-budget.test.ts` is run on this page's CSS).

### 5.7 Safety `/rmh-cars/safety`

**Concept.** Three road signs over the lane, driven under in the order of a trip: before, during, after.

**Layout grammar.** Sequenced full-bleed scene (signage gantry): a pinned scene where scroll moves a first-person camera forward under three overhead sign panels (CSS 3D `perspective: 900px`, panels at
translateZ -600, -1800, -3000 to 0 on scrub). Each panel carries one phase: "Before the trip: every driver is reviewed", "During the trip: you can see who is coming" (with the chat demo), "After the trip: reports, ratings and blocks".
"Your places" (saved places stay yours) is the verge: a final panel on the ground. At 390 or reduced motion the three panels stack, each a full sign.

**Palette** (`data-pg="safety"`): motorway blue `#0b3d91`, white `#ffffff`, pale legend `#cfe0ff`, sign yellow `#ffd200`, tarmac `#07101f`, hazard red `#e0262d`.
Pairs: white on blue 10.04:1; pale on blue 7.54:1; yellow on blue 6.92:1; white on tarmac 19.04:1; white on hazard red 4.68:1 (for the red triangle's label only; larger than 18.66px bold = counts as large text, 4.68 passes either way).
Control boundary white on blue 10.04:1.

**Typography.** Atkinson Hyperlegible Bold, 72px panel titles at 1280, 44px at 390, sentence case (legibility is the subject), tracking 0; body Atkinson 18px/1.55 in white on blue. Directions arrows are SVG.

**Signature element: "The chat that closes itself".** Inside the During panel, a looping-by-user demonstration: a trip timeline bar with Pickup, En route, Arrived, and a chat thread whose input is live while the trip is
"under way" and becomes disabled and replaced by "Chat closed: the trip ended" the moment the bar reaches Arrived (or a "Block" toggle is pressed). A second dial on the After panel is the report window: 30 ticks around a circle (`RIDE_REPORT_WINDOW_DAYS`), a
user-driven slider "Days since the trip" fills ticks and flips the label "Report open" to "Window closed" at day 31 (glyph + text). Built with React state + SVG; no loop. Data: `RIDE_REPORT_WINDOW_DAYS`, copy from existing keys.

**Motion and still path.** Scroll-forward camera over 3 stops with snap; demos advance only when the reader presses "Play the trip" or drags. Still: stacked panels, demo in its end state with a "Step" button to walk it.

**Assets.** Atkinson Hyperlegible; none. Road markings are CSS (repeating dashed gradient).

**Must keep.** Every safety statement on the three phases and the places section (the text lists in `SafetyPage`: vetted drivers, seeing who is coming, closing chat, reports within 30 days with what moderators see, two-way blocks, ratings); links to ride; `PAGE_HEAD.safety`.

**Cost.** CSS 3D with 4 transformed layers; no WebGL; 40 KB font; GSAP ScrollTrigger scrub on one timeline.

### 5.8 Rideshare `/rmh-cars/rideshare`

**Concept.** The hire coach drawn as a transit diagram: one line per class, one fare per stop.

**Layout grammar.** Map-first, diagrammatic: a full-viewport schematic map (a Beck-style diagram on white: 45-degree lines, tick stations, interchange rings) whose seven lines are the seven classes; selecting a line
(a `Tabs` strip of seven, keyboard-operable) highlights it and animates a vehicle along it, showing the class card (seats, ETA, multiplier) on the left; below the map, "How a trip runs" is a vertical line diagram with four stations (Map the trip, Choose a class, A driver claims it, Ride, rate, tip) and the estimate widget is the last station.

**Palette** (`data-pg="rideshare"`): paper `#fffdf7`, ink `#14181f`, muted `#555b66`, line blue `#0057b8`, line red `#c8321f`; the seven line colours are decorative and each line also has its label and a unique end-cap glyph (circle, square, triangle, diamond, pentagon, star, cross) so it does not depend on colour.
Pairs: ink on paper 17.49:1; muted on paper 6.71:1; line blue on paper 6.76:1; line red on paper 5.25:1; white on line blue 6.87:1. Control boundary line blue on paper 6.76:1.

**Typography.** Unbounded 700, 72px title ("The hire coach") with tracking -0.02em; station names Unbounded 600 22px; body Lora 17px; figures DM Mono. Labels on the diagram are 14px minimum, horizontal only.

**Signature element: "The class lines".** An SVG diagram generated from data: the seven lines' stop positions are computed from the class catalogue (stop distance proportional to ETA minutes and line weight to seat count; length of
each segment from `fareMultiplier`: fare per stop = fare shown at each station for the three sample trips). The vehicle marker is the model's `CoachSilhouette` shrunk to 28px. Stations are `SAMPLE_TRIPS`
(3 km, 8 km, 20 km), each station tick showing the live fare for the selected class via `fareBreakdown`. Built with SVG + a tiny route builder (`lib/rideshare/diagram.ts`, pure and unit-tested), animated by `getPointAtLength`.

**Motion and still path.** The vehicle runs the selected line once on selection (1.2s); no loop. Still: vehicle parked at the first station, all fares printed.

**Assets.** Unbounded; none (diagram is drawn).

**Must keep.** Seven classes with name, tagline, description, seats, ETA, multiplier; the four-step "from request to tip"; the estimator (distance and time inputs, class, result) from `FareEstimator`; CTAs to ride and drive; `PAGE_HEAD.rideshare`.

**Cost.** SVG only, ~10 KB script, 35 KB font.

### 5.9 Ride app `/rmh-cars/ride`

**Concept.** A taxi hailed at dusk: the map is the whole screen and everything else is one sheet.

**Layout grammar.** Full-screen, map-first with a single bottom sheet (left panel on desktop, 380px): where to, pick your ride, notes, schedule, request; then active ride panel, chat, tip, rating in the same sheet in sequence. History and upcoming rides live in a second snap of the sheet. No page chrome except the thin brand bar (the app tier outside the site shell, like games).

**Palette** (`data-pg="ride"`, an app theme: `--app-*` re-pointed): slate `#16212b`, text `#f3f6f8`, muted `#9fb0bf`, hail yellow `#ffc533`.
Pairs: text on slate 15.04:1; muted on slate 7.33:1; yellow on slate 10.33:1; slate on yellow (primary button) 10.33:1. Control boundary yellow on slate 10.33:1.

**Typography.** DM Sans and DM Mono only (the app tier's faces). Fare and ETA numerals DM Mono 700 at 44px; class names DM Sans 600 17px; nothing smaller than 14px. The radical treatment is scale: the fare is the largest thing on the screen.

**Signature element: "The ride card".** The RideClassPicker becomes a horizontal snap row of seven silhouette cards (the `CoachSilhouette` at fleet scale, so the bike looks small and the helicopter large) where the selected card lifts and shows a tick glyph and a heavier border (state is never colour alone). The fare animates between classes (number roll 200ms). Built with the existing components (`RideClassPicker`, `FareBreakdown`, `RideMap`) re-skinned by tokens; the map gets a custom MapLibre style that desaturates OSM tiles through the style's raster paint props (`raster-saturation: -0.8`, `raster-brightness-max: 0.55`) for a night map, which is the style's own property and not a re-hosted tile.

**Motion and still path.** Sheet snaps 240ms; the route draws on the map when both points are set (line-dasharray reveal); the driver marker interpolates positions (existing). Still: no route animation, markers jump.

**Assets.** None new (OSM tiles unchanged, attribution kept visible on the map: ODbL).

**Must keep (functionality).** Everything in `RidePage`: sign-in gate, pickup and drop-off search (`LocationSearch`, `SavedPlaces`), route calculation, class picker with live fare, notes, schedule for later with datetime and cancel, request/schedule/cancel flows with the same toasts and refusals, upcoming rides, history, `ActiveRidePanel`, `RideChat` (opens only while a trip is under way, closes on end or block), `RideSafety` (report, block), `TipPrompt`, `StarRating`, the driver location tracking on the map, and the link from a booked class to its model page.

**Cost.** MapLibre already lazy; the style change is zero bytes; the carded picker reuses the SVG silhouettes.

### 5.10 Drive app `/rmh-cars/drive`

**Concept.** A cockpit for one car: few numerals, a row of status lights, no decoration.

**Layout grammar.** Instrument / dashboard: a three-zone screen, a top annunciator row (Offline, Online, On trip, plus Location sharing, each a labelled lamp with an icon and text), a central readout (current state, time, today's earnings in 64px B612 Mono), and a lower panel with the
queue of open requests as a ledger (pickup, drop-off, distance, payout). On trip it swaps to the active trip pane: next waypoint, distance, the payout. Earnings and payout breakdown are in a pull-up "Logbook" drawer.

**Palette** (`data-pg="drive"`): black `#060908`, text `#e9fff3`, muted `#8fb7a2`, phosphor `#6dffb0`, alert `#ff6b6b`.
Pairs: text on black 19.10:1; muted on black 9.01:1; phosphor on black 15.79:1; black on phosphor (primary) 15.79:1; alert on black 7.20:1. Control boundary phosphor on black 15.79:1.

**Typography.** B612 Mono 700 for the readouts and lamp labels (48 to 64px numerals, 14px labels, uppercase), tracking +0.04em; body in DM Sans 16px for requests. Alert states use the label "OFFLINE" or "ERROR" plus an icon and the lamp's shape (filled disc vs ring vs square), never colour alone.

**Signature element: "The annunciator".** A row of four lamps built as `<output>` elements with `aria-live`, whose state comes from the existing driver state (online flag, active ride, `useDriverLocationShare`). A lamp has three shapes (ring = off, disc = on, square = fault) and a text word. Pressing a lamp toggles its function where the app already allows it (go online, share location). The earnings readout is a mechanical-style odometer (digit columns that roll with a CSS transform) driven by `DriverEarnings` data. Built with CSS + tiny state; no canvas.

**Motion and still path.** Odometer roll 300ms on change; a new request lights its row once (a 2s pulse that stops). Still: digits change instantly, new request is marked by a "NEW" word.

**Assets.** B612 Mono (OFL, Airbus and Intactile); none else.

**Must keep (functionality).** Everything in `DrivePage`: sign-in gate, driver application status/gating, go online/offline, open requests list with accept, active trip flow (arrive, start, complete), `RideChat`, `RideSafety`, `DriverEarnings` and `PayoutBreakdown`, `RideMap` with own location (`useDriverLocationShare`), error and refusal text.

**Cost.** One 45 KB font, CSS only otherwise.

### 5.11 Chrome pages

Covered in section 2: nav, menu, footer, 404, error. The gilt-framed ornament survives only as the 404/error door.

## 6. Test: contact-sheet check

At thumbnail size: index (purple-black, lamp, doors), models (pale blue sheet, hairline grid), model (flat saturated livery split), fares (graphite with a cream strip), heritage
(parchment road line), ownership (green and orange booklet), safety (blue sign), rideshare (white diagram with coloured lines), ride (slate map and yellow sheet), drive (black and phosphor).
No two share a ground, grammar or face. With the nav hidden each is recognisable by its signature. Layout grammars are all different:
horizontal scroller, drafting-sheet catalogue, split-screen poster, receipt ledger, vertical single-line timeline, tabbed booklet, pinned gantry scene, transit diagram, map-plus-sheet app, instrument dashboard.

## 7. Implementation order

1. **Chunk 1: foundation + index + models + model + fares.** Brand thread: nav bar, menu overlay (door), footer (livery board), 404/error door; the scoped palette mechanism (`.rmhc-pg[data-pg]`,
   `@theme inline` binding, per-model `data-model`), `public/images/rmh-cars/CREDITS.md`, the font packages for index, models, model, fares (plus `pnpm fonts:generate` and `fonts:vendor`, OFL beside them), removal of
   `PageHero`/`SectionHead`/`ClosingBand`/frame ornaments from these pages, `$page` record restructured so each editorial page can set its own font link, a unit test of every palette pair. Pages: index, models index, model, fares.
2. **Chunk 2: heritage, ownership, safety, rideshare.** Pictures into the image pipeline (seven), the road path component, the stamp book, the gantry scene, the diagram builder `lib/rideshare/diagram.ts` with tests.
3. **Chunk 3: the apps, ride and drive.** The most risk: re-skin only through tokens and layout of existing components, the MapLibre style properties, B612 Mono, annunciator; run the rider and driver flows by hand and keep their component tests green (`components/rmh-cars/__tests__`, `lib/rideshare/__tests__`).
   Then a final consistency sweep of chrome, i18n extract and Arabic mirror check.

## 8. Risks

- **Budgets.** Entry bundle must not grow: palettes are CSS in the route stylesheet, fonts are per route, GSAP Flip loads only on models. Pictures total about 0.9 MB across routes; check `image-manifest-entry-cost.test.ts`.
  Run `scripts/check-bundle-budget.ts` and `performance-guardrails.test.ts`; three.js remains in lazy chunks and at most one WebGL context per page (turntable) plus MapLibre on apps (never both on one page).
- **Performance.** Index lantern: pointer handler throttled, off-screen stop; heritage one ScrollTrigger; ownership stamp filter feature-detected and disabled by `lib/low-end.ts`. Stated frame times to be measured on the build with `audit_url` in each PR.
- **A11y.** Contrast numbers above are for the shipped hex values; a pinned test must fail on a change. The gantry and the horizontal wall both collapse to normal flow under reduced motion and below 900px. Focus rings use `var(--site-text)` per design.md, which is wrong on a blue or lamp-lit ground, so each page's ring colour is
  set to its own ink (3:1 against ground checked: white on blue, cream on purple-black, ink on parchment) and the rule text amended in the same commit (SR3: that is a gate change, with reason). Lamp mask must never hide focus-visible: the focused door stays lit.
  Colour-only state is avoided as noted (line end-caps, lamp shapes, "Fits" tick, "MINIMUM APPLIED").
- **i18n.** Every new string `t('key', { defaultValue })`; changed wording gets a new key; `pnpm i18n:extract`. Logical properties throughout: the horizontal wall, split poster, timeline road and sheet columns must mirror for Arabic; the 7-segment digits and DM Mono figures stay LTR (`dir="ltr"` on the numeral spans). Alfa Slab One, Abril Fatface, Barlow Condensed and Libre Caslon Display have no Arabic: fall back to the page's Lora then the system serif for `ar`.
- **Shared registry files.** `app/fonts/` (new css per face, generated; avoid collisions with parallel agents), `lib/appearance/fonts.ts` is not touched (these faces are not user-selectable), `lib/i18n/config.ts` (namespace `c-rmh-cars` exists, no new namespace), `lib/og/static-cards.ts` (the `section` `cars` card is reused; per-model cards are optional and not required),
  `lib/__tests__/asset-provenance-baseline.json` (lower the `public/images/rmh-cars` count with the new record), `docs/design-sources.md` shelf (no new source: Met, Wikimedia, Poly Haven, Fontsource are all already on it), `app/routeTree.gen.ts` is generated and ignored.
- **Licences to re-read on the day** (SR5): each Met item page, the Commons file pages (Bersey 1896 and Draisine are tagged PD; confirm there), each Poly Haven item. Anything not `ship`/`credit`/PD is dropped and the page falls back to the SVG silhouette.
- **Content loss.** The `CoachHouseHalls` and `rmhc-lexicon` text must be audited before heritage is rebuilt. The `ModelPage` `rmhc-caption` table and `FareEstimator` have tests; keep their DOM contracts or update the tests with the change.
- **Honesty.** Captions must say what a picture is (the Met "Wagonette" for the char-a-bancs, Daumier 1868 for the dandy horse); no claim that a Brewster & Co. photograph is the London vehicle.
- **App risk.** Ride and drive are 1,200 lines of working flows. The chunk-3 engineer restyles through tokens and layout wrappers and does not edit handlers; any structural change needs the flows re-driven (request, claim, chat, end, tip, report, block) against the local database.

## 9. Programme decisions folded in (from the cross-site programme, 2026-12-07)

The eleven sites were designed together so that no metaphor or display face repeats. Those that touch Cars:

- **Cars keeps the printed receipt and the seven-segment readout** for `/rmh-cars/fares`. The AI site's emulator gets a strip-chart recorder instead (no receipt, no thermal paper) and the Research site's optimisation report gets an analogue chronograph instead of seven-segment digits. Cars must not borrow either of those.
- **Cars' rideshare page is "the cab rank from above at night"**: a top-down plan of a rank with seven painted bays, one per class, each car drawn top-down in its bay, the road markings carrying the live `fareBreakdown` fares. The Datacenter network page takes the transit map. (Later chunk.)
- **Display faces for Cars are its own**: Cormorant (index), Pathway Extreme (showroom), Abril Fatface (model posters), Cutive Mono (tariff). None is used by another site, and each is loaded by its route only.
- Each Cars page has its own palette, grammar and signature; only the chrome (nav, menu, page wipe, footer) is shared and it reads fixed `--chrome-*` tokens.

## 10. Additional references (SR1), Awwwards included

Searched with the Awwwards MCP on 2026-12-07 (its live-page tools could not run on this machine, so only the index entries were read: name, tags, awards). Ideas and measurements only; no code, copy or assets taken.

- [PDA Architecture](https://pda.archi/en), Site of the Day (tags Architecture, Clean, Portfolio): took the restraint of one light ground, few elements and type doing the composition. Applied to the drawing-office showroom, where the sheet and its rules carry the page.
- [Horizonte Village](https://horizonte-village.com/), Site of the Day and Developer Award (Architecture, Big Background Images): took the idea of a full-bleed material background that a page moves across. Applied to the index wall of brick that a lamp reveals.
- [IN56](https://www.in56.es/), Site of the Day and Developer Award (Architecture, Big Background Images, Scrolling): took the pacing of one long background with discrete stops. Applied to the pinned, sideways travel along the wall of seven doors.
- [Maserati MC20](https://webbyawards.com/crafted-with-code/maserati-mc20) and [Hispano Suiza homepage scroll](https://www.awwwards.com/inspiration/homepage-scroll-hispano-suiza-cars): see section 3.
- Model posters: [Library of Congress "Free to Use"](https://www.loc.gov/free-to-use/) theatre and circus bills for the fat-face name on a flat field.

## 11. What chunk 1 built, and where it differs from the plan

Built: `/rmh-cars` (the wall and its lamp), `/rmh-cars/models` (the drawing office), `/rmh-cars/models/$model` (seven posters, one component, `POSTER_VARIANT` per body) and `/rmh-cars/fares` (the meter and its receipt; the estimator's job is the meter, `FareEstimator` stays for the rideshare page until its chunk). The chrome (nav, menu, wipe, footer, status pages) was rebuilt for all pages, so heritage, ownership, safety, rideshare, ride and drive run under it with their behaviour unchanged.

Deviations, each with its reason:

1. **The showroom sheet's re-lay is a CSS transition on each row's offset, not a GSAP Flip.** It needs no script, is instant under reduced motion, and the server HTML is already the final sheet.
2. **Plain CSS variables, not an `@theme inline` binding.** The page scope is `.rmhc-pg[data-pg]`, and `.rmhc-site-tokens` re-points `--site-*` for the kit's Tabs, Switch, Slider and the 3D stage. Tailwind never sees these colours, so there is nothing to bind and no raw palette class anywhere.
3. **No Poly Haven cobblestone or Studio Small HDRI.** The yard floor is CSS and the turntable keeps its own lighting. The brick wall is the Poly Haven "Brick Wall 001" diffuse map, tinted in CSS.
4. **The Bike poster's ancestor is the 1819 etching "A match between a race horse, and a hobby horse" (Library of Congress, no known restrictions), not the Commons Draisine photograph**, because Commons rate-limited every request on the day. The earlier Daumier choice was dropped after review: its print shows an allegory, not a bicycle. CREDITS.md says so; the swap is one file.
5. **The Brewster "photographs" are the Met's design drawings** of the coachbuilder's own bodies (hansom, brougham, landau, wagonette). They suit the coachbuilder's register and are CC0.
6. **The maker's plate is HTML with CSS rivets, not an SVG**: its text wraps for long liveries and translates.
7. **The scroll cross-fade is a rAF scroll handler writing one CSS variable (`--mp-p`), not GSAP ScrollTrigger**, to keep GSAP off the model route. Under reduced motion the ancestor stays at a fixed strength beside the car.
8. **The ghost starts at 38% and the wireframe at 55%** (plan: 60% and 20%): at the plan's values the wireframe was hard to see on the busier prints.
9. **The class choice on the tariff is the kit's `Tabs`**, not a third slider: seven named options read better as words, and the strip keeps keyboard roving.
10. **A page `h1` on the desk** ("RMH Cars hire tariff") above the meter, with the receipt header a second line, so the document outline starts with a heading before the instrument.

Tests that hold this: `lib/rmh-cars/__tests__/meter.test.ts` (the meter equals `fareBreakdown` for every class over the whole slider grid), `palettes.test.ts` (every palette's text pairs at 4.5:1 and boundaries at 3:1) and `components/rmh-cars/__tests__/pages.test.tsx` (server HTML of every page and the credits record).

## 12. Chunk 2: heritage, ownership, safety, rideshare, and the chunk-1 fixes

Awwwards MCP: the server timed out connecting in this run, so the live search could not be repeated. The references below are the ones already read in sections 3 and 10 plus the galleries in design-sources.md; each is idea and measurement only.

References (SR1) and what was taken:

- [IN56](https://www.in56.es/) (section 10): one long ground with discrete stops. Taken for the heritage road, where seven milestones are stops on one drawn route and the road width is the age (coach road, footpath, flight path).
- [Library of Congress "Free to Use"](https://www.loc.gov/free-to-use/) posters: a fat face on a flat field. Taken for the ownership display face (Bevan) on enamel green.
- UK motorway gantry signs (Transport Signs Regulations, Worboys typographic rules, public documents): white border, inset line, tab headings, one arrow per sign. Taken for the safety page's three signs and verge sign, set in Atkinson Hyperlegible.
- [Hispano Suiza homepage scroll](https://www.awwwards.com/inspiration/homepage-scroll-hispano-suiza-cars) (section 3): the camera holds on a subject and then moves. Taken for the gantry, which holds on each sign for most of its span.
- Taxi-rank and airport kerb bay markings (road-marking standards, public): painted bay lines with a number or word on the asphalt. Taken for the rideshare rank, with Saira Extra Condensed as the painted lettering.

Deviations from sections 5.5 to 5.8, with reasons:

1. **Rideshare is the cab rank from above (program.md)**, not the pocket-watch trip log; the fare on each bay is `fareBreakdown` for the trip on the kerb meter, and the three sample trips come from `trips.ts`, the same source the model pages use.
2. **The safety scene hides inactive signs with `visibility` rather than cross-fading them**, so only the sign the camera is on is focusable; focus on a sign scrolls its stop into place.
3. **The old coach-house halls effect, the genie and the agentic build are deleted** (`fx/effects.tsx`, `CoachSilhouette`, `FareEstimator`, `useMewsMotion`, and their CSS); heritage keeps the three halls as the groupings its milestones sit in.
4. **Fonts load by route**: each page's stylesheet, one preloaded latin face and its own CSS are linked by the `$page` route head for that slug only.

## 13. Chunk 3: the apps, and the chunk-2 review fixes

Awwwards MCP: `search_sites` (tags dashboard, maps, transportation) ran through the scratchpad client; the native MCP connection timed out in this run, so the live-page tools (`audit_url`, `analyze_accessibility`) were run through the same client against the local pages (results in the chunk report). Ideas and measurements only.

References (SR1) and what was taken:

- [AP Transit NYC subway map](https://aptransit.co/) (Honorable Mention, maps): a dark, desaturated base with saturated route lines. Taken for the ride app's night map: the OpenStreetMap tiles drawn at raster saturation -0.85 and brightness 0.5 so the amber route and the pins are the only colour.
- UK DfT Traffic Signs Manual, chapter 7 (public): the arrow forms (ahead, diverge) and the panel structure. Taken for the safety gantry's arrows, drawn as a slim shaft with a long head.
- Aircraft annunciator panels (a lamp and a legend, public cockpit documentation): a lit shape with a word beside it. Taken for the drive app's lamp row: ring is quiet, disc is good, square wants you, and each says it in a word.
- Mechanical odometers and tote boards: boxed digit wheels that turn to the number. Taken for the earnings readout.
- Ride-hailing sheets over a full-bleed map (the pattern, not any one product): a single bottom or side sheet over the map and a card row for the vehicle class. Taken for the ride app's layout; the cards are silhouettes drawn from the showroom bodies.

### 13.1 Chunk-2 review fixes, as built

1. **Safety**: a pinned first-person night lane (`.sf-scene`, 580vh, perspective stage) with five stops (approach, then the four signs) driven by one `--s` custom property; each sign has its own gantry (posts, truss, lamps). Stacked, un-pinned and fully readable below 1000px wide, below 720px tall or under reduced motion (`GANTRY_QUERY`). The chat demo and the report dial are written in sign language: a yellow-on-blue field, a yellow "closed" strip, a switch and a range drawn as sign furniture. Sign width is `min(1120px, 86vw)`.
2. **Rideshare**: the title is painted on the tarmac (elongated road lettering, `scale: 1 1.7`), the bays are a radio group, the kerb has a double yellow line, and "how a trip runs" is a route with painted stop boxes and arrows (a vertical road at 720px and below). The Saira problem was two causes: `font-stretch` found no face, and only the preloaded weight paints under `font-display: optional`. The group now ships weight 800 only and every use is 800.
3. **Ownership**: the Apply tab is a licence form (Form MW-1) with a crest, numbered boxed fields, signature rules and an "Approved" stamp in Bevan through an feTurbulence ink filter. The tabs stay.
4. **Index**: RMH-XL is royal blue (`#24477a`) and RMH-Heli steel (`#4a5a6a`), so no two bodies share a livery; door leaves open inward (86 degrees) and are clipped to their jambs.
5. **Plural**: "1 seats" is a plural key (`fact-seat-count`, `own-seat-count`, `class-seat-count`, `sheet-body-label-count`), each with `_one` and `_other`.

### 13.2 Ride app (5.9), as built

- Palette `ride`: ground `#16212b`, ink `#f3f6f8`, muted `#9fb0bf`, amber `#ffc533`; control line `#6f8497` (3:1 on the ground). Faces: DM Sans (the sheet) and DM Mono 500 (figures), both Latin and loaded by this route only, with DM Mono preloaded.
- One map fills the screen; one 420px sheet carries the request: where to, a horizontal snap row of class cards (silhouette, name, seats, fare), the notes and schedule fields, and a sticky bar with the estimated fare at 84px and the request button. On a phone the map sits above the sheet and the bar keeps the fare at 48px beside the button.
- The fare is `FareFigure`: it rolls to a new figure in 200ms (instant under reduced motion), is read out once at its final value, and is formatted by `useLocaleFormat()`.
- The route reveals along its length (`line-gradient` driven by `animate`, 700ms, instant under reduced motion). While a trip is in flight, `ActiveRidePanel` hands its pickup, drop-off and driver position up through `onMap`, so the same map follows the trip.
- Kept: sign-in gate, pending spinner, geocoding, saved places, directions, scheduling, cancel, history, report-a-trip, the polling and sockets in `ActiveRidePanel`, payments (tips).

### 13.3 Drive app (5.10), as built

- Palette `drive`: ground `#060908`, ink `#e9fff3`, phosphor `#6dffb0`, amber `#ffc533`, alert `#ff6b6b`. Face: B612 Mono 700 only (one weight, so the preload covers every use), Latin subset, OFL text vendored beside it (`app/fonts/vendor/@fontsource/b612-mono`). Prose stays in the Mews' Lora.
- Annunciator row: online, open requests, on trip, link. Each lamp is an `<output>` (a live region) with a shape and a word; link lost is a square, not only red.
- The odometer is boxed digit wheels for the take-home total, turning to the figure; the screen-reader text is the formatted amount.
- The queue is a ledger: numbered ruled lines, class, rider, both ends, notes, distance and time, the estimated pay in the right margin and Accept. The logbook is a native `<details>` drawer that holds the earnings, the pay split and recent trips.
- The trip pane is the same map and `ActiveRidePanel`; with no trip it is a standby readout.

### 13.4 Removed

`AppFrame`, `PageHero`, `SectionHead`, `ClosingBand`, `Coachline`, `FrameOrnament`, `CoachWheel`, `CornerFiligree`, `SpringFlourish`, and the CSS only they used (hero panel, wheels, section head, closing band, frame corners, fringe, frieze, the old app frame and its token block).

### 13.5 Class cards use found pictures (brief IMAGERY, owner 2026-12-07)

The ride card row no longer draws the bodies. Each card shows the class's ancestor picture (the Met, Library of Congress and Commons items already recorded for the model pages), cropped to the vehicle and drawn in the app's two colours at build time (`scripts/gen-rmh-cars-ride-cards.mjs`, about 5-21 KB each, WebP, lazy). Rows in `public/images/rmh-cars/CREDITS.md`. The rideshare page's top-down cars remain a drawn plan of the rank, as program.md asks, because a plan is information.

### 13.6 Chunk 4 fix pass (art director review of chunk 3)

1. **Index doors show photographs, not drawn bodies.** The `Coachwork` elevation behind each door (the RMH-X read as a clip-art car) is replaced by a found photograph of the real kind of vehicle: a hansom with its horse (RMH-X), a brougham in a museum (Comfort), the White House landau (Black), a 1919 Detroit Electric (Green), a six-horse tally-ho coach (XL), a high-wheeler rider (Bike) and a Coast Guard S-62 (Heli), all Library of Congress "no known restrictions" items. Each is cropped to its door's aspect and run through a three-colour livery ramp, a top lamp-glow, a vignette and grain (`scripts/gen-rmh-cars-door-plates.mjs`, 48-94 KB each, WebP). Rows in `public/images/rmh-cars/CREDITS.md`. The leaves, lantern and lamp mask are unchanged. `Coachwork` itself stays: the rideshare rank still draws plans from it, because a plan is information.
2. **Drive odometer**: only digits sit in wheels; the currency sign and the separators are unboxed, set tight (`data-kind` point or sign on `.dv-sep`). Formatting still comes from `useLocaleFormat()`.
3. **Drive kicker** wraps per segment (`.dv-seg` is nowrap): vehicle, plate, class.
4. **Safety**: one sign at a time. A sign leaves over a fifth of a stop and the next fades in only after it has gone (the first sign stands from the start).
5. **Ride** (390): the fare label stacks "Estimated fare" over the class name; nothing truncates.
6. **Bundle budget**: see `scripts/check-bundle-budget.ts` (OPT-01 note) for the measured delta.
