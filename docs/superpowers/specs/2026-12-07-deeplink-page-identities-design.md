# RMH Deeplink: design document (redesign, 2026-12-07)

Status: chunk 1 shipped 2026-12-07 on branch `pi/deeplink-1` (Index, Glossary, Charter, Bibliography, and the chrome,
status pages and fonts they share). The remaining pages are specified below and keep the legacy sheet
(`components/deeplink/legacy.css`) until their chunk. This file is the SR1 record for the site. Read first: `design.md`,
`docs/design-sources.md`, the brief, `app/routes/deeplink*`, `components/deeplink/**` (Layout, shared, pages, data,
figures, math, brain), `lib/deeplink/site.ts`, `app/fonts/deeplink.css`, `public/deeplink/*`. Base contact sheets:
`/tmp/claude-0/s/499345330735/scratchpad/shots/deeplink/base/sheet-1280.png` and `sheet-390.png` (15 instances, plus
per-page `d-deeplink*-1280.png`). Palette ratios below come from `/tmp/claude-0/s/499345330735/scratchpad/cr_dl.py`
(WCAG 2.x relative luminance).

## 0. What the site is today, and what repeats

RMH Deeplink is the neurotechnology arm: a fictional AI co-scientist for brain-computer interfaces whose maths, figures
and citations are real (72 citations in `data/citations.ts`, computed simulations in `math/`). Honest limits are the
voice.

Inventory (public URLs from `urls.txt`, 28 pages, plus app states not in the sitemap):

| Template (route file)                                                   | URLs                                                                                                  | Component                                     |
| ----------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------- | --------------------------------------------- |
| Index `deeplink/index.tsx`                                              | `/deeplink`                                                                                           | `HomePage` (astrolabe hero, brain tour)       |
| Atlas `$page` = `atlas`                                                 | `/deeplink/atlas`                                                                                     | `PageView` -> atlas list of plates            |
| Region `deeplink/atlas/$region.tsx`                                     | 8: prefrontal, motor, somatosensory, visual, temporal, hippocampus, thalamus, cerebellum              | `RegionPage`, `brain/*` (WebGL stipple)       |
| Capabilities `$page` = `capabilities`                                   | `/deeplink/capabilities`                                                                              | 3D drawer cabinet (venture-fx Cylinder)       |
| Capability `deeplink/capabilities/$id.tsx`                              | 6: decoder-design, calibration-drift, closed-loop-simulation, signal-quality, dataset-audit, write-up | `CapabilityPage` + figures + MathBlock        |
| Co-scientist `$page`                                                    | `/deeplink/co-scientist` (functional: loader runs `defaultDriftResult()`)                             | `CoScientistPage`, `LoopOrrery`, `Flythrough` |
| Instrument `$page`                                                      | `/deeplink/instrument` (four live calculators + decoder explorer)                                     | `InstrumentPage`                              |
| Methods, Bibliography, Glossary, Charter, Ethics, Open problems `$page` | one URL each                                                                                          | `MethodsPage` ... `OpenProblemsPage`          |
| Chrome: `Layout`, `Nav`, `Menu`, `Footer`, `StatusPage` (404 / error)   | every URL and every unknown one                                                                       | `shared.tsx`, `StatusPage.tsx`                |

Not in the sitemap: the 404 and error pages, the nine legacy slugs that answer 301 (`LEGACY_REDIRECTS`), and the `$page`
guard (`isDeeplinkPage`). All ten single pages are one route record (`deeplink.$page.tsx`) rendering one component each.

What repeats (the problem). Every page is the same object: lapis `#0b1440`-ish ground, a gilt astrolabe ring top right,
"Plate N" eyebrow, a centred IM Fell title between two spiral flourishes, the same sentence-case section heads ("I. /
II." gilt numerals), vellum cards (`#f3ebd5`) with gilt corners, a navy "Caveats" box with inset frame, and
gilt-gradient buttons. On the 1280 sheet Atlas, Capabilities, Bibliography, Glossary, Methods, Charter, Instrument,
Ethics and Open problems cannot be told apart at thumbnail size; Cerebellum vs Visual cortex differ only by the word.
The vellum card grid is used on Atlas, Open problems, Ethics (rights), Instrument (calculators) and Capabilities. The
one-ornament-fits-all (`ornament.tsx`: Astrolabe, Filigree, Rosette, Cartouche, Illuminated) is baroque decoration the
subject (honest statistics) never asked for. It is the "yesterday's hyperbaroque brief" the brief says to move away
from.

## 1. Brand thread (what stays shared, and why)

A visitor must know in one glance they are in RMH Deeplink, and then find that every page is a different piece of
scientific equipment or paper. The thread is the error bar, and it lives in chrome only.

1. **The mark: an error bar.** A 22px glyph replaces the rosette: a dot, a vertical whisker with end caps. SVG,
   `currentColor` whisker and a vermilion dot (`#ff8a6a`, 7.94:1 on the bar). The idea is the site's promise ("Honest
   error bars") and the motto "The future is neural. The error bars are ours." stays in the footer and 404. Wordmark:
   "RMH" in EB Garamond 600 small caps, "Deeplink" in EB Garamond italic 500, 20px.
2. **The bar.** 56px, fixed colours that no page overrides: ground `#0f1424` (a darker descendant of the old lapis),
   text `#f2eee3` (15.81:1), secondary `#aab3cf` (8.78:1). Items unchanged (The co-scientist, Capabilities, Atlas,
   Instrument, Methods, Index button). Its 3px lower rule takes `--pg-rule`, the current page's own accent. That is the
   only coupling between bar and page: constant bar, changing rule, "this room".
3. **The footer.** Full-width band in the same fixed colours: the mark, the motto, three link columns (existing link set
   unchanged), the notice that RMH Deeplink is fictional and that every citation is real, and the "no medical claims"
   line.
4. **The menu overlay** (the "Index" button). Full-height sheet in bar colours, 48px rows set in EB Garamond 36/40, each
   page numbered 01 to 13 in JetBrains Mono, followed by a 40x24 swatch of that page's ground colour with its accent
   dot. The menu is literally the site's contact sheet, which teaches that every page is a different room. Dialog/Sheet
   from `components/ui` supplies focus trap, Escape and return focus. Row targets 48px.
5. **The 404 / error pages.** The one page that keeps one palette per state. Concept: a plot with a missing point. A
   scatter of 40 dots with error bars in ink on bone (`#efeae0`, ink `#14110d`, 15.7:1), one dot absent with a dashed
   circle where it should be, the words "No data at this address." and the search-free links (Index, Atlas,
   Capabilities). Error state (`errorComponent`): the same plot with one whisker cut and "The page failed to load. Try
   again." plus a Retry button. Still path: it is already static; a single 600ms draw-on of the whiskers is the only
   motion.
6. **Faces held in common.** EB Garamond (already self-hosted and preloaded) stays as body text, 18/1.6 at 62ch, and
   JetBrains Mono stays for data and labels. These two are the voice. Everything else, display and treatment, is the
   page's.

Retired from the thread: the astrolabe/rosette/filigree ornament set, "Plate N" eyebrows on every page, the centred
spiral flourish title, vellum cards, gilt gradient buttons, the lapis ground as a site-wide palette, the
numeral-and-title `SectionHead` on every page (a plain `h2` per page grammar replaces it) and the venture-fx Genie,
LiquidReveal and Tunnel on the index. Ornament survives nowhere by default; a page may draw its own only if its concept
needs it (Atlas chart furniture, Charter numerals).

### 1.1 The scoped palette mechanism

`Layout.tsx` reads the leaf route id with `useRouterState({ select: s => s.matches.at(-1)?.routeId })` and writes
`data-dl-page="<key>"` on `.dl-root`. Keys:
`index atlas region caps cap cosci instrument methods bib gloss charter ethics open status`. Each page's sheet defines
one scoped group and the foundation sheet binds the shared helpers to it:

```
.dl-root[data-dl-page='methods'] {
  --pg-bg:#17318a; --pg-ink:#f4f7ff; --pg-mute:#b9c7f0; --pg-accent:#ffd94a; --pg-on-accent:#17318a;
  --pg-rule:#ffd94a; --pg-line:#8fa6e8; --pg-display:'Josefin Sans', system-ui, sans-serif;
}
.dl-root{ background:var(--pg-bg); color:var(--pg-ink); }
```

Chrome reads `--dl-chrome-*` (fixed). Param pages add an inline layer on their own root (`style={{'--pg-accent': ...}}`)
from a client-safe table (`lib/deeplink/palette.ts`, pure, also feeds the OG card colours). Colours enter Tailwind
through `@theme inline` bindings of `--pg-*`, never typed in class strings (`local/no-raw-palette-color`). The old
`.dl-root` lapis/gilt group is deleted, and the user's Day/Night is still ignored as before (the site draws its own
grounds): state that in the PR, since `design.md` section 1 "Every theme" asks scoped groups, not theme blindness, and
each group below passes contrast on its own.

