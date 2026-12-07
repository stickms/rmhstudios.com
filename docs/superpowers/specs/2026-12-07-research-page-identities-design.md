# RMH Research: design document (redesign, 2026-12-07)

Design only. No repo file was edited. Sources read: `design.md`, `docs/design-sources.md`, the brief, every route file under
`app/routes/rmh-research*`, `components/rmh-research/*` headers, `lib/rmh-research/*` (types, catalog, r-index, history, search),
and the base screenshots (contact sheets at 1280 and 390 in
`/tmp/claude-0/s/499345330735/scratchpad/shots/research/base/r-sheet-1280.png` and `r-sheet-390.png`).

## 0. What the site is today, and what repeats

Inventory (public URLs from the sitemap, 381 total, of which this site owns about 220):

| Template (route file)                                                                 | URLs                                     | Component                                                     |
| ------------------------------------------------------------------------------------- | ---------------------------------------- | ------------------------------------------------------------- |
| Index `rmh-research/index.tsx`                                                        | `/rmh-research`                          | `HomePage` (614 lines, 7 pinned/flow scenes)                  |
| Archive `archive.tsx`                                                                 | `/rmh-research/archive` (URL-state search) | `ArchivePage`                                                 |
| Paper `paper/$paperId.tsx`                                                            | 166 pages (164 papers + 2 report entries link out) | `PaperPage`                                       |
| Authors `authors/index.tsx`                                                           | `/authors`                               | `AuthorsPage`                                                 |
| Author `authors/$authorId.tsx`                                                        | about 60 pages                           | `AuthorPage`                                                  |
| Fields `fields/index.tsx`                                                             | `/fields`                                | `FieldsPage`                                                  |
| Field `fields/$fieldId.tsx`                                                           | 12                                       | `FieldPage`                                                   |
| Cabinet `$section` = `cabinet`                                                        | `/cabinet`                               | `CabinetPage`                                                 |
| Plate `cabinet/$fieldId.tsx`                                                          | 12                                       | `PlatePage`, `plates.tsx` (engraved SVG per field)            |
| r-index `r-index.tsx`                                                                 | `/r-index`                               | `RIndexPage` (873 lines)                                      |
| Academy `$section` = `academy`                                                        | `/academy`                               | `AcademyPage`, `lib/rmh-research/history.ts`                  |
| Methods `$section` = `methods`                                                        | `/methods`                               | `MethodsPage`                                                 |
| Colophon `$section` = `colophon`                                                      | `/colophon`                              | `ColophonPage`                                                |
| Psychology `psychology.tsx`                                                           | `/psychology`                            | `PsychologyPage` (real research, portraits, `psychology` ns)  |
| Report: feature leak `rmh-research_.reports.feature-leak.tsx`                         | `/rmh-research/reports/feature-leak`     | `components/covid/CovidPage` (915 lines, own nav/footer)      |
| Report: optimization `rmh-research_.reports.optimization.tsx`                         | `/rmh-research/reports/optimization`     | `components/optimization/*` (reuses `security.css`)           |
| Chrome: `Layout`, `Nav`, `Footer`, menu drawer, `PageWipe`, `StatusPage` (404 / error) | every URL, plus unknown ones             | `Layout.tsx`, `shared.tsx`, `StatusPage.tsx`                  |

Not in the sitemap: the 404 and error pages, the `$section` guard (anything not in `SECTION_IDS` is not-found inside the site),
and the paper entries `speed-and-optimization` and `feature-leak`, which are archive rows that link out to the report pages.
Note the two reports sit outside `Layout` (`rmh-research_` escapes the parent), so they carry their own chrome today.

What repeats on the base sheets (the problem): every `_site` page of the archive is the same object. A centred title inside
a gilt cartouche with four corner ornaments, on vellum `#f3ebdb`, Playfair Display over Spectral, a walnut band below with a
pinned scene, and the same `.stats` medallion row (Authors, Author, Fields, Field, r-index, Methods all open with it).
At thumbnail size Authors, Fields, Field, r-index, Methods, Colophon, Psychology, Archive and the Paper head are mistakable;
only the Cabinet doors, Plate, Academy hall and the two reports (navy `covid`, white `security`) differ, and the two reports
look like other sites. The pinned-bar chart is also used on Paper, Author, Field and r-index with the same grammar.

## 1. Brand thread (what stays shared, and why)

RMH Research is a learned institution that publishes fictional science with real arithmetic. A visitor must know in one
glance that every page belongs to the same institution, and then find each page a different instrument. So the thread is
small and lives in chrome only:

1. **The seal and the wordmark.** A 28px wax-red roundel (oxblood `#8a1c1c`, an engraved armillary line in `#f3ebdb`) plus
   "RMH" in Playfair Display 800 capitals and "Research" in Playfair italic 500. This is the one place Playfair survives on
   every page. Motto "Quo longius, eo certius" stays in the footer and the 404.
2. **The bar.** 56px, fixed colours (not page-scoped): ground `#16110d`, text `#f3ebdb` (15.82:1), secondary `#e0b0a0`
   (9.72:1). Items unchanged (Home, Archive, Fields, Authors, Cabinet, r-index, Academy, Methods, More menu). Its 3px lower
   rule takes `--pg-rule`, the current page's accent, and that is the only coupling between the bar and the page, so the
   bar is constant while the rule signals "this room".
3. **The footer.** A full-width ink band, same fixed colours: seal, motto, three link columns, the in-universe notice
   (all papers and people are fictional, except `/psychology`). The existing copy stays.
4. **The menu overlay.** Full-height sheet in ink, 44px+ rows set in Playfair 40/44px, each link numbered and followed by a
   16px swatch of that page's ground colour and a 2-letter page code. The menu is literally the site's contact sheet,
   which teaches the visitor that each page is a different room. Focus trap and Escape via `components/ui` Dialog/Sheet.
5. **The 404 / error pages.** The only page that keeps vellum (`#f3ebdb`, text `#1d1712` 14.97:1, seal `#8a1c1c` 7.83:1):
   a letter whose wax seal has cracked in two (SVG, two halves drift 14px apart on load, still path = already apart),
   "No such leaf in the archive.", a search form that goes to `/rmh-research/archive?q=`, and links home. Same code as now,
   restyled; no cartouche.
6. **Spectral stays as body text** (continuity, already self-hosted and preloaded) at 17/1.6. Page display faces replace
   Playfair everywhere else.

What is retired from the thread: the gilt cartouche around every page title, the `.stats` medallion row, the illuminated
drop cap on every article, the walnut/vellum alternation as a site rhythm, and the single global palette. Ornament
(`ornament.tsx`) survives only where its page's concept calls for it: Cabinet, Plate, Academy, Colophon (as specimens) and the 404.

### 1.1 The scoped palette mechanism

`Layout.tsx` reads the leaf route id (`useRouterState({ select: s => s.matches.at(-1)?.routeId })`) and writes
`data-rmhr-page="<key>"` on `.rmhr-root`. The key set: `index archive paper authors author fields field cabinet plate rindex
academy methods colophon psychology leak optimization status`. Each page sheet `pages/<key>.css` defines one scoped variable
group:

```
.rmhr-root[data-rmhr-page='archive'] {
  --pg-bg:#e6eadf; --pg-ink:#16221b; --pg-mute:#4a5a4f; --pg-accent:#9a3412; --pg-on-accent:#ffffff;
  --pg-rule:#16221b; --pg-surface:#c9d6c2; --pg-display:'Courier Prime', ui-monospace, monospace;
}
```

and `.rmhr-root` becomes `background: var(--pg-bg); color: var(--pg-ink)`. The existing role variables the foundation
sheet already exposes (`--mute`, `--wash`, `--paper`, `--on-ink`, remapped on walnut) are re-pointed at `--pg-*`, so shared
helpers (`.chip`, `.field`, `.btn`, `.kv`, `.rows`) keep working on every palette. Param pages add a second inline layer
(`style={{'--pg-hue': …}}`) on their own root only. Chrome (bar, footer, menu) reads `--chrome-*`, which no page overrides.
The 12 field pastels and 12 deep accents live in `lib/rmh-research/palette.ts` (client-safe, pure) and the same table
feeds the OG card colours.

Per-route stylesheets and faces: today the layout links all nine page sheets for every URL (`app/routes/rmh-research.tsx`).
Move each sheet and each display font's `@font-face` sheet plus a preload of its upright Latin woff2 to the page route's own
`head().links`; the layout keeps only the foundation sheet, Spectral and Playfair (wordmark). In-site navigation prefetches
on intent so there is no wait. Fonts use `font-display: optional` like the existing generated sheets.

### 1.2 Shared across pages as functional controls only

`.btn` (one wax button per view is lifted; each page restyles via `--pg-accent`), `.chip`, `.field`/`.select`, the
citation Copy button (`PaperPage` copy-to-clipboard live region), pagination, `Crumbs`. These are controls, allowed by the brief.

## 2. References (SR1)

Links are to the primary page or an authoritative copy. I did not fetch every one in this session (only Distill and the
Arntz archive licence page were verified by search); nothing from any of them is taken but ideas and measurements.

Site as a whole:

- Distill.pub, https://distill.pub: took the idea that the figure is the argument (an article's diagram is built from the data
  it reports and sits in the reading flow, with marginal notes) and the measure of ~680px text column plus ~250px margin. Left its
  template, web components and every ML figure; the journal is on hiatus and has no reusable assets for us.
- Our World in Data, https://ourworldindata.org: took the discipline of a source line under every chart and chart-first page
  heads that state the claim as the title. Left the Grapher UI, its colour set and all copy.
- Gerd Arntz / Otto Neurath, Isotype, https://gerdarntz.org: took counting by repeated unit (one mark per paper, per citation)
  as the way to show quantity. Left every sign: the estate states the works are all rights reserved (checked 2026-12-07).
- The Pudding, https://pudding.cool: took sticky-chart-beside-scrolling-text for explanation pages and their habit of letting the reader
  pick their own example. Left their code and layouts.
