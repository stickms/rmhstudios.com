# RMH Datacenter: the site scheme (SR1 record)

Status: chunk A (tokens, faces, the chrome leak, the dark pages) and chunk B (the drawing pages) shipped on
2026-12-07. This is the scheme every `/rmh-datacenter` page follows and the SR1 record for it. The older per-page
metaphors are in [datacenter-page-identities-design](2026-12-07-datacenter-page-identities-design.md); where it
disagrees with this file, this file wins.

## Programme v2 row and decisions for this site

| Site | Ground | Accent | Display | Text | Mono | Material | Mark / ornament | Image recipe | Motion signature |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Datacenter | graphite `#101214` on every page; panel `#1b1f23`, panel-2 `#262b30` | amber `#ffb347` | Anybody (width per page) | Atkinson Hyperlegible | IBM Plex Mono | matte instrument panel, 2px radius, no paper | rack-unit glyph, 44px ports, LED bars, hazard stripe | graphite duotone, 1px keyline, Plex Mono caption | segments light (`steps`), 2px amber route line |

Decisions that bind this site (programme v2, section 2): (2) Datacenter keeps the neutral graphite; Rebar and Cars
moved away from it. (3) The drafting paper is withdrawn: Facilities, Network and SLA draw on panel, and the site has no
light ground. (9) Body text is Atkinson Hyperlegible, not DM Sans (the main site's face); its vendor folder is shared
with Cars, which releases it. (13) Amber is this site's alone. (21) The 2px amber route line stays. Mobile (owner,
2026-12-07): nothing is sticky below 900px wide (Power's pinned walk, the campus model, the Tour's plan and the
Platform stack are plain blocks there) and every target is 44px.

## References used for the scheme (SR1)

Ideas and measurements only; nothing copied.

- EIA-310 19-inch rack and patch-panel documentation: the 1U module, numbered ports and LED bars as the one metaphor.
- Teenage Engineering product pages (https://teenage.engineering): one object as an instrument with a few printed
  labels on a flat ground and one saturated accent.
- Our World in Data and The Pudding long-reads: the worst number first, one chart owning the screen.
- Awwwards MCP, 2026-12-07: Dark Star Labs (`dark-star-labs`, Honorable Mention, technology and dark) looked at for how
  a dark ground carries one light and one image treatment. Left its 3D, colour and layout.


Owner's instruction (verbatim, overrides the programme rule that every page has an unrelated identity): "ensure each
venture/service that we touched has a consistent design scheme overall but distinct from the others". This file sets
the one scheme every `/rmh-datacenter` page shares. `program.md`'s ideas table still decides each page's metaphor (SLA
keeps the carbonless triplicate, Network keeps the transit diagram, Contact keeps the switchboard with the operator's
log-book line and no printed ticket). Its premise that pages share nothing is replaced. Where
`designs/datacenter.md` and `faces.md` disagree with this file, this file wins.

Evidence: `shots/datacenter/base/sheet-1280.png` (the pre-redesign "Cathedral of compute"),
`shots/datacenter/c1/sheet-1280.png` (index, facilities, three campuses, power, 404),
`shots/datacenter/c2/final-1280-sheet-1280.png` (SLA, network, platform, sustainability, cooling, power, old tour and
contact), `shots/datacenter/c3/final-sheet-1280.png` (tour, contact, 404, platform, power, cooling). Code read on
`origin/main` after #2126.

**Programme v2 (2026-12-07, `program-v2.md`), applied in this file:** Datacenter is now dark on every page. The drafting
paper `#ebe7dc` is withdrawn, because it sat within 2.5 to 3.0 CIEDE2000 of Research's vellum, Homes' survey paper and
Elections' newsprint. Facilities, Network and SLA are drawn on panel, as the control room's own screens show them. The
body face changes from DM Sans, which is the main site's face, to Atkinson Hyperlegible, which Cars releases.

## 1. Diagnosis

- **The chrome is already consistent.** The bar (`#101214`, IBM Plex Mono wordmark with the rack-unit glyph, amber
  `#ffb347` "Request capacity"), the patch-panel menu and the campus-port footer are the same on every page and the
  404. This is the strongest asset the site has and the scheme is built from it. The one leak: ten page sheets restyle
  `.dcb-foot`'s top border to their own ground colour (`[data-dcp='<page>'] .dcb-foot { border-block-start-color }` in
  every `pages/*.css` except facilities and network). That should stop.