Per-route stylesheets and faces. Today `app/routes/deeplink.tsx` links one 604-line sheet and the IM Fell/Garamond faces
for every URL. New: the layout keeps only the foundation sheet, EB Garamond, JetBrains Mono and the chrome. Each page's
sheet and each display face's `@font-face` sheet (`font-display: optional`, upright Latin woff2 preloaded) are linked
from that page's own route `head().links`. That requires splitting `deeplink.$page.tsx` into static route files per slug
(`deeplink.methods.tsx` ... ; TanStack ranks static over `$page`), keeping `$page` for the legacy 301s and not-found.
`PageView`'s map stays as the single list of bodies. In-site links prefetch on intent so no navigation waits.

### 1.2 Shared across pages as functional controls only

Buttons, the tab strip, switches, sliders, dialog and menu come from `components/ui/`; each page restyles through
`--pg-accent`. The citation `Cite` popover and `References` list stay as one functional component (it is data, not
look), reskinned by tokens. `NextPlates` (the repeated three-card footer on every page) is retired: each page ends in
its own way.

## 2. References (SR1)

Site as a whole. Awwwards results below were found with the MCP (`search_sites` by tag, previews read); the others are
from the shelf and from non-web work. Nothing is taken but ideas and measurements.

- Allen Brain Atlas / Brain Map, https://portal.brain-map.org: took region-first navigation (one structure, one address)
  and the habit of stating the species, method and scale of every measurement beside the picture. Left its viewer UI,
  colour sets, ontology colours and all data.
