# RMH Datacenter: design document (redesign of /rmh-datacenter)

> Superseded in part (2026-12-07): the site now follows one scheme, [2026-12-07-datacenter-site-scheme.md](2026-12-07-datacenter-site-scheme.md): graphite on every page, Anybody, Atkinson Hyperlegible and IBM Plex Mono. The per-page palettes and faces below are historical; the per-page metaphors stand.


Status: written 2026-12-07 for the owner's brief (every page and subpage a unique design identity), from `design.md`
and `docs/design-sources.md` (SR1 to SR7). Chunk 1 is built: the chrome, the index, Facilities, the six campus pages and
Power (section 7 records how they differ from this text). The other seven pages (network, cooling, platform, SLA,
sustainability, tour, contact) are later chunks and still wear the older skin, isolated under `data-dcp='legacy'`.
This file is the SR1 record for the redesign.

## Programme decisions folded in (art director, 2026-12-07)

These override anything below that disagrees.

- **Contact** keeps the switchboard, but no printed ticket: the enquiry appears as the operator's log-book line, a ruled
  ledger page beside the board, written as cords are patched.
- **Network** keeps the transit map (the idea belongs to this page in the whole programme).
- **SLA** keeps the carbonless triplicate (the idea belongs to this page in the whole programme).
- No handwriting, distressed or pixel faces for text. Contact's log-book hand is Recursive's casual mono, not a script.
- A display face belongs to one page in the programme, and the registry (`faces.md` beside the programme file) assigns
  this site's: Unbounded (index), Asap Condensed (facilities, reassigned from Barlow Condensed, which stays with another
  site), Anybody (campus), Big Shoulders Display (power), Martian Mono (cooling), Instrument Sans (network), Geologica
  (platform), Ibarra Real Nova (SLA), Young Serif (sustainability), Lexend Giga (tour), Recursive (contact), IBM Plex Mono
  (chrome). DM Sans and DM Mono remain the shared body and data faces.
- Every page is reviewed at 1280, 390 and right to left; text under 4.5:1, overflow at 390, an effect running at rest off
  screen, an asset without its CREDITS row, and a page that lost content or a working feature are rejected.

## 0. What is wrong now (read from the contact sheets)

All eleven templates are the same page in different words: near-black plum ground, gold hairline frames with lancet
corner ornaments, Cormorant headlines with a gold drop cap on the first paragraph, a mono "kicker" above every title, a
framed four-box stat row ("Cartouches") straight under the hero, a hero that is text left and one figure right, a
`Divider` ornament between sections and the same pale CTA band at the foot. Cathedral language (nave, narthex, lancet,
reliquary, stained glass) is applied to a subject, a datacentre, that has nothing to do with it. At thumbnail size only
the figure changes. On a phone every page is a stack of four boxes. That is the baseline this document leaves.

What survives: every fact, figure and data module (`lib/datacenter/*`), the routes, the heads and the OG cards, the
`?intent=` contact flow, the SLA credit arithmetic, the thermal model, the latency matrix, and the copy's blunt voice
("worst one included"). The new pages are made of those facts.

## 1. The brand thread (what stays shared, and why)

One idea ties the site together and it is not a look: **everything on this site is measured, and the page is built out
of the measurement.** Every page's signature element is driven by a module in `lib/datacenter/` (campus rows, the RTT
matrix, the thermal model, the SLA schedule, the hall hull). No page draws a number it did not read. The chrome says
which site you are on; the pages say what they are.

Shared, and only these (chrome and functional controls):

1. **Wordmark.** `RMH` in IBM Plex Mono 600 followed by `DATACENTER` in Plex Mono 400 at tracking 0.12em, preceded by a
   3-bar "rack unit" glyph (inline SVG, three 2px rules with a screw dot at each end, `currentColor`). Plex Mono is
   already shipped for this site (kept), so the wordmark costs nothing.