- **Below the bar there are eleven websites.** The grounds are near-black `#05070b` (index), cream drafting paper
  `#ece6d8` with navy ink (facilities), slate teal `#1e2a30` (campus), safety yellow `#f2c200` (power), violet-black
  `#0b0614` (cooling), white `#fbfbf8` (network), cobalt `#1738e6` (platform), salmon pink `#f6d9d4` (SLA), forest
  `#0f2a1d` with lime (sustainability), concrete grey `#c9cbc9` with red (tour), and petrol teal `#0e4d57` with coral
  (contact). On the c2 sheet the cobalt Platform and pink SLA read as other companies' sites. The c3 sheet's teal
  Contact and grey Tour look like two more.
- **Display faces.** There are eleven: Unbounded, Asap Condensed, Anybody, Big Shoulders Display, Martian Mono,
  Instrument Sans, Geologica, Ibarra Real Nova, Young Serif, Lexend Giga and Recursive. A wide geometric, two
  condensed grotesques, two monos, a neo-grotesque, a quirky grotesque, two serifs and a wide signage face give no
  family resemblance at all.
- **Material.** A night-time satellite screen (index), drafting paper (facilities), a dark instrument (campus), a
  safety sign (power), a thermal camera (cooling), a printed transit map (network), a toy-like product poster
  (platform), a carbon form (SLA), a magazine long-read (sustainability), a film-strip corridor (tour) and a teal
  switchboard (contact).
- **Pages that already share a scheme.** Index, Campus x6, Cooling, the lower half of Power and the 404 are all
  dark instruments with amber or campus-coloured readouts in mono. On the c1 sheet the campus pages, the power deck
  and the 404 look like one product. Facilities and Network are both drawings on light paper and pair naturally.
- **Worst offenders.** (1) Platform: cobalt full-bleed with yellow slabs in Geologica, nothing like the rest. (2)
  SLA: salmon pink with a serif contract face. (3) Sustainability: forest green and lime with Young Serif, a
  different brand. (4) Contact: petrol teal and coral in Recursive. (5) Power's top half: a full safety-yellow sign
  that clashes with its own dark lower half.
- **History.** The pre-redesign site (`base/sheet-1280.png`) was the "Cathedral of compute": gold hairlines and
  lancet frames on plum-black, Cormorant, drop caps. It was coherent but off-subject (nave, narthex, reliquary for a
  datacentre), and nothing suggests the owner wants it back. Two things from it are worth keeping and are kept: the
  warm light-on-near-black reading and the restraint of one metallic accent. The gold becomes the existing amber
  signal. The ecclesiastical ornament stays retired.

## 2. The site scheme: "the control room at night"

One identity: **a datacentre's own instrument panels, read at night: graphite panels, light readouts, one amber
signal colour, and the six campus codes as the only other colours. Drawings that a datacentre actually prints (plans,
network diagrams, contracts) are shown the way the control room shows them, as light linework on the panel.** Everything
shown is measured, which is the site's thread
from `designs/datacenter.md` section 1, and it stays.

### 2.1 Grounds and inks (three grounds)

