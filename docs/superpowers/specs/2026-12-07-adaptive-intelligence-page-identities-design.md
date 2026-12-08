# Adaptive Intelligence (/adaptive-intelligence): design document

Art direction for a redesign of every page of the microsite, committed with chunk 1 as the SR1 record. Sections 0 to 4
were written against `main` before any code changed; section 5 records the programme decisions and what chunk 1 shipped.
Written 2026-12-07 against `main` as served at localhost:7100. Base screenshots were contact sheets at 1280 and 390, one instance per template, kept outside the repo.

> **Superseded in part (2026-12-07).** The owner asked for one consistent scheme per venture. The per-page palettes, faces and accents in this document are replaced by [the site scheme](2026-12-07-adaptive-intelligence-site-scheme.md); the concepts, grammars and metaphors stay.

## 0. Where it stands now, and what repeats

Files: `app/routes/adaptive-intelligence.tsx` (layout route, head links, error/404), `app/routes/adaptive-intelligence/**`
(13 thin route files, each rendering one component), `components/rmhtech/` (`Layout.tsx`, `shared.tsx`, `ornament/`,
`motion/`, `Figures.tsx`, `Math.tsx`, `Refs.tsx`, `StatusPage.tsx`, `models.ts`, `simulations.ts`, `rungs.ts`,
`references.ts`, 14 page components, one 1,979-line `rmhtech.css` scoped under `.tmc-root`), data in
`lib/adaptive-intelligence/` (`compute.ts`, `neuro.ts`, `models.ts`, `simulations.ts`, `sitemap.ts`). Fonts: Fraunces and
Literata. Effects used today from `components/venture-fx/`: ClipReveal, Tunnel, Cylinder, Flythrough, Flip3D, Genie,
LiquidReveal, MomentumField, AgenticBuild, Disintegrate.

What repeats from page to page (read off the 1280 sheet; the 390 sheet is the same stacked):

- Every page opens with the same gilt-cornered cartouche (`PageHero` + `Frame`) in the top-left, a gear or an ink neuron
  drawn in cyan line art behind it at top-right, then a `PlateHead` ("Plate IV / Latin tag") over a short lede.
- One palette on every page: black lacquer, verdigris glow, brass, cyan. One face: Fraunces over Literata.
- Content is always the same unit: a gilt-framed panel with a corner ornament. Models, simulations, roles, chips, rules
  and the form fields are all that panel. Thumbnail test fails: the 16 tiles are the same picture.
- Ornament (gears, punch cards, filigree) is decorative; the data figures that mean something (the f-I curve, the raster,
  the dt study) are small and buried below it.
- Interior pages are all "hero, then Plate heading, then panel grid, then ClosingBand". The home and Emulator share a
  pinned-scene recipe with a side card. The 404 is the same cartouche with a gear.