- Santiago Ramon y Cajal, drawings of the nervous system (Histologie du systeme nerveux, 1909-11, via
  https://commons.wikimedia.org): took the standard that a scientific picture is drawn to show one thing, with labels
  inked directly on the object. Left the drawings themselves except the one public-domain file named in the Region
  section, whose licence is read on its Commons page.
- Registered Reports, Center for Open Science, https://www.cos.io/initiatives/registered-reports: took the idea that the
  analysis is fixed before the data arrive and that deviations are logged: it drives the Co-scientist notebook and the
  Charter. Left their forms and copy.
- Edward Tufte, sparklines, small multiples and sidenotes (Beautiful Evidence, https://www.edwardtufte.com): took
  word-sized graphics, the margin note and data-ink discipline for Bibliography, Instrument and Methods. Left the book's
  pictures and the Tufte CSS.
- D2C Life Science (Awwwards Site of the Day, search `tags: science`, https://www.d2c-lifescience.com): took the idea
  that a scientific brand can be one tactile modular object of repeated physical tiles, lit like a product, instead of a
  hero photograph. It informs the Capabilities rack. Left its 3D scene, icons, palette and motion.
- Gorilla Science (Awwwards Honorable Mention, https://watchgorillascience.com): took the restraint of one spot colour
  over a halftone monochrome picture, and the very large single-line poster title. It informs the Index and Open
  problems. Left its collage, type and mascot.

Per template references are in section 4. The non-web ones used: a printed Admiralty chart, a component datasheet, an
engineer's quad pad, a bench oscilloscope, a cyanotype blueprint, a journal reference list, a printed dictionary with
thumb index, a carved declaration, a government consent form, a card deck of problems, and a strip-chart recorder.

## 3. Assets and the record (SR4 to SR7)

**Fonts.** Self-hosted Latin woff2 (and Cyrillic/Greek not shipped), OFL-1.1 text taken from each Fontsource package,
via `scripts/gen-self-hosted-fonts.ts`, row per face in `app/fonts/` record (the generator header the existing faces
use) and a row per face in `public`-side `CREDITS.md` only if a file lands in `public/`. Checked against
`app/fonts/vendor` (present: charis-sil, cormorant(-sc), dm-mono, great-vibes, ibm-plex-_, im-fell_, italiana,
marcellus(-sc), patrick-hand, pinyon, press-start, rozha-one, space-mono, spectral, unifrakturmaguntia, alegreya,
archivo, bodoni-moda, cinzel, dm-sans, eb-garamond, fraunces, geist(-mono), inter, jetbrains-mono, literata, lora,
merriweather, newsreader, playfair-display, public-sans, source-serif-4, space-grotesk) and against the other venture
design documents in `scratchpad/designs/` (young-serif, special-elite, libre-caslon-display, instrument-serif,
courier-prime, martian-mono, bricolage-grotesque, big-shoulders-display, unbounded, saira-stencil, red-hat-mono,
libre-baskerville, gloock, forum, cutive-mono, chakra-petch, barlow-condensed, b612-mono, azeret-mono,
atkinson-hyperlegible, anton, abril-fatface, vollkorn, syne, sometype-mono, schibsted-grotesk, red-hat-display,
overpass-mono, mona-sans, crimson-pro, anybody). None of the faces below is in either list. IM Fell English and its SC
are retired from this site (no other venture uses them in the other documents, but they are removed here to end the
antique look; leave the vendored files for a later cleanup).

| Page          | Display face (Fontsource package)                                                         | Role                                        | Ship                          |
| ------------- | ----------------------------------------------------------------------------------------- | ------------------------------------------- | ----------------------------- |
| Index         | DM Serif Display (`@fontsource/dm-serif-display`)                                         | Poster headline, roman + italic             | 400, 400i, about 45 KB        |
| Atlas         | Cardo (`@fontsource/cardo`)                                                               | Chart lettering: italic place names, caps   | 400, 400i, 700; about 90 KB   |
| Region        | Old Standard TT (`@fontsource/old-standard-tt`)                                           | Nineteenth-century plate captions and heads | 400, 400i, 700; about 80 KB   |
| Capabilities  | Antonio (`@fontsource-variable/antonio`) + Chivo Mono (`@fontsource-variable/chivo-mono`) | Faceplate silkscreen                        | variable; about 55 KB total   |
| Capability    | Hanken Grotesk (`@fontsource-variable/hanken-grotesk`)                                    | Datasheet titles, tabular figures           | variable roman; about 45 KB   |
| Co-scientist  | Zilla Slab (`@fontsource/zilla-slab`) + Caveat (`@fontsource-variable/caveat`)            | Notebook heads; marginal pen notes          | 500, 700; about 70 KB + 25 KB |
| Instrument    | Michroma (`@fontsource/michroma`) + Share Tech Mono (`@fontsource/share-tech-mono`)       | Panel titles; readouts                      | 400 each; about 35 KB         |
| Methods       | Josefin Sans (`@fontsource-variable/josefin-sans`)                                        | Drafting-hand capitals                      | variable roman; about 40 KB   |
| Bibliography  | STIX Two Text (`@fontsource-variable/stix-two-text`)                                      | Journal text, real small caps and italics   | roman + italic; about 110 KB  |
| Glossary      | Brygada 1918 (`@fontsource-variable/brygada-1918`)                                        | Dictionary headwords                        | roman + italic; about 80 KB   |
| Charter       | Tenor Sans (`@fontsource/tenor-sans`)                                                     | Inscriptional capitals                      | 400; about 25 KB              |
| Ethics        | Libre Franklin (`@fontsource-variable/libre-franklin`)                                    | Form labels                                 | variable roman; about 50 KB   |
| Open problems | League Gothic (`@fontsource-variable/league-gothic`)                                      | Poster numerals and titles                  | variable; about 30 KB         |

Each is loaded only on its page (about 25 to 110 KB per page; none on the entry bundle). Package names and weights are
to be confirmed with `pnpm add` against the registry before chunk work starts; if one is missing, the fallback in the
same role is named per page in section 4. The OFL text for every face is copied next to its woff2 (a subset is a
modified version: no reserved-name issue is expected for these, checked per package).

**Pictures and data (all on the shelf, all committed, rows in `public/deeplink/CREDITS.md`, new file; the folder is in
`asset-provenance-baseline.json` with 4 files, so the record must also say what is known about each old file):**

| Asset                                         | Source and item                                                                                                                                                                          | Licence (read the item page on the day)                                                         | Use                                        | Size budget                  |
| --------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------- | ------------------------------------------ | ---------------------------- |
| Lateral hemisphere engraving                  | Wikimedia Commons, Gray's Anatomy (1918) fig. 726 "Lateral surface of left cerebral hemisphere" (`Gray726`)                                                                              | Public domain (1918 book; verify the file page)                                                 | Atlas chart basemap, Region inset          | one webp 1400px, about 90 KB |
| Medial hemisphere engraving                   | Wikimedia Commons, Gray's Anatomy (1918) next plate of the series (`Gray727`, medial surface; confirm caption)                                                                           | Public domain (verify)                                                                          | Atlas chart second projection              | about 90 KB                  |
| Purkinje and granule cells, pigeon cerebellum | Wikimedia Commons `PurkinjeCell.jpg`, Cajal 1899 (author d. 1934)                                                                                                                        | Public domain (life+70, verify the tag on the file page; skip if the US tag is false)           | Cerebellum region inset                    | about 50 KB                  |
| Brass-aluminium PBR colour map                | ambientCG, a brushed-metal material (pick one of the `Metal0xx` set; confirm ID on the page)                                                                                             | CC0-1.0                                                                                         | Capabilities faceplate texture, 512px webp | about 60 KB                  |
| Brain stipple point cloud                     | existing `public/deeplink/brain-stipple.bin`, built by `scripts/deeplink-brain-stipple.mjs` from the June 2026 `public/models/brain.glb` (`git show 6d33242c77:public/models/brain.glb`) | **Origin of the mesh is not recorded in the repo** (the commit says only "add new brain model") | Region signature (WebGL)                   | 400 KB (existing)            |
| Existing posters                              | `brain-plate*.webp` (3 files, made from the stipple)                                                                                                                                     | follows the stipple                                                                             | Region still path                          | existing                     |

The stipple is the only open item. Before chunk 2: trace the glb to its source (author, licence). If it cannot be
traced, it is `ask` under SR5 and the owner decides. The design does not depend on it: the Region fallback (section 4.3)
draws the same stipple in 2D from the Gray's Anatomy lateral and medial plates by Floyd-Steinberg sampling of their dark
pixels at build time (`scripts/deeplink-plate-stipple.mjs`, our code, input `Gray726`/`Gray727`), which keeps the
engraved-point look from public-domain inputs. Everything else on the site (rasters, scopes, traces, forms, graph paper,
hatch, error-bar plots, noise) is drawn in SVG, canvas and CSS from the site's own `math/` code and needs no asset. No
sounds, no icons beyond the existing `lucide-react` functional ones (menu, copy, external link).

## 4. Pages

Common rules for every page below. Text pairs are measured against the page ground at the worst point; control borders
3:1 or better (`--pg-ink` at 100% on its ground, hairlines that carry meaning use `--pg-ink`, purely decorative ones are
`aria-hidden`). State is never colour alone (glyph, text, weight or position as well). 44px targets. Focus ring
`outline: 2px solid var(--pg-ink)`, offset 2px (on the dark pages the ink is light). Body 18/1.6 EB Garamond at 62ch,
`text-wrap: pretty`; headlines `text-wrap: balance`; tabular figures in all data; `hanging-punctuation` where supported.
Every string `t('key', { defaultValue })` in `c-deeplink`; changed wording is a new key; `pnpm i18n:extract` after.
Logical properties only (`ps-*`, `border-s`, `inset-inline-start`); drawings that carry direction (the rack cables, the
raster time axis, the oscilloscope time base) keep time left-to-right in `dir=rtl` and say so in an `aria-label`, but
labels and layout mirror. Motion durations from `lib/motion.ts` tokens, with new tokens added there (`--dl-ease-draw`,
600ms, cubic `0.22,1,0.36,1`). Loops stop when the tab is hidden, off screen or idle; every frame loop is in the
`raf-loop-allowlist`. Copy keeps substance and may be rewritten in the brand voice (short, true, no
"unlock"/"seamless").

### 4.1 Index `/deeplink`

- **Concept.** The headline is the silence between the spikes: a strip chart of a 64-channel recording running behind
  "The future is neural.", with the letters carved out of the noise.
- **Layout grammar.** Full-bleed poster, then asymmetric editorial (7/5 columns, marginal "n=" notes), then a horizontal
  contents ruler. Left-aligned throughout, nothing centred.
- **Palette** (`index`, a print ground): bg `#efeae0`, ink `#14110d` (15.70:1), muted `#5a544a` (6.25:1), accent
  vermilion `#b92d14` (5.08:1; use for text and the live tick colour), on-accent `#ffffff` over `#b92d14` (6.09:1), rule
  `#14110d`, tick ground `#8a8374` (decor only, not text). Final strip: ink band `#14110d` with bone text (15.70:1).
- **Typography.** Headline DM Serif Display 400, 11.5vw clamp 72px to 190px, line-height 0.88, tracking -0.03em, "is
  neural." in italic, vermilion. Subline EB Garamond italic 28px. Section heads: EB Garamond 600 small caps 15px,
  tracking 0.08em, ink. Data notes JetBrains Mono 12px muted. Body 20/1.55 at 60ch. No drop cap.
- **Signature element: the strip-chart hero.** A 2D canvas (`HeroRaster`) behind the headline. Data: 64 channels, each
  channel's spike times come from `syntheticTrace(seed, …)` + `thresholdCrossings` (`math/signal.ts`) at a deterministic
  seed per channel (the same code the Instrument page uses, so the poster is a real recording of a synthetic neuron). A
  tick is 1px by 14px. A headline mask is rasterised once from the DOM text (offscreen canvas, glyph rects dilated 8px);
  ticks inside the mask are not drawn, so the title is the gap and its DOM text (ink) never sits on a tick. Ticks in
  `#8a8374`; the 5% nearest the pointer, or the focused control, draw in vermilion. Under the headline, one line of
  mono: "64 channels, synthetic, seed 7. Not a recording of a person." (honest limits). Build: canvas 2D,
  devicePixelRatio capped at 1.5 (1 on mobile), `OffscreenCanvas` not needed. Cost target: 64 x about 40 visible ticks
  per frame, under 1.5 ms; canvas bytes in JS under 6 KB gzip; no three.js, no GSAP.
- **Below the hero.** (1) The claim in two columns: the existing copy, with the sentence "It does not read minds" set as
  a pull line in DM Serif italic. (2) "Watch a decoder be wrong": a compact live panel built from `kalmanDemo(seed)`:
  the true cursor path and the decoded path as two hairlines, R squared with its interval printed beside it, and a "new
  seed" button. Not a card: a rule above and below, figure left, three lines of reading right. (3) The contents ruler,
  below.
- **Contents ruler.** One horizontal axis "0 s to 13 s" of 13 ticks (the 13 page templates in menu order), each tick a
  link, with the page name set vertically in mono (rotated -90deg logical `writing-mode: vertical-rl`) and a 44px hit
  slab. A tick is as tall as the page is long (word count normalised, pure data from `site.ts`: no invented figures,
  labelled "relative length"). On 390px it becomes a vertical ledger of the same links.
- **Motion + still.** The strip chart scrolls at 24px/s for the 1.5 viewport heights the hero is visible and the tab is
  visible, then stops; entry: ticks fill in from the left over 900ms (`ease-draw`). Still path
  (`prefers-reduced-motion`, Globe Still): one painted frame, no scroll; nothing missing, since all copy is DOM. Hidden
  tab and off-screen stop the loop; an idle (no pointer) loop still runs only while visible and under 20 s, then rests.
- **Assets.** DM Serif Display (OFL, `app/fonts/` record row). No picture.
- **Keep.** All home copy (claim, "what it does and does not do", the five-movement summary becomes one line linking to
  the co-scientist), the two entry links (Meet the co-scientist, Try the instrument), the brain tour moves to Atlas and
  Region (its eight plates are not lost).
- **Contact-sheet identity.** Bone ground, black hairline strip chart, one giant serif line. Nothing else on the site is
  light with a black strip chart.

### 4.2 Atlas `/deeplink/atlas`

- **Concept.** An Admiralty chart of the brain: eight soundings on two engraved projections, with the honest note that
  the boundaries are approximate.
- **Layout grammar.** Map-first. A 9-column chart on the left (lateral and medial projections side by side, each with
  graticule and scale bar), a 3-column legend column on the right with eight numbered entries. No cards.
- **Palette** (`atlas`, sea-glass): bg `#dfe9e4`, ink `#16313f` (10.95:1), muted `#41596a` (5.91:1), accent chart
  magenta `#a3154f` (6.09:1), land (the engraving after duotone) `#c7d3cc` and water lines `#9db4ac` (decor, not text),
  pin text `#ffffff` on `#a3154f` (6.9:1).
- **Typography.** Cardo: title "The Atlas" 96px caps, tracking 0.12em, Cardo 700; place names Cardo italic 22px;
  coordinates and units JetBrains Mono 12px. Legend entries Cardo 18px with the region's one-line theme. Notes Cardo
  italic.
- **Signature element: the chart.** Two `<img>` of the duotoned Gray plates (CSS `mix-blend-mode: multiply` over
  `--pg-land`, filter `grayscale(1) contrast(1.1)`) inside one SVG viewBox, an SVG graticule at 8mm spacing labelled in
  mono (labelled "orientation grid, not stereotaxic"), a scale bar, and eight pins (circle, 24px, magenta, white
  numeral) at fixed fractional positions per plate (`data/chart.ts`: region id, which projection, x, y, label side).
  Deep structures (hippocampus, thalamus) sit on the medial projection and are drawn as dashed outlines with a "deep"
  tag (not colour alone). Leader lines are straight hairlines to the legend. Hover or focus on a pin or legend row
  highlights both, strokes the region's outline path, and dims the rest; Enter goes to the region. Data: `REGION_IDS`,
  `useRegionCopy` (name, theme).
- **Motion + still.** On entry the graticule draws in (700ms), pins drop in sequence 40ms apart; hover highlight 160ms.
  Still: everything drawn, no sequence. No loop.
- **390px.** A two-tab strip (`components/ui` Tabs: Lateral / Medial), one projection at a time, legend as a numbered
  list under it.
- **Assets.** `Gray726`, `Gray727` webp (public domain, `public/deeplink/CREDITS.md` rows; credit "Gray's Anatomy, 1918,
  via Wikimedia Commons"); Cardo.
- **Keep.** The eight region links, each plate's name and theme, the statement that region boundaries are approximate
  for orientation, the explanatory intro (what each plate shows, that the atlas is an engineer's view of signals and
  models).
- **References.** An Admiralty chart (magenta soundings, buff land, fine graticule); the Allen Brain Atlas (above);
  Gray's Anatomy plates themselves.

### 4.3 Region `/deeplink/atlas/$region` (8)

- **Concept.** One specimen folio per region: a stippled brain turned to the structure, with the structure inked in its
  own colour, and the notes numbered like a dissection plate.
- **Layout grammar.** Split screen, sticky: a 55vw plate on one side that stays put, 45vw of numbered notes scrolling on
  the other. Odd plates put the specimen on the start side, even plates on the end side (so Prefrontal, Somatosensory,
  Temporal, Thalamus mirror Motor, Visual, Hippocampus, Cerebellum).
- **Palette** (`region`, deep dark with a per-region accent). Base bg `#101820`, ink `#e8eef2` (15.29:1), muted
  `#9fb0bd` (8.03:1). Per-region accent (text on the ground, all computed): prefrontal `#ff9d7a` 8.82, motor `#ffd166`
  12.41, somatosensory `#8fe3b0` 11.74, visual `#7fc8ff` 9.89, temporal `#c9a6ff` 8.85, hippocampus `#ff8fb8` 8.41,
  thalamus `#6fe0d6` 11.34, cerebellum `#f2e27a` 13.58. The ground is the base mixed 8% toward the accent
  (`color-mix(in oklch)`), re-checked: every accent stays above 8:1. A "Caveats" block is an `#ffffff` text-on-`#1f2a33`
  inset (13.7:1) with the word "Caveat" and a hazard glyph, so it is distinguished without colour.
- **Typography.** Old Standard TT: title 72px 700, "Plate IV of VIII" in italic 20px muted; numbered notes with small
  roman numerals, note heads Old Standard TT 700 22px; body EB Garamond 18/1.6; captions Old Standard TT italic 15px;
  coordinates in mono.
- **Signature element: the stipple specimen.** Keep `brain-gl.ts` (plain WebGL1, 40,000 stipple points, no frame loop).
  New: the highlight colour is the region's accent (uniform `u_hi`); the base points are re-tinted `#9fb0bd` and bone;
  the aspect and camera pose come from `tourState` for that region; keyboard arrow keys and pointer drag rotate it
  (draws on demand, `draw()` per input event, no rAF loop); a mono caption states the view ("left lateral, 40 deg, yaw")
  and "region boundaries approximate". Deep regions (hippocampus, thalamus) use the existing x-ray thinning. If the
  stipple's provenance is not cleared, the fallback is the build-time 2D stipple of `Gray726`/`Gray727` as a static
  `<canvas>`-free webp per region with the region painted in accent over it (8 posters, about 30 KB each, from the same
  script); the page is then still correct and the three.js-free promise holds. The cerebellum plate also carries the
  Cajal Purkinje drawing as a captioned inset (public-domain file, verified) beside note II.
- **Variation by data.** The accent, the camera pose, the side the specimen sits on, the roman plate number, the x-ray
  state, the big outline numeral behind the title (`II.`), the per-region reference list, and for cerebellum the Cajal
  inset. Previous/next at the foot are two text links with the neighbours' accents as the underline colour.
- **Motion + still.** The camera eases from the previous plate's pose to this one in 900ms on load (a one-off, from a
  stored pose when arriving from the atlas via the view-transition name `dl-specimen`), then rests. Still: the poster
  webp or the first frame at the final pose, no easing.
- **Assets.** Old Standard TT; `brain-stipple.bin` (pending provenance) or generated plates; `Gray726/727`; one Cajal
  file.
- **Keep.** Per region: What is recorded, What decoding work targets, What the literature shows, Caveats, What the
  co-scientist does about it, References (with `Cite`), and the neighbours' links. Every sentence of `regions.ts`.
- **References.** A Gray's Anatomy plate spread (plate left, notes right); Cajal's labelled drawings; the Allen Brain
  Atlas structure page.

### 4.4 Capabilities `/deeplink/capabilities`

- **Concept.** The co-scientist as a rack of six instruments patched into one signal chain, in the order of the research
  loop.
- **Layout grammar.** Horizontal scroller: a snap track of six faceplates (420x420px each) with cables looping between
  them, full-bleed, with the page title small on the top-start and a mono key at the foot. Scroll-snap, arrow-key and
  drag.
- **Palette** (`caps`, brushed aluminium): bg `#c9ccce`, ink `#14161a` (11.22:1), muted `#3d4247` (6.29:1), accent LED
  red `#9e1f18` (4.89:1 for text), panel `#e3e5e6`, screws and edges `#6b7076` (decor), cable `#14161a`, LED on
  `#ff4a3d` on `#14161a` (5.7:1, never the only cue: there is an "IN" / "OUT" legend and a thicker cable).
- **Typography.** Antonio 600 caps, silkscreen: module names 44px, tracking 0.06em; Chivo Mono 12px labels ("IN", "OUT",
  "R2 0.83"); the motto line in EB Garamond italic 20px. Title "The rack" small in Antonio 28px.
- **Signature element: the patch bay.** Each faceplate is a CSS panel on the aluminium texture (ambientCG, 512px,
  multiplied at 14%), with the name, one-line motto, a mono readout and a labelled jack in and out. The readouts are
  computed on mount from the site's own maths with fixed seeds (decoder design: velocity R2 from `kalmanDemo`;
  calibration and drift: last-day gain from `defaultDriftResult`; closed loop: ITR from `bitsPerMinute`; signal quality:
  SNR of `syntheticTrace`; dataset audit: `chanceThreshold` for 100 trials; write-up: the Wilson interval for the same).
  Cables are one SVG overlay with catenary paths computed from jack positions (resize observer), drawn in the loop
  order; hover or focus on a module thickens its two cables and lights its LED; Enter opens the capability. Order is
  `CAPABILITY_IDS`.
- **Motion + still.** Cables settle (a 600ms draw with a 4px sag) on first view; the active LED pulses once (240ms) per
  focus; the track momentum is native scroll-snap. Still: cables at rest, LEDs static with text legends. No loops.
- **390px.** A vertical rack: modules stack, cables become short vertical drops between jacks.
- **Assets.** One ambientCG metal map (CC0, record row; confirm item ID and licence on the page the day it is taken);
  Antonio, Chivo Mono. Reference D2C Life Science (tactile modular tiles).
- **Keep.** The six capabilities, their mottos and summaries, links to each page, the opening paragraph (each capability
  is a piece of the research loop; "none touches a person directly").
- **References.** A Eurorack/19-inch rack front panel; D2C Life Science; a telephone patch bay.

### 4.5 Capability `/deeplink/capabilities/$id` (6)

- **Concept.** A component datasheet: the capability is a part with pins, ratings and typical characteristics, and its
  limits are the "absolute maximum ratings".
- **Layout grammar.** Ledger and table first. A 12-column datasheet: a sticky left rail with a package pin-out drawing
  and the part code, a centre column of numbered sections 1 to 6 (What it does, What it reads, Method, How it is
  evaluated, Where it fails, References) with rules between them, a right margin of figure and equation exhibits.
  Section numbers are tabular mono. No boxes: ruled tables.
- **Palette** (`cap`, printed on stock, six instances): ink `#101214`, per-instance ground and accent, all computed.
  Mint `#d7ebdd` (ink 15.03; muted `#3b4a40` 7.51; accent `#14663a` 5.62) for decoder design; rose `#f3d6d6` (13.77;
  `#5a3a3a` 7.33; `#a3162a` 5.69) for calibration and drift; lilac `#e0dcf1` (14.01; `#463f66` 7.25; `#4b36b0` 6.39) for
  closed-loop simulation; sky `#d6e6f2` (14.71; `#34506a` 6.58; `#0b5a9e` 5.54) for signal quality; peach `#f6dcc6`
  (14.28; `#6a4326` 6.54; `#a8430a` 4.60) for dataset audit; stone `#e8e6dc` (15.00; `#4d4a3c` 7.11; `#7a5a00` 5.10) for
  write-up. Table rules at ink 100%.
- **Typography.** Hanken Grotesk 800, title 64px, tracking -0.03em, line-height 0.95, set in caps for the part code
  ("DL-01 DECODER DESIGN") at 14px, tracking 0.12em; section heads 600 20px; figures and ratings in JetBrains Mono with
  `font-variant-numeric: tabular-nums`; body EB Garamond 18/1.6.
- **Signature element: the package pin-out.** An SVG DIP package whose left pins are the capability's inputs and right
  pins its outputs (new `pins` field on `CapabilityCopy`, short labels, translated). Pin 1 is notched; a dot marks it.
  Pin count varies by capability (8 to 14). Below it the "Absolute maximum ratings" table from the existing `limits`
  array, each row prefixed by a mono code `L1`, `L2`... and the word "Exceeding this fails the analysis" in the table
  head. The existing figure (`KalmanFigure`, `DriftFigure`...) is "Typical characteristics, Fig. 1" in the right margin,
  its caption set datasheet-style with test conditions ("seed 11, 32 units, 0.1 s bins", read from the figure's own
  props).
- **Variation by data.** Ground and accent per capability, part code `DL-01` to `DL-06` in loop order, pin count and
  labels, which figure and equations it exhibits (the existing map in `CapabilityPage.tsx`), revision line (from the
  page's last citation year, a real number).
- **Motion + still.** The pin-out draws pin by pin (360ms total) on load; the figure's trace draws on (900ms) when in
  view. Still: all drawn.
- **Assets.** Hanken Grotesk; no pictures.
- **Keep.** All six sections of each capability's copy, equations (`MathBlock`), figures, references, the previous/next
  capability in loop order (as "Pin 6: next stage" text links).
- **References.** A Texas Instruments-style component datasheet; Tufte sparklines for the in-text figures.

### 4.6 Co-scientist `/deeplink/co-scientist` (functional, keep)

- **Concept.** The lab notebook for one worked example, entered in five movements on an engineer's quad pad, with the
  protocol frozen before the result and a red pen for what the result refutes.
- **Layout grammar.** Editorial long-read with a left margin: a ruled quad pad ground, a 4-column text measure (62ch)
  and a right margin of handwritten annotations tied to the numbers by arrows. Entries are numbered "Movement I" to "V";
  no pinned scene, no flythrough.
- **Palette** (`cosci`, quad pad): bg `#f5f0b5`, ink `#1b2233` (13.61:1), muted `#55533a` (6.71:1), red pen `#a4161a`
  (6.65:1), grid lines `#c9c58a` (decor, 1px, 8mm major / 2mm minor lines drawn with a CSS gradient), figure surfaces
  are transparent (no card).
- **Typography.** Zilla Slab 700 titles 56px (movement heads 32px), body EB Garamond 18/1.6, marginal notes Caveat 500
  22px, `#a4161a` at 6.65:1 (for notes set over the pad); numbers in mono. Section numerals in Zilla Slab 500.
- **Signature element: the plotted notebook.** The five movements are laid out down the page as dated-by-day entries
  (the "days" are the simulated 10 days of `DRIFT_PROTOCOL`, honestly labelled "simulated day"). Figures (the existing
  `DriftFigure`, `KalmanFigure`) are redrawn in a pen-plotter style: stroke widths 1.6px, ink `#1b2233`, the claim's
  refutation threshold line in red pen, and drawn on with `stroke-dashoffset` when scrolled to. Margin annotations in
  Caveat are generated from the `DriftResult` (the loader result): "gain on day 10 = 0.xx [lo, hi]", "n = 8 seeds", an
  SVG arrow path to the number's x position in the figure. The conclusion line says supported or not supported, computed
  from `drift.lastDayGain.lo > 0.2` exactly as today. Equations (`KalmanModel`, `KalmanSteps`, `CosineTuning`) are set
  in the main column on the pad with hairline underlines, not boxed.
- **Motion + still.** Draw-on 900ms per figure as it enters view (CSS `animation-timeline: view()` where supported, else
  an IntersectionObserver class). The `AgenticBuild`/`Flythrough` venture-fx scenes are removed from this page; the five
  stages become a hand-drawn five-box flow at the top (SVG, one 800ms draw). Still: everything drawn, flow static.
- **Assets.** Zilla Slab, Caveat (OFL rows); CSS grid; no picture.
- **Keep.** The route loader and `defaultDriftResult()` (computed once, hydrated, not recomputed), all five movements,
  the protocol table (`protocolRows`), every number from the result, the equations, the "what a human does at this step"
  lines, the references and next links.
- **References.** Registered Reports (above); a bound lab notebook with a signed witness line; an engineer's quad pad.

### 4.7 Instrument `/deeplink/instrument`

- **Concept.** A bench instrument: the four calculators and the decoder explorer sit on one front panel and drive a
  two-channel scope.
- **Layout grammar.** Instrument/dashboard. A scope screen (16:10) on the start side that stays sticky, a panel of
  controls on the end side, a stacked readout strip under the screen. Calculators are modules on the panel separated by
  silkscreen rules, not cards.
- **Palette** (`instrument`, dark phosphor): bg `#0b130f`, ink `#d9f2e0` (15.91:1), muted `#8fb09a` (7.94:1), trace
  `#8ee6a0` (12.54:1), warn amber `#ffb84d` (10.96:1; with a "!" glyph and the word WARN), grid `#1d2e24` (decor), panel
  `#111d17`, control borders `#8fb09a` (7.9:1).
- **Typography.** Michroma 400 uppercase panel titles, 15px, tracking 0.1em (page title 44px); Share Tech Mono for the
  readouts at 28px (big values) and 14px (units, labels); body EB Garamond 17/1.55 in the explanation drawers.
- **Signature element: the scope.** A canvas 2D scope with eight divisions, labelled "V/div" and "ms/div". The selected
  calculator draws its own physics from the existing maths: ITR shows accuracy against chance as two lines; aliasing
  draws the true sine and the aliased sample reconstruction (`aliasFrequency`); thermal noise draws a Gaussian trace of
  the computed RMS (`thermalNoiseVrms`); chance level plots the binomial tail (`binomialUpperTail`) with the
  `chanceThreshold` cursor; the decoder explorer plots the true and decoded velocity. Sliders are the existing `Slider`
  controls with 44px thumbs; changing one redraws the scope once. A "Run" toggle (off by default) scrolls the trace for
  at most 20 s and stops on hidden tab, off screen, idle or when toggled; the scope is the only frame loop on the page
  and is in the allowlist. Readouts show bits per selection, bits per minute, Hz, microvolts and so on,
  `aria-live="polite"` on the primary readout only, debounced 400ms.
- **Motion + still.** One redraw per input; the Run loop as above; focus draws a 2px ink ring around the whole module.
  Still: the scope draws one static frame per state and Run is hidden; every number remains in the readouts.
- **Assets.** Michroma, Share Tech Mono. No picture.
- **Keep.** All four calculators with their equations (`WolpawItr`, `ItrRate`, `Nyquist`, `AliasFold`, `ThermalNoise`,
  `QuantisationSnr`, `ChanceThreshold`), the decoder explorer, the figures list ("What the dials trace out") as scope
  presets, the venture-fx `MomentumField` is removed.
- **References.** A bench oscilloscope front panel (division graticule, cursors); the Pudding's reader-picks-the-example
  habit; Tufte on word-sized graphics.

### 4.8 Methods `/deeplink/methods`

- **Concept.** A cyanotype of the signal path: one voltage trace followed from the electrode to the error bar, redrawn
  at each stage.
- **Layout grammar.** Scrollytelling with a sticky figure: a 40% text column (stage, equation, caveat) and a 60% sticky
  blueprint sheet that changes state with each stage. Seven stages (Acquisition, Detection, Binning, Decoding,
  Evaluation, Uncertainty, Reporting) become a left rail ruler with numbers.
- **Palette** (`methods`, cyanotype): bg `#17318a`, ink `#f4f7ff` (10.63:1), muted `#b9c7f0` (6.78:1), accent `#ffd94a`
  (8.29:1), line `#8fa6e8` (decor, 1px drafting lines), `#ffffff` text on the ground 11.4:1.
- **Typography.** Josefin Sans 300 caps at 56px for stage heads, tracking 0.14em, 600 for numerals; body EB Garamond
  18/1.6 in `#f4f7ff`; annotations JetBrains Mono 12px `#b9c7f0`. Equations are the existing MathML in `#f4f7ff`, 22px.
- **Signature element: the one trace.** An SVG sheet, drawn at 1200 points from
  `syntheticTrace(seed 3, 0.25 s, 30 kHz)`. Stage states: (1) raw trace with noise floor band (`rms`, `medianNoise`);
  (2) the noise estimate and threshold line at `-4.5 x median/0.6745` (the formula the page already states) with
  `thresholdCrossings` ticks; (3) 50ms bins as a bar row under the trace; (4) the binned counts feeding `fitKalman` and
  `decodeKalman`, decoded velocity as a second line; (5) held-out block shaded against the calibration block; (6) the
  interval band (`wilson`, `meanCi95`); (7) the report line as a one-row table. Stage change = layer opacity/stroke
  transitions only (no morph), driven by an IntersectionObserver on each stage's text; the figure carries a mono caption
  naming the stage and what is computed. Everything is derived from the same seeds on mount, in a `useMemo` (one 4 ms
  task).
- **Motion + still.** Layers cross-fade 360ms; the trace draws in 700ms on first stage. Still: the sheet shows stage 7
  with all layers present and a stage list the reader can click; each stage is also a static small figure in the text
  flow below 1024px.
- **Assets.** Josefin Sans; drafting grid and title block in CSS/SVG.
- **Keep.** All stages' text and equations (`SnrDb`, `QuantisationSnr`, `MedianNoise`, `CosineTuning`, `KalmanModel`,
  `WilsonInterval`, `RSquared`, `FittsIndex`, `SmoothBatch`), figures and references.
- **References.** A cyanotype blueprint; Tufte small multiples; the Pudding's sticky-figure scrollytelling (idea only).

### 4.9 Bibliography `/deeplink/bibliography`

- **Concept.** The reference list of a journal article, with its citations counted and its years drawn: 72 real works,
  each with a note on what it shows.
- **Layout grammar.** Ledger and table first, and typographic: a hung-indent reference list in two registers (reference
  left, annotation right), grouped by topic, with a sticky year histogram and topic filter at the top. No cards.
- **Palette** (`bib`, journal white): bg `#ffffff`, ink `#111111` (18.88:1), muted `#595959` (7.00:1), link `#0b4fd6`
  (6.77:1, underlined), rule `#111111` at 1px, histogram bar fill `#111111`, selected bar `#0b4fd6`.
- **Typography.** STIX Two Text: authors in small caps 15px, titles in 18px roman, venues in italic, annotations 16px
  muted; page title STIX Two Text 700 at 72px, tracking -0.02em, `text-wrap: balance`; topic heads in small caps 14px
  with 0.08em tracking; years tabular mono 13px.
- **Signature element: the year strip.** An SVG histogram, 1948 to 2021, one bar per year (count from `CITATIONS` by
  `year` and `topic`; the topic filter recolours it), sparkline-sized (full width, 56px tall) with mono tick labels
  every decade. Clicking a bar or arrowing through it (it is a `role="slider"`-free list of 74 buttons grouped by
  decade, with the group focusable) filters the list by year range; clear with Escape. Each reference row ends with
  "Cited on: Motor cortex, Decoder design" computed from the `cites` arrays of `regions.ts`, `capabilities.ts` and
  `open-problems`, as backlinks. A small search box (`components/ui` Input) filters by author or title client-side.
- **Motion + still.** Bars grow once (360ms). No loop. Still: bars at height.
- **Assets.** STIX Two Text; no picture.
- **Keep.** Every citation (authors, year, title, venue, volume/pages as printed), every annotation, the topic order
  (foundations, acquisition and spike sorting, decoding, closed loop, evaluation, regions, ethics), the invitation to
  check the references, and the BibTeX/plain copy action if present on `Cite`.
- **References.** A Nature or Science reference list; Tufte sparklines; Our World in Data's source line (idea only).

### 4.10 Glossary `/deeplink/glossary`

- **Concept.** A printed dictionary for neural-interface engineering, with a thumb index and running heads.
- **Layout grammar.** Dictionary: two columns of entries with a fixed thumb-index rail on the inline end; a running head
  at the top of the viewport shows the first and last headword on screen ("aliasing - closed loop"), like the corner of
  a dictionary page. Left-aligned entries, no cards.
- **Palette** (`gloss`, pink dictionary stock): bg `#efd8cf`, ink `#2b1510` (12.64:1), muted `#6b3f33` (6.46:1), accent
  `#8a1c10` (6.83:1), rule `#2b1510`, thumb tabs `#8a1c10` with `#ffffff` letters (8.2:1).
- **Typography.** Brygada 1918: headwords 700 at 28px; part of speech in italic; definitions at 18px; the running head
  14px caps tracking 0.1em; page title "Glossary" at 112px in 700 with the entry count in mono. Cross-references in
  small caps ("SEE ALSO").
- **Signature element: the thumb index and the running head.** The rail has one 44px tab per letter that has entries
  (letters from the data, nothing invented), each an anchor with the letter and a mono count; the current letter is
  bold, filled and has a position-start marker so state is not colour alone. The running head is a sticky element
  updated by an IntersectionObserver (throttled to animation frame; no loop). "See also" links are found by scanning
  each definition for other headwords in the data (pure function, tested in `__tests__`).
- **Motion + still.** Jump to a letter scrolls with `scroll-behavior: smooth` (disabled under reduced motion); the
  current-tab fill moves in 160ms. Still: instant jumps.
- **Assets.** Brygada 1918.
- **Keep.** Every term and its definition (aliasing, BCI, binning, chance level, closed loop, drift, ITR, Kalman filter,
  ... the full set in `GlossaryPage.tsx`), the order alphabetical, the one-line intro.
- **References.** A Merriam-Webster style print dictionary with thumb index; Typewolf's dictionary-face listings (idea
  of looking only).

### 4.11 Charter `/deeplink/charter`

- **Concept.** A declaration read aloud, one article per breath: nine commitments carved into an oxblood broadside.
- **Layout grammar.** Poster/broadside: each article is a full-height band with a huge roman numeral on the inline start
  (35%) and the sentence on the end side, with generous space. The opening "What this is" and the closing colophon are
  short bands of the same shape.
- **Palette** (`charter`, oxblood and ivory): bg `#4a0f1a`, ink `#f6ead8` (12.86:1), muted `#dcb9b0` (8.45:1), accent
  `#f0b35a` (8.22:1), `#ffffff` 15.28:1, rule `#f0b35a` at 1px (decor).
- **Typography.** Tenor Sans 400 caps: numerals 22vw clamp 160px to 320px, outlined to filled; article text in Tenor
  Sans caps at 28px, tracking 0.08em, line-height 1.25, max 28ch per line; the "What this is" paragraph in EB Garamond
  22/1.55 ivory; the colophon in mono 12px muted. Article one gets a rule above.
- **Signature element: numerals that fill.** Each numeral is `<span aria-hidden>` text with
  `-webkit-text-stroke: 2px accent` and transparent fill, filling to accent as the band crosses the viewport centre
  (`animation-timeline: view()`, falling back to an IntersectionObserver class toggle; the DOM carries the article
  number in the `ol` markup for a screen reader). A thin vertical ruler along the inline start has nine ticks showing
  progress. Last band: the signature line for the human author of a report ("A human author edits, signs and answers for
  it.") as a drawn rule with the word "signed" absent: the page does not impersonate a signature.
- **Motion + still.** Fill over 600ms per numeral. Still: all numerals filled and nothing scrolls into place.
- **Assets.** Tenor Sans.
- **Keep.** "What this is" declaration, the nine articles verbatim in meaning, the colophon ("How it was made").
- **References.** A carved civic inscription (capital letters at monumental scale); a printed broadside; the Charter of
  Fundamental Rights as a poster (typographic idea only).

### 4.12 Ethics `/deeplink/ethics`

- **Concept.** A data-use form that fills in with what the co-scientist will and will not accept.
- **Layout grammar.** Split screen, form-first: on the start side, the three source blocks as a form's sections (Four
  proposed rights, Four priorities, An intergovernmental standard) as numbered fields with their labels; on the sticky
  end side, the "Data use request" form with live output.
- **Palette** (`ethics`, form stock): bg `#f6f3ee`, ink `#14182b` (15.87:1), muted `#4d546b` (6.79:1), form blue
  `#2b4acb` (6.44:1), rule `#14182b`, accepted tick `#14663a` on `#f6f3ee` (5.7:1) with a check glyph, refused `#a3162a`
  (5.5:1) with a cross glyph and the word "Refused".
- **Typography.** Libre Franklin 800 title at 64px with tight tracking; field labels 700 13px caps tracking 0.08em;
  entered values (the ticked boxes' reasons) in JetBrains Mono 15px in form blue; body EB Garamond 18/1.6.
- **Signature element: the data-use request.** A four-row form: "What the lab would release" with switches
  (`components/ui` Switch, 44px): raw recording; derived features and labels; participant identifiers; per-trial
  timestamps. Each switch produces a verdict line bound to the six rules already on the page: raw recording -> "Refused.
  It never holds raw recordings (rule 1)."; derived features -> "Accepted for a stated question (rules 1, 2).";
  identifiers -> "Refused. It asks for the minimum (rule 2)."; timestamps -> "Accepted only as aggregates (rule 3)." The
  verdict is text with an icon and a word; an `aria-live="polite"` region announces the change. Below it a "Requested by
  / Question / Datasheet" field group is decorative disabled placeholders removed: it carries no invented data. No
  network call, no storage.
- **Motion + still.** Verdict lines type in 160ms (opacity), nothing else moves. Still: identical, instant.
- **Assets.** Libre Franklin.
- **Keep.** Ienca and Andorno's four rights with definitions, Yuste et al.'s four priorities, the OECD standard
  paragraph, the six data rules, the six references; the statement that nothing on the site is medical advice.
- **References.** A government consent form (labelled fields and rules); Yuste et al. 2017 and Ienca and Andorno 2017
  (the sources themselves); the Pudding's reader-controlled examples.

### 4.13 Open problems `/deeplink/open-problems`

- **Concept.** The unsolved: six sheets stacked like a deck of marked-up cards, each pinned over the last.
- **Layout grammar.** Sticky card deck: each problem is a full-width sheet that sticks, with the next sliding over it
  and a 4px offset, so the top edges of earlier sheets stay visible as a stack of tabs (title only). On touch, sheets
  are normal blocks.
- **Palette** (`open`, ochre): bg `#d99a2b`, ink `#1a1204` (7.60:1), muted `#3d2a06` (5.62:1), sheet edge `#1a1204` 1px,
  sheet alternates `#d99a2b` and `#e6b04f`: ink on `#e6b04f` is computed at 9.44:1 in the build test (add to
  `site-tokens`-style pair test).
- **Typography.** League Gothic: numeral 40vw clamp 220px to 480px in muted; title 88px caps tracking -0.005em,
  line-height 0.95, `text-wrap: balance`; "Why it is hard" and "What the co-scientist can do" heads in EB Garamond 600
  small caps 14px; body EB Garamond 19/1.55.
- **Signature element: the deck.** CSS `position: sticky; top: calc(var(--i) * 64px)` per sheet, so a visible 64px title
  strip of each earlier sheet remains at the top (clickable, jumps back), with a counter "3 of 6". Each sheet carries a
  "papers" row of small dots, one per entry in its `cites` (the real count; labelled "n papers bear on this", no
  invented gap). Cites link to the bibliography rows.
- **Motion + still.** Native sticky only; a 160ms transform on the sheet's tab on hover. Still: identical.
- **Assets.** League Gothic.
- **Keep.** Six problems (stability, offline-online, metrics, benchmarks, small data, ground truth) with why and what
  the co-scientist can contribute, citations.
- **References.** Gorilla Science (single spot colour, oversized line); a card deck of reference cards; an engineer's
  "known issues" list.

### 4.14 404 and error (chrome)

See section 1, item 5. Reference: a scatter plot with a missing observation (Tufte's data-ink point).

## 5. Implementation order

Chunk 1: **foundation + Index + three templates.**

1. Foundation: `data-dl-page` mechanism, `--pg-*` groups, retire `ornament.tsx` and the old `.dl-root` group, split
   `deeplink.$page.tsx` into per-slug static routes, per-route stylesheet and font links, the error-bar mark, nav,
   footer, menu overlay, the 404/error plot, new motion tokens, the `public/deeplink/CREDITS.md` with the four existing
   files marked "origin not recorded".
2. Index (strip chart, decoder panel, contents ruler).
3. Glossary, Charter, Bibliography (text pages; they prove three type systems and three palettes cheaply).

Chunk 2: **the figures and the brain (5).** Atlas, Region (the stipple or its fallback; provenance decision first),
Capabilities, Capability, Co-scientist.

Chunk 3: **instruments (4).** Instrument, Methods, Ethics, Open problems.

Before each chunk: `pnpm i18n:extract`, `pnpm test components/deeplink`, `pnpm typecheck`, `pnpm lint:config` if the
lint config changes, `pnpm check:consistency`. Run the OG coverage test and check each page's `head()` is unchanged.
Update `lib/og/static-cards.ts` section colours to the page palettes.

## 6. Risks

- **Brain mesh provenance.** `brain-stipple.bin` comes from a model whose source the repo does not state. Settle it
  before chunk 2 (SR5: unknown means `ask`); the fallback is built from public-domain Gray plates and keeps the design.
- **Wikimedia items.** `Gray726`, `Gray727` and the Cajal file must be re-read on their Commons pages the day they are
  taken (licence, US status, author death year); fall back to a different plate or drop the inset if a tag is wrong. The
  ambientCG item ID is a placeholder until picked.
- **Font packages.** The Fontsource names above are from memory; confirm each exists and its weights, otherwise use the
  named role fallback (DM Serif Display -> `Libre Bodoni`; Cardo -> `Gelasio`; Zilla Slab -> `Roboto Slab`; Michroma ->
  `Orbitron`). Thirteen faces is a lot of licence rows; each is loaded on its page only.
- **Budgets.** Entry bundle: the layout keeps one foundation sheet and two faces; `lib/deeplink/site.ts` stays ids and
  one line each (it ships in every page). Heavy code stays in lazy route chunks: the WebGL renderer, the raster and
  scope canvases, the Methods sheet. Page costs to state in each PR: font weight per page, JS (raster about 6 KB, scope
  about 8 KB, Methods sheet about 10 KB gzip), frame time of the index raster, the Methods compute task (about 4 ms),
  long tasks (the region WebGL builds on idle, not on load). Frame loops (index raster, scope Run) go in
  `raf-loop-allowlist`.
- **A11y.** Three decorative canvases are `aria-hidden` and carry equivalent text; the rack, atlas pins and ruler are
  real links; the thumb index and year strip are focusable lists with visible state; colour is never the only cue (glyph
  and word on every verdict, tag on deep structures, count labels). Scroll-driven animation has a class-toggle fallback
  and a still path. The Methods sticky sheet and Open problems sticky deck are plain blocks under 768px and with Still.
- **i18n.** Every new string is a new key; Arabic: logical properties; the time axes (raster, scope, rack order) keep
  left-to-right time with an announced label. Tenor Sans, Cardo, Old Standard TT, STIX and Brygada have Latin only:
  other scripts fall back to the system serif in the `--pg-display` stack (CSS `unicode-range` stacks, tested with the
  `ar` locale).
- **Shared registry files.** `app/routes/deeplink.tsx` and new per-slug routes (regen `routeTree`),
  `lib/deeplink/site.ts` (`PAGE_HEADS` unchanged), `lib/deeplink/sitemap.ts`, `lib/og/static-cards.ts`,
  `lib/i18n/config.ts` (no new namespace; keep `c-deeplink`), the i18n catalogs,
  `lib/__tests__/asset-provenance-baseline.json` (the `public/deeplink` count stays 4 until a record exists, then the
  folder leaves the baseline), `lib/__tests__/design-sources.test.ts` and `docs/design-sources.md` (add Fontsource
  families and the Wikimedia items to the shelf notes if the shelf rows do not cover them: Fontsource and Wikimedia are
  already rows). `components/venture-fx/` is no longer imported on this site except as a deliberate choice.
- **Copy.** Where headings are rewritten (for example "The Atlas"), the old key's wording changes, so new keys. No claim
  in copy may exceed what the real papers show; the Atlas and Region keep their "approximate boundaries, orientation
  only" line.
- **Test of the whole.** On a thumbnail contact sheet the 13 templates are: bone strip chart, sea-glass chart, dark
  specimen folios, aluminium rack, six coloured datasheets, yellow quad pad, phosphor scope, cyanotype sheet, white
  journal, pink dictionary, oxblood broadside, form white and blue, ochre card deck. With the nav hidden each is still
  itself.

## 7. Programme decisions folded in (art director, 2026-12-07)

These override anything above that they contradict. An idea and a display face belong to one page in the whole
programme.

- `/deeplink/capabilities/$id` is no longer a component datasheet (the AI site's models pages keep that). It is a
  laboratory protocol in the manner of a methods journal: numbered procedure steps in a wide column with timing and
  critical-step marks (glyph and label), an inputs and equipment list as a hung column, and a troubleshooting table.
- `/deeplink/instrument` is a spectrum analyser with a waterfall display: signals in frequency over time, the
  calculators and the decoder explorer as its front-panel controls. The oscilloscope trace belongs to the AI site.
- `/deeplink/methods` is a printed circuit board: the signal path as copper traces on a dark solder-mask board with
  white silkscreen reference designators, each processing stage a component. The blueprint treatment belongs to Rebar
  and AI.
- `/deeplink/atlas` keeps the plate but is set as a scientific plate, not an Admiralty chart.
- `/deeplink/co-scientist` keeps the lab notebook; the notebook idea is not used on any other site.
- Display faces for chunk 1: Index DM Serif Display, Glossary Brygada 1918, Bibliography STIX Two Text, Charter
  Bellefair, all with EB Garamond for running text. Ethics takes Public Sans in its chunk. Each is Latin only,
  self-hosted, linked from its own route and licensed under the SIL Open Font License, with the licence text beside the
  files.

## 8. Chunk 1 references (SR1)

Found with the Awwwards MCP while building the four pages (`search_sites`, `get_site_details`). Ideas and measurements
only.

- Contra Labs, "Creative Intelligence 2026" (Awwwards, tag typography): took very large serif poster type set against a
  flat ground with almost nothing else on the screen. It informs the Charter's one-word opening band. Left its palette,
  copy and motion.
- "Never Just a Building" (Awwwards): took a serif poster headline whose last word turns italic, with a small mono
  source line under it. It informs the Index headline ("The future / is neural.") and its mono caption. Left its layout
  and imagery.
- SavoirFaire (Awwwards): took the mixing of a serif with a plain grotesque at very different sizes on one line of
  reading. It informs the Bibliography's serif title over a mono and grotesque apparatus. Left its colour and grid.
- "Shelter Dog Wait Times" (Awwwards): took the habit of counting every unit instead of summarising it. It informs the
  Bibliography's year strip (one bar per year) and the Glossary's per-letter counts. Left its illustration.
- Outside the web: a printed dictionary leaf (running head with first and last headword, thumb index), a multichannel
  extracellular recording on a screen (rasters of spikes with a rhythm underneath), an oxblood broadside with numbered
  articles, a journal's reference list with a decade ruler. Nothing is taken from them but structure.

## 9. Chunk 1 as built, and where it departs from sections 4.1, 4.9, 4.10 and 4.11

- Index: the strip chart behind the headline is computed from seeded synthetic spike statistics in
  `components/deeplink/math/raster.ts` (lognormal firing rates, a shared rhythm and a per-shank rhythm applied by
  thinning, a 2 ms refractory period, bursts), not from `syntheticTrace`. It is one canvas, painted once offscreen, then
  drawn with holes cleared over the text rectangles so the headline holds 4.5:1 at its worst point. The caption says it
  is 64 channels, synthetic, seed 7. Under reduced motion it is one painted frame. Cost: one canvas at device pixel
  ratio capped at 2, a bounded scroll of the raster, no idle loop (it stops off screen, in a hidden tab, and at the end
  of its travel).
- Contents ruler (Charter): the ticks are of equal height. Section 4.11 sketched ticks scaled to the length of each
  article; there is no honest length data to draw them from, so none is invented.
- Glossary: one grid per letter (a sticky letter and a two-column list) instead of page-wide columns, so reading order
  stays alphabetical. The running head and the thumb tab share one observer and one frame request per batch.
- Legacy sheet: the unredesigned pages keep `legacy.css`, linked only by their routes (`legacyLinks()`), so the new
  pages carry none of it. The old `ornament.tsx`, `BrainTour` and `LoopOrrery` stay for the chunk that rebuilds the
  Atlas and the co-scientist.
- Right-to-left: the time axes (year strip, spike raster) are forced `direction: ltr` and labelled; everything else
  mirrors.

## 10. Chunk 2 references (SR1)

Atlas, regions, capabilities, capability protocols and co-scientist. Found with the Awwwards MCP (`search_sites`,
`get_site_details`; its live-page tools could not start a browser in this session, so no page was opened through them).
Ideas and measurements only.

- "Searching for Birds" (Awwwards, Honorable Mention): took the treatment of a natural-history plate as a working
  document: an engraving carrying fine numbered callouts and a ruled legend, instead of a hero picture. It informs the
  Atlas chart (numbered soundings over a ruled graticule, a legend in 9 of 12 columns) and the cerebellum inset. Left
  its palette, illustrations and scroll mechanics.
- An Admiralty chart (sheet margins, scale bar, "Signs used" key, soundings as small numerals): took the idea that a
  chart states its own limits in a key box and a scale bar. It informs the "Signs used" box and the Remarks on the
  Atlas.
- Nature Protocols and Bio-protocol pages: took the order of a methods protocol (Overview, Procedure with numbered
  steps, Equipment, Anticipated results, Troubleshooting table, Limitations) and the "critical step" callout. It
  replaces the datasheet concept of section 4.5; the part codes DL-01 to DL-06 stay.
- Tufte, "The Visual Display of Quantitative Information": took the plain printed skin for figures (hairline axes,
  direct labels, no box), applied in `styles/figures.css`.
- A graph-paper (quad-ruled) laboratory notebook with margin notes in red pen: took the grid ground, the hand-wobbled
  boxes and the margin note, for the co-scientist.
- A rack unit faceplate (brushed aluminium, jacks, a patched cable, a seven-segment style readout): took the panel and
  the patch cable, for the capabilities index.

## 11. Chunk 2 as built, and where it departs from sections 4.2 to 4.6

- Capability pages are protocols, not datasheets (program.md replaces the pin-out). Each capability has 5 to 8 steps
  with a qualitative "when" (never an invented duration), an equipment list, and a troubleshooting table, in
  `components/deeplink/data/protocols.ts`. Critical steps carry a diamond glyph and the words "Critical step", a left
  border and a tint, so state is never colour alone.
- The WebGL stipple brain is dropped. Its point data had no recorded origin (SR4), so it was deleted with `brain/`. The
  Atlas and regions use two public-domain plates (Gray's Anatomy, 1918, plates 726 and 727) printed as an alpha mask, so
  the engraving takes the page's ink. The Region signature is a 2D SVG: the region is lit in its accent by a clipped
  ellipse and wash, dashed if deep. Cost: no WebGL on these pages at all.
- The cerebellum is on neither plate. It is drawn dashed beneath the lateral plate and labelled "Lies below this plate".
  Cajal's 1899 Purkinje drawing sits beside it as an inset (same file as the Adaptive Intelligence site).
- The capabilities index is a rack of six faceplates whose readouts are computed by the site's own maths
  (`math/readouts.ts`, seed 11) and labelled SIMULATED. Under 760px the rack is vertical.
- Co-scientist: the loop is five hand-drawn boxes and a margin list; under 640px the sketch is hidden because the words
  would print at 4px, and the list says the same.
- Chunk 1 fix: `Layout` set `data-dl-page` from `children`, which the route always passed, so the index, glossary and
  charter fell back to one palette. It now takes a `status` prop, passed only by the error and not-found views, so every
  page keeps its own key.
- Deleted with this chunk: `brain/`, `LoopOrrery`, `scripts/deeplink-brain-stipple.mjs`, the three brain plates and the
  stipple binary, and the legacy rules for the atlas, capability, tour, loop and orrery.

## 14. Chunk 3 references (SR1)

Instrument, methods, ethics and open problems. Found with the Awwwards MCP (`search_sites`, `get_site_details`) and the
galleries in `docs/design-sources.md`. Ideas and measurements only; no code or assets taken.

- Instrument: Awwwards search on tags `science` and `data visualization`, plus the front-panel look of bench test
  equipment. Took the idea of a screen set into a panel of labelled controls with the numerals in a fixed-width face and
  the explanation kept outside the screen. Measured: one phosphor green on near-black at 12.5:1.
- Methods: Awwwards search on tags `technology` and `scrolling`. Took the idea of a pinned figure that is read stage by
  stage while text scrolls past it, and the habit of annotating one object instead of cutting to a new picture per step.
  Measured: one copper accent on a dark green ground.
- Ethics: Awwwards search on tags `editorial` and `typography`, and paper forms from public agencies. Took heavy
  grotesque caps for field labels over a flat paper ground, entered text in a different face and colour from the form.
  Measured: form blue 6.4:1 on paper.
- Open problems: Awwwards search on tags `typography`, plus index-card stock. Took a condensed display face at poster
  size for numerals and a stack of sheets whose edges stay visible. Measured: ink 7.6:1 on ochre.

## 15. Chunk 3 as built, and where it departs from sections 4.7, 4.8, 4.12 and 4.13

- Fonts, each loaded only by its own route with a preload and the OFL text beside the files: Michroma and Share Tech
  Mono (instrument), Oxanium (methods), Public Sans (ethics), League Gothic (open problems). `font-display: optional`,
  Latin subset. The IM Fell faces and `deeplink-legacy.css` are deleted.
- Images: `instrument-bench.webp` and `methods-board.webp`, built with `pnpm shelf:build` (recipes in
  `public/deeplink/images.recipes.json`), with rows in `public/deeplink/CREDITS.md`.
- The scenes are pure builders (`math/scene.ts`) feeding canvas painters that paint once per change, clamp DPR to 2 and
  have no frame loop. The methods board sets `data-stage` straight on its element from an IntersectionObserver, so a
  stage change does not re-render the figures.
- Last chunk clean-up: `PageView`, `legacy-head`, `legacy.css`, `ornament` and `motion/` are deleted;
  `app/routes/deeplink.$page.tsx` only redirects or returns not-found.
- Performance (Chromium, 1280 by 800, dev server): median frame 17 ms on all four pages. Long tasks of 1 to 3.5 s on
  `/deeplink/methods` were traced to the dev server compiling idle-preloaded route modules (they occur with the page
  content hidden and with no scrolling, and not on ethics); a production build does not do this.

## Site scheme

The lapis scheme that supersedes section 1 of this design (palette, display face, ground and material) is in
[2026-12-07-deeplink-site-scheme.md](2026-12-07-deeplink-site-scheme.md). Page concepts here still stand.