| Token | Hex | Use |
| --- | --- | --- |
| `--dc-graphite` | `#101214` | ground of every page, the three drawing pages included; bar, menu, footer |
| `--dc-panel` | `#1b1f23` | raised surfaces on graphite: figure plates, forms, cards, the switchboard, the drawing sheets of Facilities, Network and SLA, Contact's log book |
| `--dc-panel-2` | `#262b30` | the sheet edge behind a sheet (SLA's copies 2 and 3, a drawing's title block) |
| text on graphite / panel | `#eef1f3` | |
| muted on graphite / panel | `#a3acb3` | |
| rule on dark | `#3a4148` (decorative), `#6b747c` (control boundary) | |
| `--dc-amber` signal (accent) | `#ffb347` | CTA fill, live state, selected item, the route line, hazard stripes, pins, the selected run in a drawing |
| campus codes on dark | ASH `#6fb3ff`, DUB `#5fe0a0`, SIN `#ff8f6b`, FRA `#ffd166`, PDX `#7be0e0`, GRU `#e08bd0` (existing `--dcb-c-*`) | |

Computed contrast (WCAG 2.x, script `scratchpad/cr-schemes.py`):

| Pair | Ratio |
| --- | --- |
| `#eef1f3` on graphite / on panel | 16.5:1 / 14.6:1 |
| `#a3acb3` on graphite / on panel | 8.1:1 / 7.2:1 |
| amber `#ffb347` on graphite / on panel | 10.5:1 / 9.3:1 |
| graphite on amber (button text) | 10.5:1 |
| `#6b747c` control border on graphite / panel | 3.9:1 / 3.5:1 |
| campus on graphite: ASH 8.6, DUB 11.3, SIN 8.4, FRA 13.0, PDX 12.1, GRU 7.8 (on panel 7.6 / 10.0 / 7.4 / 11.5 / 10.7 / 6.9) | |
| `#eef1f3` / `#a3acb3` on panel-2 `#262b30` | 12.6:1 / 6.2:1 (computed, `v2/col.py`) |

Campus colour is never alone: it always travels with the code (`ASH-01`) and name. Focus ring:
`outline: 2px solid currentColor; outline-offset: 2px` (`#eef1f3` on every ground).

### 2.2 Type (two families and one mono)

- **Anybody** (`@fontsource-variable/anybody`, OFL, already vendored for Campus; one file carries weight 100-900 and
  width 50-150%) is the site's display face. Pages vary only its **width and weight**, never the family: index
  `font-stretch: 150%` 900 for "148 MW"; facilities 75% 700 caps for sheet titles; campus keeps width-from-hall-aspect;
  power 60% 850 caps for station titles; tour 150% 800 caps for door titles; network 85% 600 for station names;
  platform 110% 800 for product names; sustainability and SLA 100% 600 sentence case for chapter and part heads;
  cooling and contact 100% 700 for the headline. This is the family resemblance the site lacks today.
- **Atkinson Hyperlegible** (`@fontsource/atkinson-hyperlegible`, OFL, already vendored for Cars' safety page, which
  releases it; add `400-italic.css` and `700-italic.css`) for body and UI, 16-18px / 1.5. It was drawn for legibility
  at a glance, which is what an operator's panel needs. It replaces DM Sans, which is the main site's face and must not
  be a venture's text face.
- **IBM Plex Mono** 400/600 (vendored, `app/fonts/dc-chrome.css`, the chrome face) for every readout, label, code,
  table figure, the cooling OSD and the contact log-book line (Plex Mono italic, which needs `400-italic.css` added).
- Arabic: no Arabic catalogue exists yet; Arabic strings fall back to the system Arabic face with no letterspacing under `[lang=ar]`. Vendor IBM Plex Sans Arabic before the first Arabic strings land.
- **Kept:** Anybody, IBM Plex Mono. **Added:** Atkinson Hyperlegible (from Cars). **Dropped from the site:** DM Sans as
  the body face, and Unbounded, Asap Condensed, Big Shoulders
  Display, Martian Mono, Instrument Sans, Geologica, Ibarra Real Nova, Young Serif, Lexend Giga, Recursive (ten
  families). `faces.md` rows for Datacenter change to "site faces: Anybody (width per page) / Atkinson Hyperlegible / IBM
  Plex Mono".

Scale (declared once in `theme.css` as `--dc-fs-*`): display `clamp(56px, 10vw, 168px)` / 0.9 for a word title; h1 `clamp(34px, 5vw, 64px)` for a sentence headline; h2
`clamp(28px, 3.2vw, 40px)` / 1.05; h3 20px; body 17px; data 14px Plex Mono; label 12px Plex Mono caps +0.08em.