- Edward Tufte, sparklines, slopegraphs and sidenotes (Beautiful Evidence; https://www.edwardtufte.com): took word-sized graphics,
  the two-point slope chart and margin notes. Left the Tufte CSS and book pictures.

Per template references are in each section (§4). The non-web ones: a printed star atlas, library card catalogue, a trading
card, a treemap, ice-core strata, a Victorian cabinet, an engraved plate, a cyanotype, a chronology wall, a carbon-copy form
and a video game about forms, a type specimen, an inkblot card, a film title sequence, and an oscilloscope.

## 3. Assets and the record (SR4 to SR7)

New fonts (self-hosted woff2 latin plus the script subset used, OFL-1.1 text from each Fontsource package; regenerate with
`scripts/gen-self-hosted-fonts.ts`; record row in `app/fonts/` record or the generator's header, as the existing faces do).
Checked against `app/fonts/vendor` and `app/fonts/*.css` (already used by other ventures, so excluded here: Spectral and
Playfair are this site's own; Cinzel, EB Garamond, Cormorant, Bodoni Moda, Fraunces, Newsreader, Literata, Space Grotesk,
Archivo, IBM Plex, JetBrains Mono, Space Mono, IM Fell, Rozha One, Marcellus, Italiana, Lora, Alegreya, Source Serif, Inter,
Geist, Merriweather, Public Sans, Press Start 2P, Patrick Hand, Pinyon Script, Great Vibes, UnifrakturMaguntia, Charis SIL):

| Page          | Face (Fontsource package)                                  | Why                                              | Weight to ship                     |
| ------------- | ---------------------------------------------------------- | ------------------------------------------------ | ---------------------------------- |
| Index         | Instrument Serif (`@fontsource/instrument-serif`, 400, 400i) | a condensed, high-contrast serif that holds at 220px | 2 files, about 30 KB                |
| Archive       | Courier Prime (`@fontsource/courier-prime`)                 | typed catalogue cards                             | 400, 700; about 40 KB               |
| Paper         | Crimson Pro (`@fontsource-variable/crimson-pro`)            | journal text face with real italics and small caps | variable roman + italic; about 70 KB |
| Authors       | Big Shoulders Display (`@fontsource-variable/big-shoulders-display`) | Chicago-signage poster condensed caps     | variable; about 35 KB               |
| Author        | Syne (`@fontsource-variable/syne`)                          | wide, odd, character for a name as a nameplate    | variable; about 30 KB               |
| Fields        | Bricolage Grotesque (`@fontsource-variable/bricolage-grotesque`) | optical-size and width axes for tile labels | variable; about 60 KB               |
| Field         | Alfa Slab One (`@fontsource/alfa-slab-one`)                 | slab like geological survey headers               | 400; about 25 KB                    |
| Cabinet       | Forum (`@fontsource/forum`)                                 | Roman inscription capitals for brass label plates | 400; about 20 KB                    |
| Plate         | Libre Caslon Display (`@fontsource/libre-caslon-display`)   | engraver's caption setting                        | 400; about 25 KB                    |
| r-index       | Martian Mono (`@fontsource-variable/martian-mono`)          | wide mono for a technical drawing                 | variable (wdth, wght); about 45 KB  |
| Academy       | Young Serif (`@fontsource/young-serif`)                     | warm chronicle serif                              | 400; about 30 KB                    |
| Methods       | Saira Stencil One (`@fontsource/saira-stencil-one`)         | rubber stamps                                     | 400; about 30 KB                    |
| Colophon      | Anybody (`@fontsource-variable/anybody`)                    | width axis 50 to 150 for the specimen             | variable; about 55 KB               |
| Psychology    | Gloock (`@fontsource/gloock`)                               | heavy editorial serif for titles                  | 400; about 25 KB                    |
| Feature leak  | Anton (`@fontsource/anton`) and Special Elite (`@fontsource/special-elite`) | file-label stencil and typed notes | 400 each; about 45 KB               |
| Optimization  | Chakra Petch (`@fontsource/chakra-petch`)                   | instrument-panel capitals                         | 500, 700; about 40 KB               |

Licence: each is OFL-1.1 (Special Elite is Apache-2.0 on Google Fonts). SR5 says read the licence at the source on the day
it is taken; the implementer reads each Fontsource page and the upstream Google Fonts METADATA, and records the licence
text. All are `credit`-class on the shelf (Google Fonts, Fontsource `per item`). Fontsource is on the shelf; no new source row is
needed for fonts. Faces are never loaded outside their own route.

Pictures, textures, icons, data (each also needs a row in a record beside it; target folder `public/rmh-research/`, which
today has four JPEGs and no record. `lib/__tests__/asset-provenance-baseline.json` lists it, so adding files requires a
`CREDITS.md` with rows for the new files and a line saying the four older JPEGs are unchecked or checked):

| Asset                                                                   | Source (shelf row)                     | Licence               | Page          | Shipped as                                      |
| ----------------------------------------------------------------------- | -------------------------------------- | --------------------- | ------------- | ----------------------------------------------- |
| Dark walnut wood colour and roughness maps (Poly Haven, `dark_wood`)    | Poly Haven                             | CC0 (`ship`)          | Cabinet       | 1k colour only, WebP q70, about 90 KB           |
| Cork board colour map (ambientCG, a `Cork` material; Poly Haven `cork_board_01` is the fallback) | ambientCG / Poly Haven | CC0 (`ship`) | Feature leak  | 1k tile, WebP, about 80 KB, `background-repeat`  |
| Fluent UI Emoji 3D pushpin, "Pushpin" (red, 3D)                         | Fluent UI Emoji                        | MIT (`ship`)          | Feature leak  | one PNG 128px, about 12 KB                      |
| A bone-paper material (ambientCG `Paper` family), colour only           | ambientCG                              | CC0 (`ship`)          | Plate         | 1k tile, WebP, about 60 KB                      |
| ColorBrewer "Paired" and "Set2" (the 12 field accents)                  | ColorBrewer                            | Apache-2.0 (`ship`)   | Paper, Fields, Field | 24 hex values in `palette.ts`; credit in the colophon |
| Psychology portraits (already in `public/images/psychology/`, Wikimedia) | existing record `lib/psychology/people.ts` | per portrait   | Psychology    | unchanged                                       |
| Everything else (star chart, tree rings, inkblots, treemap, slopegraph, seven-segment digits, handwriting stroke, seals) | made in-house, drawn by code | project's own | all | row in the record: "generated by `lib/rmh-research/...`, no external source" |

Not taken, deliberately: Isotype signs (all rights reserved), Haeckel plates or any museum print (the plates remain our own
generated engravings in `plates.tsx`; the Met Open Access / Rijksmuseum are named only as references). No new shelf source is
introduced. No new runtime dependency is introduced: treemap squarify (about 35 lines), the star layout, the sieve physics
and tree-ring noise are small pure modules; GSAP and ScrollTrigger already ship (`components/rmh-research/motion/gsap.ts`)
and the venture-fx kit already exists. Everything heavy is a lazy route chunk.

## 4. The pages

Conventions used below. "Still path": under `prefers-reduced-motion` or `motionStill()` the page renders its end state with
no loop, and every canvas has an SVG or static fallback that is rendered on the server first (so the page is complete
without script and for crawlers). Contrast ratios were computed (WCAG relative luminance) in
`/tmp/claude-0/s/499345330735/scratchpad/cr.py`. Display sizes below are new steps added to a local scale in the page sheet
(not arbitrary class values), per `local/no-arbitrary-type-size`. All strings through `t('key', { defaultValue })` in
`c-rmh-research`; changed wording gets a new key. All spacing, borders and positions logical (Arabic mirrors; charts
flip with `dir`, polar charts do not mirror but their labels do).

### 4.1 Index, `/rmh-research`

- **Concept.** The archive as a night sky: every paper a star, every citation a line from a newer star to an older one, the twelve fields twelve sectors.
- **Layout grammar.** Full-bleed scene (poster), then a single-column essay with word-sized graphics, then a leader-dot table of contents. No sections of cards, no stat row.
- **Palette** (`data-rmhr-page=index`): ground `#120d1c` (aubergine black), ink `#efe8f5` (15.94:1), mute `#a99fbd` (7.62:1), star gold `#f0c75e` (11.85:1), flare `#ff8f70` (8.56:1, used for the selected paper's lines and the one button; button label `#120d1c` on `#ff8f70` is 8.56:1).
- **Typography.** Instrument Serif. Page title "A chart of who relied on whom" at 9vw clamp 56 to 168px, lowercase, 0.92 line height, italic on the second half. Essay at 40/44px Instrument Serif with Spectral 17px for supporting paragraphs. Sector labels in DM Mono 12px (existing mono) uppercase with 0.08em tracking.
- **Signature element.** The sky: an SVG 1000x1000 viewBox, server-rendered, with one `<circle>` per paper (166) and one `<path>` per citation (from `PAPERS[].refs`, a few hundred lines drawn as quadratic curves bending toward the centre). Angle = the paper's field sector (order of `FIELDS`, 30 degrees each) plus a stable jitter from a hash of the id; radius = year (2011 at r=60, 2026 at r=470, so older work is at the core and everything cites inward); radius of the star = sqrt(resonanceOf(id).total); filled when resonance > 0 and a hollow ring when 0 (state not by colour alone), a small cross on report entries. A canvas layer is not needed: SVG with 166 circles and a few hundred paths is cheap, and only the selected paper's lines are highlighted via a class. Interaction: pointer or focus on a star lights its references inward and citers outward, and writes a caption (title, authors, year, field, resonance) into an `aria-live` region at the lower start corner; a "Find a paper" box dims non-matching stars live using `searchArchive` (client-safe) and is also a real GET form to `/rmh-research/archive?q=` (works without script). Every star is a link (`/rmh-research/paper/$id`), reachable in field then year order with Tab; arrow keys move between neighbours in the same sector. The 12 sector labels are links to `/fields/$id`.
- **Motion and still path.** Arrival: stars appear ring by ring from 2011 outward over 2.4 seconds (CSS `animation-delay: calc(var(--y) * 120ms)` on opacity and a 6px scale, no JS), one time; the sky rotates one fifth of a turn across the page scroll (`animation-timeline: scroll(root)` on a wrapping `<g>`, with a `@supports not` fallback of no rotation); no loop at rest. The still path draws the final sky without arrival or rotation. The sparkwords in the essay are static SVG.
- **Assets.** None external. Instrument Serif (OFL-1.1, Fontsource). Record row: "star-sky layout generated in `lib/rmh-research/sky.ts`".
- **Must keep.** The name, the motto, the search form to the archive, the top-papers list (now the first five lines of the essay: title, resonance as sparkword bars), the fellows (top of the r-index ranking, links to authors), links to every section and both reports, the fields list (the sector labels), the live archive numbers (papers, authors, fields, citations: spelled inside sentences with the figure in bold), and the seal near the end ("sealed in the archive" line). Every number from `ARCHIVE_STATS` and `AUTHOR_RANKING`.
- **Responsive.** At 390px the sky is 100vw square under the title; sector labels reduce to codes; tap selects a star and the caption shows with an "Open paper" link (44px). The essay is one column.
- **Reference.** Andreas Cellarius, *Harmonia Macrocosmica* (1660, Rijksmuseum copy, https://www.rijksmuseum.nl): took radial star-chart composition with sector labels on the rim and the title living in the corner. Left the engraved figures and pictures. NASA Eyes on the Solar System (https://eyes.nasa.gov): took highlight-on-focus of orbits with one active object and a calm dark UI. Left its UI and data. Connected Papers (https://www.connectedpapers.com): took neighbourhood-of-a-paper as the unit of exploration. Left the force-layout graph and its pricing design.
- **Cost.** About 166 + 400 SVG elements, under 60 KB of markup (compressed 12 KB), about 5 KB script for hover and caption, 1 font (2 files, 30 KB). Frame time: hover only toggles classes; no rAF loop.

### 4.2 Archive, `/rmh-research/archive`

- **Concept.** A library's card catalogue drawer: you flip through typed cards, and the drawer's guide cards are the filters.
- **Layout grammar.** Ledger and table first (a working tool, no scenes): a sticky query rail at the inline start, a drawer of cards at the inline end.
- **Palette** (`archive`): ground `#e6eadf` (sage ledger), card `#c9d6c2` is only the guide tab fill, cards themselves `#f4f6ee`; ink `#16221b` (13.45:1; 10.86:1 on the tab fill), mute `#4a5a4f` (6.00:1), accent `#9a3412` (5.98:1) for the selected sort and the match highlight (which is also underlined and bold, never colour alone).
- **Typography.** Courier Prime. Card title 20/1.35 bold; catalogue line 14/1.5; guide tabs 13px uppercase bold with 0.06em tracking; the page title is a typed line "SEARCH THE ARCHIVE" at 40px with a blinking-free block cursor (static) after it.
- **Signature element.** The drawer. Each result is a catalogue card (CSS: 3:5 landscape ratio, 1px rule, a punched rod hole 14px circle at the inline start bottom centre drawn with a radial-gradient, a typed top line `AUTHOR. Year.`, title on the second line with hanging indent, call number "PHYS 2019-047" derived from field code, year and the paper's index in its year). The filters are guide cards: twelve staggered tabs (`a` links with `aria-current`, 44px tall, staggered by `translate` in four positions like real divider tabs) across the top of the drawer; the sort and year range sit on the rail. A year histogram (`papersPerYear` for the current result set, 16 tiny bars drawn in `<svg>`) is the rail's ruler, and clicking a bar sets the year in the URL. The drawer's depth appears as a stack: the next three cards peek out below the first by 4px offsets with `box-shadow`, built with CSS only. Pagination is "Drawer 1 of 7" with prev/next and numbered links.
- **Motion and still path.** Changing a filter navigates (URL state, server rendered); the new set of cards "flicks" in with a 160ms staggered CSS clip animation of the first ten cards only. Still path: no flick, cards are simply there. No loop.
- **Assets.** Courier Prime. None else.
- **Must keep.** `parseArchiveSearch` URL state (q, field, sort, page, year), server rendering, plain GET forms before hydration, filters as real links with `aria-current`, result count, report entries linking out to the report pages, the empty state (as an empty drawer: "No cards match. Try fewer words."), pagination, keyboard order. All of `searchArchive`, `paginate`, `pageWindow`.
- **Responsive.** At 390px the rail becomes a top disclosure "Filter the drawer" (button, 44px) and tabs become a horizontally scrolling strip (`overflow-x: auto`, `scroll-snap`), cards full width; call number moves under the title.
- **Reference.** Library of Congress card catalog (https://www.loc.gov, photographs of the Main Reading Room catalog): took the proportions (3x5 inch card), hanging indent, typed call number, the rod hole and the divider tabs. Left the photographs. Google Scholar results (https://scholar.google.com): took the cognitive order of each result (title, authors line, venue, snippet, actions). Left everything visual. A bibliographic OPAC like Harvard HOLLIS (https://hollis.harvard.edu): took facets on the rail. Left its layout.
- **Cost.** No new JS beyond the existing; one CSS file about 6 KB; Courier Prime 40 KB.

### 4.3 Paper, `/rmh-research/paper/$paperId` (166 instances)

- **Concept.** A journal article printed with its own citation river running down the margin.
- **Layout grammar.** Editorial long-read with a three-track grid (Tufte-like): reading column 38rem, marginalia track 14rem, and a full-width "river" band between the abstract and the references.
- **Palette** (`paper`): ground `#fcfcfa`, ink `#101827` (17.30:1), mute `#4b5563` (7.36:1), accent = the field's deep colour (`palette.ts`, 12 values; each at least 5.8:1 on the ground, for example mathematics `#1d4ed8` 6.5, physics `#5b32c4` 7.6, astronomy `#3040b0` 8.2). White on a deep accent is at least 5.9:1 (button, chips).
- **Typography.** Crimson Pro. Title 56/1.02 weight 600 at 1280, 36 at 390; abstract at 22/1.5 italic; body 19/1.6; marginal notes 14/1.4 in Crimson Pro small caps for labels; numbers in DM Mono 12. No drop cap, no cartouche.
- **Signature element.** The citation river: a Sankey-style SVG built from `resonanceOf(id)` and `citedBy(id)`. Left stream = all citing papers (width = count); it splits at three gates, drawn as labelled vertical rules: "Independent" (shares no author), "Live" (cited in turn, or in the grace years), "Carried" (from another field, weight 2). Each remaining stream ends at a bar whose length is the paper's resonance, the number the r-index counts. The streams are ribbons coloured by field of the citing paper (12 greys-to-accent steps: only the paper's own field gets the accent, others get ink at 25/45/70% so the picture does not need a legend of 12 colours) and each ribbon has a hatch pattern in addition for removed streams (state not by colour). Hover or focus a ribbon: marginal note names the citing paper and why it was cut ("same author: Okafor"); the ribbon list below the figure is a real `<table>` of citing papers with the verdict column (for screen readers, and always complete). Built in React with hand-computed cubic paths (no d3 dependency), data from `catalog.ts` (`classifyCitation`).
- **Motion and still path.** The river fills left to right as it enters the viewport (stroke-dashoffset, one pass, 900ms, IntersectionObserver, not scroll-pinned any more). Still path: complete.
- **Assets.** Crimson Pro; ColorBrewer Paired (Apache-2.0) for the 12 accents. Record rows in the colophon and `CREDITS.md`.
- **Must keep.** Crumbs, title, byline (authors link to `/authors/$id`; `byline` for institutional papers), venue, year, field, kind, abstract and keywords (links to archive search), the citation block (reference and BibTeX, each copyable with the live region), who cites it, what it cites, related work; for `kind: 'report'` entries the abstract plus a link to the report page; `head()` and OG (`og.research.$kind.$id`). Resonance numbers from `resonanceOf`.
- **Instances vary by data.** Accent hue by field. The river's shape is the paper's own: a paper with no citations shows a single stub and the sentence "Nobody has cited this yet"; carried-heavy papers show a wide third gate and a pennant "crossed fields". The running head carries the folio number `pp. <index in year>`. Papers by an institutional byline (reports) show an ink band instead of author names. The margin track holds one note per keyword that is also an archive filter. Layout variant: papers with more than 12 references switch the reference list to two columns at 1280.
- **Reference.** Distill.pub (https://distill.pub): took the figure-as-argument and the margin track; left everything else. *Nature* print article layout (https://www.nature.com, open the PDF of an Article): took the rhythm of a title in heavy serif over an italic standfirst and small-caps section labels; left its typography and colours. Minard's 1869 map of Napoleon's march (Wikimedia Commons, public domain): took the single band whose width is the quantity, narrowing as it goes. Left the map.
- **Cost.** One SVG of about 60 elements; no canvas; about 4 KB script; Crimson Pro roman and italic about 70 KB, preloaded only on these routes.

### 4.4 Authors, `/rmh-research/authors`

- **Concept.** Every author's h and r drawn as one line between two numbers, so you can see who gains when self-citation is discounted.
- **Layout grammar.** Poster plus slopegraph: a giant ranking numeral column and a two-axis slope chart with a roll of names.
- **Palette** (`authors`): ground `#f4d21f` (signal yellow), ink `#111111` (12.67:1), highlighted rows ground `#ffe45c` (ink 14.84:1), inverted band `#111111` with `#f4d21f` text (12.67:1). Lines: black 2px, with a solid line for r > h, a dashed line for r < h and a dotted line for equal (the encoding is not colour).
- **Typography.** Big Shoulders Display, 900, uppercase. Page title "WHO MATTERS" at 18vw (up to 280px), tracking -0.01em, line height 0.82, cropped by the viewport's inline end. Names in the roll 28px; numbers DM Mono 14.
- **Signature element.** The slopegraph: two vertical axes, h on the left and r on the right (scale 0 to the maximum from `AUTHOR_RANKING`, shared), one line per author (about 60 lines), each labelled at both ends with the name on the right axis and the number on the left. Overlapping labels are staggered by a simple label-nudge pass (pure function, 30 lines). A field filter (the existing `aria-pressed` buttons, URL state) greys all other lines to 12% ink and bolds the chosen field's. A sort control (r, h, papers: existing `AUTHOR_SORTS`) reorders the roll beside the graph. A hovered or focused name highlights its line and shows "r 6, h 9: 3 below h" in a pinned caption. Built in SVG, server rendered; the roll is the accessible list (every row a link to `/authors/$id`, with h, r, papers, lab).
- **Motion and still path.** On load the lines draw from the h axis to the r axis (stroke-dashoffset, 700ms, once, staggered by rank). Under reduced motion they are drawn. No loop.
- **Assets.** Big Shoulders Display (OFL-1.1). None else.
- **Must keep.** The ranking with h, r, papers and lab; field filter and sort in the URL via `validateSearch`; links to author pages; the explanation line pointing to `/r-index`; on phones a row is name plus h and r.
- **Responsive.** At 390px the slopegraph is replaced by the ranked roll alone with a tiny inline slope glyph (24x16 SVG) at the row's end; title at 22vw.
- **Reference.** Josef Müller-Brockmann, *der Film* and the Beethoven poster (Zurich Tonhalle, 1955; https://www.moma.org holds copies): took a single flat colour field with huge type and a strict grid. Left the specific compositions. Edward Tufte's slopegraph (Beautiful Evidence): took the encoding and label stagger. Left his examples. Our World in Data's ranked slope charts (https://ourworldindata.org/charts): took label placement at line ends. Left the Grapher UI.
- **Cost.** About 60 paths, 130 text nodes; script about 3 KB; font about 35 KB.

### 4.5 Author, `/rmh-research/authors/$authorId` (about 60)

- **Concept.** A trading card for a researcher's body of work, with their r-core drawn as a square of tiles.
- **Layout grammar.** Split screen: a sticky tall nameplate card at the inline start (36% wide), a scrolling dossier at the inline end.
- **Palette** (`author`): ground `#2a3550` (slate), ink `#f2efe6` (10.60:1), mute `#b9c3dd` (6.91:1), gold for the core `#ffcf5c` (8.32:1). The nameplate card takes the author's accent: one of 12 hue steps from a hash of the id (stable), always paired with a text colour chosen to hold 4.5:1 (computed in `palette.ts` at build via the same contrast helper as `lib/themes`).
- **Typography.** Syne 800 for the name at 11vw down to 56px, set as a vertical-rhythm stack (given name over family name, family name outlined with `-webkit-text-stroke` 2px and transparent fill, still 4.5:1 via solid stroke colour on ground). Role, lab and "since" in DM Mono 13. Section labels Syne 600 14px uppercase.
- **Signature element.** The r-core tiles: an SVG waffle where each paper is a column (papers sorted by resonance, from `papersByAuthor`), and each column is built of one tile per unit of resonance (tiles outlined, carried citations drawn as double-height tiles with a diagonal line, so weight is not colour alone). An r by r square outline is drawn over the first r columns from the baseline; tiles inside the square fill in the gold, outside in muted slate; the square's side is the author's r, and a caption on the square reads "r = 6: six papers with resonance at least 6". A second, smaller waffle (raw citations, h-square) sits beside it so r and h can be compared at a glance. Papers link to their pages; focus on a column prints its title in the caption. Built in SVG from `rCore`, `resonanceOf`, `authorMetrics`.
- **Motion and still path.** Tiles settle column by column (translateY from -12px, 18ms stagger, once per view); under reduced motion everything sits. The nameplate card tilts to the pointer by 3 degrees max (CSS custom properties from a pointermove handler, only when a fine pointer is present; off for still).
- **Assets.** Syne. None else. Record: "waffle layout generated by `lib/rmh-research/waffle.ts`".
- **Must keep.** Name, role, lab, home field, since; metrics (papers, citations, h, r, resonance totals); r-core papers list; newest first list; co-authors (links); links to papers; OG card. Everything in `AuthorPage` and `authorMetrics`.
- **Instances vary by data.** Accent hue from the id hash. The monogram (initials, 38vw, 4% ink behind the dossier) differs. Authors with r at least 5 get the "core" in gold and a laurel line "In the r-core"; authors with r below 3 get a narrow waffle that is left-aligned and a sentence that says what would raise it. Authors whose r is greater than h show a marker "gains under r"; r lower than h "loses under r". Home field sets the small field glyph beside the name.
- **Reference.** Topps baseball cards, 1952 series (Smithsonian National Museum of American History holds examples, https://americanhistory.si.edu): took the nameplate-as-object and one-line stat footer. Left the photography. Durfee-square diagram on the h-index Wikipedia page (https://en.wikipedia.org/wiki/H-index): took the square-in-a-bar-chart construction. Left the figure. Football Manager player profile screens (Interface In Game, https://interfaceingame.com): took the sticky identity column beside scrolling detail. Left everything visual.
- **Cost.** SVG of at most 200 rects; script about 3 KB; Syne about 30 KB.

### 4.6 Fields, `/rmh-research/fields`

- **Concept.** The sciences as a map of land: each field a plot whose area is the number of papers.
- **Layout grammar.** Map-first treemap, four division continents with the field plots inside.
- **Palette** (`fields`): ground `#e7e3f4` (lilac), ink `#1a1530` (13.98:1), mute `#4a4468` (7.20:1); division tile fills from ColorBrewer Set2 darkened to at least 4.5:1 against white: formal `#4b3fa0` (white 8.34:1), physical `#0e6b8a`, life `#17703a`, human `#a4470a`; field plots are lighter tints of their division with ink text (for example `#9fd8c0` with ink 11.74:1).
- **Typography.** Bricolage Grotesque with the width axis: field names at 12-18vw tile-fit using `wdth` 75 to 100 and `opsz` 96, 700; counts in DM Mono. Page title "Twelve fields" at 12vw, `wdth` 75 so it is a tall narrow banner.
- **Signature element.** The squarified treemap: 12 plots grouped under 4 division rectangles, areas from `FIELD_STATS[].papers`, computed in `lib/rmh-research/treemap.ts` (a pure squarify function with a unit test, no dependency). Each plot is a link to `/fields/$id`, shows code (`MATH`), name, paper count, and a miniature sparkline of its papers per year. Hover or focus raises the plot (2px outline plus a hatch overlay, not colour alone) and shows its top paper in the caption strip below. Below the map the complete list of fields as rows on rules is kept (and is the accessible equivalent), grouped by division with each division's blurb.
- **Motion and still path.** The treemap tiles grow in from their division's corner (scale 0.9 to 1, 400ms, once). Still path: tiles are set.
- **Assets.** Bricolage Grotesque; ColorBrewer Set2 for hue (Apache-2.0).
- **Must keep.** All 12 fields, the 4 divisions with their names and blurbs, links, counts, the list as a no-motion equivalent.
- **Responsive.** At 390px the treemap becomes a single column of full-width plots whose heights are proportional to papers (min 88px, 44px target satisfied), then the list.
- **Reference.** Martin Wattenberg's SmartMoney Map of the Market (1998, https://www.bewitched.com/marketmap.html): took the squarified treemap with area as quantity and colour as group. Left the stock data and colours. Ben Shneiderman's treemaps (https://www.cs.umd.edu/hcil/treemap-history/): took the algorithmic idea. Mendeleev's periodic table (public domain): took the idea of a chart you can read as both a map and a list.
- **Cost.** 16 rects and 12 sparklines, under 10 KB script including squarify; font about 60 KB.

### 4.7 Field, `/rmh-research/fields/$fieldId` (12)

- **Concept.** A core sample of one field: a horizontal strip of years you read like a drill core.
- **Layout grammar.** Horizontal scroller (native `overflow-x` with `scroll-snap`, a focusable region labelled by the field) with a fixed title at the inline start.
- **Palette** (`field`): ground = the field's saturated mid tone, ink `#0e0e0e`. Ratios (ink on ground): mathematics `#a9c4f5` 10.9, computer science `#9fd8e8` 12.4, engineering `#e8c27a` 11.4, physics `#c3b1f0` 10.0, chemistry `#f0a8c4` 10.2, astronomy `#8fa0e8` 7.7, earth `#c8d28a` 12.0, biology `#8fd6a0` 11.3, medicine `#f0a09a` 9.4, neuroscience `#f2b27a` 10.5, psychology `#e6a3e0` 9.8, social sciences `#a3d9c7` 12.2. Deep accents (white text on them at least 5.9:1): `#1d4ed8 #0e6b8a #8a5a00 #5b32c4 #b0245f #3040b0 #566b00 #17703a #b3261e #a4470a #9a2e8e #0f6a52`. Text sits only in ink; deep accents are fills.
- **Typography.** Alfa Slab One for the title (18vw clamp, uppercase) and the year labels (28px); body Spectral; counts DM Mono.
- **Signature element.** The core: a strip 16 columns wide (2011 to 2026, 180px each) divided into strata. Each column is a vertical stack of one block per paper that year (height from resonance, so thick strata are influential years), the block filled with the division's texture (formal: graph-paper grid; physical: contour lines; life: voronoi cells; human: dot matrix, all as SVG `<pattern>` we draw, no downloads). Blocks are links to the papers. Arcs above the strip connect papers to the papers they cite in the same field (thin black curves; cross-field citations leave the top edge as arrows labelled with the other field's code from `fieldExchange`). A year ruler along the bottom is sticky; a minimap along the top is the whole core in 120px. People of the field ranked by r and the exchange table follow in a normal vertical section after the strip.
- **Motion and still path.** The strip scrolls natively; vertical wheel is not hijacked (the region takes horizontal scroll or Shift+wheel and keyboard arrows; a visible "Scroll along the years" hint with prev/next buttons, 44px). Blocks drop in as columns enter view (CSS `animation-timeline: view(inline)`; fallback: none). Still path: no animation.
- **Assets.** Alfa Slab One; patterns drawn in SVG; ColorBrewer values.
- **Must keep.** Field numbers (papers, authors, citations, h and r), papers per year chart (it is the strip), most resonant papers, people ranked by r, exchange table, every paper listed (the list below the strip), `head()` meta.
- **Instances vary by data.** Ground and deep accent by field; texture by division; strip density by that field's papers per year; the title is the field name in Alfa Slab (long names like "Economics & Social Science" shrink with `clamp` and wrap); fields with fewer papers show wider empty strata and a note "quiet years".
- **Reference.** Warming stripes by Ed Hawkins (https://showyourstripes.info): took the idea that one coloured strip per year makes a whole history legible at once. Left the colours and images. USGS stratigraphic column conventions (https://pubs.usgs.gov): took textures standing for materials. Left their symbols. Timeline scrollers on Hoverstat.es (https://hoverstat.es): took the confidence of a deliberate horizontal read. Left their sites.
- **Cost.** At most 40 blocks per field, about 150 SVG nodes, no script beyond scroll hint; Alfa 25 KB.

### 4.8 Cabinet, `/rmh-research/cabinet`

- **Concept.** An apothecary cabinet of twelve brass-labelled drawers, one per field.
- **Layout grammar.** Card deck: a 4x3 wall of drawer fronts; the drawer you focus pulls out.
- **Palette** (`cabinet`): ground `#1d130d` (walnut), ink `#f1e6cf` (14.73:1), brass `#d9b866` (9.55:1), mute `#b8a581` (7.59:1). Brass label plates are `#d9b866` with ink `#1d130d` (9.55:1).
- **Typography.** Forum 400. Title "The Cabinet" at 10vw capitals with 0.12em tracking; drawer labels 20px capitals in the brass plate; numerals in roman via the existing `roman()`.
- **Signature element.** The drawer wall: CSS 3D (`perspective: 1400px`) with 12 drawers, each a `<a>` to `/cabinet/$id`. On hover, focus or the first tap, the drawer's front translates `translateZ(60px)` and a card slides from within showing the field's engraved plate thumbnail (`FieldPlate`, already SVG); the other drawers dim 40% (and keep a visible outline). The wood is a CC0 Poly Haven dark wood colour map (1k) on the drawer fronts with a procedural brass pull (radial-gradient). The four divisions are four rows with brass strap hardware spanning them. Keep the doors: on first arrival (not on repeat visits, remembered in `sessionStorage`) the two doors swing open once over 1.2s on page load (CSS only), replacing the scroll-pinned doors.
- **Motion and still path.** Doors once, drawers on hover; both removed under still, which shows an open cabinet with drawers shut. No loop.
- **Assets.** Poly Haven `dark_wood` colour map (CC0, `ship`), converted to WebP 1024px; Forum (OFL-1.1). Record: `public/rmh-research/CREDITS.md`: "wood-dark.webp: Poly Haven, dark_wood, CC0, resized and re-encoded".
- **Must keep.** Twelve drawers and links, plate numbers, division grouping, inscription text, the intro copy, `head()` for the section.
- **Reference.** Ole Worm's cabinet of curiosities, *Museum Wormianum* (1655 frontispiece; public domain via Wikimedia Commons): took the idea of a wall of compartments each holding one kind of thing. Left the engraving. Wellcome Collection's apothecary drawers displays (https://wellcomecollection.org): took the hardware proportions: brass label plates on small drawer fronts. Left their photography. Interface In Game inventory screens (https://interfaceingame.com): took the highlight-and-dim selection model.
- **Cost.** 12 elements, one wood texture 90 KB, no script except the first-visit flag (under 1 KB).

### 4.9 Plate, `/rmh-research/cabinet/$fieldId` (12)

- **Concept.** A single engraved plate laid on a bone-paper sheet, with numbered callouts you can read like a museum label.
- **Layout grammar.** Specimen sheet / museum object page: the plate is the page, centred on the sheet with a plate mark (embossed rectangle) and a legend table in the margin.
- **Palette** (`plate`): sheet `#efe6d2` (bone), ink `#1b1410` (14.66:1), mute `#5a4a38` (6.85:1), engraver's red for callout numbers `#7a1f1f` (8.28:1). The plate's own ink varies by field among six iron-gall tints (all at least 7:1 on the sheet).
- **Typography.** Libre Caslon Display. Title "Plate IV: Astronomy & Space" at 5vw with italic field name; legend at 15/1.5 Spectral; callout numbers in Caslon italics at 18.
- **Signature element.** The plate under a loupe: the existing `FieldPlate` SVG, enlarged to 70vh, with its figures numbered with leader lines (hand-placed anchors in `plates.tsx` data, one per figure from `usePlateFigures`). Hovering a legend entry draws its figure heavier and fades the rest; a "Loupe" toggle (button, `aria-pressed`) shows a 2.2x magnifying circle that follows the pointer (CSS `clip-path: circle()` over a scaled duplicate `<use>`), off by default and unavailable on touch (tap a callout instead). The paper's texture is the ambientCG paper map on the sheet, and the plate mark is a double `box-shadow` inset. Specimens (top papers) sit under the sheet as a catalogue strip.
- **Motion and still path.** The plate is engraved line by line as it enters (the existing `.sc-draw` reading `--p`, but driven by one IntersectionObserver-timed CSS transition of 1.8s, not a pinned scroll); still path shows the finished plate.
- **Assets.** Libre Caslon Display (OFL-1.1); ambientCG paper colour map (CC0, `ship`), WebP 1024; the engraved plates are in-house, rows in the record.
- **Must keep.** Plate number, field code, figures list with what each draws, caption, specimens (top 3 papers), previous and next plates, crumbs, `head()` meta.
- **Instances vary by data.** Field-specific plate artwork, ink tint, callout count (the number of figures), plate numeral, and the legend is ordered by the figure order of the field.
- **Reference.** Ernst Haeckel, *Kunstformen der Natur* (1904; public domain, Wikimedia Commons or Biodiversity Heritage Library): took symmetric plate-on-sheet composition and a numbered legend. Left the creatures. Diderot and d'Alembert, *Encyclopedie* plates (1751 to 1772; public domain): took the callout letters and leader lines. Left the engravings. The Met's Open Access prints (https://www.metmuseum.org/art/collection): took how an object page frames a plate with its measurements. Left the images.
- **Cost.** One SVG as today; loupe is 1.5 KB script; paper map 60 KB.

### 4.10 r-index, `/rmh-research/r-index`

- **Concept.** A sieving machine: citations fall through three gates and what is left is the paper's resonance.
- **Layout grammar.** Sticky chart beside scrolling text (scrollytelling, The Pudding style), with the reader's own choice of paper.
- **Palette** (`rindex`): ground `#0f4c81` (cyanotype blue), ink `#ffffff` (8.86:1), mute `#bcd7ee` (5.94:1), accent `#ffd166` (6.14:1) for the passed citations; rejected citations are drawn as white outlines with an X (shape, not colour). Panel for dense tables `#0b3a64` (white 11.4:1).
- **Typography.** Martian Mono, uppercase labels `wdth` 112, headings 40/1.1 at `wght` 700; body Spectral 18 in white. The definition of the r-index is set as a formula block in Martian Mono 24px.
- **Signature element.** The sieve: a canvas (DPR cap 2) with the chosen paper's citing papers as small dots falling under gravity into a three-gate funnel (a Galton-board-style peg field drawn as three horizontal slits). Gate 1 removes dots whose citing paper shares an author; gate 2 removes dots from papers nobody cited (unless within the grace years); gate 3 doubles dots from another field (a dot passes and splits in two). Each dot carries a citing paper from `citedBy()` and the classification from `classifyCitation`, so what falls is real. The reader changes the example paper with a combobox (the 12 most-cited papers plus search) and the author example with a second one; the count tallies at the bottom, matching the paper's page. The text steps (the problem, the three rules, the cut, the definition, h against r, FAQ) scroll beside it and set the sieve's state with `data-step`. A deterministic physics (fixed-step, seeded) means the same paper always lands the same way; 166 papers at most 60 dots each.
- **Motion and still path.** The dots fall only while the chart is on screen and the tab visible; the loop stops 1s after settling (`raf-loop-allowlist` stop condition). Still path: an SVG diagram of the final state is rendered by the server (a Sankey with three gates, with counts), and the canvas is not mounted; the combobox still works and re-renders the SVG.
- **Assets.** Martian Mono (OFL-1.1). None else.
- **Must keep.** Every explanation (the problem, the sifting, the cut, the definition, h against r over the archive, the questions), numbers from `catalog.ts` and rules from `r-index.ts` (`GRACE_YEARS`, `CARRIED_WEIGHT`), the example chosen from the catalogue at module load, never by id.
- **Reference.** Galton board (Sir Francis Galton, *Natural Inheritance* 1889; public domain figure on Wikimedia Commons): took the falling-particle metaphor. Left the figure. Anna Atkins, *Photographs of British Algae: Cyanotype Impressions* (1843; the New York Public Library holds digitised copies, public domain, https://digitalcollections.nypl.org): took the exact cyanotype blue and white linework as a palette for a scientific drawing. Left the plates. The Pudding (https://pudding.cool): took scroll-driven state of a sticky figure.
- **Cost.** Canvas module about 6 KB gz, lazy chunk; at most 60 dots; stops idle; weak devices (`lib/low-end.ts`) get the SVG.

### 4.11 Academy, `/rmh-research/academy`

- **Concept.** The institute as a felled tree: one ring per year, thick where the archive grew.
- **Layout grammar.** Timeline as a radial cross-section, sticky at the inline start with era text scrolling at the inline end, then a ledger of years.
- **Palette** (`academy`): ground `#4a1420` (wine), ink `#f5e9d6` (12.40:1), gilt `#e2c27a` (8.66:1), mute `#d9bfc0` (8.61:1). Ring fills use the four division colours lightened until each is at least 3:1 against the ground (graphics need 3:1) and are told apart by ring-segment hatch as well.
- **Typography.** Young Serif. Title "An academy, ring by ring" at 8vw; era names 44px; years in Young Serif at 22px set along the rings with `textPath`. Body Spectral 18.
- **Signature element.** The cross-section: an SVG of 16 concentric rings (2011 at the pith, 2026 at the bark), ring thickness = papers that year from `chronicle()`, each ring split into arc segments per division, outlined with a gentle wobble (radius perturbed by 1D simplex-like noise seeded by the year, so it looks grown, not drawn). Radial cracks mark "fields opened" (a crack line labelled with the field code), a small notch marks each appointment year. Scroll advances an "inspected ring": the era text steps (`eras()`) highlight their ring range and write the year's figures (papers, appointments, fields opened, crossings, the most resonant paper) into a caption. Click or focus a ring to read it. Built in SVG, ring reveal by CSS `animation-timeline: view()` with a GSAP ScrollTrigger fallback already in the motion folder; the annals table (every year) remains below.
- **Motion and still path.** Rings are drawn from the pith outward as the section enters (stroke-dashoffset per ring); the inspected-ring stepping follows scroll. Still path: all rings drawn, all era sections listed, no stepping.
- **Assets.** Young Serif; none external. Record row: "ring geometry generated by `lib/rmh-research/rings.ts`".
- **Must keep.** Charter text, history year by year from `history.ts`, the era steps, the annals table, the figures, the opening year of the first appointment.
- **Reference.** Dendrochronology cross-sections (Laboratory of Tree-Ring Research, University of Arizona, https://ltrr.arizona.edu, photographs not used): took rings as a time axis with width as growth. Left their images. Charles and Ray Eames, *A Computer Perspective* timeline wall (1971; IBM, held by the Library of Congress): took the idea of a chronology as a physical wall with era captions. Left the artefacts. Warming stripes (https://showyourstripes.info): took year-per-unit legibility.
- **Cost.** One SVG of about 100 paths (16 rings x segments), about 5 KB script; font 30 KB.

### 4.12 Methods, `/rmh-research/methods`

- **Concept.** The routing slip a manuscript carries: five stamps, two signatures, one wax seal.
- **Layout grammar.** A document (skeuomorphic form), a tall carbon-copy sheet centred over a pink desk, with a checklist form for the rules.
- **Palette** (`methods`): ground `#f6d8d6` (carbon pink), ink `#1b1f3b` (12.03:1), mute `#5b2a3a` (8.55:1), stamp red `#a3121f` (5.90:1; white on it 7.88:1), form lines `#1b1f3b` at 40% for decoration only (the fields carry a 3:1 border `#6b5360`).
- **Typography.** Saira Stencil One for stamps and the title ("ROUTING SLIP" at 9vw); field labels Spectral small caps 13px; the filled-in values in Spectral italic 18; checks in Spectral 17.
- **Signature element.** The stamped slip: five stamp boxes (Submission, The answer to review, Admission, The seal, The measure) in a vertical sequence, each a labelled form block. As the slip scrolls, each stamp presses in: an SVG rubber-stamp (stencil text in a double ring, slight rotation by id, 85% opacity with a fine grain mask from `feTurbulence`) scales 1.35 to 1 with 120ms ease and a 4px offset shadow collapse; the referee signature is an SVG path drawn by stroke-dashoffset; at admission the wax seal presses (reuses the seal SVG). The rules the catalogue keeps (the same ones `catalog.test.ts` enforces) are a checklist with check marks drawn on after each stamp. The measure leads to a button to `/r-index`.
- **Motion and still path.** Each stamp presses once as it enters the viewport (IntersectionObserver); a visible Replay button (44px, text) replays all. Still path: all stamps pressed, signature complete.
- **Assets.** Saira Stencil One; none external.
- **Must keep.** The five stages and their copy, the review by two referees from outside the field, the checks, the measure, the link to `/r-index`.
- **Reference.** *Papers, Please* by Lucas Pope (2013, game; https://papersplea.se): took the satisfaction of a stamp landing as the only motion and the form as the interface. Left every asset and sound. NCR carbon-copy business forms (any scanned example on Wikimedia Commons): took the pink and the offset ruled fields. Left the images. UK Post Office registered-mail slips (Postal Museum, https://www.postalmuseum.org): took the stamp placement and rows of boxes. Left the photographs.
- **Cost.** About 12 SVG elements and one filter (cap `feTurbulence` baseFrequency, applied to stamps only); script 1.5 KB; font 30 KB.

### 4.13 Colophon, `/rmh-research/colophon`

- **Concept.** A type specimen sheet of the institute's own faces, with registration marks, that tells you exactly how the pages are made.
- **Layout grammar.** Swiss specimen sheet: a hard 12-column grid with visible columns marks, giant glyphs, and a table of every face, palette and tool.
- **Palette** (`colophon`): ground `#ffffff`, ink `#0a0a0a` (19.80:1), mute `#595959` (7.00:1), overprint orange `#ff5a1f` used only for registration marks and large shapes (3.12:1 on white, graphics only; text on it is ink 6.35:1).
- **Typography.** Anybody (width axis 50 to 150). The title "COLOPHON" is animated between wdth 50 and 150 on pointer position (the reader's cursor moves along the axis) and fixed at 100 for still. Specimens of every site face (Playfair Display, Spectral, and each page face in the table: Instrument Serif, Courier Prime, Crimson Pro, Big Shoulders Display, Syne, Bricolage Grotesque, Alfa Slab One, Forum, Libre Caslon Display, Martian Mono, Young Serif, Saira Stencil One, Anybody, Gloock, Anton, Special Elite, Chakra Petch) are loaded on demand when their row scrolls into view (this is the one page that fetches them all, lazily, subsetting to the glyphs of the sample line). Samples 64px.
- **Signature element.** The axis specimen plus the "room key": a 16-row table, one row per page of the site: the page's swatch (ground, ink, accent with ratios), its face with a live glyph sample, its signature element in a sentence, and the licence of every asset it uses. Registration marks (crosshair circles) and colour bars sit in the margin; the orange overprint offsets 3px on hover as a misregistration, which is a non-colour state. The ornament vocabulary (`ornament.tsx`) is shown as specimens here. This page also carries the credits: ColorBrewer, Poly Haven, ambientCG, Fluent UI Emoji, Fontsource and every font licence (the in-page copy of the CREDITS record).
- **Motion and still path.** Pointer-driven wdth only on pointer devices, throttled to rAF while the pointer moves, and none at rest; still path fixed at 100.
- **Assets.** Anybody (OFL-1.1); samples from the faces above.
- **Must keep.** The two original faces and their specimens, the palette with names, the ornament vocabulary, "what moves and why", and the credits.
- **Reference.** Fonts In Use (https://fontsinuse.com): took how a specimen is set beside its use and its credit line. Left their archive. Axis-Praxis variable font playground (https://www.axis-praxis.org): took the axis-follows-pointer idea. Left its UI. Wim Crouwel's *Vormgevers* poster grid (Stedelijk Museum, 1968, https://www.stedelijk.nl): took the exposed grid. Left the type.
- **Cost.** Lazy font loads only when rows enter view (about 15 faces x 30 KB, none before then); script 2 KB.

### 4.14 Psychology, `/rmh-research/psychology`

- **Concept.** A deck of case cards, each an experiment that shaped how the site behaves, on a Rorschach card.
- **Layout grammar.** Card deck: a draggable stack at 1280 (fan on the left, current card large at the right), a plain list of cards below.
- **Palette** (`psych`): ground `#e9e9e4`, ink `#111111` (15.50:1), mute `#444444` (8.00:1), coral `#b23a1a` for the "applied here" tags (4.91:1; white on it 5.98:1), blot `#111111`. Each card back takes a colour keyed to the topic: all verified for ink at least 7:1.
- **Typography.** Gloock for the title ("What we know about you" style: kept from the old copy) at 10vw and for card headings at 40px; body Spectral; "applied here" tags Spectral small caps.
- **Signature element.** The inkblot: an SVG filter blob (a `feTurbulence` field thresholded with `feComponentTransfer` and mirrored across the vertical axis with `<use transform="scale(-1,1)">`) seeded per card, so each card's blot is its own. The cards are the existing findings (each names a published finding, the people, where the site applies it, and what it deliberately does not do), with portraits cut out over the blot as the card's face (existing `public/images/psychology/*.webp`; initials where no free portrait exists). Hover or focus fans the deck; arrow keys move through it; the card's back lists "Where we apply it" and "What we do not do" in two columns.
- **Motion and still path.** Cards shuffle and settle (translate/rotate over 300ms, once on view); the blot seed morphs for 600ms on card change. Still path: list of cards in order with blots static.
- **Assets.** Gloock; portraits unchanged with their `CREDIT_CHANGES`; blots in-house.
- **Must keep.** Everything: it is real. All findings, people, portraits with licence credit, the site-application and the "does not do" statements, strings in the `psychology` namespace under the same keys, credits.
- **Reference.** Hermann Rorschach, *Psychodiagnostik* (1921; plates public domain, Wikimedia Commons): took the mirrored blot as a form, generated not copied. Left the plates. Penguin Books' 1935 paperback covers (https://www.penguin.co.uk/about-us/our-history): took bold flat bands and one distinct face. Left the layout. Interface In Game card-collection screens (https://interfaceingame.com): took the fan-and-focus.
- **Cost.** One SVG filter per visible card (limit 6 mounted); script 3 KB; font 25 KB.

### 4.15 Report: feature leak, `/rmh-research/reports/feature-leak`

- **Concept.** The evidence board: five facts, a ship-date ledger and nine engineers, pinned to cork and tied with red string.
- **Layout grammar.** Evidence board: free-pinned notes on a large field with connecting lines (poster plus map), and a gantt-style ledger.
- **Palette** (`leak`): cork ground `#b98b5a` (ink `#1a1410` on it 6.00:1, so text never sits on bare cork), paper notes `#f7f2e4` (ink 16.31:1), string `#c1121f` (5.57:1 on notes; 3:1 on cork for graphics), dark band `#241a12` (text `#f7f2e4` 15.25:1).
- **Typography.** Anton for the file label ("FEATURE LEAK" stencilled at 12vw, with "THE TRUE ORIGINS OF X" as typed line), Special Elite for notes and ledger rows at 16/1.5, handwriting-like annotations are the same face rotated 2 degrees in red.
- **Signature element.** The string: an SVG layer over the board connecting five numbered fact notes to the ledger rows and to nine departing-engineer notes; strings are quadratic curves with a slight droop, drawn as the user scrolls (stroke-dashoffset linked to `animation-timeline: view()`), and hovering a note highlights its strings and dims the rest. A gantt ledger (ship dates by product on a shared time axis, from the report's own dates) sits on a dark band so the key finding, the date gap, is the longest bar. Pushpins (Fluent 3D pushpin PNG, 128px) are the note anchors. Below, the finding is a typed memo with a redaction bar over one line that reveals on focus ("reveal" toggle, a button) so the redaction is a real control.
- **Motion and still path.** Strings draw once; notes arrive with a small rotation settle (200ms). Still path: strings drawn, notes at rest.
- **Assets.** Cork colour map (ambientCG or Poly Haven, CC0), Fluent UI Emoji 3D pushpin (MIT), Anton and Special Elite. Record rows in `public/rmh-research/CREDITS.md`.
- **Must keep.** All of `CovidPage` content: the origin facts, chronology, ship-date ledger, cover-up section, record, the "else" section and the final finding "A lab-adjacent incident remains the most likely origin" and its caveats. The page must add the shared RMH Research bar and footer (it currently has its own nav `cvd-nav` and sits outside the layout); `head()`/OG stay in the route.
- **Responsive.** At 390px the board becomes a vertical stack: notes alternate left and right offsets (via logical `margin-inline-start` of 0 and 12%), strings reduce to short connectors between consecutive notes; the ledger becomes a horizontally scrollable table.
- **Reference.** Se7en (1995) main titles by Kyle Cooper (https://www.artofthetitle.com/title/se7en/): took handwritten annotation, scratched typed text and the feel of an obsessive file. Left the footage and typography. Forensic Architecture (https://forensic-architecture.org): took the discipline of a timeline of claims with sources. Left their visuals. The cork-and-string trope in film and television investigations, as a visual idea only.
- **Cost.** Cork WebP 80 KB (tile), pushpin 12 KB, one SVG overlay under 40 paths, script 2 KB; the existing `covid.css` (to be rewritten) is replaced.

### 4.16 Report: optimization, `/rmh-research/reports/optimization`

- **Concept.** A lab timing run: the page is a stopwatch that counts down as you scroll, one lap per optimization.
- **Layout grammar.** Instrument and dashboard: an oscilloscope-green panel with a sticky readout and lap tables.
- **Palette** (`optimization`): ground `#07110b`, phosphor `#4dff9a` (14.70:1), ink `#cfe8d8` (14.80:1), mute `#7fa591` (7.03:1), warning amber `#ffb703` (10.99:1) for regressions, which also get a minus glyph and the word "slower".
- **Typography.** Chakra Petch 700 capitals for headings (title "EVERY MILLISECOND" at 9vw), 500 for body at 17/1.55; readout digits are drawn as seven-segment SVG (our own 8-path glyph set, no font).
- **Signature element.** The countdown: a sticky seven-segment readout (top inline end) showing the total, derived from the report's own figures in `optimization-data.ts` (for example 292 KB, minus 40 seconds, 50 ms, 40 to 110 ms): scrolling past each section changes the readout to that section's figure and animates the digits; and a waterfall chart (SVG, bars for each build or runtime step on a shared time axis, before in muted green and after in phosphor, with value labels so the difference is not by colour) is drawn at the page centre. Lap tables list each optimization with before, after and the saving as a column and a bar glyph. The oscilloscope grid is a CSS repeating-linear-gradient at 10% contrast on the ground (decoration).
- **Motion and still path.** Digits tick over when a section enters (200ms flip). Still path: the readout shows the headline figure and each section prints its own figure inline.
- **Assets.** Chakra Petch (OFL-1.1); seven-segment digits drawn in-house; none else.
- **Must keep.** All content in `optimization-data.ts` and `optimization-runtime-data.ts` (every measured number), all sections (runtime, results, closing), the nav anchors; it gains the shared RMH Research bar and footer instead of `OptimizationNav` and `OptimizationFooter` (they are removed or become section anchors). `head()`/OG stay. It stops depending on `security.css`.
- **Reference.** Tektronix 465 oscilloscope front panel (public photographs, e.g. Wikimedia Commons): took the phosphor colour on black, the graticule at 10% and the discipline of the labelled readout. Left the photographs. Chrome DevTools Performance panel waterfall (https://developer.chrome.com/docs/devtools/performance): took the bar-per-step time axis. Left the UI. Formula 1 live timing screens (Interface In Game, https://interfaceingame.com): took the lap-delta column with a sign glyph.
- **Cost.** One SVG waterfall of about 40 bars, a readout of 7 digits x 7 segments, script 2.5 KB; font 40 KB.

### 4.17 Section fallback and unknown pages

`/rmh-research/$section` with an id outside `SECTION_IDS` stays not-found inside the site (the 404 of §1). The `SectionPage` component keeps dispatching the four section pages by id; each section page takes its own `data-rmhr-page` key from the section id (the router leaf is the shared `$section` route, so the layout reads `params.section` as the key for that route).

## 5. Do the pages differ? (thumbnail test)

| Page          | Ground        | Grammar              | Display face            | Signature                         |
| ------------- | ------------- | -------------------- | ----------------------- | --------------------------------- |
| Index         | aubergine black | full-bleed poster + essay | Instrument Serif   | star sky of the citation graph    |
| Archive       | sage          | ledger / drawer      | Courier Prime           | catalogue cards and guide tabs    |
| Paper         | white         | editorial + margin   | Crimson Pro             | citation river                    |
| Authors       | signal yellow | poster + slopegraph  | Big Shoulders Display   | h to r slopegraph                 |
| Author        | slate         | split nameplate card | Syne                    | r-core tile square                |
| Fields        | lilac         | treemap map          | Bricolage Grotesque     | area-true treemap                 |
| Field         | field pastel  | horizontal core scroller | Alfa Slab One       | strata strip with arcs            |
| Cabinet       | walnut        | card deck of drawers | Forum                   | pulling 3D drawers                |
| Plate         | bone          | specimen sheet       | Libre Caslon Display    | loupe over numbered plate         |
| r-index       | cyanotype     | scrollytelling       | Martian Mono            | the sieve                         |
| Academy       | wine          | radial timeline      | Young Serif             | tree rings                        |
| Methods       | carbon pink   | skeuomorphic form    | Saira Stencil One       | stamps and signature              |
| Colophon      | white + orange | Swiss specimen grid | Anybody                 | wdth axis + room key table        |
| Psychology    | grey + black  | card deck (fan)      | Gloock                  | generated inkblots                |
| Feature leak  | cork + notes  | evidence board       | Anton + Special Elite   | red string                        |
| Optimization  | phosphor black | instrument panel    | Chakra Petch            | countdown readout + waterfall     |

Ground clashes to watch: Index (aubergine, L 5), Academy (wine, saturated) and Cabinet (walnut) are the three dark warm pages,
differing in hue, texture and layout; Colophon and Paper are both near-white and differ in type and grid (the Paper accent is the
field's, the Colophon's is orange only in marks). Archive and Methods are light tinted (green, pink) and differ in everything else.

## 6. Implementation order

Chunk 1: foundation, index and three more templates (one engineer, one chunk of a few hours each):
1. Foundation: `data-rmhr-page` mechanism in `Layout.tsx`; `--pg-*` groups, re-pointing the foundation sheet roles; the bar, footer and menu overlay refresh; the 404 and error pages; per-route links for sheets and faces (remove the nine page sheets from `rmh-research.tsx`); `lib/rmh-research/palette.ts` with the 12 field colours; the `PageWipe` kept or replaced by a bar-rule tint transition; a shared `ResearchChrome` export so the reports can mount the bar and footer.
2. Index `/rmh-research` (the sky).
3. Archive.
4. Paper (166 instances; the river).
5. Authors (slopegraph).

Chunk 2: Author, Fields, Field, Cabinet, Plate.
Chunk 3: r-index, Academy, Methods, Colophon, Psychology.
Chunk 4: Feature leak, Optimization, the `/credits` line and `CREDITS.md` record completion, the Colophon room-key sync, i18n extraction, OG card colour pass.

Each chunk ships its own `pnpm i18n:extract`, `design-sources` record rows, tests for pure modules (`sky.ts`, `treemap.ts`, `waffle.ts`, `rings.ts`, the label nudger, `palette.ts` contrast pairs) and `pnpm check:consistency`.

## 7. Risks

- **Budgets.** The site entry budget holds because every page face and sheet moves to its route; the largest lazy chunks are r-index (canvas, about 6 KB gz own code), Colophon (lazy fonts), Index (SVG markup about 12 KB gz). Check `scripts/check-bundle-budget.ts` after chunk 1 (removing nine sheets from the layout should lower the entry). 16 new font families add about 600 KB of woff2 across the site, each loaded only on its page; if the owner finds that heavy, the cheap swaps are Alfa Slab One to the default Playfair 900, and Forum to Spectral small caps.
- **Performance.** Index and Authors draw hundreds of SVG nodes: use `content-visibility`/no filters on them; hover handled by class toggle. The Methods and Psychology filters (`feTurbulence`) must be capped (rendered once into a bitmap on mount, not per frame) so `filter-cost-budget.test.ts` holds. R-index's loop must have its stop condition for `raf-loop-allowlist.test.ts` and must pause on hidden tabs and when off screen; weak devices (`lib/low-end.ts`) get the SVG.
- **A11y.** Every chart has a table or list equivalent that is the primary accessible path (Index list of sector links, Paper river table, Authors roll, Fields list, Field paper list, Academy annals, r-index SVG state, Feature leak ledger table). Hatches and glyphs carry state with colour. Check contrasts of text over cork (notes only), over the sky (labels sit on the plain ground), and the Authors slopegraph labels on yellow. The Field page horizontal scroller must be keyboard operable (focusable region, arrow keys, prev/next buttons) and not trap focus; Colophon's pointer-driven width must not change layout size (use `font-variation-settings` inside a fixed-size box). 44px targets on tabs, stars (give each star an invisible 44px hit circle), pins and cards.
- **i18n and RTL.** About 300 new keys in `c-rmh-research` (and the existing `psychology` namespace left as is). Polar charts do not mirror; the slopegraph, drawer, tabs and strip do (the strip starts at the inline start, so the oldest year is on the right in Arabic). The Arabic font stack is Noto Naskh in the foundation sheet; the display faces fall back to it for Arabic automatically (they lack Arabic glyphs), so check headings with fallback.
- **Shared registry files** touched: `app/routes/rmh-research.tsx` and each route's `head().links` (in chunk order); `lib/fonts/self-hosted.ts` and `scripts/gen-self-hosted-fonts.ts` (the generated `app/fonts/rmh-research.css` plus one generated sheet per added face; keep generated files per the generator, not by hand); `lib/i18n/config.ts` only if a new namespace is added (none planned); `lib/__tests__/asset-provenance-baseline.json` (it shrinks only when a folder gains a record, so adding `public/rmh-research/CREDITS.md` and bringing the folder out of the baseline needs the number lowered in the same commit); `eslint-local-rules/design-scope.js` `PALETTE_BASELINE` (the new page sheets define palettes as scoped variable groups and should not need baseline entries); `lib/og/static-cards.ts` colours if the card refresh is taken. The two reports live in `components/covid/` and `components/optimization/`, which are shared with no other site now, but check `rg -n "components/covid|components/optimization"` for other importers before rewriting; `security.css` is shared with the security page (do not edit it, copy what is needed).
- **Content loss.** Reports and Psychology are the riskiest rewrites (long copy, real data); the rule is: keep the data modules (`optimization-data.ts`, the covid copy, `lib/psychology/people.ts`) untouched and restyle around them, and add a test that every key of the old copy still renders.
- **Owner decisions.** None of the design.md §18 open decisions is touched. The cork-board red-string idea and the stamped-form Methods are the most stylised; if the owner objects, the fallbacks are an ordinary dossier page and an ordinary five-step list.

## 8. Decisions folded in after the programme pass (2026-12-07)

These override the sections above where they differ.

- **Faces.** Index: Petrona (title and essay). Archive: Courier Prime 400 and 700. Paper: Crimson Pro, roman and italic.
  Authors: Six Caps. Playfair and Spectral stay for the chrome and for the pages of later chunks. No Special Elite or any
  distressed typewriter face anywhere (programme rule); Courier Prime is a clean typewriter face. Each is self-hosted the
  repo's way (`scripts/gen-self-hosted-fonts.ts` GROUPS, Latin subset, `font-display: optional`, route `head()` link plus
  preload of the Latin file, OFL text beside the vendored package) and loaded by its route only.
- **Methods** loses the carbon-copy treatment (kept by Datacenter SLA); the routing slip, stamps, signatures and wax seal
  stay. The reports change as the programme lists (chronograph for optimization, light-box table for feature-leak). Those
  pages are later chunks.
- **Chrome as built.** A constant ink bar (`#16110d`, 56px) with a 3px rule under it that takes the page's rule colour, a
  wax-seal roundel, and an ink footer. The bar no longer hides on scroll and the page wipe is gone. The menu is an ink
  sheet of numbered rows, each with a swatch of that page's ground and a two-letter code, and a text "You are here".
- **Index sky, as built.** 168 papers and 460 citation edges are laid out by `lib/rmh-research/sky.ts`: angle is the
  field's 30 degree sector (display order, clockwise from the top) plus a hash jitter, radius is the year, edges are
  quadratic curves bent toward the centre. It is labelled (axes sentence, ring years, sector codes, field list that links
  to the fields). Scroll-driven rotation was **dropped**: a labelled figure should hold still. Hover and focus light a
  paper and its citations by toggling classes on the drawn SVG, with arrow-key walking inside a sector and tap-selects on
  touch. A Find box dims the stars that miss a query.
- **Archive, as built.** Typed catalogue cards (`AUTHOR. Year.`, hanging-indent title, two-line abstract, call number such
  as `PHYS 2019-047`, rod hole), staggered guide-card tabs for the 13 field filters, a year ruler whose bars are links
  that set `from` and `to`, and the pager worded "Drawer N of M". Every filter, query parameter and count is unchanged.
- **Paper, as built.** 38rem column, 14rem margin of keyword notes (each an archive search), full-width river band. The
  river is `lib/rmh-research/river.ts`: one ribbon per citing paper through three gates (independent, live, carried),
  ending in a bar whose height is the resonance, to the unit (a test holds this for every paper). The cited-by table is
  the accessible form and lights its ribbon. No GSAP, no pinned scene, no client code beyond the highlight and the copy
  buttons.
- **Authors, as built.** The slopegraph from h to r with the roll under it. Solid when r beats h, dashed when it trails,
  dotted when equal. At phone width the figure gives way to the ranked roll with a 24 by 16 slope glyph per row.
- **Palette credit.** The twelve field accents are the dark half of ColorBrewer "Paired" (Apache-2.0), darkened until each
  reaches 5.8:1 on the paper ground (`lib/rmh-research/palette.ts`).

## 9. New SR1 references from the Awwwards MCP (chunk 1)

The live-page tools of the MCP were unavailable in this session (Playwright is not installed for it), so these come from
the gallery and site-of-the-day listings.

- Never Just a Building (Awwwards site of the day): took the idea that one oversized cropped display word can carry a
  page's whole identity; the Authors poster crops "WHO MATTERS" at the inline end on that idea, in a different face and
  palette. Left its layouts, imagery and code.
- Creative Intelligence: looked at, left. Its dark gradient hero was too close to the programme's list of looks to avoid.

## 11. Chunk 2 as built: author, fields, field, cabinet, plate (2026-12-07)

Decisions that changed from the page entries above:

- **Fields** is an HTML-positioned squarified treemap (`lib/rmh-research/treemap.ts`) sized with container query units,
  with each division drawn in its own SVG texture; the grouped list below it carries the same content in words.
- **Field** is a core strip: the title is a grid sibling of the scroller, not sticky; block heights scale to the field's
  own best paper (`blockHeight(score, max)` in `lib/rmh-research/strata.ts`) so a quiet field is not a row of stubs.
  The scroll-driven block entrance was dropped: `independence.test.ts` forbids `animation-timeline` outside `.is-armed`;
  blocks drop in on a 0.7s time-based animation, still under reduced motion.
- **Cabinet** has no ring and no swinging doors (the venture-fx `PlateCylinder` and its CSS are deleted). It is a walnut
  case in four division columns of brass-labelled drawers; a drawer opens on hover or focus to show its engraving.
- **Plate** has no pinned scene. The engraving is cut line by line when the page opens (`pl-cut`, still under reduced
  motion) and its figures are numbered in a caption column. Anchored callout leader lines on the engraving were not
  built: they need a hand-placed anchor table for twelve plates and were left for a later chunk.
- New faces, each loaded by its route only: Syne (author), Encode Sans (fields), Rokkitt (field), Forum (cabinet),
  Libre Caslon Display (plate). New assets: Poly Haven dark wood and ambientCG paper, both CC0, recorded in
  `public/rmh-research/CREDITS.md`.
- Index: the empty bottom-left space is filled by a full-width twelve-field band and a newest-paper panel.

References used (SR1): the treemap is after Ben Shneiderman's treemaps and Bruls, Huizing and van Wijk's squarified
layout (algorithm only, our own code); the waffle after Cleveland-style unit charts; the cabinet after Worm's
*Museum Wormianum* frontispiece and apothecary drawer walls; the plate after Haeckel's plates on a sheet. Nothing of
any site's code or assets was taken.

Checks: the Awwwards `audit_url` ran on `/cabinet` and `/cabinet/astronomy` (30 fps on the sandbox dev server, no long
tasks); its `analyze_accessibility` could not run here (Playwright is not installed for it), so keyboard focus was
checked by a Playwright script instead (3px solid ring on every stop on the five pages).

## 9b. Chunk 3 as built (r-index, Academy, Methods, Colophon, Psychology)

Fixes to chunk 2 first (art director): the author low-data state is a sentence and two bars against the field median
instead of an empty chart, and the unit caption wraps outside the SVG; the author card's family name is solid, not
outlined; the cabinet is lacquer with a brass card-holder and typed cards, no kitsch; the twelve plates are redrawn with
hatching and numbered callouts; the field strip band has the tallest stack for its height.

- **r-index** is a cyanotype sieve in Sono: a sticky stage and scrolling beats. Citations (dots) fall through three gates
  (independent, live, crossed a field); survivors go to the bin and carried dots get a twin. A picker lets the reader
  choose a paper; the list of papers and the rules stay as text. Still path: the last step is drawn.
- **Academy** is the felled tree: a cross-section of seeded rings (`lib/rmh-research/rings.ts`, one ring a year, width
  from the year's papers, noise from a seed, so the wobble is the same every load) on wine, in Charis SIL, with the
  eras, the ledger in the header, and the annals as a table.
- **Methods** is the routing slip on a manila desk. The programme dropped carbon-copy, so the pink ground and the
  offset-ruled carbon look are gone (ground `#d6c398` desk, `#fbf8ee` slip). Five boxes, each with its stencil stamp
  (Saira Stencil One in a double ring, tilted by index) that presses once as the box enters view (transform and opacity
  only; the `feTurbulence` grain in section 4.12 was dropped, so no filter cost), two signatures drawn by
  `stroke-dashoffset`, the wax seal at admission, a checklist with drawn ticks, and the worth of a citation as a table.
  "Press the stamps again" replays. Still path: every stamp pressed and signature drawn (server HTML is pressed; the
  client arms only when motion is welcome).
- **Colophon** is a twelve-column Swiss specimen on white with orange registration marks; the word's width axis
  (Roboto Flex, wdth 25 to 151) follows the pointer on fine-pointer devices and a labelled slider for everyone else; the
  room key is a table of fourteen pages with ground and face, each sample fetched only when it scrolls into view
  (`document.fonts.load`). The two original faces, the palette with its names and hex, the ornament specimens, the
  motion note and a credits list are kept or added. Feature leak and Optimization are not in the room key yet (chunk 4).
- **Psychology** is a deck: a fan of slivers per group is the index; each finding is a card with a face (generated
  inkblot from `lib/rmh-research/inkblot.ts`, mirrored and seeded, never a Rorschach plate; grayscale round portraits;
  Gloock title; group colour band) and a back (the finding, then the line in coral saying where the site applies it).
  All old keys, the credits and the closing link are kept.
- Deleted: `fx.tsx`, `pages/fx.css`, `motion/Scene.tsx`, `PageHead`, the Scene rules in `rmh-research.css`, and the
  `fxCss`, `vfxCss` and psychology links in the layout.
- New faces, each loaded by its route only: Sono, Charis SIL, Saira Stencil One, Roboto Flex, Gloock.

Imagery (owner direction, 2026-12-07: found pictures, treated, never drawn pictures). The r-index header carries a real
cyanotype, Anna Atkins's hart's-tongue fern (Cleveland Museum of Art, CC0), mapped to the page's navy and ice
(`scripts/gen-rmh-research-cyanotype.mjs`). The academy has a strip of real pine growth rings (Wikimedia Commons,
public domain) mapped to wine and gilt (`scripts/gen-rmh-research-rings.mjs`); the drawn ring cross-section stays because
every ring is a number (a year's papers), so it is a diagram. The psychology deck's faces are Rorschach's ten plates of
1921 (public domain), cropped whole and to a wing, greyscale and multiplied on the group colour
(`scripts/gen-rmh-research-blots.mjs`), replacing the generated blots (`inkblot.ts` and its test are deleted; the old
line about "never a Rorschach plate" is withdrawn, since the plates are the subject of the page). The routing slip and
its desk lie on the CC0 bone paper scan already in the repo. The plates stay line diagrams of constructions (a truss, a
conic section): information drawings, not pictures. The colophon and its grid carry no pictures. Pictures ship as WebP only;
the four unrecorded JPEGs under `public/rmh-research/` (unused since chunk 1) are deleted.

References (SR1, with the Awwwards MCP, which connected this run): Online Museum Archive, Tiroler Landesmuseen
(Awwwards Honorable Mention, Oct 2023, `online-museum-archive`) for how a museum archive lays one treated object against
quiet type, taking the proportion of picture to caption; Grafiche Turato (`grafiche-turato`) for print-house type
specimens, taking the scale contrast of one huge word against small text; and from outside the web: Anna Atkins,
*Photographs of British Algae* (1843) for the cyanotype ground; dendrochronology plates of tree-ring series for the
academy; Lucas Pope's *Papers, Please* and Royal Mail registered-post slips for the routing slip, taking only the stamp
as the one motion; Wim Crouwel's *Vormgevers* poster grid (Stedelijk Museum, 1968) and Fonts In Use specimen sheets for
the colophon, with Axis-Praxis for the axis-follows-pointer idea; Penguin Books' colour-banded covers for the deck.
Ideas and measurements only; no site's code, assets or text.

Checks: see the pull request.

## 10. Counts

168 papers, 460 citation edges, 54 authors, 12 fields; 91 papers are uncited (resonance 0), the most cited has 11
citations, the highest resonance is 12.