2. **The bar.** 56px, fixed, always the same neutral ground `#101214` with text `#f2f4f5` (17.02:1) and muted
   `#a3acb3` (8.14:1), active page marked by an underline plus `aria-current` (not colour alone), focus ring
   `outline: 2px solid #f2f4f5; outline-offset: 2px` (the bar is dark on every page, so one ring colour works; inside
   pages the ring uses that page's `--dcp-text`). Items: Facilities, Power, Cooling, Network, Platform, SLA,
   Sustainability, Tour, "Request capacity" (button, `#ffb347` fill, `#101214` text, 10.54:1), Menu. The bar being
   identical on every page is what lets the page below it be wildly different.
3. **The menu overlay is a patch panel.** A full-screen sheet (`components/ui` Dialog/Sheet semantics, focus trap,
   Esc) laid out as a 24-port patch panel: 6 campus ports (ASH DUB FRA SIN PDX GRU, each with the campus's committed
   capacity as a 10-segment LED bar plus the number) on the top row, eight page ports below, each a link with a
   cable stub drawn to the Request button. Ports are 44px square minimum. Static colours: panel `#101214`, ports
   `#1d2125` with 3:1 border `#6b747c`.
4. **The footer is the other end of the patch panel.** A strip with six campus ports (links to the campus pages), the
   four desk addresses (capacity, NOC, peering, abuse, from `ContactPage`), legal/privacy links the site already
   carries, and the RMH Studios parent link. Same neutral ground as the bar. No ornament.
5. **404 and error:** "No cable on this port." The patch panel with one port unplugged and a cable end hanging;
   copy states what happened and gives two links (Facilities, Home). Error variant: "Port fault", with a Retry button.
   Rendered in neutral chrome ground with the Index page's type, so a dead address never inherits a page's palette.
6. **Route change:** a 2px line in `#ffb347` draws across the top of the viewport in 180ms (CSS `scaleX`), replacing
   `PageWipe`. Reduced motion: no line, content swaps.
7. **Campus colour code.** Six campus accents (section 3.3) are a site-wide thread: wherever a campus appears (menu
   ports, footer, Facilities cards, Network nodes, Sustainability charts, Tour plan) it takes its own accent plus its
   code and name, never colour alone.

Everything else is per page. The shell no longer owns a ground colour: it sets `data-dcp="<page>"` on `.rmhdc-root`
from the leaf route (`useMatches()`; SSR-safe, no flash) and the page's scoped group does the rest.

### Scoped palette mechanism

`components/rmh-datacenter/theme.css` (in the entry-adjacent chrome sheet) defines the contract only:

```css
.rmhdc-root { --dcp-bg:#101214; --dcp-surface:#1d2125; --dcp-text:#f2f4f5; --dcp-muted:#a3acb3;
              --dcp-accent:#ffb347; --dcp-accent-fg:#101214; --dcp-rule:#6b747c; }   /* neutral: 404, error, chrome */
```

Each page owns a sheet `components/rmh-datacenter/pages/<page>.css` that redefines the group under
`[data-dcp='<page>']` and carries all of its layout. The page route's `head()` links its own sheet and its own font
sheet (`app/fonts/dc-<page>.css`, generated by `scripts/gen-self-hosted-fonts.ts`, `font-display: optional`, Latin file
preloaded with `preloadFont`). The layout route links only chrome + tokens + IBM Plex Mono + DM Sans (the site body
face, already global). So a visit to one page never pays for another page's face or CSS. Colours are variables, not
class strings, which satisfies `local/no-raw-palette-color`. Display sizes are `clamp()` steps declared once in each
page sheet as `--dcp-fs-*`.

Type thread: **body in DM Sans (site face), data in IBM Plex Mono (site data face)**, each page adds one display
treatment. Retired from this site: Cormorant, Cormorant SC (their files in `app/fonts/vendor` are removed with
`app/fonts/rmh-datacenter.css` rewrite, which also drops about 14 files from the entry preload path).

Design-system retirements for this site: `ornament.tsx`, `lancet.ts`, `glass.ts`, `PageWipe`, `Cartouche(s)`,
`Divider`, `Frame` corner ornaments, drop caps, `PageHero` kicker/title/line pattern, the shared `ClosingBand`/`Cta`.
`Ledger`/`LedgerRow` survive only inside SLA and Facilities where the page's grammar is a ledger. Each page writes its
own closing call to action, in its own grammar (every page keeps a "Request capacity" route, with the existing
`?intent=` value).

## 2. References (SR1)

Site-wide (the thread):

- [Open Compute Project facility documents, https://www.opencompute.org/]: took
  the idea that a facility is described by drawn, labelled, numbered diagrams with figures printed on them, and that
  every figure has a unit and a source. Left their layout (grey PDF specs) and every illustration.
- [Bloomberg Businessweek's "What is a data center?" style explainers and The Pudding, https://pudding.cool]: took
  the structure of a data story where one chart owns the screen at a time and the text moves around it. Left their
  charts, copy and colour.
- [Teenage Engineering product pages, https://teenage.engineering]: took the way one product is shown as an
  instrument with a few printed labels instead of marketing blocks, and the use of one saturated accent on a flat
  ground. Left their photography, type and grids.
- [Patch-panel and rack elevation drawings as used in network documentation (EIA-310 19-inch rack standard), standards
  reference]: took the 1U = 44.45 mm module, the numbered port grid and the LED bar as the chrome's one metaphor. Left
  all brand artwork.
- [Awwwards MCP, first stop for per-page references; nothing from it is kept in the repo (docs/design-sources.md
  section 2)]. Chunk 1 queries (2026-12-07, cached index only; the live-capture tools were unavailable): `search_sites`
  tags globe/webgl, scrolling/three-js, technical/minimal.
  - [Shopify Live Globe 2025, Site of the Day 2026-01-19, https://bfcm.shop]: took the idea that a single globe can
    carry live figures with one pinned point per place and the rest left dark; left its pinball, palette and models.
  - [The Shrinking Apartment, Awwwards nominee 2026, https://awedeco.com/t/the-shrinking-apartment/]: took scale as the
    argument (one drawing resized by one quantity), the logic behind Facilities drawing every hall at one scale; left
    its furniture drawings and copy.
  - [ETML Technical school Lausanne, https://www.etml.ch/]: took the restraint of a flat technical ground with a single
    ruling colour and exact grid, for the Facilities sheet; left its layout and type.

Per page (each entry takes ideas and measurements; what each left is stated in the sentence after "took" in the section's concept and signature):

- Index: [Black Marble / Earth at Night, NASA Earth Observatory, https://earthobservatory.nasa.gov/features/NightLights]
  as the picture; [Active Theory's WebGL globe-and-scroll scenes via Awwwards, looked at not copied] for pinned camera
  moves; [cobe, https://github.com/shuding/cobe] for how little code a point-on-sphere pin needs.
- Facilities: [Architectural flat-file drawing sets, e.g. the Art Institute of Chicago / Library of Congress HABS
  (Historic American Buildings Survey) sheets, https://www.loc.gov/collections/historic-american-buildings-landscapes-and-engineering-records/];
  [Standards Manual, https://standardsmanual.com] (the NYCTA graphics standards reissue) for specimen-sheet catalogue
  rhythm; [Are.na-style index grids].
- Campus: [Teenage Engineering OP-1 field page] for a single object with callouts; [Apple product "tech specs"
  comparison] for the dossier column; [Dieter Rams / Braun spec sheets] for the printed-dossier voice.
- Power: [IEEE Std 315 / ANSI one-line diagram conventions]; [Industrial safety signage, ANSI Z535 yellow-black];
  [Bartosz Ciechanowski, https://ciechanowski.me] for diagrams you operate; [The Pudding "horizontal narrative" pieces].
- Cooling: [FLIR thermal camera on-screen display (iron palette, spot meter, isotherm bar)]; [NASA/JPL Eyes on the Earth
  thermal views, https://eyes.nasa.gov]; [Ryoji Ikeda's data.matrix for the idea of a data field as a raw picture].
- Network: [Massimo Vignelli's 1972 New York subway diagram and its 2008 Weekender, https://standardsmanual.com / MTA
  map history]; [Tokyo Metro / Transport for London Tube diagram principles (Harry Beck)]; [The Pudding "Pop Quiz"
  style latency matrices].
- Platform: [Memphis-era product posters and IKEA assembly diagrams]; [Bruno Simon's folio for stacking physical
  objects, looked at only]; [Notion/Figma-free configurators like Teenage Engineering's choose-your-kit pages].
- SLA: [IRS Form 1040 and carbonless triplicate invoice forms]; [Edward Tufte's "Visual Display" sparkline tables];
  [GOV.UK Frontend form patterns, https://github.com/alphagov/govuk-frontend] for error and input behaviour.
- Sustainability: [The Pudding long-reads, https://pudding.cool]; [Our World in Data articles, https://ourworldindata.org]
  for sticky marginal charts; [Patagonia Footprint Chronicles] for stating the worst number first.
- Tour: [Kubrick's "2001" and "Alien" corridor title sequences]; [Panopticon film strips: Chris Marker's "La Jetée"
  still-and-cut rhythm]; [Hitman/Control level-select access cards] for the badge and door vocabulary.
- Contact: [Switchboard operator panels, Bell System 1920s]; [Bell System operator log books, a ruled ledger page written line by line], [Recursive
  specimen, https://www.recursive.design] for the casual-mono text.

Each of these gives ideas and measurements only (SR2). No markup, picture, copy, shader or font is taken from any of
them. The four reference links above that are not websites (standards, signage, film) are fine as non-web references
(docs/design-sources.md section 3 says a non-site reference helps).

## 3. Pages

Palette contrast figures below were computed (WCAG relative luminance) on 2026-12-07; "G" marks a graphic-only pair
(3:1 needed, shape or text also carries the state).

Template inventory (11 templates, 16 public URLs, plus error/404):

| URL                                  | Route file                                   | Component                     |
| ------------------------------------ | -------------------------------------------- | ----------------------------- |
| /rmh-datacenter                      | `app/routes/rmh-datacenter/index.tsx`        | `HomePage`                    |
| /rmh-datacenter/facilities           | `facilities/index.tsx`                       | `FacilitiesPage`              |
| /rmh-datacenter/facilities/$campus x6| `facilities/$campus.tsx` (ash-01, dub-02, fra-03, gru-01, pdx-01, sin-01) | `CampusPage` |
| /rmh-datacenter/power                | `power.tsx`                                  | `PowerPage`                   |
| /rmh-datacenter/cooling              | `cooling.tsx`                                | `CoolingPage`                 |
| /rmh-datacenter/network              | `network.tsx`                                | `NetworkPage`                 |
| /rmh-datacenter/platform             | `platform.tsx`                               | `PlatformPage`                |
| /rmh-datacenter/sla                  | `sla.tsx`                                    | `SlaPage`                     |
| /rmh-datacenter/sustainability       | `sustainability.tsx`                         | `SustainabilityPage`          |
| /rmh-datacenter/tour                 | `tour.tsx`                                   | `TourPage`                    |
| /rmh-datacenter/contact              | `contact.tsx` (`?intent=`)                   | `ContactPage`                 |
| error / not found (inside layout)    | `app/routes/rmh-datacenter.tsx`              | `DcErrorPage`, `DcNotFoundPage` |

All 16 are in the sitemap (`urls.txt`); there are no app pages outside it. `HallDiagram.tsx`, `StatusPage.tsx`,
`campus-copy.ts` and `useCampusNames.ts` are support modules.

### 3.1 Index: `/rmh-datacenter`

- **Concept.** The estate seen from orbit at night: six lit points on the real night-side Earth, and scrolling is
  descending onto them one by one.
- **Layout grammar.** Full-bleed pinned scene (one canvas owns the screen), text as a caption stack bottom-start, an
  altitude ruler down the inline-end edge. After the scene (a 500vh scroll track) the page ends in a short plain
  "ways in" strip: five product names and Request capacity.
- **Palette** (`[data-dcp='index']`): bg `#05070b`, text `#eaf0f7` (17.57:1), muted `#9aa7b8` (8.25:1), accent sodium
  `#ffb347` (11.32:1), campus pin `#5df2b0` (14.2:1). Button: `#05070b` on `#ffb347` 11.32:1.
- **Typography.** Display: **Unbounded** (Fontsource variable, OFL-1.1, wide heavy geometric; unused elsewhere in the
  repo). The hero numeral "148 MW" at `clamp(72px, 16vw, 240px)`, weight 800, tracking -0.02em, one line. Headline
  below it in DM Sans 500 at 28px. Captions DM Sans 16/1.5, data Plex Mono 13.
- **Signature element.** A three.js globe (lazy, via `venture-fx/webgl/mount.ts` pattern, one context) textured with
  NASA Black Marble, tinted amber in the fragment shader (greyscale texture times `#ffb347`, gamma lifted so city
  lights read as sodium lamps). Six pins at the real lon/lat from `CAMPUS_COORDS`, each a ring whose radius is
  `sqrt(megawatts)` (62 MW Ashburn largest) and whose pulse period is fixed. GSAP ScrollTrigger pins the section and
  scrubs the camera along a spline through the six campuses in order of megawatts (ASH, DUB, FRA, SIN, PDX, GRU); at
  each stop the caption stack shows that campus's code, MW, halls and PUE and a "Open <campus>" link, and the altitude
  ruler counts down from orbit to "hall floor". Data: `lib/datacenter/campuses.ts` and `network.ts`. Built with:
  three.js `SphereGeometry(1, 96, 64)` + custom `ShaderMaterial`, DOM captions; no postprocessing.
- **Motion + still path.** Camera spline scrubbed by scroll; pins pulse (1.6 s) only while the scene is on screen and
  the tab visible (IntersectionObserver + `visibilitychange`, loop ends when both settle). Still path (reduced motion,
  Globe Still, no WebGL, `lib/low-end.ts` weak device): a pre-rendered poster `index-night.webp` (the same globe
  screenshotted at 1600x900, from our shader) with the six pins as absolutely positioned SVG, and the six campus
  captions as an ordinary vertical list, each with its link. Nothing is hidden by the missing motion.
- **Assets.**
  - NASA Visible Earth "Earth at Night (Black Marble) 2016 Grayscale Maps", item 144897, file 3600x1800 JPEG
    (https://visibleearth.nasa.gov/images/144897/earth-at-night-black-marble-2016-grayscale-maps/144935l). Licence
    on the shelf: NASA images, `credit` (not copyrighted in the US, NASA media guidelines: credit "NASA Earth
    Observatory image by Joshua Stevens, using Black Marble data from NASA's Earth Observatory / Suomi NPP"; confirm
    the credit line and rights on the item page on the day, SR5). Downscale to 2048x1024 WebP (about 180 KB) via
    `pnpm images:variants` inputs, plus the 1600x900 poster (about 60 KB). Record row in
    `public/rmh-datacenter/CREDITS.md` (new file; the folder holds only `hall-*.svg` and `nave-*.svg` today, which are
    retired and removed with their rows).
  - Unbounded: Fontsource `@fontsource-variable/unbounded`, OFL-1.1, `credit` row (Fontsource "per item"; read the
    package LICENSE), OFL text beside the files in `app/fonts/vendor`. Record: `app/fonts/` is outside the gate, add the
    row to `docs/design-sources.md` only if the source is new (Fontsource is already on the shelf), and note in
    `CREDITS.md`.
- **Must keep.** Hero claim and lede (floor space, power, network), the five platform names linking to
  `/rmh-datacenter/platform`, the six campuses with links, the four fleet figures (6, 148 MW, PUE 1.12, 99.999%)
  derived from data not typed, both CTAs (See the platform, Request capacity), the home copy sections (first-tenant
  story, two of everything, three loops, one AS) which become the five captions between the campus stops, the
  committed-capacity meter per campus (in each campus stop's caption).
- **Param variation.** n/a.
- **Cost.** about 245 KB images + Unbounded Latin about 30 KB + the shared three.js lazy chunk (already used by
  Campus); entry bundle unchanged. Target 60 fps on a mid phone at DPR clamp 1.5, one draw call; state in PR.

### 3.2 Facilities index: `/rmh-datacenter/facilities`

- **Concept.** A flat-file drawer of six architectural sheets, one per hall, all drawn to the same scale so the
  Ashburn building dwarfs Gru.
- **Layout grammar.** Catalogue / plan-sheet index: a 3-column (2 at 768, 1 at 390) sheet grid on a drawing-paper
  ground, each sheet a title-blocked drawing. A sticky left-edge sort rail (Size / PUE / Opened / Committed) reorders
  the sheets with a FLIP animation. No hero.
- **Palette** (`facilities`): paper `#ece6d8`, ink `#14233a` (12.68:1), muted ink `#4a566a` (5.96:1), stamp red
  `#a82e14` (5.5:1, text-safe) used only for the "committed" overprint stamp, rule `#14233a` at 100% for borders
  (12.68). Paper grain by SVG `feTurbulence` (no asset).
- **Typography.** Display: **Asap Condensed** (Fontsource, OFL-1.1; drafting-sheet DIN-like; reassigned from Barlow Condensed by the face registry), all caps 600, sheet
  titles at 40px, tracking 0.04em, plus Plex Mono 12px for title-block fields ("SHEET 03 / 06", "SCALE 1:1000",
  "OPENED 2018"). Body DM Sans 15/1.5. A countable deliberate absence: no serif, no drop caps.
- **Signature element.** The six halls drawn at true relative scale as plan + isometric wireframe (from
  `hallWireframe` / `hallHull` in `lib/datacenter/hall-hull.ts`, which already produces each campus's own length,
  width, height, bay square and pitch) as SVG strokes in ink, with the committed fraction rendered as a hatched fill
  of the rack rows (`committed` 0..1, same row-fill idea as the old OrganMeter) and a red "COMMITTED 87%" stamp
  rotated -3deg. Hovering/focusing a sheet lifts it out of the drawer (translateY, 160 ms) and reveals the spec rows
  (tier, PUE, cooling, supply, carriers, certs) as a title-block table. SVG paths drawn via GSAP `DrawSVG`-style
  dasharray (existing `Draw.tsx` helper, kept) on first entry only.
- **Motion + still path.** Draw-in on entry (once), FLIP on sort (240 ms), lift on hover. Reduced motion: drawings are
  fully drawn, sort reorders instantly, lift becomes a visible border change. Nothing loops.
- **Assets.** Asap Condensed (Fontsource, OFL-1.1, credit). Paper grain: original SVG filter, recorded as original.
  Hall drawings: generated from our data, no asset.
- **Must keep.** Hero stats (6 campuses, 16 halls, 148 MW, 210 MW land banked) become the drawer label line; each
  campus's spec rows, description (`campus-copy`), committed capacity meter, and link to its page; "Five layers between
  the road and your cabinet" security section (becomes a section view drawing: five stacked horizontal bands labelled
  perimeter / building / hall / cage / cabinet) and the closing "Walk the hall" CTA to `/tour`.
- **Param variation.** n/a (index of the instances).

### 3.3 Campus: `/rmh-datacenter/facilities/$campus` (x6)

- **Concept.** A site survey dossier: the building as a model you can turn on the desk while the file about it scrolls
  beside it.
- **Layout grammar.** Split screen: left 50% sticky 3D model + live readouts, right 50% scrolling dossier of numbered
  sections (1 Floor, 2 Power, 3 Cooling, 4 Carriers, 5 Latency). At 390px the model becomes a 56vh sticky header with
  the dossier sliding over it.
- **Palette** (`campus`): ground `#1e2a30` (mid slate), text `#eef3f1` (13.1:1), muted `#a7b8b9` (7.14:1), plus the
  instance accent (all on the ground, text-safe): ASH `#6fb3ff` 6.7:1, DUB `#5fe0a0` 8.86:1, SIN `#ff8f6b` 6.57:1, FRA
  `#ffd166` 10.19:1, PDX `#7be0e0` 9.5:1, GRU `#e08bd0` 6.14:1. Accent on accent-fg `#10181b` for buttons.
- **Typography.** Display: **Anybody** (Fontsource variable, OFL-1.1, width axis 50 to 150). The campus code
  ("ASH-01") is set 130px tall and its `font-stretch` is mapped to the hall's aspect (`length / width`): Ashburn
  96x38 gets the widest setting, Singapore 58x32 narrower. The setting is data, not decoration. Section heads in
  Anybody 600 at 24px, stretch 100. Body DM Sans 16/1.6, figures Plex Mono.
- **Signature element.** The existing `hallHull` wireframe (three.js, lazy) becomes an orbitable model: drag to
  rotate, arrow keys to step 15deg, double-tap reset. Rack rows are instanced boxes lit up to `committed` (87% of
  Ashburn's racks lit in the accent, the rest in muted). Carrier count draws that many fibre lines entering at the
  building edge (14 at ASH, 6 at PDX). A PUE dial (SVG arc, 1.0 to 1.4 range, existing PUE_TARGET tick at 1.20) sits
  under the model. Built from `campuses.ts`; all geometry procedural.
- **Motion + still path.** Slow auto-rotate 0.04 rad/s only while on screen and the user has not touched it; stops on
  first interaction and in hidden tabs. Reduced motion / no WebGL: a static isometric SVG of the same hull (the
  `hallWireframe` SVG already used) with the same lit racks, and the PUE dial as SVG. Keyboard rotation and reset
  work in both.
- **Assets.** Anybody (Fontsource, OFL-1.1). No picture. Optionally a CC0 ambientCG "Concrete" PBR tile for the floor
  plane if the flat look needs it: skip by default (cost).
- **Must keep.** Name, region, code; stats (contracted MW, halls, PUE TTM, carriers); description and floor copy
  (campus-copy); committed capacity, efficiency against 1.40 floor, renewable share meters; spec table (opened, tier,
  cooling, supply, WUE, certs); latency to the other five campuses (from `network.ts`); other-campus pager; CTA with
  campus name; the reliquary flip card's content is merged into the spec list. `key={campus}` remount stays.
- **How each instance varies.** Accent from the table above; model proportions, row count and pitch from `hall`;
  lit-rack share from `committed`; fibre-line count from `carriers`; code stretch from hall aspect; cooling design
  chooses a motif in the dossier margin (rdhx: door lines; free: open arrows; dlc: manifold pipes; adiabatic: mist
  dots; evaporative: waves; chilled: loop) as a 160px SVG; renewable 0% (Sao Paulo spot grid) gets a hatched "grid"
  badge instead of the green leaf, so the worst case is shown, not hidden; Frankfurt adds a heat-export arrow
  (14 GWh). Two instances are never the same silhouette.

### 3.4 Power: `/rmh-datacenter/power`

- **Concept.** A single-line electrical drawing you walk: utility to cabinet, left to right, A path above B path.
- **Layout grammar.** Horizontal scroller. A pinned viewport scrubs a 700vw canvas of one-line drawing; a vertical
  scroll maps to horizontal travel. Station text boxes hang off the drawing like drawing notes. After the walk a
  conventional two-column section lists PUE per campus.
- **Palette** (`power`): ground safety yellow `#f2c200`, ink `#111111` (11.23:1), muted ink `#3a3000` (7.79:1), inverse
  panels `#111111` with text `#f4efe0` (16.43:1) and yellow `#f2c200` (11.23:1). Dead-line grey `#9c9270` on `#111`
  (6.08:1). Hazard stripe at the top and bottom edges (CSS `repeating-linear-gradient`, decorative).
- **Typography.** Display: **Big Shoulders Display** (Fontsource variable, OFL-1.1, condensed American Gothic
  signage). Station titles 96px caps weight 900 ("UTILITY", "UPS", "GENERATION", "DISTRIBUTION"), tracking 0.01em; the
  PUE table numerals in Plex Mono. Body DM Sans.
- **Signature element.** An SVG single-line diagram in ANSI/IEEE one-line symbols (feeder breaker, transformer,
  switchgear bus, UPS, generator circle-G, ATS, busway, PDU, cabinet) drawn by us. Two parallel paths A and B. A
  "current" is a dashed stroke whose dash-offset is tied to scroll progress; at the Generation station a toggle
  "Lose the utility" flips the A side to dead grey, the UPS side holds (8 minutes, labelled), the generator starts
  after a stated delay, and the cabinet stays lit on B throughout. State is shown with text ("A FEED: DEAD") and a
  symbol (open breaker), not colour alone. Data: station copy from the existing `pow-*` keys; per-campus PUE table
  from `CAMPUSES` sorted, with a bar for each in ink on yellow (the worst, Singapore 1.28, last and labelled).
  Built with GSAP ScrollTrigger (pin + `x` scrub) plus SVG; no canvas.
- **Motion + still path.** Scroll-scrubbed travel, no autoplay. "Lose the utility" is a 1.2 s state change on click.
  Reduced motion: no pin; the drawing is shown as a 4-row wrapped static diagram at full width scrollable on x
  with keyboard focus (`tabindex=0`, scrollable region labelled), station notes below as a list, the toggle still works
  and changes state without animation.
- **Assets.** Big Shoulders Display (Fontsource, OFL-1.1). Symbols original SVG (record "original, drawn for the
  project"). Optional Phosphor `lightning` glyph (MIT) for the station icon.
- **Must keep.** Four stats (PUE 1.12, renewable 91%, WUE 0.31, heat 14 GWh) become the closing table's header line;
  the four stations and their text; the per-campus PUE comparison worst-included; heat-export section; the CTA
  "your share of all of this, monthly" with `?intent=` to contact. The old Power page doubled as "Power & cooling"
  title; its cooling half moves to `/cooling` which already exists.
- **Param variation.** n/a.

### 3.5 Cooling: `/rmh-datacenter/cooling`

- **Concept.** A thermal camera pointed at one hall: switch the cooling design and watch the heat go where it goes.
- **Layout grammar.** Instrument. A full-viewport camera view with an on-screen display (OSD): spot meter, isotherm
  bar, mode switch, a reticle that follows the pointer or arrow keys. Below, the "what each building was built around"
  table is a spec strip of six cards, not a ledger.
- **Palette** (`cooling`): ground `#0b0614`, text `#f4ecff` (17.41:1), muted `#b3a2cc` (8.53:1), OSD accent `#ffb347`
  (11.23:1). Iron ramp (graphic) `#2a0a5e` `#8a1c7c` (2.42:1 against the ground, G; it only fills the field and each
  rack prints its figure) `#e8553a` (5.51:1) `#ffb347` `#fff6d6` (18.47:1).
- **Typography.** Display: **Martian Mono** (Fontsource variable, OFL-1.1, width + weight axes), OSD readouts at
  56px weight 300, width 112; mode titles in the same face at 20px caps. Body DM Sans. Display-as-instrument.
- **Signature element.** A WebGL fragment shader (raw WebGL2, about 120 lines, no dependency) paints the hall's
  72 racks (6 rows x 12, from `hallInlets(mode)`) as a bilinear-upsampled temperature texture through the iron
  palette, with simplex-noise shimmer (webgl-noise, MIT, notice kept) advected upward; a spot meter reads the rack
  under the reticle: row, rack, inlet °C, kW (`rackKw`), band label from `thermalBand`. An isotherm bar on the
  right edge lists 18 and 27 (ASHRAE) tick marks. Mode switch (Open air / Contained RDHx / Direct liquid) swaps the
  data texture with a 600 ms cross-fade; the summary shows `hallSummary(mode)` (hottest inlet, % in envelope) beside
  it, "42.3 °C, 67%" in open air. Labelled "an illustration, not telemetry", as now.
- **Motion + still path.** Shimmer loop only while visible; DPR clamp 1.5; resting when the mode is unchanged and the
  pointer idle for 5 s (the shader renders one frame and stops). No WebGL / reduced motion / weak device: the same
  72 racks as a Canvas2D or DOM grid with the same ramp and printed numbers (the existing `dc-glass` table
  restyled), keyboard cells navigable with arrows (`role=grid`).
- **Assets.** Martian Mono (Fontsource, OFL-1.1; confirm package on the day). webgl-noise (shelf, MIT) pasted into
  the shader with its Ashima/Gustavson notice in the file header. No picture.
- **Must keep.** Three modes and their text, the 6x12 table values, legend, "three loops, chosen by climate"
  explanation, per-campus cooling design cards (six, from `campus-copy` and `campuses.ts`), the 40 kW cabinet CTA.
- **Param variation.** n/a.

### 3.6 Network: `/rmh-datacenter/network`

- **Concept.** The backbone drawn as a transit map: six stations, coloured lines, and a ride time between any two.
- **Layout grammar.** Map-first: a full-width schematic diagram (octilinear, Vignelli-style) with a side panel that
  becomes a trip planner: pick From and To, the route lights and the RTT prints as "minutes".
- **Palette** (`network`): ground `#fbfbf8`, ink `#14161a` (17.47:1), muted `#555b66` (6.59:1). Line colours (G, graphic
  with a label and a dash pattern each so colour is never alone): `#d95f02` 3.62, `#7570b3` 4.29, `#e7298a` 3.99,
  `#4c8a14` 4.09, `#12806a` 4.69, `#1f5fbf` 5.88 (ColorBrewer Dark2-derived hues, darkened, Apache-2.0 notice kept).
- **Typography.** Display: **Instrument Sans** (Fontsource variable, OFL-1.1), a neo-grotesque in the Helvetica
  role: station names at 28px weight 700, line labels in white on a rounded pill, ride times in Plex Mono 18.
  Treatment: flush-left, tight, all figures tabular. Body DM Sans.
- **Signature element.** The RTT matrix (`rttPairs()` in `lib/datacenter/network.ts`, 15 pairs) drawn as a schematic:
  stations at the campuses' real relative positions pulled to 45-degree grid angles, edges length-free but labelled
  with ms. The choose-two trip planner highlights the shortest path by RTT (Dijkstra over the 15 pairs, a few lines)
  and prints "ASH to SIN 214 ms direct". A faint land silhouette sits under the diagram at 6% ink opacity (Natural
  Earth via world-atlas land-110m, pre-projected to the 1000x500 plate by a script). The "Light a campus" control from
  the old page becomes tapping a station: its lines light and the others' ms values print in a "From here" list.
  Built with SVG + React state, no animation library; 15 edges, 6 nodes.
- **Motion + still path.** Route highlight stroke draws in 400 ms; station labels do not move. Reduced motion: route
  highlights instantly. No loops at all, so nothing to pause.
- **Assets.** Instrument Sans (Fontsource, OFL-1.1). world-atlas `land-110m.json` (ISC) -> a pre-simplified SVG path of
  about 25 KB via `scripts/gen-network-land.ts`; Natural Earth public domain; row in `public/rmh-datacenter/CREDITS.md`.
  ColorBrewer (Apache-2.0) notice kept in the CSS comment.
- **Must keep.** Backbone 400G, peers 640+, transit 4, scrubbing 18 Tbps as the map legend; the full RTT matrix as an
  accessible `<table>` (kept, visually collapsed under "Read as a table"); "how traffic leaves the building" section
  (three route cards: peering, transit, backbone) and DDoS mitigation text; open peering policy CTA with the
  peering desk address.
- **Param variation.** n/a.

### 3.7 Platform: `/rmh-datacenter/platform`

- **Concept.** Five products as five slabs of one stack: you choose how many layers you want us to own.
- **Layout grammar.** Stacking configurator on a flat colour field: a centred isometric column of five slabs
  (Colocation at the bottom to Resilience at the top) and a datasheet drawer. Choosing "stop caring at layer N" sets
  slabs 1..N to ours (filled) and the rest to yours (outline). On mobile the stack is the sticky top 40vh.
- **Palette** (`platform`): ground cobalt `#1738e6`, text `#ffffff` (7.65:1), light text `#dfe6ff` (6.16:1), accent
  signal yellow `#ffe14d` (5.88:1 on cobalt), datasheet drawer `#f4f1ea` with ink `#14161a` (16.06:1) and cobalt text
  `#1738e6` on it (6.78:1). Yellow-filled button with `#14161a` text 13.91:1.
- **Typography.** Display: **Bricolage Grotesque** (Fontsource variable, OFL-1.1, optical size + width axes). Product
  names in 96px at opsz 96, width 75 (narrow, dense), weight 800, sentence case; slab labels in 20px width 100.
  Body DM Sans. This is the page that is loud and warm.
- **Signature element.** The slab stack, built from CSS 3D transforms on five divs (preserve-3d, `rotateX(58deg)
  rotateZ(-32deg)`), each slab carrying a pictogram drawn in SVG (cabinet, server, accelerator die, drives, twin
  halls). Selecting a slab "pulls it out" by 48px along its normal and fills the drawer with the datasheet (the
  existing `plat-*` copy and spec rows). The "stop caring at layer" slider (Radix-style `Slider` from `components/ui`)
  is the primary control; its state reads out as text ("You own 2 layers, we own 3").
- **Motion + still path.** Slab pull-out 220 ms spring; stack rotates 6deg on pointer move (desktop only). Reduced
  motion: no rotate, no spring; selection toggles state instantly. No loops.
- **Assets.** Bricolage Grotesque (Fontsource, OFL-1.1, credit). Pictograms original. Optional Phosphor icons (MIT)
  for the five product glyphs if a drawn pictogram runs long.
- **Must keep.** All five product sections and their text (colocation, bare metal, accelerated compute, storage,
  resilience), their anchor ids (`#colocation`, `#bare-metal`, `#accelerated`, `#storage`, `#resilience`: the home page
  and menu link to them, so each id maps to selecting that slab and opening its drawer, and works with the hash), the
  spec rows per product, CTA "send a load, get a hall".
- **Param variation.** n/a.

### 3.8 SLA: `/rmh-datacenter/sla`

- **Concept.** What we sign, laid out as the form it is: a triplicate carbonless contract schedule with a month of
  minutes you can blot out.
- **Layout grammar.** Ledger and table first. A numbered schedule (Part 1 Commitments, Part 2 Credits, Part 3
  Response, Part 4 Exclusions) as ruled rows with right-aligned figures, and the calculator as a perforated stub at
  the foot. Narrow single column (62ch) centred on the form, nothing multi-column except the ledger rows.
- **Palette** (`sla`): carbonless pink `#f6d9d4`, ink `#2a1215` (13.21:1), muted `#6b3a3f` (6.86:1), credit red
  `#a31f17` (5.71:1), blue copy ink `#1f3b8c` (7.66:1) for typed entries (what the user types or the computed value),
  so "yours" and "ours" differ by colour and by font (typewriter vs sans).
- **Typography.** Display: **Instrument Serif** (Fontsource static 400, roman and italic, OFL-1.1) for part titles at
  64px italic, with the figures set in IBM Plex Mono 18 tabular. Headline "What we sign" is 88px roman with the
  "and what it costs us when we miss" in italic. Body DM Sans 16.
- **Signature element.** The month grid: 43,200 minutes (30 days x 1440) drawn on a 240x180 canvas as one dot per
  minute (CSS-pixel 3px dots, 2px gap). A downtime slider (seconds) from 0 to 1 day blots minutes in credit-red
  squares: at 99.999% allowance (about 26 s) less than half of one dot is blotted, which is the point, and the
  ledger below updates availability, credit tier and credit percentage using `availability()`, `creditFor()`, and
  `allowance()` from `lib/datacenter/sla.ts` (the same code the current calculator runs, extracted unchanged). A
  second slider sets days in the month (28 to 31). Output also prints as text and `aria-live="polite"`. Built with
  canvas 2D (one draw per input change, no loop).
- **Motion + still path.** None at rest. Input changes redraw immediately (no animation). A carbonless "press" effect
  of 120 ms on the stub's top edge; skipped under reduced motion. Still path is the whole page.
- **Assets.** Instrument Serif (Fontsource, OFL-1.1). Carbonless grain: SVG `feTurbulence`, recorded as original. No
  picture.
- **Must keep.** Four commitments (99.999% power and cooling, 100% blended transit, P1 15 min, NOC 15 min), the credit
  schedule (four tiers), response table, exclusions ("what does not count, said plainly"), the calculator with its
  inputs (minutes both feeds were down, days in month) and outputs (availability, credit on the affected charge),
  and the MSA CTA.
- **Param variation.** n/a.

### 3.9 Sustainability: `/rmh-datacenter/sustainability`

- **Concept.** A short annual report written as a long-read that opens with the number we would rather not print.
- **Layout grammar.** Editorial long-read with sticky marginalia: a 680px reading column (start) and a sticky 5/12
  chart panel (end) that swaps its chart as each chapter scrolls past (scrollama-style via IntersectionObserver, no
  library). Chapters: Supply, Heat, Water, The three numbers we would rather not print.
- **Palette** (`sustainability`): forest `#0f2a1d`, text `#eef5e6` (13.76:1), muted `#a9c2a8` (8.01:1), lime accent
  `#c8f169` (11.86:1), sun `#ffd23f` (10.62:1), water `#6ec6ff` (8.17:1). Hydro, wind, solar, spot grid are
  distinguished by glyph and pattern as well.
- **Typography.** Display: **Young Serif** (Fontsource static 400, OFL-1.1; confirm the licence on its Fontsource page
  on the day), chapter heads at 56px, running sentences as pull-quotes at 32px in the same face. Body in DM Sans
  17/1.65, the reading measure 60ch.
- **Signature element.** The chart panel: chapter 1 is a waffle of 135 of 148 MW (one cell = 1 MW, 148 cells) coloured
  and patterned by supply (`supply` + `megawatts` per campus; Sao Paulo's 8 MW spot-grid cells hatched grey);
  chapter 2 is Frankfurt's 14 GWh heat export as a horizontal flow bar and the homes figure from the copy;
  chapter 3 is WUE per campus as dots on a log-ish rail, worst labelled. Chapter 4 prints three numbers (the
  three limits from the existing `sus-limits` section) as large figures. Waffle, dots and flow are SVG from
  `campuses.ts`; transitions are CSS opacity/transform between charts.
- **Motion + still path.** Chart swaps cross-fade 300 ms as chapters enter; cells in the waffle fill in a 600 ms
  stagger once. Reduced motion: no stagger, no cross-fade, and the chart panel stacks inline beneath each chapter
  (all four charts visible in order, nothing hidden). No loops.
- **Assets.** Young Serif (Fontsource, OFL-1.1). Phosphor `sun`, `wind`, `drop`, `plug` icons (MIT) for the legend;
  ColorBrewer notice for the pattern fills if used. No picture; this page stays fast.
- **Must keep.** Four fleet figures (91% renewable, PUE 1.12, WUE 0.31, 14 GWh), per-campus supply table (as an
  accessible `<table>` under the waffle with the "Power sourcing per campus" content), heat section, the three
  limits text, CTA "your share of all of this, monthly".
- **Param variation.** n/a.

### 3.10 Tour: `/rmh-datacenter/tour`

- **Concept.** The walk from the front door to the NOC as eight doors, each one a still from the film of the visit.
- **Layout grammar.** Snap-scroll sequence of eight full-viewport "doors" (timeline in space): a fixed plan at the
  inline-start edge shows where you are, and a badge at the top-end gets stamped at each door. Between doors a
  1-second hard cut, as in film, not a smooth scroll.
- **Palette** (`tour`): concrete `#c9cbc9`, ink `#0e0f10` (11.76:1), muted `#3b3e40` (6.6:1), access red `#b3180d` used
  only as a fill under white text (`#ffffff` on it 6.88:1; red text directly on concrete is 4.22:1 so it is never
  used for small text), inverse panel `#0e0f10` with `#c9cbc9` text (11.76:1) and `#ff5a4d` marks (6.23:1).
- **Typography.** Display: **Syne** (Fontsource variable, OFL-1.1; confirm the licence on the Fontsource page on the
  day), extra-bold 800, door titles at `clamp(64px, 11vw, 168px)` in sentence case with the door number as a 12px Plex
  Mono tag ("DOOR 3 of 8"). Body DM Sans 17/1.6.
- **Signature element.** The access sequence: each door is a duotone (ink and concrete, 1-bit halftone through CSS
  `mask` and an SVG `feColorMatrix`) photograph filling the viewport with the station text on an ink panel; a
  `clip-path: inset()` pair of door leaves slides open as the section enters, the way a mantrap opens only after
  the one behind closes (door 2 literally shows two leaves in sequence). The plan on the left is a rectilinear hall
  plan (our own SVG, not the old cruciform), with the eight stations as numbered ports and the current one lit and
  labelled in text. Built with CSS scroll-snap + `animation-timeline: view()` where supported, GSAP fallback.
  Data: the eight station records already on the page (`tour-1..8-*` copy). Keyboard: Arrow Down / PageDown go to
  the next door, `Home`/`End`, with focus moved to the door heading.
- **Motion + still path.** Doors open once per entry; no loops. Reduced motion: no snap, no doors, a normal vertical
  page with each station as a section with its photo at 16:9 and its text beneath, plan inline at the top. Still path
  is complete.
- **Assets.** Pexels photographs (licence on the shelf: Pexels License, `ship`; re-read each item page on the day and
  confirm no identifiable person): 4597280 "Black Hardwares on Data Server Room"
  (https://www.pexels.com/photo/black-hardwares-on-data-server-room-4597280/), 5480781 "Server Racks on Data Center"
  (https://www.pexels.com/photo/server-racks-on-data-center-5480781/), 6466141 "Network Servers on an Enclosure"
  (https://www.pexels.com/photo/network-servers-on-an-enclosure-6466141/) used for the machine-room stations (3 to 6),
  each duotoned so they read as ours; the other stations (door, mantrap, plant yard, NOC) use drawn plan details
  instead of invented pictures, because we have no honest photograph of those rooms. Each downscaled to 1600px
  WebP, about 90 KB each, rows in `public/rmh-datacenter/CREDITS.md` (item, author, link, date, "duotoned, resized").
  Syne from Fontsource.
- **Must keep.** All eight stations (narthex lobby becomes "Lobby", mantrap, data hall, cage, meet-me room, electrical
  rooms, generators and roof, NOC) with their names, rooms and text; the plan with 8 stations; the fly-through is
  replaced by the door sequence (the toggle "Fly down the nave" and "Back to the page" is dropped; the sequence is the
  default and the plain page is the reduced path); the CTA "walk the hall before you sign" (a tour request, `?intent=Site tour`).
  The cathedral station names are rewritten in the brand voice ("Lobby", "Mantrap", "Data hall"...).
- **Param variation.** n/a.

### 3.11 Contact: `/rmh-datacenter/contact`

> Programme decision (2026-12-07): wherever this section says ticket or receipt, read the operator's log-book line: a ruled
> ledger page beside the board, the line written as cords are patched. No printed ticket, no thermal paper.

- **Concept.** The capacity desk is a switchboard: plug a cord into a desk, and your enquiry prints as a ticket.
- **Layout grammar.** Form as object: left, a switchboard of nine labelled jacks (one per intent) with cords; right, a
  ticket (receipt) printing live as fields are filled. The three desk addresses (capacity, NOC, peering, abuse) sit as
  a printed card under the switchboard. Single column on 390px, ticket after the form fields.
- **Palette** (`contact`): peacock `#0e4d57`, text cream `#fdf3e7` (8.63:1), muted `#c5dcd9` (6.59:1), coral `#ff8a6a` for
  cords and large display (4.1:1: only at 24px+ or as a graphic; small text on peacock is cream), ticket `#fdf3e7` with
  ink `#10282c` (14.06:1) and coral-deep `#a8452b` text on the ticket (5.39:1), coral fill with `#10282c` text 6.68:1.
- **Typography.** Display: **Recursive** (Fontsource variable, OFL-1.1, axes MONO and CASL; confirm the package on the
  day) at MONO 1, CASL 1 (casual monospace) for the headline "Send a load, not a product name." at 72px, and the
  ticket text at 16px MONO 1 CASL 0. Body DM Sans 16/1.6, labels Plex Mono 13.
- **Signature element.** The ticket: a monospaced 32-column receipt (`white-space: pre-wrap`, built from the same
  `Enquiry` fields as `composeMailto`) that types out character by character as you enter text, ends with a zig-zag
  torn edge (CSS mask), and is exactly the body the `mailto:` will carry, so the picture and the behaviour are the same
  object. The switchboard is a SVG with nine jacks, each a real radio-group item (arrow keys, label, 44px); picking one
  animates a cord from a plug to the jack and sets `intent`. `?intent=` preselects the jack (as now, unknown goes to
  Colocation). Data: `INTENTS`, `composeMailto`, `DESK_EMAIL` unchanged.
- **Motion + still path.** Typing at 12 ms/char only for appended characters; cord draw 300 ms. Reduced motion: ticket
  updates instantly, cord is static. No loops. The "no mail client registered" fallback panel (address to copy) stays.
- **Assets.** Recursive (Fontsource, OFL-1.1). Jack/cord SVG original, torn-edge mask original.
- **Must keep.** All form fields (name, email, organisation, desk/intent, power envelope, regions, detail), the
  `mailto:` hand-off and the follow-up panel with the address copy control, `?intent=` handling, the desk table (who
  reads what), the response commitments ("an engineer, not a queue") and the four answers before you write.
- **Param variation.** n/a (query-string preselects a jack).

## 4. Differences, checked

| Page | Grammar | Ground | Display face | Signature |
| --- | --- | --- | --- | --- |
| Index | pinned full-bleed scene | black-blue `#05070b` | Unbounded | night-side globe |
| Facilities | catalogue of plan sheets | paper `#ece6d8` | Barlow Condensed | true-scale hall drawings |
| Campus | split screen, sticky model | slate `#1e2a30` + accent | Anybody (width = data) | orbitable hall + code stretch |
| Power | horizontal scroller | safety yellow `#f2c200` | Big Shoulders Display | walkable one-line diagram |
| Cooling | instrument / OSD | violet-black `#0b0614` | Martian Mono | thermal camera shader |
| Network | map-first, trip planner | white `#fbfbf8` + 6 lines | Instrument Sans | transit diagram of the RTT matrix |
| Platform | stacking configurator | cobalt `#1738e6` | Bricolage Grotesque | isometric slab stack |
| SLA | ledger / form, one column | carbonless pink `#f6d9d4` | Instrument Serif | 43,200-minute grid |
| Sustainability | long-read + sticky charts | forest `#0f2a1d` | Young Serif | MW waffle by supply |
| Tour | snap sequence of doors | concrete `#c9cbc9` + red | Syne | door-leaf access sequence |
| Contact | form as switchboard + ticket | peacock `#0e4d57` | Recursive | live ticket = mailto body |

On a thumbnail sheet: night globe, white paper drawings, yellow, violet heat field, white colored lines, cobalt, pink,
forest, grey concrete and teal are eleven different pictures, and with the nav hidden each is still itself (a globe, a
drawer of plans, a yellow diagram, a thermal image, a map, a blue stack, a pink form, a green report, a photo door, a
receipt).

All display faces were checked against `app/fonts/*.css` on 2026-12-07: none of Unbounded, Barlow Condensed, Anybody,
Big Shoulders Display, Martian Mono, Instrument Sans, Bricolage Grotesque, Instrument Serif, Young Serif, Syne, Recursive
is used by another venture site. Each needs its Fontsource package, licence and row added in the same commit.
Total new Latin font weight if every face is loaded once: about 11 files x 25 to 40 KB, but each only on its own page.

## 5. Implementation order

**Chunk 1: foundation + Index + 3 templates (Facilities, Campus, Power).**
- Foundation: new `theme.css` token contract and `data-dcp` wiring in `Layout.tsx`; new wordmark/Nav/Menu patch
  panel/Footer/404/error in `shared.tsx` (split into `chrome/`); retire `ornament.tsx`, `lancet.ts`, `glass.ts`,
  `PageWipe`, `Cartouche`, `Divider`; rewrite `app/fonts/rmh-datacenter.css` to chrome faces (Plex Mono, DM Sans) and
  generate `dc-<page>.css` font sheets; per-page `head()` links; `public/rmh-datacenter/CREDITS.md`; update
  `pages.test.tsx`.
- Routes: `/` (Index globe, poster fallback), `/facilities` (sheet grid + sort), `/facilities/$campus` (six instances,
  accent + motifs), `/power` (horizontal scroller).

**Chunk 2: Cooling, Network, Platform, SLA, Sustainability** (5 templates). Order inside: SLA (pure arithmetic and
canvas, lowest risk), Network, Platform, Sustainability, Cooling (WebGL).

**Chunk 3: Tour, Contact** (2 templates), the Pexels asset pass, then the full a11y and still-path sweep, an
`audit_url` run per page, i18n extraction and the README of the site's design.

## 6. Risks

- **Budgets.** Entry bundle must not grow: nothing from `components/venture-fx` WebGL, three.js, GSAP or page CSS goes
  in the layout route. Each page sheet and font link lives in its own route `head()`. Measure with
  `scripts/check-bundle-budget.ts`; the Index texture (about 180 KB) and Tour photos (about 270 KB) are the heaviest
  assets and must be lazy (`loading="lazy"`, `fetchpriority` only on the first screen).
- **Perf.** Index and Campus are the two three.js scenes (never both on one route; each one context, DPR clamp 1.5);
  Cooling a raw WebGL2 shader (no dependency, one quad). Verify frame time on a mid phone with `audit_url`, and keep
  `lib/low-end.ts` fallbacks as the designed still paths, not empty states.
- **Pinned/horizontal scroll (Index, Power) and snap (Tour).** Risk of scroll trapping on touch, keyboard access and
  the iOS bars. Use native scroll with `position: sticky` + scroll-linked transforms (no scroll hijack, no Lenis),
  keep `Tab` order in DOM order, and verify at 390 and 1280 and in Safari with the iOS screenshot workflow.
- **A11y.** Text over globe, photos and shader: put captions on `#05070b`/ink panels at 90% with measured worst-point
  contrast; the Cooling field is never the only carrier of a reading (every rack prints its number, bands are labelled);
  red/coral text rules above (Tour, Contact) are binding; state (live, dead, lit) is always a label or glyph too.
  All SVG diagrams get `role=img` plus a text alternative or a table twin (Power, Network, Sustainability).
- **i18n.** Many new strings and rewritten copy (cathedral names go): new keys, `pnpm i18n:extract`, all in the
  `c-rmh-datacenter` namespace. Logical properties throughout; RTL mirrors the Power scroll direction, the Tour plan
  edge, the Facilities sort rail and the Contact layout. Barlow Condensed, Syne, Instrument Serif, Young Serif, Anybody,
  Recursive, Unbounded, Martian Mono and Big Shoulders have limited non-Latin coverage: each page's display rule must
  list a fallback (`font-family: ..., 'DM Sans', system-ui`) and Arabic/CJK headings fall back to the body face at the
  same weight.
- **Shared registry files.** Touch only: `lib/appearance/fonts.ts` (not needed: faces are site-private), `lib/fonts`
  (self-hosted list), `scripts/gen-self-hosted-fonts.ts` (add the 11 sheets), `lib/__tests__/asset-provenance-baseline.json`
  (the folder `public/rmh-datacenter` gains a `CREDITS.md`; the retired hall SVGs remove files so the baseline
  number, if listed, must be lowered), `lib/images/variants.gen.ts` via `pnpm images:variants`, the `eslint` palette
  baseline if a raw colour slips into TSX, `docs/design-sources.md` only if a source is new (Fontsource, Pexels, NASA
  and world-atlas are all on the shelf already; webgl-noise too). `lib/datacenter/pictures.ts` and
  `scripts/gen-datacenter-pictures.ts` (the cathedral SVG generator and its staleness test) are retired together.
- **SR gates.** `design-sources.test.ts` needs the new `CREDITS.md` rows; the NASA credit line and Pexels item
  pages must be re-read on the day (SR5). `components/rmh-pmc/`, `rmh-capital/`, `features/medschools/` untouched.
- **Content.** The brief forbids content loss; every "Must keep" list above is the checklist, and the existing
  `__tests__/pages.test.tsx` is kept and extended (anchor ids on Platform, `?intent=`, mailto, SLA numbers, RTT
  table, 6 campus instances).
- **Scope and effort.** Campus (shader-free but 3D + six variants), Cooling (shader) and Tour (photo pipeline) are the
  three largest builds; if time runs short, ship Tour with the reduced-motion layout as the only layout and add the
  door sequence second.


## 7. As built: chunk 1 (2026-12-07)

Built: the chrome (bar, patch-panel menu, footer, route-change line, error and 404 pages), the scoped palette mechanism,
per-route lazy CSS and fonts, `/rmh-datacenter`, `/rmh-datacenter/facilities`, the six
`/rmh-datacenter/facilities/$campus` pages and `/rmh-datacenter/power`. Where the build differs from the text above:

- **Index.** The globe is one lazy three.js context and one draw call. The Black Marble texture is read in the fragment
  shader from the object-space normal; the six campuses are rings drawn in the same shader (radius from the square root of
  the megawatts), the active one pulsing three times after the camera arrives. The camera arithmetic is shared with the
  still poster's labels and the tests (`lib/datacenter/globe-view.ts`). The scrub is a small scroll reader that sets a
  fractional stage, not GSAP ScrollTrigger: one fewer dependency on the first screen. The loop rests once the camera has
  arrived and the pulse has run, and wakes on scroll. The server HTML is complete (poster plus a flowed list of the
  stops); the sticky live scene applies only with scripting on, motion allowed and a capable device. The two posters
  (`index-night-wide.webp`, `index-night-tall.webp`) are screenshots of the same shader at the orbit view, with the
  campus labels drawn as SVG text over them. The physical-left caption and right-hand altitude ruler are a documented
  exception: they sit beside a picture of a planet, which is physical, not logical.
- **Facilities.** Plan, isometric and stamp as designed; every sheet shares one scale (one drawing unit is one metre).
  The hatch is the committed share of each rack row. The FLIP sort is a Web Animations API call, not GSAP. The draw-in
  is armed only for a sheet that arrives below the fold, so the server HTML and the first screen are fully drawn. The
  title-block rows below the four fixed fields open on hover and focus and are always open where hover does not exist.
  Old in-page anchors (`#ash-01`) still land on their sheet.
- **Campus.** The model is the lofted hull as line segments, the cabinets one instanced mesh (the committed share lit in
  the accent, scattered by a fixed shuffle), one fibre line per carrier entering at the end wall. The idle turn (0.04
  rad/s) runs only while the model is near the viewport and stops at the first touch. Without WebGL or under reduced
  motion the same hall is an SVG re-projected as it turns, with the same lit rows and fibre lines. The code's width axis
  is `codeStretch(hall)` (62 to 150 percent, read from length over width), and the type is sized from its container so
  the widest code still fits. The cooling motifs, the hatched grid badge (Sao Paulo) and the heat arrow (Frankfurt) are
  as designed.
- **Power.** Four stations, each with its own length of the drawing; both paths cross every boundary at one height. With
  scripting and motion the track is pinned and the scroll scrubs it sideways and runs the dashes; otherwise it is a
  labelled, focusable region scrolled by hand and every note is also in the page as text. "Lose the utility" opens the A
  breaker, the A UPS holds, and after a stated delay (2.4 s, immediate under reduced motion) the A generator carries the
  hall; the B path stays lit throughout, and the state is written in a live region as well as drawn. The scrub is a
  scroll reader, not GSAP.
- **Retired with this chunk.** `HallDiagram`, `glass.ts`, the `PinnedScene` helper, the six `hall-*.svg` pictures and
  their generator code, the old combined stylesheet and its Cormorant files from the entry path. `ornament.tsx`,
  `lancet.ts`, `shared.tsx`, `motion/` and `legacy.css` stay until the last chunk, because the seven later pages still
  use them.
- **Measurement.** The Awwwards MCP's search and detail tools ran for chunk 1 (references above); its live-page tools (motion DNA,
  `audit_url`, `analyze_accessibility`) need a Playwright install the machine does not have, so they could not run; frame times and
  long tasks were measured with the browser's own Performance Observer (see the pull request).

## 8. As built: chunk 2 (SLA, Network, Platform, Sustainability, Cooling; 2026-12-07)

References (SR1), found with the Awwwards MCP's search tools through its command-line client (`search_sites` on
data-visualisation, transit map, configurator and editorial tags; the in-session server timed out and one result page
returned a 503). Ideas and measurements only; no code, asset, copy or colour was taken.

- [Vargov "Generative 3D-Configurator", https://vargov.design]: took the idea of a configurator where one control
  rebuilds a whole object and the readout rewrites itself in words, not a spec table. Used for Platform's "stop caring
  at layer N" slider and its "you own X layers, we own N" sentence. Left its models, motion and palette.
- [AP Transit, NYC Subway Map, https://aptransit.co]: took the way a transit diagram labels a line at both ends with a
  letter in a disc, and how a selected route is drawn over the others (case, then centre line). Used for Network's trunk
  tags and route overlay. Left its geography, colours and typography.
- [Market Map, https://marketmap.one]: took the density rule for data pages, a figure beside every mark and no legend
  that must be decoded before the number is read. Used for Sustainability's waffle and water rail.
- [SavoirFaire, https://www.savoirfaire.nyc/, Site of the Day]: took the long-read rhythm of one large figure, a short
  line and then the evidence. Used for Sustainability's opening 0%. Left its imagery and type.
- [Qualitative colour: ColorBrewer Dark2, shelf, Apache-2.0]: the hue family of Network's five lines.
- [Thermal camera on-screen displays and the "iron" palette used by FLIR-type imagers, standards of practice]: took the
  five-stop violet to white-hot ramp, the spot meter and isotherm bar. Cooling is drawn from the project's own model.
- [Carbonless multi-part business forms, 1970s office supply catalogues, physical object]: took the stacked offset
  sheets and the perforated stub. SLA's grain is an original `feTurbulence` filter.

Decisions that changed from the plan above:

- **Faces.** SLA is set in Ibarra Real Nova (not Instrument Serif), Platform in Geologica (not Bricolage Grotesque),
  Network in Instrument Sans, Sustainability in Young Serif, Cooling in Martian Mono. The programme's display-face
  de-duplication across sites moved the first two; each is self-hosted, loaded by its route only, Latin preloaded, with
  its OFL text beside it.
- **SLA.** The calculator is a perforated stub below the form: minutes down (number input and 0 to 240 slider) and a
  days select. The month is a canvas of 240 columns, 2 px a minute, with a 24 by 6 loupe at the top-left, so one minute
  is visible and the whole month is too; blotted minutes are the red ones. Availability, the credit tier and the dots
  blotted are printed as text beside it.
- **Network.** Six stations on five trunk lines. The five trunks are the minimum spanning tree of the 15 round-trip
  times (Dublin-Frankfurt 21, Ashburn-Hillsboro 61, Ashburn-Dublin 68, Ashburn-Sao Paulo 118, Frankfurt-Singapore 162),
  computed by `trunks()` in `lib/datacenter/network-route.ts`, so the diagram is the data and not a drawing of it.
  `bestRoute()` runs Dijkstra over the same pairs and finds that Dublin to Singapore is quicker through Frankfurt (183
  ms) than direct (186 ms); the planner says so and flags the pair "by relay". The page ships two layouts of the same
  diagram (wide and tall) because six labelled stations do not fit one 390 px composition; CSS shows one. The full
  matrix remains a table in a collapsed `details`. The coastline is Natural Earth through world-atlas, reduced by
  `scripts/gen-network-land.ts` to a 25 KB path.
- **Platform.** The slider means "the layer you stop caring at": layers above it are yours, layers below are ours, and
  the slab stack and the readout both follow it. Picking a slab (or opening a `#hash`) opens that datasheet; the other
  four stay in the page, `hidden`. The 3D is CSS only (five divs).
- **Sustainability.** Four charts, each drawn twice: inline under its chapter, and in a sticky panel that swaps with the
  chapter, shown only on a wide screen with motion allowed. Narrow, reduced-motion and script-less readers get the
  inline copy, so all four are always visible in order. The waffle cells fill as the chart scrolls into view with a CSS
  scroll-driven animation where supported and are simply present elsewhere.
- **Cooling.** The camera is one raw WebGL2 triangle and a 12 by 6 R8 texture (about 150 lines, `webgl-noise` simplex
  noise, MIT, notice in the file). The shimmer runs for five seconds after a change and then the loop stops; it also
  stops off screen and in a hidden tab; reduced motion gets a single still frame per change. A 72-cell `role="grid"`
  with roving tabindex and arrow keys sits over it and prints every figure on a dark plate. Below 700 px the hall is
  transposed to 6 columns by 12 rows and the shader is told, so the camera fills a phone. Without WebGL or on a low-end
  device the same grid is painted by the same palette in plain CSS (`lib/datacenter/iron.ts`, shared with the shader and
  held to it by a test), so only the shimmer is missing.
- **Retired with this chunk.** The cathedral picture generator (`lib/datacenter/pictures.ts`,
  `scripts/gen-datacenter-pictures.ts` and its test), `nave-stone.svg` and `nave-glass.svg`, `lancet.ts`,
  `motion/Counter.tsx`, the rose, organ, arch-head, glyph and cartouche ornament and its CSS, and every `legacy.css`
  rule whose class no component uses any more. `ornament.tsx` keeps only the frame corners and the busbar, `shared.tsx`
  and `motion/` stay for Tour and Contact (chunk 3).
- **Measurement.** See the pull request for `audit_url` and `analyze_accessibility` on Cooling and Network.

## 9. As built: chunk 3 (Tour, Contact, and the chunk 2 review fixes; 2026-12-07)

References used for chunk 3 (SR1; ideas and measurements only, nothing copied):

- [PDA Architecture, https://pda.archi/en (Awwwards Site of the Day, 5 Dec 2026, jury 7.3)]: took a numbered project
  sequence with a plan-like index beside full-bleed plates and restrained caps captions. Left their photography, type
  and transitions.
- [Casa Tori Retreat, https://casa-tori.com/ (Awwwards nominee, Fullscreen, scroll-snap tags)]: took the idea of one
  idea per screen with a hard rhythm between screens. Left everything visual.
- [STILL / FORM, https://stillform.homes/ (Awwwards Honorable Mention, Nov 2026)]: took the plan-and-section vocabulary
  beside the pictures. Left the 3D.
- Switchboard operator panels (Bell System jack fields, cord shelf) and the paper log books operators kept: took the
  jack grid, the cord that runs to one jack, and the ruled page written line by line.
- Awwwards MCP calls: `search_sites` (scroll-snap, architecture, forms), `get_site_details` on the four sites above.
  The live-page tools (`get_motion_dna`, `analyze_scroll_map`) could not start in the sandbox (the client could not
  load Playwright), so no timings were taken from live sites.

**Tour, as built.** Eight doors, each a screen-printed still beside an ink panel with the room's text; a rectilinear
plan at the inline-start edge (a strip of eight 44px ports on a phone) lights the room you are at and says "Door N of
8" in words; a badge at the top-end is stamped at each door (hidden on a phone, where the strip says it). Three doors
carries a found photograph, all eight screen-printed offline into the page's ink and concrete (ordered dither to five
tones, so the file is the final picture: no runtime filter): hall, cage and meet-me room from Pexels; lobby desk (Carol
M. Highsmith, Library of Congress), mantrap turnstile and NOC control room (Historic American Engineering Record),
electrical switchboard (HAER, Jet Lowe) and generator (Mikael Häggström, CC0) from the shelf's Library of Congress and
Wikimedia Commons rows (owner's imagery rule of 2026-12-07: no drawn pictures; the plan at the edge stays drawn, it is
information). Each is 1000 x 625 at about 105 KB (the first three are 1200 x 750). A pair of door leaves opens once as a door arrives (the mantrap opens a
red pair after the concrete pair: the one behind closes before the one in front opens). Server HTML and reduced motion
have every door open and no snap. Keyboard: focus a door heading (tab, or choose a port), then Arrow Down/Page Down,
Arrow Up/Page Up, Home, End. Decisions that differ from section 3.10: Lexend Giga titles are sized
`clamp(26px, 3.6vw, 56px)` (the face is wide; 168px would not fit a door title like "Electrical rooms"); the doors do
not use GSAP (IntersectionObserver plus a CSS transition), and the hard 1-second cut is the leaf opening rather than a
scroll hijack; scroll-snap is `proximity`.

**Contact, as built.** The switchboard is nine jacks in a real radio group (a visually hidden radio inside each label,
focus ring on the label, 92px cells); the chosen jack takes a plug, a coral frame and the word "patched", and a cord
is run to it from the shelf along the gaps between the jacks (measured from the laid-out board, so it follows any grid
and either direction; it draws in 300 ms, still under reduced motion). Beside the board is the operator's log book, a
ruled page that is written as the fields are filled from `enquiryLines`, the same function `composeMailto` builds the
mail body from, so the page and the mail are one text. No ticket, no receipt (programme decision). Recursive is used as
Recursive Mono (the `mono.css` file, weight and MONO axes, 72 KB Latin): the casual axis needs the 305 KB full file and
was dropped. The follow-up panel now has a copy-the-address control.

**Platform (chunk 2 review).** The CSS-3D stack is now one flat SVG in a low isometric projection (no preserve-3d, no
composited layers; the full-page headless screenshot no longer crashes). Slabs are spaced so each top face shows its
pictogram at half the slab's short side, hairlines are 1.5px at any size, the number is a small corner label. The
pointer lean is dropped. The lede opens differently from the headline (key `plat-lede-2`).

**Power (chunk 2 review).** Link-button colour: the site-wide `button { color: inherit }` outranked `.pw-toggle`; both
power buttons are now scoped under `.rmhdc-root`. At 700px and below one title block for the drawing set sits under the
drawing inside the gutter instead of one cut by the viewport per sheet.

**Dead code removed.** `shared.tsx`, `ornament.tsx`, `motion/`, `legacy.css`, `legacy-links.ts`, the Cormorant sheet
`app/fonts/rmh-datacenter.css` and the Cormorant vendor folders.

**Chunk 3 references added by the second pass.** Awwwards MCP live-page tools were unavailable; Commons API was rate-limited, so the
Commons files were taken by their file pages and the Library of Congress items by their JSON records, licences read on each.