### 2.3 Chrome (identical on every page, unchanged except one leak)

Bar, patch-panel menu, campus-port footer, 404/error "No cable on this port", the 2px amber route line: keep as built
in `components/rmh-datacenter/chrome.tsx` and `theme.css`. Remove the per-page `.dcb-foot` border overrides; the
footer's top rule is `#3a4148` on every page, so the bar and footer frame every page the same way.

Page frame: every page opens with the same **panel head**: a Plex Mono 12px caps label line (`RMH DATACENTER /
<PAGE>` at the start, the measured figure's source and date at the end, e.g. `SOURCE lib/datacenter · 90-DAY`) over
a 1px rule, then the Anybody headline at that page's width. Max width 1280px, 12 columns, 24px gutters, vertical
rhythm in 44px units (1U).

### 2.4 Material: instrument panel

Matte graphite panels, no texture, no gloss, no glass, no glow. A surface is `--dc-panel` with a 1px `#3a4148`
keyline and 2px radius (equipment corners, not pills; remove the `corner-shape` pill radii). Labels sit on panels
like silkscreen: Plex Mono caps, small, muted. Drawing pages are the same panel: a sheet on panel with a title block on
panel-2, 1px `#eef1f3` and `#a3acb3` lines, no shadow. Readouts (numbers) are the brightest thing on any panel.

### 2.5 Ornament and marks

- The **rack-unit glyph** (three 2px rules with screw dots) is the site mark: the wordmark, list bullets, section
  markers.
- **Ports**: 44px square ports with a 1px border are the unit for any set of choices (campus pickers, platform
  layers, switchboard jacks, tour door index). Selected port: amber fill with graphite text plus a filled dot.
- **LED bars**: 10-segment bars for capacity and shares, segments lit in amber or the campus code, with the number
  printed beside them.
- **Hazard stripe**: 45deg amber/graphite stripe, 8px, used only where something is live or dangerous (Power's
  electrical path, the "worst one included" row, the 404 port). Never decoration elsewhere.
- Retired for good: lancets, gilt frames, drop caps, cartouches, the felt, cobalt and pink grounds.

### 2.6 Image treatment (one recipe)

Every found picture (today `public/rmh-datacenter/black-marble-2048.webp`, `index-night-{wide,tall}.webp`,
`tour-*.webp` x8) gets one grade: **graphite duotone**. Desaturate to luminance, map shadows to `#101214` and
highlights to `#f3efe6` (a warm white, so city lights and lamps keep a little warmth without a hue), black point 4%,
white point 96%, WebP q80 at 2x display size, a 1px `#3a4148` keyline, never cut out, never tinted with amber or a
campus colour. Amber in a picture only comes from what we draw over it (globe pins, door numbers). Caption in Plex
Mono 12px with the credit from `public/rmh-datacenter/CREDITS.md`. The Black Marble poster is re-graded too: it loses
its native sodium tint and the amber campus pins become the only colour on it. Drawing stays for information graphics
(hall plans, one-line diagram, thermal field, transit diagram, slabs, waffle).

### 2.7 Motion signature: segments light

Values arrive the way an instrument shows them: LED segments light in order (`steps(n)`, 30ms a segment, once), lines
draw once along their path (stroke-dashoffset, 600-900ms), the route line crosses the top in 180ms. Nothing loops at
rest except the index globe's slow turn, which runs only while in view and visible and costs one WebGL draw per
frame (stated in `globe-effect.ts`; static poster fallback on low-end and reduced motion). Still path everywhere:
final state drawn at once.

### 2.8 What a page may vary

- Its layout grammar and its one metaphor from `program.md` (night globe, plan sheets, hall plan, one-line diagram,
  thermal OSD, transit diagram, slab configurator, carbonless triplicate, long-read with waffle, door-leaf sequence,
  switchboard with log book).
- Its figure types, and their internal data colours where the colour is the data (cooling's iron thermal ramp, the
  campus codes).
- Its ground: graphite, always. A drawing page sets its sheet on panel.
- Its **Anybody width and weight** (2.2).
- A **tint within the family**: the hazard stripe (Power only as a band), amber wash at 8% behind a selected panel.
  No new hues.

## 3. Per-page deltas

Mechanism: `theme.css` defines the site tokens; each `pages/<page>.css` stops redefining `--dcp-bg/-surface/-text/
-muted/-accent/-rule` with its own hexes and instead picks one of two groups (`[data-dcp-ground='dark']` default,
`[data-dcp-ground='sheet']` for facilities, network, sla, which only frames the drawing on panel). Layout and figures
stay in the page sheet.

| Page | Change to join the scheme | Keep unchanged |
| --- | --- | --- |
| Index `/rmh-datacenter` (`pages/index.css`, `HomePage.tsx`, `globe/globe-effect.ts`) | Ground `#05070b` -> graphite, surface `#0c1118` -> panel, muted `#9aa7b8` -> `#a3acb3`. Unbounded "148 MW" -> Anybody 900 at 150% width. Night pictures re-graded (2.6). Remove `.dcb-foot` override. | Globe and its pinned camera chapters, figures, CTAs, poster fallback. |
| Facilities (`pages/facilities.css`, `FacilitiesPage.tsx`, `CampusDrawings.tsx`) | Cream `#ece6d8` -> graphite, the plan sheets on panel; navy ink `#14233a` -> `#eef1f3` for type and lines, `#a3acb3` for secondary lines; the "committed" stamps from red to an amber outline with the word; campus codes on sheets use the dark campus codes. Asap Condensed titles -> Anybody 700 at 75% caps. | Plan-sheet catalogue, same-scale drawings, sort control, five-layer section. |
| Campus x6 (`pages/campus.css`, `CampusPage.tsx`, `campus/HallModel.tsx`) | Slate `#1e2a30` -> graphite, surface `#263840` -> panel, rule `#7d9094` -> `#6b747c`, muted `#a7b8b9` -> `#a3acb3`. Anybody stays (now the site face); the width-from-hall-aspect rule stays. PUE gauge and bars keep the campus code. Remove `.dcb-foot` override. | 3D hall, controls, dossier, latency list, prev/next campus. |
| Power (`pages/power.css`, `PowerPage.tsx`, `PowerDrawing.tsx`) | Safety-yellow ground `#f2c200` -> graphite for the whole page; the yellow becomes the site amber: a hazard-stripe band under the panel head and the electrical path drawn in amber on graphite (already so in the lower deck). The top sections' black-on-yellow type -> `#eef1f3` on graphite. Big Shoulders station titles and "POWER" -> Anybody 850 at 60% caps. PUE table: worst row keeps the stripe plus the word WORST. | One-line diagram, lose-the-utility control, trailing-twelve-month figures, PUE-per-campus ranking. |
| Cooling (`pages/cooling.css`, `CoolingPage.tsx`, `cooling/thermal-effect.ts`) | Violet-black `#0b0614` -> graphite, surface `#170d26` -> panel, text `#fff6d6` -> `#eef1f3`, muted `#c7b8d6` -> `#a3acb3`, rule `#6d5a85` -> `#6b747c`. Martian Mono OSD and headline -> Plex Mono for the OSD, Anybody 700 for "Three loops, chosen by climate". The iron thermal ramp stays inside the thermal figure only (it is data). | Thermal field and design switch, spot meter, isotherm bar, three loop descriptions, per-campus list. |
| Network (`pages/network.css`, `NetworkPage.tsx`) | White `#fbfbf8` -> graphite, the diagram on panel; ink `#14161a` -> `#eef1f3`. Transit lines use the dark campus codes. Instrument Sans -> Anybody 600 at 85% for station names, Atkinson Hyperlegible for the trip planner. Selected trip: amber line plus the word. | Transit diagram, trip planner, latency matrix, "read it as a table", traffic list. |
| Platform (`pages/platform.css`, `PlatformPage.tsx`) | Cobalt `#1738e6` -> graphite; yellow `#ffe14d` slabs -> panel-grey slabs with 1px `#6b747c` edges, the selected layer filled amber with graphite label; spec card from paper `#f4f1ea` to panel. Geologica -> Anybody 800 at 110%. "You own 3 layers, we own 2" as an LED bar of five segments. Closing "Send a load, get a hall" in Anybody on graphite with the amber button. | Isometric slab configurator and layer tabs, layer spec rows, closing CTA with `?intent=`. |
| SLA (`pages/sla.css`, `SlaPage.tsx`) | Salmon `#f6d9d4` -> graphite; ink `#2a1215` -> `#eef1f3`; accent red `#a31f17` -> amber. The triplicate keeps its metaphor: copy 1 is a panel sheet; copies 2 and 3 show only as two offset edges behind it (6px strips in panel-2 `#262b30` and `#30363c`, labelled "COPY 2 · NOC", "COPY 3 · FINANCE" in Plex Mono muted) rather than pink and yellow sheets. Ibarra Real Nova -> Anybody 600 sentence case for part titles; figures Plex Mono. | Commitments ledger, credit schedule and arithmetic, credit calculator, who-answers list. |
| Sustainability (`pages/sustainability.css`, `SustainabilityPage.tsx`) | Forest `#0f2a1d` -> graphite; lime `#c8f169` "0%" and accents -> amber; surface `#17382a` -> panel. The MW waffle: renewable squares filled `#eef1f3`, grid squares outlined `#6b747c`, campus code on the row labels (legend keeps pattern + word). Young Serif chapters and pull-quotes -> Anybody 600 at 100%, long-read body Atkinson Hyperlegible 18px / 1.6 at 66ch. | Worst-number-first order, chapter structure, per-campus supply table, figures. |
| Tour (`pages/tour.css`, `TourPage.tsx`) | Concrete `#c9cbc9` -> graphite; door cards from `#0e0f10` -> panel; red `#b3180d` access badge -> amber badge with the word and the door count; photos re-graded (2.6). Lexend Giga -> Anybody 800 at 150% caps. Remove `.dcb-foot` override. | Eight-door access sequence, door index, photos, per-door copy, reduced-motion stills. |
| Contact (`pages/contact.css`, `ContactPage.tsx`) | Petrol `#0e4d57` -> graphite; switchboard on panel with ports per 2.5; coral `#ff8a6a` -> amber for the patched jack and Compose button; the operator's log book is a panel page with ruled lines `#3a4148` beside the board, the log line in Plex Mono italic `#eef1f3`. Recursive -> Anybody 700 headline, Plex Mono labels. | Switchboard intent picker, log-book line written as cords patch, form fields, desks, FAQ, `?intent=` flow. |
| 404 / error (`StatusPage.tsx`) | Already in scheme (graphite, unplugged port). Headline from DM Sans to Anybody 700, body to Atkinson Hyperlegible; the hanging cable end gets the hazard stripe. | Copy, two links, retry on error. |

## 4. Implementation chunks

**Chunk A: tokens, faces, chrome leak, dark pages (one PR).**
- `components/rmh-datacenter/theme.css`: site tokens (2.1) including `--dc-panel-2`, the sheet group, type scale, port/LED/stripe/panel utilities, 2px radius.
- `pages/{index,campus,power,cooling,platform,sustainability,tour,contact}.css`: remove palette blocks and `.dcb-foot`
  overrides; retune figures and faces per section 3. Components: `HomePage.tsx`, `PowerPage.tsx`,
  `PowerDrawing.tsx`, `CoolingPage.tsx`, `PlatformPage.tsx`, `SustainabilityPage.tsx`, `TourPage.tsx`,
  `ContactPage.tsx`, `StatusPage.tsx`.
- Routes: `app/routes/rmh-datacenter/{index,power,cooling,platform,sustainability,tour,contact}.tsx` drop their font
  sheet import and preload; `app/routes/rmh-datacenter.tsx` links `app/fonts/dc-display.css` (Anybody, renamed from
  `dc-campus.css`) and preloads `anybody-latin-wdth-normal.woff2` beside Plex Mono 600; theme-color `#101214`.
- `scripts/gen-self-hosted-fonts.ts`: remove the entries for `dc-index` (Unbounded, ~l.466), `dc-facilities` (Asap
  Condensed, ~472), `dc-power` (Big Shoulders Display, ~485), `dc-sla` (Ibarra Real Nova, ~492), `dc-network`
  (Instrument Sans, ~498), `dc-platform` (Geologica, ~504), `dc-sustainability` (Young Serif, ~510), `dc-cooling`
  (Martian Mono, ~516), `dc-tour` (Lexend Giga, ~522), `dc-contact` (Recursive, ~528); rename `dc-campus` to
  `dc-display` (used by the layout route); add `400-italic.css` to `dc-chrome` for Plex Mono italic. Regenerate, then
  delete `app/fonts/dc-{index,facilities,power,sla,network,platform,sustainability,cooling,tour,contact}.css` and the
  vendor folders `@fontsource-variable/{unbounded,big-shoulders-display,martian-mono,instrument-sans,geologica,
  ibarra-real-nova,lexend-giga,recursive}`, `@fontsource/{asap-condensed,young-serif}` after `git grep` shows no other
  user. Update `app/fonts/CREDITS.md` and `faces.md`.
- Re-grade the eleven pictures with the recipe (sharp: greyscale, `linear`/levels, tint map via `recomb` or a 2-stop
  LUT), keep filenames, update `public/rmh-datacenter/CREDITS.md` rows ("graded: graphite duotone").

**Chunk B: the drawing pages (one PR).** `pages/{facilities,network,sla}.css`, `FacilitiesPage.tsx`,
`CampusDrawings.tsx`, `NetworkPage.tsx`, `SlaPage.tsx`; routes `facilities/index.tsx`, `network.tsx`, `sla.tsx` drop
their font imports, theme-color `#101214`. The fonts entry `dc-chrome` (or a new `dc-text`) adds Atkinson Hyperlegible
400, 700 and both italics; the Cars entry that vendored it (`~l.486`) is removed by Cars chunk A, so move it, do not
delete the vendor folder. Then contact sheets at 1280, 390, RTL and reduced motion for all twelve
templates (the six campuses as one row), a contrast run against 2.1, `pnpm check:bundle` (ten fewer font files on the
site, one shared display file).

## 5. Distinct from the other sites

Datacenter is the only site that is graphite on every page with amber as its one signal, the only one whose display
face is Anybody, whose text face is Atkinson Hyperlegible and whose mono is IBM Plex Mono. The comparison table in
`program-v2.md` is the authority. The points that touch this site:

- **Dark neighbours.** Rebar moves to tempered violet-black steel `#161220` and Cars to red lacquer `#180a0e`, so the
  three dark venture grounds are neutral, violet and red (CIEDE2000 9.2 and 8.2 from graphite). Ladder keeps a near-black
  board, but only in its bar and in bands on a salmon page, and its signal is a redder orange `#ff7a3d` (20.1 from amber).
- **Amber.** `#ffb347` is this site's alone. Elections' lamp is yellow `#f5c400`. Rebar's candle `#f2a24a` is only drawn
  light (flames, the panorama, bottle dots), never UI and never LED digits.
- **No light paper.** With the drafting paper withdrawn, Datacenter has no light ground at all, which keeps it clear of
  the six light-paper sites.
- **Faces.** IBM Plex Sans belongs to Ladder and Plex Mono to Datacenter; neither site sets the other's cut. DM Sans
  stays the main site's face only.
- **Pictures.** Graphite duotone with a 1px keyline and a Plex Mono caption. Rebar's silver monotone is frameless with
  a hard edge on violet-black, so the two dark photo treatments differ in frame, tone and caption face.