Facts worth keeping, because they are good raw material: the Hodgkin-Huxley, LIF, Izhikevich, Brunel raster and dt
study are computed in the browser from the equations (`lib/adaptive-intelligence/neuro.ts`); the compute estimator and
the seven-rung ladder are real arithmetic (`compute.ts`); the copy is specific and honest ("whole-brain emulation of a
human has not been achieved, and this page says so first"). The redesign shows these instead of framing them.

## 1. Inventory of templates

Public URLs (from `urls.txt`, 22) and app pages outside the sitemap.

| #   | Template                   | URLs                                                                               | Component                         |
| --- | -------------------------- | ---------------------------------------------------------------------------------- | --------------------------------- |
| 1   | Index                      | `/adaptive-intelligence`                                                           | `pages/HomePage.tsx`              |
| 2   | Models index               | `/models`                                                                          | `ModelsPage.tsx`                  |
| 3   | Model (param, 5)           | `/models/lif`, `izhikevich`, `hodgkin-huxley`, `multicompartment`, `rate`          | `ModelPage.tsx`                   |
| 4   | Simulations index          | `/simulations`                                                                     | `SimulationsPage.tsx`             |
| 5   | Simulation (param, 5)      | `/simulations/brunel-2000`, `potjans-diesmann`, `c-elegans`, `hh-dt-study`, `neuromorphic-port` | `SimulationPage.tsx` |
| 6   | Emulator (interactive)     | `/emulator`                                                                        | `EmulatorPage.tsx`                |
| 7   | Method (nav: "Validation") | `/method`                                                                          | `MethodPage.tsx`                  |
| 8   | Ledger                     | `/ledger`                                                                          | `LedgerPage.tsx`                  |
| 9   | Compute (calculator)       | `/compute`                                                                         | `ComputePage.tsx`                 |
| 10  | Neuromorphic               | `/neuromorphic`                                                                    | `NeuromorphicPage.tsx`            |
| 11  | Ethics                     | `/ethics`                                                                          | `EthicsPage.tsx`                  |
| 12  | Open problems              | `/open-problems`                                                                   | `OpenProblemsPage.tsx`            |
| 13  | Careers                    | `/careers`                                                                         | `CareersPage.tsx`                 |
| 14  | Contact                    | `/contact`                                                                         | `ContactPage.tsx`                 |
| 15  | Status (not in sitemap)    | unknown address under the site (404), route error                                  | `StatusPage.tsx` (`AiNotFoundPage`, `AiErrorPage`) |

All paths are under `/adaptive-intelligence`. Two `rmh-research/paper/adaptive-*` lines in `urls.txt` belong to another
site. Every page is dark-only today and ignores Day and Night; the redesign keeps that independence (each page owns a
palette; the nav and footer do not follow the reader's Day/Night edition either), which design.md section 1 allows
once the palettes are scoped variable groups and contrast-checked.

## 2. Brand thread: what stays shared and why

The thread is chrome only. Everything inside `<main>` belongs to the page.

1. **The wordmark and the spike.** "Adaptive Intelligence" in Fraunces italic (the site's own face, already preloaded)
   beside the existing mark (`public/brand/adaptive-intelligence-mark.svg`), which is kept untouched. Fraunces
   stays the site's face because the wordmark and the home page use it; no other page's display type is Fraunces
   except the index (set very differently, below).
2. **The bar.** A 56px bar, always ink (`#0b0b0c`) with warm white text (`#f2efe6`, 17.1:1) and muted `#a9a79f` (8.2:1),
   on every page, so the visitor always knows the site. Left: wordmark. Centre (at 1100px and up): the ten nav items as
   numbered mono labels (`01 Emulator`, `02 Models` ...), the current one underlined and marked `aria-current`. Right:
   "Index" menu button (44px target). A 3px rule under the bar takes the current page's accent (`--p-accent`), the one
   place a page's palette reaches the chrome, so a switch of page is felt at the top edge. Skip link stays first.
3. **The Index menu overlay** replaces the old menu. It is a directory of all fifteen templates, each row set in that
   page's own display face with a swatch of its ground and accent. It is the live contact sheet of the site and the
   proof that the pages differ. Focus trap, Escape, 44px rows, `aria-current`.
4. **The footer** is a colophon in DM Mono-sized mono (IBM Plex Mono): the site name, the sections, the contact
   addresses and legal lines that exist today (kept as they are), then one set line: "Set in ..." naming each page's
   face. Ink ground like the bar.
5. **The 404 and error pages** (section 4.15): a resting neuron, "Resting potential -70 mV. No spike." Same ink as the
   bar; the one page that is chrome-coloured.
6. **The route change** replaces the bloom: a 240ms wipe in the arriving page's ground colour from the bar down
   (`clip-path`, `--p-bg`). Nothing under reduced motion (instant swap).

What is not shared and is retired: the gilt `Frame` and corners, `Gear`, `PunchCard` as decoration, the cartouche hero,
`PlateHead` Roman numerals and Latin tags, the verdigris wash and spark field on `.tmc-root::before`, `ClosingBand` as
a universal footer-of-page, and the single `.k-*` stylesheet. Functional controls (Cta buttons, inputs, sliders)
come from `components/ui/` where the kit has them; the one-bright-button `Cta lume` is dropped.

### Scoped palette mechanism

Each page is wrapped by one `AiPage` component that renders `<div class="ai-page ai-p-<id>" data-ai-page="<id>">`.
The page's stylesheet defines a variable group on `.ai-p-<id>`:

```css
.ai-p-ledger {
  --p-bg: #dde8dc; --p-ink: #14261a; --p-mute: #44594a; --p-accent: #a02a24;
  --p-rule: #a8bba9; --p-accent-ink: #ffffff; --p-display: 'Libre Baskerville', ...;
  background: var(--p-bg); color: var(--p-ink);
}
```

(design.md section 1, "Every theme": a scoped variable group, not colours in class strings; page CSS lives in
stylesheets, so `local/no-raw-palette-color` is not touched.) The page's CSS file is imported by its page component
(`import './ledger.css'`) so Vite emits it into that route's lazy chunk and the entry never carries 14 stylesheets;
`rmhtech.css` shrinks to the shell (bar, menu, footer, skip link, focus ring, `AiPage`). `AiPage` also sets the bar's
rule colour through a CSS variable on `.tmc-root` via a `data-ai-page` attribute. `.tmc-root` loses its dark background
and `color-scheme: dark`; each `.ai-p-*` sets its own `color-scheme` (dark pages `dark`, light pages `light`) so native
controls and scrollbars follow.

Focus ring everywhere: `outline: 2px solid currentColor; outline-offset: 2px`, on every page ground (design.md uses
`--site-text`; here `currentColor` of the control on its page ground, each checked at 3:1 or better in section 4).

## 3. References (SR1)

Looked at, never copied (SR2). No screenshot or palette from Awwwards or any gallery is kept; the Awwwards MCP was not
used for this list, so these were chosen from the shelf's galleries by name and from non-web work; section 5.3 adds the
Awwwards references taken during the build.

- [Powers of Ten, Charles and Ray Eames, 1977](https://www.eamesoffice.com/the-work/powers-of-ten/): took the idea of one
  axis that carries the whole subject, with the current magnitude read out as a number while the view moves. Left the
  film's footage and its fixed camera path; ours is the reader's own scroll and a log axis of neuron counts.
- [Cajal, Textura del sistema nervioso del hombre y de los vertebrados](https://commons.wikimedia.org/wiki/Category:Santiago_Ram%C3%B3n_y_Cajal): took
  the plate as a format: a dense ink drawing on paper, a short caption beneath, plate and figure lettering; and the
  ink-on-cream palette. Left the Latin plate numbering and the museum-case framing the site does today.
- [Distill](https://distill.pub) (archive): took the margin column for figures and the habit of putting the live
  figure next to the sentence that explains it, with its caption in the margin. Left its centred title block and grey type.
- [Ciechanowski, "Mechanical Watch" and other essays](https://ciechanowski.me): took restraint: one sentence, one
  manipulable thing, nothing around it; slow reveals that the reader controls. Left the single-column white page for the pages
  that have no manipulable thing.
- [The Pudding](https://pudding.cool): took scroll-narrated numbers, where the number on screen changes as the text passes.
  Used for the index odometer. Left its chart styling.
- [Oscilloscopes and their graticules](https://en.wikipedia.org/wiki/Oscilloscope): took the 8 by 10 graticule with
  its fine subdivisions, the trace as a bright line on a dark screen, the channel label and volts-per-division readout
  beside it. Left skeuomorphic knobs.
- [Nomograms (d'Ocagne)](https://en.wikipedia.org/wiki/Nomogram): took the method: parallel logarithmic scales with a
  straight line across them that reads the answer. Left the printed look of a particular nomogram.
- [Dieter Rams and Dietrich Lubs, Braun ET 66 calculator](https://en.wikipedia.org/wiki/Dieter_Rams): took the grouping
  of keys by function and colour, one orange accent used for the thing that matters, small precise labels. Left the
  shape of the device.
- [Teenage Engineering OP-1](https://teenage.engineering/products/op-1): took pale instrument grey with one saturated
  signal colour, labelled state lamps, and a console that reads as a tool. Left the product's icons.
- [NOAA nautical charts](https://nauticalcharts.noaa.gov/): took soundings (small depth numbers scattered over the
  chart), graticule borders with degree ticks, and a pale water ground with dark linework. Left compass roses and coastlines.
- [Anna Atkins, Photographs of British Algae: Cyanotype Impressions](https://en.wikipedia.org/wiki/Anna_Atkins): took the
  cyanotype as a real material: Prussian blue ground, white image, handwritten caption. Left nothing; one of her plates is a shelf asset below.
- [Hilbert's problems](https://en.wikipedia.org/wiki/Hilbert%27s_problems): took the form: numbered problems stated
  flatly, each with what would count as a solution. Left the 1900 diction.
- [Certificate Transparency logs](https://certificate.transparency.dev): took the idea that makes the Ledger
  legible: an append-only chain where changing one old entry changes every later hash. Left the Merkle-tree vocabulary.
- [Josef Muller-Brockmann](https://en.wikipedia.org/wiki/Josef_M%C3%BCller-Brockmann): took the Swiss grid poster:
  one huge grotesque word, a strict column, red used as a mark. Left the photography.
- [Jenny Holzer, Truisms](https://en.wikipedia.org/wiki/Truisms): took the single statement set large, one at a time,
  where the sentence is the whole picture. Left the LED signs.
- [Ken Shirriff, righto.com](https://www.righto.com): took the annotated die photograph: a chip shown at floorplan
  scale with labelled blocks. Left his photographs.
- [Darwin's Notebook B, "I think"](https://darwin-online.org.uk): took the notebook as a record of an experiment in
  progress: dated entries, struck lines, marginal sums. Left the facsimile pages.
- [FlyWire Codex](https://codex.flywire.ai): took the density of a connectome browser: a count beside every
  name, units always shown. Left its 3D viewer.
- Library call slips and pigeonhole mail walls (non-web): took the slip as a form (printed lines, a stamped status) and
  the cubby wall as a way to hold four small documents. No link; a physical genre.

## 4. The pages

Faces named are all open (OFL unless noted) and from Fontsource, self-hosted with their licence text beside the files
(`app/fonts/vendor/`, already the home for vendored faces), `font-display: optional`, one latin woff2 preloaded per page
only. None of them is in `app/fonts/*.css` today (checked 2026-12-07): the faces already used by other ventures are
Spectral, Playfair Display, EB Garamond, Lora, Alegreya, Source Serif 4, Great Vibes, Cormorant (+SC), Bodoni Moda, Space
Mono, Newsreader, JetBrains Mono, IBM Plex Sans, Fraunces (this site), Cinzel, Press Start 2P, IBM Plex Mono, Space
Grotesk, Rozha One, Archivo, Marcellus, Italiana and a few scripts. Deliberately shared: Fraunces and Literata (this
site's own thread) and IBM Plex Mono for data text (a small shared monospaced face already vendored; IBM Plex Sans Arabic is the Arabic
fallback, see risks). Re-read each face's licence on its Fontsource/Google Fonts page on the day it is
taken (SR5). Contrast pairs were computed with the WCAG relative-luminance formula (a short script, not kept).

### 4.1 Index: `/adaptive-intelligence`

- **Concept.** One axis of neuron counts, from a single cell to a human brain, that you scroll down while a giant
  number counts the neurons you are looking at.
- **Layout grammar.** Poster-axis scroll: a hung vertical log ruler at the inline-start edge, content blocks staggered
  along it by magnitude (each block's inline offset grows with log10 of its neuron count), a first screen that is one big
  plate and one number. Asymmetric 12-column grid; the axis is column 1.
- **Palette** (`.ai-p-index`, light, warm): ground `#efe6d2`, ink `#1b1712` (14.4:1), muted `#5b5143` (6.3:1), accent
  oxblood `#8c2f1b` (6.7:1 as text, `#efe6d2` on it 6.7:1 for a filled button). Rules are ink at 22% alpha (non-text).
- **Typography.** Fraunces at its extremes: the odometer in Fraunces 900, `opsz` 144, `SOFT` 0, `WONK` 1,
  `font-variant-numeric: tabular-nums lining-nums`, clamp(64px, 14vw, 220px) / 0.9, tracking -0.04em, `text-wrap:
  nowrap` with the digits grouped in thin spaces. Headlines Fraunces 600 italic, 56 / 1.02, balanced. Body Literata 18 /
  1.65 at 62ch. Rung labels IBM Plex Mono 12, uppercase, 0.08em.
- **Signature element: the odometer on the decade ruler.** An SVG ruler (ticks at every decade 10^0 to 10^11, labelled
  at each rung) pinned at the inline-start edge; a marker slides along it with scroll progress and a huge number beside
  the first screen's headline reads the neuron count at the marker (log-interpolated between the seven rungs). Built
  with SVG + the existing `PinnedScene`/GSAP ScrollTrigger (`motion/`), the number written by a text node update in a
  `ScrollTrigger.onUpdate`. Data: `RUNGS` and `rungEstimate()` in `lib/adaptive-intelligence/compute.ts` (neurons, memory,
  FLOP/s per rung, all shown beside each block as a three-line mono readout, with the assumptions the page already
  states).
- **Hero picture.** Cajal's drawing of Purkinje cells and granule cells in pigeon cerebellum, shown as a full plate at
  the first screen's inline-end with its caption set like a plate caption ("Purkinje cell (A) ... Cajal, 1899"), cropped
  to show the arbor, `mix-blend-mode: multiply` on the paper ground so it reads as printed on it. The "86,000,000,000"
  odometer starts on it ("one of these").
- **Motion and still path.** The marker and number are scroll-linked (no time-based loop); blocks rise 24px over 480ms
  on first sight (`--k-ease`). Still path (`motionStill()`/reduced motion): the ruler is static, the number shows the
  human brain figure, all seven rung readouts are visible at rest, nothing is pinned.
- **Assets.** (a) Cajal pigeon-cerebellum drawing, Wikimedia Commons `File:PurkinjeCell.jpg` (en.wikipedia mirror
  copies give: Cajal, 1899, Instituto Cajal, public domain by author's death in 1934 and by pre-1929 US publication;
  the Commons page itself could not be loaded on the day because Commons rate-limited this session: **read the file
  page and its licence tag before taking it, SR5; if it says anything but public domain, drop it and take another Cajal
  plate whose page does**). `per item`. Convert to AVIF/WebP at 1600w via `pnpm images:variants`, aim at 90 KB hero.
  Record row in `public/images/adaptive-intelligence/CREDITS.md`: File, Source Wikimedia Commons, Author Santiago Ramon y
  Cajal, Licence Public domain (as the page states), Link, Taken date, Changes (crop, resize, AVIF). (b) Fraunces
  variable (already vendored; the `opsz`/`SOFT`/`WONK` axes are used). Paper grain: a 160px CSS noise via an inline SVG
  `feTurbulence` data URI (own work, row says "original").
- **Keeps.** Hero statement and link to Emulator and Compute; the ladder with every rung's facts, source and assumptions;
  the neuron-to-equations teaser and the Brunel raster teaser (small live figures from `neuro.ts`); the Emulator loop
  and the Ledger-in-one-line (set as a single typed line under the ladder); the five simulation links; the closing line.
  Headline copy may be rewritten ("The future is neural. We compute it." keeps its meaning).
- **Param variation.** None.

### 4.2 Models index: `/adaptive-intelligence/models`

- **Concept.** Five neuron models on a rack of oscilloscope channels, each channel drawing its own trace.
- **Layout grammar.** Instrument bay / channel strips: five full-width horizontal strips stacked, each a graticule with a
  trace left and a readout column right; a sort control on top. Not a grid of cards.
- **Palette** (`.ai-p-models`, dark): ground `#060907`, text `#d7f5dd` (17.1:1), muted `#8fb59a` (8.8:1), phosphor accent
  `#7dff9a` (15.9:1; used for traces and the active channel, always with a text marker), graticule lines `#4d7a5a`
  (4.05:1 against the ground, non-text 3:1 holds). No glow on text.
- **Typography.** Big Shoulders Display (OFL, Fontsource `big-shoulders-display`), 800, uppercase, condensed, 96 / 0.9 for
  the page title and 44 for channel names; readouts IBM Plex Mono 13 tabular (`V/div`, `ms/div`, FLOP per step). Body Literata.
- **Signature element: the rack.** Each strip's trace is the model's own output, drawn as an SVG path (~400 points) on a
  10 by 4 graticule with subdivisions, left to right once on first sight (stroke-dashoffset, 900ms, staggered 120ms down the
  rack). Traces: LIF `lifTrace`, Izhikevich `izhikevichTrace` (regular spiking), Hodgkin-Huxley `hhRun('rk4', 0.025)`;
  multi-compartment (soma and a dendrite compartment, the dendrite trace lagging and smoothed) and rate (r relaxing to
  its fixed point) get two small pure functions added to `neuro.ts`, each stated on the page. Readout column: state
  variables, cost per step (the page's existing cost rows from `models.ts`), "details per cell" as a bar. The sort
  button re-orders the rack (cheapest per cell / most detailed) with a 300ms FLIP; the rack is a list, each strip a link
  (`aria-label` with the model name), the whole strip focusable with a visible ring. Hover/focus: the strip's trace
  brightens and the tagline expands beside it.
- **Motion and still path.** Draw-in once and a rest state; no continuous sweep. Under reduced motion: traces
  fully drawn, sort re-orders without animation.
- **Assets.** Big Shoulders Display (OFL-1.1, Fontsource, per item read on the day). IBM Plex Mono vendored already. No
  pictures. Graticule is CSS/SVG (original).
- **Keeps.** All five models with name, tagline, summary, plate number as ordinal, cost rows, the link to each model
  page, the order cheapest to most detailed (rate last), the catalogue intro.
- **Param variation.** n/a (index).

### 4.3 Model: `/adaptive-intelligence/models/$model` (5 instances)

- **Concept.** A component datasheet for a mathematical neuron: part number, equations, characteristic curves, ratings,
  errata.
- **Layout grammar.** Three-column datasheet: a 180px left index of section anchors (sticky), a centre column of
  equations and prose at 66ch, a right marginalia column where each figure sits level with the sentence it explains. Hairline
  boxed tables for "What it costs". At 390 the margin figures fold under their paragraph.
- **Palette** (`.ai-p-model`, light, neutral grey), ground `#f2f2f0`, ink `#0f1115` (16.9:1), muted `#565b63` (6.1:1),
  rule `#d9dad6`. Each instance sets `--p-accent`: LIF `#9a4a00` (5.59), Izhikevich `#00695f` (5.88), Hodgkin-Huxley
  `#b3261e` (5.83), multi-compartment `#5b3fb0` (6.73), rate `#2d6a1f` (5.87), all ratios on the ground; the accent colours
  the part number, the equation numbers, links (also underlined) and the traces, and in filled form carries `#f2f2f0`
  text at the same ratios.
- **Typography.** Bricolage Grotesque (OFL, Fontsource `bricolage-grotesque`, variable `opsz` `wdth` `wght`), part
  number in `wdth` 75, 800, 120 / 0.85 ("LIF-01", "IZH-02", "HH-03", "MC-04", "RM-05"), headings 600 at 24 / 1.2; body
  Literata 17 / 1.6; datasheet labels and values IBM Plex Mono 12 tabular, `table`s with `font-variant-numeric:
  tabular-nums`. Equations stay MathML (`Math.tsx`), set at 22px with the equation number hung in the margin.
- **Signature element: the characteristic curve.** The page's large figure is not a decoration: a double-height panel
  titled "Characteristics" holds the model's own computed figure from `Figures.tsx` (LIF trace and f-I, Izhikevich four
  patterns, HH spikes; multi-compartment and rate get one each) with a parameter slider (I in pA or nA as the model
  uses) that re-computes the trace live (pure functions in `neuro.ts`, cheap). Built with SVG; no WebGL. Slider and
  numeric field both labelled; the figure has an `aria-describedby` text summary of the current rate.
- **Motion and still path.** The figure redraws on input (120ms ease-out); the curve draws on first sight (once).
  Reduced motion: no draw-in, redraw is immediate.
- **Assets.** Bricolage Grotesque (OFL). No pictures. Part-number glyphs are text. One hand-drawn SVG schematic per
  instance (RC circuit, phase plane, gating traces, cable tree, population sigmoid), original work, recorded as such.
- **Keeps.** Equations in MathML, the reading lines, assumptions, cost rows, "where it breaks", where the Emulator
  uses it, the reference list, the computed figures, links to neighbouring models. Head/OG via `MODEL_HEAD` unchanged.
- **Param variation (by data).** Beyond accent and part number: LIF: layout default, schematic = RC circuit with a
  charging curve. Izhikevich: the Characteristics panel becomes a 2 by 2 of firing patterns (`IZHIKEVICH_KINDS`) and the
  schematic a v-u phase plane. Hodgkin-Huxley: the numerics ("what a time step costs", the dt study) is promoted to
  directly after the equations, the schematic is four stacked gating traces (V, m, h, n). Multi-compartment: the left
  index column holds a branching cable-tree figure (a depth-4 binary tree of cylinders, built from
  `ornament/geometry.ts`'s tree helper) that highlights the compartment named in the current paragraph. Rate: the page
  has one equation, set at display size with its line-by-line reading, and the Characteristics panel is the f-I sigmoid
  with the mean-field fixed point.

### 4.4 Simulations index: `/adaptive-intelligence/simulations`

- **Concept.** A nautical chart of the five studies: where each sits in network size and in the cost of running it.
- **Layout grammar.** Map-first: a full-bleed chart (log neurons across, log FLOP/s up) with the studies as charted
  points, and the list below only as the accessible and 390px layout.
- **Palette** (`.ai-p-simidx`, mid-tone, cool): ground `#bfe0dc`, ink `#062a30` (10.8:1), muted `#2c5b60` (5.4:1), accent
  vermilion `#a3290f` (5.2:1), chart lines in ink at 40% (non-text, checked above 3:1 by taking `#2c5b60` for the lines
  that carry meaning).
- **Typography.** DM Serif Display (OFL, `dm-serif-display`), 72 / 1 for the title, study names 28 / 1.1 in italic on the
  chart; chart numerals and soundings IBM Plex Mono 11 tabular; body Literata.
- **Signature element: soundings.** The chart's field is scattered with tiny depth-sounding numbers that are the real
  values of the grid (the cost at every decade intersection, `estimateCompute`), so the "water" is data; the five studies
  are charted as pins with leader lines and names. Built with SVG (~60 text nodes); a pin is a link (`aria-label`: study, neurons, FLOP/s).
  Data: `rungEstimate` per rung for hh-dt-study (one neuron), c-elegans (worm), brunel-2000 and neuromorphic-port (the Brunel
  network the port starts from), potjans-diesmann (microcircuit); the chart footnote states that the port is plotted at
  its source network.
- **Motion and still path.** Pins drop in with a 200ms fade staggered by neuron count when the chart first scrolls
  into view; hover or focus draws a pair of graticule lines to the axes with the values. Reduced motion: all pins and values static.
- **Assets.** DM Serif Display (OFL). Graticule border and soundings original. No pictures.
- **Keeps.** All five studies with title, question and link, the chart's text equivalent as a list (kept under the chart
  on desktop and as the primary layout at 390).
- **Param variation.** n/a (index).

### 4.5 Simulation: `/adaptive-intelligence/simulations/$simulation` (5 instances)

- **Concept.** The page is one lab-notebook entry: a dated study written up beside its own run card.
- **Layout grammar.** Notebook folio with a sticky run card: ruled page, a red margin rule at inline-start, the entry as
  numbered steps ("1. Question", "2. Model", ...), the run card (the Ledger entry) sticky in the inline-end column on
  desktop and a collapsible strip at 390. Figures run wide across both columns.
- **Palette** (`.ai-p-simpage`, light, yellow pad): ground `#fbf1c4`, ink `#1d2a6b` (11.6:1; blue-black ballpoint), muted
  `#5a5230` (6.9:1), margin and struck-line red `#b3261e` (5.75). Ruling lines `#cdbf7e` (decorative). The instance sets
  `--p-ink` shade per study (see below), each computed against the ground (section 4.5 instance list).
- **Typography.** Old Standard TT (OFL, `old-standard-tt`), 700 for the title at 64 / 1.04, italic for the question;
  entries IBM Plex Mono 13 / 1.7 for the run card; body Literata 17 / 1.7 on the ruled lines (line-height locked to the 28px
  rule so text sits on the lines).
- **Signature element: the frontispiece, drawn from the study's data.** One large figure per instance, hand-lettered in
  SVG, always the study's own: Brunel: the raster (`brunelRaster`, existing `RasterFigure`), enlarged; Potjans-Diesmann:
  the eight-population layered column drawn to scale of its neuron counts (L2/3e 20,683, L2/3i 5,834, L4e 21,915, L4i
  5,479, L5e 4,850, L5i 1,065, L6e 14,395, L6i 2,948, summing to 77,169 as the title says); C. elegans: 302 nodes on a ring
  grouped by class with the count in the centre (no wiring is drawn; the page states the wiring is not a model); dt study:
  the convergence plot (`DtFigure`, Euler against RK4, log-log); neuromorphic port: a smooth curve and its 8-, 4- and 2-bit
  staircase quantisations, computed from `lifTrace`. Built in SVG; each figure keeps its text alternative.
- **Motion and still path.** The sticky run card's rows underline in step with the numbered step in view (reuses the
  existing row-lighting from `LedgerPage`/`EmulatorPage`, now an IntersectionObserver, no GSAP). Figures draw once.
  Reduced motion: all rows marked, figures complete.
- **Assets.** Old Standard TT (OFL). Notebook rule is a CSS `repeating-linear-gradient` (original). No pictures.
- **Keeps.** Question, model facts, the steps the Emulator takes, the illustrative Ledger entry (hashes labelled
  invented), how it is checked, where it can be wrong, sources, computed figures for the Brunel and dt studies. `SIMULATION_HEAD`
  untouched.
- **Param variation (by data).** Frontispiece (above); ink shade: Brunel `#1d2a6b` (11.6:1), Potjans-Diesmann `#12435f` (9.3), C. elegans `#3b1f6b` (11.6), dt study `#0e3d2a` (10.8), neuromorphic port `#5a1f2e` (11.1), all computed on `#fbf1c4`; entry date line from the study's
  year; the number of steps differs (the page's own).

### 4.6 Emulator: `/adaptive-intelligence/emulator`

- **Concept.** A bench instrument that prints a receipt: one simulation run, from question to Ledger entry, with the
  receipt growing as you scroll.
- **Layout grammar.** Instrument / console, pinned: a full-viewport panel with six stage buttons (Ask, Plan, Budget, Run,
  Check, Log) as a lit button row on the left, the live budget and raster in the centre, and a thermal-paper strip hanging
  from a slot at the inline-end that prints the run card. Below the pin: "What the Emulator does not decide" as a
  two-column errata, not a card row.
- **Palette** (`.ai-p-emu`, light, instrument grey): ground `#d6d6d2`, ink `#111111` (13.0:1), muted `#4a4a47` (6.1:1), signal
  blue `#1740e0` (5.06:1 on the ground; `#ffffff` text on it 7.4:1), paper strip `#f4f1e8` with `#111111` text (16.7:1).
- **Typography.** Martian Mono (OFL, `martian-mono` variable `wdth` `wght`), headings 700 uppercase `wdth` 112 at 40 / 1;
  the receipt in Martian Mono 13 / 1.5; body Literata. Stage labels 12 uppercase with 0.08em.
- **Signature element: the receipt printer.** Scroll (or a stage button, or the Arrow keys on the button row) advances the
  stage; the paper strip translates out of the slot line by line (6 rows of `CARD` in the existing `EmulatorPage`) via a
  CSS `clip-path`/`translateY` progress variable `--print`. The strip's last row is the run id line `H(parent || body)`.
  The budget (`estimateCompute` for the Brunel network) and the raster (`RasterFigure`, `brunelRaster`) update beside it
  and keep working exactly as today (function and data untouched). Built with CSS variables + the existing `PinnedScene`
  (GSAP). Stage buttons are real `button`s in a `role="tablist"`-like roving group; the active one is also marked by an
  arrow glyph and bold weight, not colour alone.
- **Motion and still path.** Printing is 90ms per row with a stepped ease (`steps(4)`) and an optional click from
  ZzFX (MIT, no files), **off by default** and behind a visible "Sound" toggle (nothing plays unasked). Still path: no pin;
  the strip is shown fully printed under the console, the stage buttons scroll to their sections.
- **Assets.** Martian Mono (OFL, per item). ZzFX (shelf: MIT, `ship`), an optional dependency of ~1 KB inlined with its
  notice; row in the code comment header (SR7 item 7). No pictures.
- **Keeps.** The six-step narrative (ask, plan, budget, run, check, log), the illustrative run card, the budget
  and the raster computed live, the "does not decide" list, links to the Ledger and Compute.
- **Param variation.** n/a.

### 4.7 Method (validation): `/adaptive-intelligence/method`

- **Concept.** A verdict screen that tells you whether two runs agree, in three different senses of "agree".
- **Layout grammar.** Split screen: a fixed left half (the comparison bench) and a scrolling right half (the three
  kinds of agreement, then statistics, numerical against model error, failure modes), each as a numbered paragraph
  with a hung red numeral. At 390 the bench is a sticky 300px strip on top.
- **Palette** (`.ai-p-method`, light, Swiss): ground `#ffffff`, ink `#111111` (18.9:1), muted `#555555` (7.5:1), red
  `#d4231a` (5.18:1 as text; white on red 5.18:1).
- **Typography.** Hanken Grotesk (OFL, `hanken-grotesk` variable), 900, tracking -0.05em, lowercase, 18vw / 0.82 for
  the opening word ("agree?"), 28 / 1.1 for the numbered heads at 700; body Hanken 400 17 / 1.6 at 60ch; figures IBM
  Plex Mono 12.
- **Signature element: the agreement bench.** Two spike trains (reference seed 2000 and candidate seed 2001 at dt/2,
  both from `brunelRaster`) are drawn as two aligned rasters. A "jitter" slider (0 to 5 ms) shifts the candidate's spike
  times by a seeded random offset, and three verdict rows recompute live: **bit-exact** (identical or not), **spike-time**
  (coincidence within a stated window; the percentage of spikes that match), **statistical** (rate and CV of ISI of the
  two within the stated tolerances). Each verdict is a glyph plus a word ("same" / "differs"), never colour alone. Built
  in SVG + pure functions in `neuro.ts`; the maths stays visible in the text. It makes the page's central claim,
  "agreement has three levels", something you can break.
- **Motion and still path.** The two rasters scroll-reveal once; the slider is the interaction. Reduced motion: no reveal.
- **Assets.** Hanken Grotesk (OFL). No pictures.
- **Keeps.** Three kinds of agreement, the statistics, numerical error then model error, failure modes, links
  (the existing `Link` to the Ledger and models).
- **Param variation.** n/a.

### 4.8 Ledger: `/adaptive-intelligence/ledger`

- **Concept.** A bound account book where every simulation run is a line and each line carries the hash of the line
  before it.
- **Layout grammar.** Ledger / table-first: a ruled double-column register (columns: no., run, model, parameters,
  outputs, hash) as the page's spine, with the four guarantees and "what it does not do" written as footnote rows
  beneath the register in the same table. A margin gutter holds the chain marks.
- **Palette** (`.ai-p-ledger`, light, green paper): ground `#dde8dc`, ink `#14261a` (12.6:1), muted `#44594a` (6.0:1),
  red rule and the altered-entry mark `#a02a24` (5.84).
- **Typography.** Libre Baskerville (OFL, `libre-baskerville`) 700 italic for the title at 60 / 1.05, small caps column
  heads at 12; register cells IBM Plex Mono 13 tabular; footnotes Literata 15.
- **Signature element: the tamper test.** The sample entry (existing `CARD`, now eight chained rows) has real SHA-256
  hashes. The reader can edit any cell of an earlier entry ("Edit this value" button toggles an input per cell); on
  input, the page recomputes that row's hash and every later hash with `crypto.subtle.digest('SHA-256', ...)` (async,
  already in every browser), and the changed rows get a red tick glyph, the word "altered" and a strikethrough old hash,
  while rows before stay put. A "Reset" button restores. Initial hashes are real and precomputed at build time by a script
  (the engineer pastes them into a constant, with the inputs shown), so the server HTML is complete. Built with React state
  only; no new library. "What a re-run reports" is a second small register below.
- **Motion and still path.** Recomputed rows flash for 400ms in the register's red-tint (`#ead0c9` ground, text `#14261a` at
  10.9:1). Reduced motion: no flash; the altered mark and word remain. No motion at rest.
- **Assets.** Libre Baskerville (OFL). Ruled lines in CSS. Optional paper colour map: an ambientCG "Paper" material (CC0), ~40 KB, only if
  the CSS ruling reads flat on review; otherwise none. (Item ids read on the day; `ship`.)
- **Keeps.** The anatomy of one entry (model, environment, parameters, outputs, chain), four guarantees, what it does not
  do, what a re-run reports, the illustrative-hash disclaimer (now: real hashes of the shown text).
- **Param variation.** n/a.

### 4.9 Compute: `/adaptive-intelligence/compute`

- **Concept.** A nomogram: drag a straight line across logarithmic scales and read what a simulation will cost.
- **Layout grammar.** Calculator / instrument: left a Braun-style key panel of inputs grouped by function (network; rate and
  step; constants), centre the nomogram, right the readout. The seven-rung table ("The ladder, rung by rung") is a
  compact table below. The formula in MathML sits last, set large.
- **Palette** (`.ai-p-compute`, light, saturated orange): ground `#ff6a13`, ink `#111111` (6.58:1), dark text on the
  readout `#2a1100` (6.21:1); the input wells and readout panel are `#111111` with `#ffffff` text (18.9:1) and orange
  numerals `#ff6a13` on `#111111` (6.58:1); control boundaries are `#111111` on orange (6.58, above 3:1).
- **Typography.** Anybody (OFL, Fontsource `anybody` variable `wdth` 50 to 150): the page title in `wdth` 150, 900, 7vw /
  0.9; key labels `wdth` 75 at 12 uppercase; readout numerals IBM Plex Mono 28 tabular; helper text Literata.
- **Signature element: the nomogram.** Four vertical logarithmic scales (neurons N, synapses per neuron K, rate r,
  and the answer FLOP/s) drawn as SVG; the line through the chosen values on the first three scales is drawn as a straight
  line and the answer scale is read where a derived midline crosses it. Because FLOP/s is a sum of two terms (updates plus
  events), the page draws the two partial answers as two ticks on the answer scale and marks their sum, and
  states that it is a first-order estimate, as `compute.ts` does. Dragging a handle on a scale (or arrowing: each scale is
  an `input type="range"` underneath, visually hidden but real) updates the input fields and the readout. The existing
  calculator (all constants editable, default Potjans-Diesmann, server-rendered default) stays: the nomogram is a second
  view bound to the same state. Built in SVG, pure functions from `compute.ts`.
- **Motion and still path.** Handles move with the pointer; the line springs nowhere (no easing beyond 80ms). Reduced
  motion identical (it is direct manipulation).
- **Assets.** Anybody (OFL). No pictures.
- **Keeps.** All calculator inputs and constants, memory/events/FLOP/communication outputs, the formula in MathML, the rung
  table, defaults for server HTML, `useLocaleFormat` numerals.
- **Param variation.** n/a.

### 4.10 Neuromorphic: `/adaptive-intelligence/neuromorphic`

- **Concept.** Three chips drawn at floorplan scale, one core per cell, with the paper's counts beside each.
- **Layout grammar.** Horizontal scroller: pinned on desktop, the vertical scroll travels the page's width: panel 1 "Why a
  different machine", then the three chips side by side on a copper trace, then "What changes in a port" and "What to
  measure". At 390 and under reduced motion it is an ordinary vertical page with the floorplans stacked at reduced scale.
- **Palette** (`.ai-p-neuro`, dark, indigo): ground `#1b1034`, text `#efe8ff` (15.1:1), muted `#b3a6d6` (8.0:1), copper
  `#e09a63` (7.7:1; the ground on copper 7.7:1 for filled buttons).
- **Typography.** Syne (OFL, `syne` variable 400 to 800), 800 uppercase wide for the chip names at 72 / 0.95; labels
  IBM Plex Mono 12; body Literata 17.
- **Signature element: three floorplans.** TrueNorth is a 64 by 64 grid of 4,096 core cells (drawn as one SVG `<pattern>`
  fill, not 4,096 nodes); Loihi is a 16 by 8 grid of 128 cores; SpiNNaker is a 1,000 by 1,000 field of dots on a canvas (one
  million cores, drawn once to a 1000px canvas, `aria-hidden`, with the numbers in text). The counts are the page's own
  (4,096 cores, one million neurons, 256 million synapses; 128 cores, about 130,000 neurons, 130 million synapses;
  a million-core target) and the per-neuron synapse counts are computed beside them (256 and about 1,000). One cell is
  expanded as a labelled schematic (neurons, synapse memory, router) in text and simple shapes. Built with SVG and one
  canvas; no 3D.
- **Motion and still path.** The pin moves the strip with scroll (GSAP `x`), the grids "power on" once (opacity steps,
  600ms) as they enter. Still path: no pin, all grids lit, vertical.
- **Assets.** Syne (OFL). Drawings original. Die-photo ideas from righto.com are looked at only (`look`); no photograph
  is used.
- **Keeps.** Why a different machine, the three chips and their counts as given, what changes in a port, what to measure,
  the "no energy numbers" stance, sources.
- **Param variation.** n/a (the three chips are content, not routes).

### 4.11 Ethics: `/adaptive-intelligence/ethics`

- **Concept.** Sentences the site may and may not say about minds, shown one at a time, with the overreaching ones struck out.
- **Layout grammar.** Slow statement stack: one narrow centred-by-measure column, each statement given a full viewport
  height with a line counter in the margin; the open questions about simulated minds follow as a numbered quiet list; further reading last. No grid, no cards.
- **Palette** (`.ai-p-ethics`, dark, warm graphite): ground `#24211f`, text `#efe9df` (13.3:1), muted `#b5ada0` (7.2:1),
  amber `#e6b655` (8.5:1) for the strike marks and counter.
- **Typography.** Crimson Pro (OFL, `crimson-pro` variable), light 300 italic at clamp(32px, 5vw, 72px) / 1.15 for the
  statements; the rewritten sentence in 400 upright at 24; counters IBM Plex Mono 12. Body 20 / 1.6 at 52ch.
- **Signature element: the strike.** Each rule on the page ("We use 'modeled' ...", the claims discipline list) is a pair:
  the claim we do not make, set large, and the sentence we do make. As the first scrolls through the viewport centre, an
  amber line strikes through the false claim and the true one appears beneath (CSS scroll-driven animations,
  `animation-timeline: view()`). Safari without support: the page gets the final state (struck plus replacement), via
  `@supports not (animation-timeline: view())`. The strike is also the word "Not claimed:" and the replacement "We say:",
  so meaning does not depend on the line or colour.
- **Motion and still path.** Scroll-linked, no loops. Reduced motion: the struck and replacement states are shown at once, no animation.
- **Assets.** Crimson Pro (OFL). No pictures.
- **Keeps.** The claims discipline (every rule), the open questions about simulated minds (as questions, no claim), the further
  reading list (`RefList`), and the statement that no simulation is claimed to be conscious.
- **Param variation.** n/a.

### 4.12 Open problems: `/adaptive-intelligence/open-problems`

- **Concept.** Six unsolved problems on a cyanotype, each with the references that bear on it.
- **Layout grammar.** Problem set: a two-column sheet, giant numerals 1 to 6 in the inline-start column, each problem
  stated flatly with "What would count as solved" below; then the annotated bibliography as a hanging-indent list that
  can be filtered by problem. The first line states that whole-brain emulation of a human has not been achieved.
- **Palette** (`.ai-p-open`, mid-tone, Prussian blue): ground `#15408f`, text `#f3f6ff` (9.0:1), muted `#c3d2f5` (6.4:1),
  highlight `#ffe38a` (7.7:1) used for the selected problem with an underline and a "selected" word.
- **Typography.** Gloock (OFL, `gloock`) for the numerals at 200px (outlined with `-webkit-text-stroke: 2px` in
  `#f3f6ff`, fill none) and the page title at 80 / 0.95; problem text Literata 19 / 1.6; bibliography Literata 15 with hanging
  indent; labels IBM Plex Mono 12.
- **Signature element: the plate and the filter.** Behind the page's first screen, one real cyanotype of an alga (Anna
  Atkins) as the plate, its white image on Prussian blue meeting the page ground. Choosing a numeral (6 buttons) dims
  the references that are not tagged to that problem and moves the highlighted ones to the top (data: `REF_IDS`, with a
  `problems: number[]` field added to each ref in `references.ts`), so the bibliography reads as evidence per problem.
  Built with CSS and a small client-side filter; the list is complete without it.
- **Motion and still path.** The filter reorders with a 240ms FLIP; the plate has a one-time 1.2s exposure (the image
  moves from the ground blue to white via a CSS `mask` sweep). Reduced motion: complete, instant.
- **Assets.** (a) One Anna Atkins cyanotype plate from Wikimedia Commons ("Photographs of British Algae: Cyanotype
  Impressions", 1843-53; public domain by age; the file page is read for its tag before taking, `per item`, the
  engineer names the exact file in the CREDITS row). Convert to AVIF at 1400w, aim at 70 KB. (b) Gloock (OFL).
- **Keeps.** The six problems, the "not achieved" statement first, the annotated bibliography with every `REF_IDS` entry.
- **Param variation.** n/a.

### 4.13 Careers: `/adaptive-intelligence/careers`

- **Concept.** A department pigeonhole wall: four founding roles and two notes on how we work, each a folded paper in a cubby.
- **Layout grammar.** Cubby wall (a grid with a fixed cell, the one grid among these pages, and it is a wall rather than
  a card row): a 3 by 2 wall of recessed cubbies, each with a handwritten-style tab label, a folded paper sticking
  out; the role's text lives on the paper. Four cubbies are roles ("Founding engineer", "Numerics and HPC engineer",
  "Neuromorphic software engineer", "Computational neuroscientist"), two are "How we hire" and "How we work".
- **Palette** (`.ai-p-careers`, mid-tone, dusty pink): wall `#f2c4bb`, ink `#2b0d12` (11.5:1), muted `#5e2c32` (7.1:1);
  cubby interiors `#2b0d12` with the paper `#f2c4bb`-on-ink labels (11.5:1) and paper sheets `#fbf1e3` with ink text.
- **Typography.** League Gothic (OFL, League of Moveable Type on the shelf), 400 uppercase 0.02em at 120 / 0.9 for the
  title and 44 for tab labels; paper text Literata 16 / 1.5; apply links IBM Plex Mono 13 uppercase, underlined.
- **Signature element: the pull.** Hovering or focusing a cubby (or pressing Enter on it) slides its paper up 56px
  (CSS `translateY` on a `:focus-within`/`:hover` state, 260ms ease-out), revealing the role and its "Write to us about this
  role" mailto (still `mailto:careers@...` with the existing subject). On touch the first tap pulls, the second applies.
  Papers at rest show the role title only. Depth by an inset gradient in each cubby: allowed after 2026-12-06.
- **Motion and still path.** Pull is a state change, not a loop. Reduced motion: no slide; all papers are shown pulled out and all text visible.
- **Assets.** League Gothic (OFL). Paper grain: original SVG noise. No pictures.
- **Keeps.** Four roles (text, mailto and subject unchanged), how we hire, how we work, the email address.
- **Param variation.** n/a.

### 4.14 Contact: `/adaptive-intelligence/contact`

- **Concept.** A library call slip: you fill in a request and it becomes an email.
- **Layout grammar.** Slip-and-envelope: one oversized slip (a form with printed rules) on the inline-start, a live
  carbon-copy strip of the composed email on the inline-end, direct addresses as a stamped label below. Not a two-card layout:
  the slip is the form and the strip is its preview.
- **Palette** (`.ai-p-contact`, light, manila): ground `#e6cf9f`, ink `#20170d` (11.6:1), muted `#55442a` (6.1:1), stamp
  blue `#1d3f8f` (6.4:1; white on it 9.7:1 for the submit button).
- **Typography.** Courier Prime (OFL, `courier-prime`) 700 for the slip title ("Request access") at 56 / 1, typed field
  values at 17; printed labels in Courier Prime 12 uppercase; helper text Literata. Typewriter forms only on this page.
- **Signature element: the carbon.** As the reader types, the carbon strip shows the exact message the mail app will
  receive (the `accessMailto` output, subject and body, line by line); pressing "Compose email" stamps "SENT TO YOUR
  MAIL APP" in blue (rotated -4deg, a glyph plus text), because the page itself sends nothing (as today). Built in React
  state + CSS; zero libraries.
- **Motion and still path.** The stamp lands in 160ms (scale 1.15 to 1). Reduced motion: stamp appears at once.
- **Assets.** Courier Prime (OFL). Slip perforation and grain original.
- **Keeps.** The five fields (name, institution, role, data, use), the mailto behaviour and subject, the direct addresses
  (access and careers), the "nothing is sent from the page" behaviour.
- **Param variation.** n/a.

### 4.15 Status pages: 404 and error

- **Concept.** A neuron at rest, with nothing to fire it.
- **Layout grammar.** Full-bleed scene: a flat trace at -70 mV across the screen on the chrome ink, with the message
  below; no frame.
- **Palette** (chrome ink): ground `#0b0b0c`, text `#f2efe6` (17.1:1), muted `#a9a79f` (8.2:1), trace `#f2efe6`.
- **Typography.** Fraunces italic 900 at clamp(48px, 9vw, 140px) for "No such page."; mono readout "V = -70 mV. No spike."
  IBM Plex Mono 13.
- **Signature element: the flat line, and one spike.** A resting trace that fires a single spike when the reader presses
  the "Go to the front page" button (the spike travels across and then navigates). SVG path + the existing `lifTrace`
  shape. The error variant shows the same line with a flat reading and a "Try again" button (`reset`).
- **Motion and still path.** Spike is a 500ms path draw on activation only. Reduced motion: navigates directly.
- **Assets.** None beyond Fraunces.
- **Keeps.** Both the not-found and error components inside the layout, the link home and the reset action.
- **Param variation.** n/a.

### Contact sheet check (thumbnail test)

On a sheet at thumbnail size the pages must separate on ground alone: cream+oxblood (index), black+green (models), grey+ink
(model; accent varies), pale aqua (simulations), yellow pad (simulation), warm grey+blue (emulator), pure white+red
(method), pale sage (ledger), orange (compute), indigo (neuromorphic), graphite+amber (ethics), Prussian blue (open
problems), pink (careers), manila (contact). The closest pairs are model (grey) vs method (white) and ledger (sage) vs
simulations (aqua); they differ in grammar and type as well (datasheet columns and condensed grotesk against a split screen
and an 18vw lowercase word; a ruled register against a chart). With the nav hidden each page is still itself because
each has one thing no other has: the odometer, the rack, the characteristic curve, the soundings, the entry
and its card, the receipt, the bench, the tamper test, the nomogram, the floorplans, the strike, the filter, the cubbies, the carbon.

## 5. Implementation order

- **Chunk 1: foundation, index and three more templates (4 pages).** Shell: `Layout.tsx`, new `Bar`, `IndexMenu` (directory
  overlay), `Footer` colophon, `AiPage` + the scoped-palette mechanism, route-change wipe, per-page stylesheet split (move
  `rmhtech.css` down to the shell only; keep old page CSS in place until its page is rebuilt, scoped so both coexist), font
  CSS `app/fonts/adaptive-intelligence.css` with the index/models/model faces and `preloadFont` per route, 404 and error
  page (4.15). Pages: Index (4.1), Models index (4.2), Model (4.3), Status pages. Records: `public/images/adaptive-intelligence/CREDITS.md` with the Cajal row;
  OFL texts beside the new faces. New small functions in `neuro.ts` (rate, two-compartment). Update `pages.test.tsx` and
  `literal-keys.test.ts`, run `pnpm i18n:extract`. Routes: `/`, `/models`, `/models/$model` (x5), the 404.
- **Chunk 2: five templates.** Simulations index (4.4), Simulation (4.5) x5, Emulator (4.6), Ledger (4.8), Compute (4.9).
  The hash constants script for the Ledger; the nomogram.
- **Chunk 3: five templates.** Method (4.7), Neuromorphic (4.10), Ethics (4.11), Open problems (4.12), Careers (4.13).
  Record the Atkins plate; add `problems` tags to `references.ts`.
- **Chunk 4: Contact (4.14) and clean-up.** Delete `ornament/`'s unused parts, `PlateHead`, `PageHero`, `ClosingBand`,
  `Frame`, the old `.k-*` rules and unused `venture-fx` imports; re-run `pnpm check:consistency`, bundle budget, i18n gates, Arabic
  sweep; contact-sheet self-check against two references.

## 6. Risks

- **Budgets.** Fourteen faces and two pictures. Per route only: one display woff2 (latin subset, 20 to 60 KB; variable faces
  with several axes are the heavy ones: Bricolage, Martian Mono and Anybody ~50 to 80 KB: use the axis-limited Fontsource
  files, not the full-axis one), the Cajal AVIF about 90 KB, the Atkins AVIF about 70 KB. Both pictures lazy below the
  fold except the index hero (`fetchpriority=high`, `width`/`height` set). Nothing goes in the entry bundle: CSS is
  imported by the page component, so verify with `scripts/check-bundle-budget.ts` that the layout route's head no longer links one 1,979-line sheet and
  that per-page CSS lands in lazy chunks (TanStack code-splits route components; confirm). `image-manifest-entry-cost.test.ts`
  applies to the images.
- **Performance.** No WebGL needed anywhere in this design (SVG, CSS, two canvases: the SpiNNaker field and none else). The
  1000 by 1000 canvas is drawn once and stays static; no frame loop. Scroll-linked work (index odometer, neuromorphic pin,
  Emulator pin) uses the existing GSAP ScrollTrigger scope and stops with the page: they need entries in `raf-loop-allowlist`
  only if they add a requestAnimationFrame loop (they should not). Ethics uses native scroll-driven animations (no JS).
  The tamper test and nomogram are event-driven; the jitter slider recomputes a raster of a few thousand spikes per input and
  must be throttled to one frame (`requestAnimationFrame` once, no loop).
- **Accessibility.** Ethics and Compute's nomogram hide meaning in graphics: both keep real inputs/text underneath (range
  inputs, "Not claimed / We say" words). State by glyph and word on every page (verdict rows, altered mark, active stage,
  selected problem). The pinned scenes (Index, Emulator, Neuromorphic) all have a no-pin vertical path under reduced motion
  and under `motionStill()`; focus order follows DOM order in both. 44px targets for stage buttons, cubbies, numeral
  filter, pins on the chart (pin hit area enlarged beyond its drawn size). The carbon strip and receipt are `aria-live="polite"`
  only on user action, not on scroll. Focus ring colour is `currentColor`: check on the orange and Prussian pages that it is 3:1
  (black on orange 6.6, white on blue 9.0).
- **i18n.** Every string through `t('key', { defaultValue })`; changed wording gets a new key; run `pnpm i18n:extract`;
  `literal-keys.test.ts` must still pass (keys written as literals). New copy is short and specific (design.md section 6).
  The models, simulations and rungs data files are translated through hooks and stay hook-based.
- **RTL and scripts.** Logical properties only (`ps-`, `ms-`, `inset-inline-*`, `border-inline-start`); the margin rule, the
  ruler, the cubby tabs, the margin gutter and the datasheet's right marginalia all mirror. League Gothic, Anybody, Syne,
  Gloock, Big Shoulders, Courier Prime, Martian Mono, DM Serif Display, Old Standard TT and Libre Baskerville have no Arabic
  glyphs: `:lang(ar)` switches display type to IBM Plex Sans Arabic (shelf: covers Arabic) at a lowered size, and the
  odometer keeps Latin digits only in `en`. The nomogram's axes and numerals are LTR content inside RTL layout (`dir="ltr"`
  on the SVG). Chinese/Japanese fall back to the system face; check line breaking of the 18vw "agree?" word (translated, it
  may be longer: `font-size` uses `clamp` and the string wraps with `overflow-wrap: anywhere`).
- **Shared registry files touched.** `lib/fonts/self-hosted.ts` (new preloads, if faces are registered there), the font
  CSS under `app/fonts/` (one new `adaptive-intelligence.css`), `lib/i18n/config.ts` (namespace `c-rmhtech` already
  exists: no new one), `lib/og/static-cards.ts` and `static-card-index.ts` (no change: titles and card images stay), `lib/adaptive-intelligence/sitemap.ts`
  (no change), `lib/__tests__/asset-provenance-baseline.json` (new asset folder needs its record, nothing added to the baseline),
  `lib/__tests__/design-sources.test.ts` (new source rows on the shelf: Hanken Grotesk, Libre Baskerville etc. are
  Google Fonts/Fontsource, already covered; the Wikimedia Commons row exists; Atkins/Cajal need no new row). The 15 `head()`
  functions and OG cards are unchanged.
- **Licences to confirm on the day (SR5).** Both pictures are public-domain scans but the Commons file pages, rate-limited in this
  session, must be read for the tag and for any rights statement of the photographing institution; if a page states
  restrictions, take a different plate. All faces are OFL as expected for Fontsource packages, to be confirmed on each
  package's `LICENSE`.
- **Honesty of data.** Study-to-chart placement on the simulations index uses the nearest rung's stated assumptions; the
  neuromorphic port is plotted at its source network and says so. The C. elegans figure draws no wiring and says so. The
  Ledger hashes are real hashes of the visible text, and the page says the entries are illustrative.
- **Scope held.** No other site's folder, no `components/venture-fx/` change (the effects kit is no longer imported by most
  pages; its tests are unaffected), no change to behaviour or URLs.


## 5. Programme decisions folded in (2026-12-07) and what chunk 1 shipped

This section supersedes the earlier sections where they differ. The programme's art director deduplicated metaphors and
display faces across all the company's sites; these are the decisions that touch this site.

### 5.1 Decisions

- Index (`/adaptive-intelligence`): Piazzolla, a variable serif, for the number and the headlines. Warm paper, ink,
  one oxblood. The Cajal plate and the odometer are the identity. Fraunces remains the wordmark's face only.
- Models index: **a rack of oscilloscope channels** in Teko, phosphor on near-black. The models-oscilloscope idea is
  this site's alone (Deeplink's instrument page was moved to a spectrum analyser with a waterfall).
- Model datasheet: **a component datasheet**, the only datasheet in the programme, in Funnel Display on light grey with
  one accent per model and a part number (LIF-01, IZH-02, HH-03, MC-04, RM-05). Deeplink's capability pages were moved
  to a laboratory protocol so the two do not rhyme.
- Simulations index: **a Hertzsprung-Russell-style diagram** of the five studies (network size against run cost).
- Simulation pages: **a line-printer job listing on green-bar paper**, one real figure set into the listing.
- Emulator: **a strip-chart recorder** (chart paper, pens, event-marker ticks, the Ledger entry as the last typed
  annotation). The receipt metaphor belongs to RMH Cars.
- Open problems: **a cyanotype** with a real Anna Atkins plate (botanical, not a blueprint).
- Contact: the call slip stays; the live preview is **an envelope with a glassine address window**.
- Careers: **a dendritic arbor**, the department drawn as one neuron, roles at its terminals.

Chunks 2 and later build the pages in those rows. Chunk 1 is the shell, the index, the models index, the datasheet and
the 404 and error pages.

### 5.2 Chunk 1: what shipped, against this document

- Chrome: the bar, the Index directory, the route wipe, the colophon footer and the status pages, in
  `components/rmhtech/Shell.tsx`, `shell.css` and `StatusPage.tsx`. The legacy `.tmc-root` sheet stays for the pages
  that chunk 2 and later replace; the nav, menu, bloom, home hero and footer rules were deleted from it.
- Index: a scroll-driven odometer of neuron counts on a log ruler, seven rungs, computed constants, live figures
  (a Hodgkin-Huxley trace and a client-only Brunel raster), the Loop, the ledger line with a real FNV-1a checksum and
  five study rows. The still path (reduced motion or the Globe motion setting) shows the human figure and every
  reveal complete.
- Models index: five channels, each a real run of its model (`components/rmhtech/rack.ts`): LIF from `lifTrace`,
  Izhikevich, Hodgkin-Huxley by RK4, a two-compartment neuron (soma and dendrite) and a population rate model.
  Each channel states its own volts per division and ms per division. The order control (catalogue, cheapest per cell,
  most detailed) re-orders the rack with a 300 ms FLIP and announces the new order politely.
- Datasheet: MathML equations numbered the way a datasheet numbers them, a sticky section index with scrollspy, the
  schematic in the margin beside the first sentence, and a live Characteristics panel whose curves are recomputed from
  the model's integrator as the input slider moves: V(t) and f-I for LIF, four firing patterns and a v-u phase plane
  for Izhikevich, V(t), gating variables, steady-state curves and the time-step study for Hodgkin-Huxley, soma and
  dendrite traces and the rheobase for the two-compartment model, and the transfer curve with its fixed points and two
  runs for the rate model. The cable page's index column carries a tree whose highlighted compartment follows the
  paragraph being read.
- New numerics: `lib/adaptive-intelligence/neuro-sheet.ts` (gating limits, gated HH run, Izhikevich nullclines,
  two-compartment model and its rheobase, rate model fixed points), with tests in
  `components/rmhtech/__tests__/sheet.test.ts`.

### 5.3 References taken during chunk 1 (SR1)

The Awwwards MCP was available for this chunk. Gallery search and `audit_url` ran; `analyze_scroll_map` and
`analyze_accessibility` need a playwright that the aw client lacks and could not run.

- Awwwards, "Shelter Dog Wait Times" (https://furlyo.com/t/shelter-dog-wait-times/): took the idea of a count that
  is narrated by scroll, with the number on screen following the text beside it; used for the index odometer.
  Left its 3D scene.
- Awwwards, "Never Just a Building" (https://neverjustabuilding.org): took the story that traces one number back to
  its source, one step per screen. Left its WebGL.
- Cajal, drawing of a Purkinje cell (Wikimedia Commons, `File:PurkinjeCell.jpg`, public domain): the index plate, with
  its record in `public/images/adaptive-intelligence/CREDITS.md`.
- Oscilloscope graticules (ten divisions by four, fine ticks on the centre axes, a readout per channel): the models rack.
- Component datasheets (part number, ratings table, characteristic curves with numbered figures): the model pages.

### 5.4 Deviations and limits

- The design document's 8 by 10 graticule became 10 by 4 on the rack, because five channels have to fit one screen.
- `audit_url` on the dev server (unminified, with other worktrees' servers competing for memory): models 28 fps, worst
  frame 178 ms, 3 long tasks (max 117 ms); the Hodgkin-Huxley datasheet 24 fps, worst frame 302 ms, 5 long tasks
  (max 289 ms, the time-step study and gating run at first render). These are development-build figures, not a
  production measurement. Its CSS findings (blur, custom-property keyframes) come from the legacy global sheets.
- `analyze_accessibility` could not run (no playwright in the aw client); keyboard order, focus rings, the Index
  menu's focus trap and Escape, reduced motion, 390 and 1280 widths and RTL were checked by hand in a real browser.

## 6. Chunk 2: simulations, simulation, emulator, ledger, compute

### 6.1 What shipped, and where it differs from sections 4.4 to 4.9

Art-director overrides, applied: the simulations index is a Hertzsprung-Russell-style scientific plate (neurons against
real-time FLOP/s on log-log axes, discs sized by memory, the scale ladder as the main sequence, mouse and human as open
rings); a simulation is a line-printer job listing on green-bar fanfold (band tint, job number and banner and figure
change per study); the emulator is a strip-chart recorder whose paper is the scroll (no receipt); the index headline
"Eighty-six billion neurons. We start with one." is untouched.

- Simulations (`SimulationsPage`): Sorts Mill Goudy on pale teal. All five studies are on the plate; the port is drawn
  at the Brunel network it starts from, at a 1 ms chip step and one byte per synapse (a stated assumption, in the
  caption). The wide and compact plates are two SVGs; the key list below is the accessible and the phone reading.
- Simulation (`SimulationPage`, `SimulationFigures`): PT Mono. Every vertical measure is a multiple of the line height,
  so the three-line bands sit under the text. Figure per study: raster (Brunel), eight population bars summing to
  77,169 (Potjans-Diesmann), a 302-node ring with no wiring drawn (C. elegans), Euler against RK4 error over dt
  (Hodgkin-Huxley) and 8, 4 and 2 bit staircases (port).
- Emulator: Overpass Mono, grey housing, blue pen. Six event marks (ask, plan, budget, run, check, log) with one pen per
  stage. The second seed runs when the browser is idle.
- Ledger: Radley, green paper. Eight lines hashed with real SHA-256 (Web Crypto, constants checked against Node in
  `lib/adaptive-intelligence/__tests__/ledger.test.ts`); "Edit a value" breaks that line and every one below it, with
  the state shown in words and a glyph as well as colour.
- Compute: Syncopate on orange. Section 4.9's nomogram became a logarithmic length-addition chart with two chains and a
  marked sum, because a single-line nomogram cannot express a sum of products; bars are draggable and the keys are
  ordinary fields. The Flythrough is removed.
- Copy changes: the emulator raster lede said 1,000 + 200 neurons while the miniature is 800 + 200, so it has a new key
  (`emu.raster.lede2`).

### 6.2 References taken (SR1)

The Awwwards MCP failed to connect through the tool bridge for part of this chunk; the local aw client ran
`search_sites`, `get_site_details`, `audit_url`. `analyze_accessibility` needs Playwright, which the aw client does not
have, so keyboard order, focus rings, 390 and 1280 widths, RTL and reduced motion were checked by hand in a real
browser. Several detail requests returned HTTP 503. Nothing was copied, no screenshot kept.

- Simulations: Awwwards, "Via Star Chart Calculator" (slug `via-star-chart-calculator`, found by search; its detail page
  returned 503, so only the idea was taken: a star chart read as an instrument). Hertzsprung-Russell diagrams in
  astronomy textbooks: the axes, the diagonal sequence, disc size as a third quantity.
- Simulation: line-printer listings on green-bar paper (1970s computing manuals): tractor-feed holes, banner page,
  bands of three lines. Awwwards, "Ordix" (https://ordix.org/): took the sureness of a period look held to one
  system. Left its imagery.
- Emulator: strip-chart recorders and the event-marker channel on their edge; Awwwards, "Device Calculator"
  (https://www.brighthouse.co.uk/how-long-do-you-spend-on-your-device/): an interactive measurement presented as one
  continuous object. Left its layout.
- Ledger: bound account books (double rule at the margin, red ink for corrections) and Awwwards "Ledger Market" (slug
  `ledger-market`, detail 503; idea only). Footnote marks as the form for the guarantees.
- Compute: d'Ocagne's nomograms and the slide rule (multiplication as addition of lengths); Awwwards "Helmer Scientific
  Matters" (slug `helmer-scientific-matters`, detail not fetched). Took the idea of one saturated field of colour carrying
  instrument-grade drawing.

### 6.3 Cost and limits

`audit_url` against the dev server (unminified, a loaded machine): simulations 27 fps, worst frame 356 ms, 1 long task
(63 ms); emulator 11 fps, worst frame 581 ms, 4 long tasks (max 569 ms, first Brunel run plus hydration). Development
figures, not production. The emulator's first run is the cost to watch; the second seed already waits for idle time.
Port assumption: dt 1 ms and one byte per synapse. The C. elegans ring draws 302 nodes and no wiring on purpose.


## 7. Chunks 3 and 4: method, neuromorphic, ethics, open problems, careers, contact, clean-up

### 7.1 What shipped, and where it differs from sections 4.7 and 4.10 to 4.14

- Method: a split screen. The huge lowercase "agree?" on the left, a sticky bench on the right. The bench offers three
  candidates (a copy, a half step, seed 2001) and a 0 to 5 ms jitter slider, and judges each three ways: bit for bit,
  spike for spike within 1 ms, and by statistics (rate and CV). Every verdict is an `=` or `≠` glyph plus the word.
  Tolerances are in `lib/adaptive-intelligence/agreement.ts`. Decision changed during the build: the rate tolerance is 30
  percent, not 10, because the honest seed-to-seed spread of the Brunel network is 20 to 28 percent; a 10 percent
  tolerance would have failed a different seed of the same model. Measured: reference 3,325 spikes, 11.59 Hz, CV 0.493;
  half step 8.32 Hz, CV 0.41, 3.8 percent of spikes coincident.
- Neuromorphic: a pinned horizontal strip driven by one scroll handler (no GSAP; the strip is plain vertical below
  900 px, under reduced motion and under still motion). TrueNorth 64 x 64 grid, Loihi 16 x 8, SpiNNaker 1000 x 1000
  seeded canvas. Per-core and per-neuron counts are computed (244 and 256; 1,016 and about 1,000).
- Ethics: five claim and rule pairs, each claim struck by a scroll-linked animation (CSS view timeline, final state shown
  where unsupported or under reduced motion). The claims were reworded to avoid the banned words (`ethics.claim.1-5`).
- Open problems: the Atkins cyanotype plate (public domain, treated by `pnpm shelf:build`, webp only), six outlined
  numerals as toggle buttons (selected state is yellow stroke plus the word "selected"), a "What would count as solved"
  block per problem, and a bibliography that reorders by FLIP to the works that bear on the chosen problem (`problems`
  field in `references.ts`). Skipped under reduced motion.
- Careers: the department as one neuron. `growArbor` (seeded, `lib/adaptive-intelligence/arbor.ts`) reaches six terminals
  (four roles, two notes). Choosing a terminal opens its text; without script the first role is open and each terminal
  links to its own text. A myelinated axon runs to the footer address. This replaces the idea of a tree of cards.
- Contact: a call slip on manila in Xanh Mono. An envelope with a glassine window shows the first lines of the message
  the slip writes (not a carbon strip); a stamp lands in 160 ms after the mail app is opened (instant under reduced
  motion). Nothing is sent from the page. The three direct addresses are unchanged.
- Clean-up: `ornament/`, `PlateHead`, `PageHero`, `ClosingBand`, `Frame`, `Cta`, `usePageMotion`, the GSAP wrapper and
  every `.k-*` rule are deleted. `rmhtech.css` keeps the root, resets, the `.k-eq` equation block Compute still uses, and a
  `:target` scroll margin. `shared.tsx` keeps the two addresses. `RefList` now emits unstyled markup that each page styles.

### 7.2 Faces added (one page each)

Hanken Grotesk (method), Krona One (neuromorphic), Faustina (ethics), Chonburi (open problems), Red Hat Display
(careers), Xanh Mono (contact). Latin subsets, `font-display: optional`, loaded only by each route's `head()` link and
preload, OFL text beside the files, rows in the site's CREDITS.

### 7.3 References taken (SR1)

The Awwwards searches for horizontal chip layouts and branching-tree careers pages returned no matches in the cached
index; `analyze_accessibility` needs Playwright, which is not installed, so contrast, focus order and widths were checked
by hand in a real browser. Nothing was copied, no screenshot kept.

- Method: Swiss poster practice (Muller-Brockmann's grid, one huge word against a column of small text); the form of a
  referee's report, numbered paragraphs hung in the margin; Awwwards "Horizonte Village" for the confidence of a
  split screen with one sticky half (idea only).
- Neuromorphic: the die photographs and floorplans in the TrueNorth and Loihi papers; Ken Shirriff's chip-reading posts
  (a core read as a grid of repeated cells); Awwwards "C-Screens" for a pinned horizontal sequence (timing and the fixed
  progress bar only).
- Ethics: parliamentary amendments with struck text; Jenny Holzer's truisms (a sentence set large and flat, with no
  decoration around it).
- Open problems: Anna Atkins, "Photographs of British Algae: Cyanotype Impressions" (1843), the first book of
  photographic images; problem sets and exam papers (numbered, with what counts as an answer); Awwwards "Blob Mixer"
  for treating a single object as the whole page (idea only).
- Careers: Cajal's drawings of pyramidal arbors (the branching rule: two children per split, S-curves, twigs); lumped
  axon diagrams with myelin segments in textbooks.
- Contact: library call slips and the glassine-window envelope; a rubber stamp with a hard edge.

### 7.4 Cost and limits

`audit_url` on the dev server (unminified, shared machine): neuromorphic 21 fps, 65 dropped frames, 3 long tasks;
careers 1 long task (the fps counter reads 0 because nothing animates after the one-time growth). The anti-pattern scan
points at the shared stylesheet (`css:3`), not the chunk's own rules. Development figures, not production.
