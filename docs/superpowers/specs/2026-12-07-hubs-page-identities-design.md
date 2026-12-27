# The two hubs, /ventures and /services: design document (2026-12-07)

Scope: `app/routes/_site/ventures.tsx`, `app/routes/_site/services/index.tsx` (and `services.tsx`, the empty layout, which
stays as it is). This is the SR1 record for chunk 1 and carries the programme decisions (section 9). Built in `components/hubs/`.

Base shots (1280 and 390): the designers' baseline shots (not committed) (`hubs-ventures-*`,
`hubs-services-*`, `hubs-sheet-1280.png`, `hubs-sheet-390.png`; `prev-sheet-1280.png` is the seven-plus destinations as they
look today).

## Read first: a drawer and a table (2026-12-27), which overrides everything below where they differ

The owner found both pages plain and the folders unlike folders. What ships now:

- **`/ventures` is a file drawer.** Seven folders stand one behind another. The front one leans open on its papers: a
  print (the scene from section 9) and two sheets, each a link to a page inside that venture. The wheel, a swipe, the
  arrow keys, a tab or the row of small folders turns it (`components/hubs/use-drawer.ts`). Pressing the folder still goes
  straight to the venture (owner, 2026-12-20). The address keeps the folder in front, so Back returns to it. Without
  script, under Still and in a window under 600px tall it is a plain list of open folders.
- **`/services` is a table of eight things** (`components/hubs/things.tsx`), each with one trick under the pointer, under
  focus, or on a touch screen when it is scrolled to the reading height.
- **Both pages hydrate.** They were static documents. The drawer's wheel, swipe and keys need script, and so does the
  touch trigger on `/services`.
- **Gone:** the swatch strip, the scroll-linked mount, the inverted entries, the thumb index, the collage ad, and the
  Ventures fact lines, which repeated the sentence above them.
- **Kept:** the site frame and type, the chip registry, the wordmark outlines, the found pictures and the true data.

References, timings and the measured cost in Firefox and Chromium are in `components/hubs/REFERENCES.md`.

## The site scheme (2026-12-09), which overrides the rest of this document where they differ

Chunk 1 below gave each hub a world of its own (Ventures a warm drawer with a manila label, Services a yellow sheet in
Work Sans capitals). The art director rejected it: the hubs are RMH Studios' own directory pages, so they take the site
tier's scheme and look native to the Meniscus site in its one centred 640px column. What ships:

- **Frame and type.** `PageLayout`'s title block (`.site-display-3` title, lede) and the shell's right margin on both
  pages, the site tokens for every ground and ink, so Day, Night and the bought themes follow. The only families set
  as type are the site's DM Sans and DM Mono (design.md section 3, held by `type-ratchet.test.ts`: the hubs are the
  unit `hubs` in `lib/__tests__/design-units.ts`). Work Sans, its vendored files and its CSS are deleted, as are the
  drawer label, the masthead and every DM Mono capitals label.
- **Wordmarks.** Each destination's name is drawn in its own site's face as an SVG outline
  (`components/hubs/wordmarks/outlines.gen.ts`, made by `scripts/outline-wordmarks.mjs` from the vendored faces, credited
  with the OFL text beside it): one `<symbol>` per page, the plain name kept as text beside each drawing. No wordmark
  font is loaded; about 40 KB of markup on /ventures and 22 KB on /services before gzip.
- **Colour.** The hub has none of its own. The only other colour is each destination's chip: its page ground, ink and
  accent, read from that site's own scheme (the registry in `app/styles/hub-chips.css`, held by
  `components/hubs/__tests__/hubs.test.tsx`: 4.5:1 text, each ground equal to that site's stylesheet). Deeplink is lapis
  and gilt, its name in IM Fell English with "RMH" in EB Garamond small capitals.
- **Material.** Flat. Each chip sits on the site ground with one 1px `--hub-edge` keyline (4.05:1 Day, 4.11:1 Night) and
  `--site-radius`. The card grain and paper tooth textures are deleted with their CREDITS rows.
- **Ornament.** One, shared: the swatch strip (ground, ink and accent squares, then the wordmark's family in DM Mono).
- **Pictures.** Only inside a chip, baked with that destination's recipe: the Bentley to the Cars albumen ramp
  (greyscale, levels 2 to 98%, `#1a0f0a` / `#7a5a3c` / `#ebdfc4`), the velvet in full colour as published.
- **Motion.** Each chip mounts on `view()` (swatches fill, then strokes draw), Ventures folders stack and lift 6px,
  Services entries invert, over 160ms on an ease-out quad with the arrow at 120ms (measured on Linear's changelog,
  REFERENCES.md). The folder stack keeps under 40% of the window: one to six tabs by window height (all seven rows from 800px
  tall), each tab row opaque so a stuck folder shows only its tab, and the drawer keeps blank room after the last folder
  so the page can scroll until every earlier folder is folded to its tab. 0 KB of script, no frame loop; the measured paint cost is in `hubs.css`.
  Under Globe motion Still everything is drawn whole, nothing is sticky and nothing transitions.
- **Focus.** The shell's ring, 2px `--site-text` at 3px offset, on the stretched link's box; on a stacked folder a second
  ring in the chip's ink sits 8px inside.

References for both hubs are in `components/hubs/REFERENCES.md`.

## 0. Inventory and what the two pages are now

| URL                                        | File                                                             | Notes                                                                                                                                                                                         |
| ------------------------------------------ | ---------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `/ventures` (sitemap)                      | `app/routes/_site/ventures.tsx`                                  | `staticData.staticDocument: true`. `validateSearch` accepts `?tab=` (`rmh-capital`, `rmh-datacenter`, `rmh-pmc`, `rmh-research`, `adaptive-intelligence`, `deeplink`, `elections`) and today only opens the list. OG card in `lib/og/static-cards.ts` (`file: 'ventures'`). |
| `/services` (sitemap)                      | `app/routes/_site/services/index.tsx`                            | `staticDocument: true`. `?tab=` (`homes`, `rmhladder`, `rideshare`, `restaurant`, `cars`, `fashion`); `beforeLoad` redirects `cars` to `/rmh-cars/models` and `fashion` to `/rmh-fashion`. OG card `file: 'services'`. |
| `/services` layout                         | `app/routes/_site/services.tsx`                                  | `<Outlet/>` plus a default title. No chrome. Unchanged (its comment explains why it must not own a canonical).                                                                                |
| `/services/fashion`, `/services/rebar-rutabaga` | `services/fashion.tsx`, `app/routes/services.rebar-rutabaga.tsx` | 301 redirects. Not templates. Unchanged.                                                                                                                                                  |

There are two page templates and no param routes. Destinations (all kept, all links kept): Ventures: RMH Capital
`/rmh-capital`, RMH Datacenter `/rmh-datacenter`, RMH PMC `/rmh-pmc`, RMH Research `/rmh-research`, Adaptive Intelligence
`/adaptive-intelligence`, RMH Deeplink `/deeplink`, RMH Elections `/elections`. Services: RMHHomes `/homes`, RMHLadder
`/rmhladder`, RMH Rideshare `/rmh-cars/rideshare`, Rebar & Rutabaga `/rebar-rutabaga`, RMH Med Schools `/med`, RMH Cars
`/rmh-cars`, RMH Fashion `/rmh-fashion`. Capital, PMC and Med Schools are outside this programme and are shown as they ship.

What repeats today (from the sheets). The two pages are one template with different arrays: a `PageLayout` title and a grey
lede, then `Cells columns={2}` of `HubLinkRow`: a 20px blue lucide icon, an 18px DM Sans name, a muted two-to-five-line
description, hairlines between. Fourteen destinations whose own sites are now (or are about to be) fourteen different
worlds all appear in the same type, the same blue and the same line, so the hub says nothing about what is behind a link.
At 1280 the right half of the column is ragged and the page ends at 790px with empty ground; at 390 the floating globe
sits on top of the fourth row's text. The hub's whole job is "which door", and it gives no evidence about the door.

What survives: every destination, every description (rewritten only to add a specific fact line, never removed), the
heads, the canonicals, the OG cards, the `?tab=` links, the fact that both pages are static documents.

## 1. The brand thread (what stays shared, and why)

The hubs are `_site` pages (design.md §4): the shell (top bar, left sections, globe, right margin) is not touched and is the
chrome. The hubs are not a venture site, so the thread between them is not a wordmark. It is one idea:

**A hub shows the door in the door's own type.** Every destination is drawn from one registry of identities, in its own
wordmark face and its own ground, ink and accent, so the visitor sees what they are about to enter. The two pages differ in
what object carries that evidence: a drawer of folders (Ventures) and a printed directory of display ads (Services).

Shared, and only these:

1. **The identity registry.** `components/hubs/hubs.css` defines one scoped group per destination, `[data-chip='datacenter']
   { --chip-bg; --chip-ink; --chip-accent; --chip-muted; --chip-face }`, copied from that site's own index palette (listed in
   §4.3). `components/hubs/identities.ts` holds ids, hrefs and the names, nothing colour-related, so no hex is typed in a class
   string (`local/no-raw-palette-color`). A test (`lib/__tests__/hub-identities.test.ts`) reads the CSS and fails a chip whose
   ink/ground is under 4.5:1 or whose accent text is under 4.5:1.
2. **The wordmark subsets.** Each brand's name is set in the face of its own wordmark as a subset of exactly the glyphs of
   its name (2 to 4 KB each, §5). One source of truth for both hubs; neither hub loads a face the other needs.
3. **The stretched link.** One real `<a>` per destination, stretched over its folder or entry (`::after` inset 0), so the whole
   object is the 44px+ target, the name is the accessible name and the description is `aria-describedby`.
4. **No JavaScript.** Both stay `staticDocument: true`: every effect below is CSS (sticky, `:hover`, `:focus-visible`,
   `:target`, `view()` timelines) or inline SVG. No island, no three.js, no GSAP, so first load ships zero script and the
   static-document integration test (`testing/integration/static-documents.test.ts`) keeps passing without an exception.
5. **Words.** Short, specific, true; a fact line from the existing copy, no numbers invented (design.md §6). Brand names are
   not translated; everything else is `t('key', { defaultValue })`.

Not shared: layout, palette, display face, motion, signature. The shell chrome around them stays Day/Night as the reader
chose; each page paints its own surface inside the column (§4.0).

## 2. References (SR1)

Site as a whole (what a hub of differently-dressed destinations should be):

- Pantone and Munsell swatch books ([Munsell atlas, Public Domain Review](https://publicdomainreview.org/collection/munsell-atlas/),
  [Pantone](https://en.wikipedia.org/wiki/Pantone)): took the idea that a set of different things is shown by their own
  colour chips, each with a code and a name, side by side. Left the numbering systems, the fan-deck pivot (a fan hides most of
  each chip and fails on a phone) and every colour value.
- [Fonts In Use, local US telephone directories](https://fontsinuse.com/uses/6554/local-us-telephone-directory) and
  [Tedium on Bell Centennial and ink traps](https://tedium.co/2025/03/05/phone-book-typography-bell-centennial-ink-trap/):
  took the display-ad box (an advertiser buys a box and sets it in its own type), the dot leader, the thumb index, the
  two-colour printing economy. Left the Walking Fingers mark and every Bell typeface (not open).
- Two26 Studio, Awwwards Site of the Day, 2026-11-24 (via the Awwwards MCP, palette `#FF5400` on `#F8EEE8`, GSAP, Webflow;
  [two26.studio](https://two26.studio/)): took the confidence of one flat saturated colour world with very heavy display
  type as the whole identity of a page. Left its illustration, its orange, its loops and its cursor.
- Casa Momo, Awwwards Site of the Day, 2026-12-02 ([casamomo.at](https://www.casamomo.at/), palette `#0E1201` / `#FFF0CA`):
  took the proportion: a name set very large and split across the frame so the type is the picture. Left the photography and
  the tunnel parallax.

`/ventures` (a drawer of folders):

- [File folder and third-cut tabs](https://en.wikipedia.org/wiki/File_folder): took the staggered tab positions that let a
  stack of folders show every name at once, which is the whole logic of the page. Left the manila literalism: only the
  grain of card survives, folders take their brands' colours.
- [CSS scroll-driven animations (Chrome for Developers)](https://developer.chrome.com/docs/css-ui/scroll-driven-animations)
  and [MDN `position: sticky`](https://developer.mozilla.org/en-US/docs/Web/CSS/position): took the `view()` timeline with
  `animation-range: entry 10% cover 35%` for a draw-in that costs no script, and sticky stacking offsets by index. Left the demos.
- Munsell/Pantone above, for the swatch-per-brand idea inside each folder's scene.

`/services` (a printed directory):

- Telephone-directory display ads and the Fonts In Use entries above: took the boxed advertiser, the verb-first heading
  ("Plumbers"), leader dots, the thumb index, yellow stock under black ink.
- [Thumb index](https://en.wikipedia.org/wiki/Thumb_index): took the half-round notches cut into the page edge, each labelled,
  each a jump. Left dictionary letters (our entries are numbered).
- Two26 above, for yellow-as-the-whole-page and black type at a size that is the layout.

Self-check at thumbnail size: Ventures is a column of seven colour slabs with staggered tabs on a near-black drawer;
Services is a yellow sheet with black heavy type and seven boxed ads on its right. They are not mistakable with each other
or with any of the fourteen destinations, and with the shell hidden each is still itself.

## 3. Assets (shelf, licence read at the item)

| Asset | Source (shelf §4) | Item | Licence as read 2026-12-07 | Use | Record row |
| --- | --- | --- | --- | --- | --- |
| Card grain for the Ventures drawer and folders | [ambientCG](https://ambientcg.com) | `Cardboard002` (preview colour map, 2048px) | CC0-1.0, read at https://docs.ambientcg.com/license/ ("CC0 1.0 Universal ... commercial use ... redistribution allowed; attribution appreciated") | Greyscale, 512px crop, WebP about 30 KB, `soft-light` over each folder face at 12% | `public/hubs/CREDITS.md` |
| Paper tooth for the Services sheet | ambientCG | `Paper001` (white paper, colour map) | CC0-1.0 as above | Greyscale, 512px crop, WebP about 25 KB, `multiply` over the yellow at 18% | same |
| Services display face | [Fontsource / Google Fonts](https://fontsource.org/fonts/work-sans) | Work Sans, variable `wght` latin (`@fontsource-variable/work-sans`), instance 800 and 900 | OFL-1.1 ("Copyright 2019 The Work Sans Project Authors"), read at github.com/google/fonts `ofl/worksans/OFL.txt` | Verbs, page title. About 30 KB. Not used by any other site in `app/fonts/` or the sibling documents (checked by search) | `app/fonts/CREDITS` row beside the vendored copy, plus the OFL text |
| Wordmark subsets (13) | Fontsource / Google Fonts | The face of each brand's own wordmark: Bodoni Moda (Capital, as shipped), IBM Plex Mono 600 (Datacenter), Archivo 800 (PMC, as shipped), Playfair Display 700 (Research), Fraunces italic (Adaptive), EB Garamond 600 (Deeplink), Space Grotesk 700 (Elections), Familjen Grotesk 700 (Homes), IBM Plex Sans Condensed 700 (Ladder), DM Mono 500 (Rideshare), Alegreya 700 plus UnifrakturMaguntia `&` (Rebar), Marcellus SC (Cars), Italiana (Fashion). Med Schools keeps DM Sans 700 (already loaded) | OFL-1.1 each; each family's licence file is re-read on the day (SR5) and copied beside the files. A subset is a modified version: the subsets are renamed `Hub Wordmark <id>` | Static instances cut with fontTools `instancer`, then `pyftsubset` to the glyphs of the name only, woff2. 2 to 4 KB each | `public/hubs/wordmarks/CREDITS.md`, one row per face with the author and the changes |

Nothing is hot-linked. The tool that cuts the subsets is `scripts/subset-wordmarks.mjs` (dev-only, output committed). The
shelf already lists ambientCG and Fontsource/Google Fonts, so no new shelf source is added. `public/hubs/` is a new folder
under `public/`: its `CREDITS.md` is required by `lib/__tests__/design-sources.test.ts`. No icon set is used: lucide icons
leave the hubs (a destination is its wordmark, not a pictogram).

## 4. Pages

### 4.0 Where the pages sit in the shell

Both pages keep `PageFrame`/shell semantics. `/ventures` adds `<NoMargin />` (two-column frame) and `wide`, so the folders
have the whole content track (about 880px at 1280). `/services` keeps the right margin (the search stays at hand) and takes
`wide` (800px). Each page renders its own `h1` inside `PageFrame` instead of `PageLayout`'s title block, because the title
is part of the object (a drawer label, a directory head). The shell paints `--ed-ground` under the column; each page
paints its own opaque surface over that, so the flyover sky never crosses its words. A wrapper `data-hub="ventures"` or
`data-hub="services"` carries the scoped variable group. Stylesheets are linked from the route's `head()` as `?url` files
(`components/hubs/ventures.css`, `components/hubs/services.css`, plus `hubs.css` for the registry), so none of it enters
the site-wide entry.

### 4.1 `/ventures`: the drawer

- **Concept.** A filing drawer holding seven folders, one per brand, each in the brand's own colours and type, whose
  staggered tabs stack up as an index as you scroll.
- **Layout grammar.** Stacked sticky folders (filing-cabinet): a title label, then seven full-width folders in one column,
  each `position: sticky` so the next slides over it and leaves its tab. Not a grid, not cards.
- **Palette** (scoped `data-hub='ventures'`; light on dark drawer): drawer `#211d19`, text `#efe7d6` (13.61:1), muted
  `#b5aa97` (7.30:1), label card manila `#e6d3a3` with ink `#2a2013` (10.81:1) and muted `#5a4a2a` (5.81:1). Folder chips,
  each ink / ground, accent / ground, muted / ground, all computed:

  | Folder (order, alternating dark and light so neighbours never merge) | ground | ink (ratio) | accent (ratio) | muted (ratio) | wordmark face |
  | --- | --- | --- | --- | --- | --- |
  | 1 RMH Capital (as shipped) | `#2b111b` | `#f6e3a1` (13.70) | `#d9b25a` (8.73) | `#cdb98a` (9.10) | Bodoni Moda |
  | 2 Adaptive Intelligence | `#efe6d2` | `#1b1712` (14.36) | `#8c2f1b` (6.67) | `#5b5143` (6.26) | Fraunces italic |
  | 3 RMH Datacenter | `#05070b` | `#eaf0f7` (17.57) | `#ffb347` (11.32) | `#9aa7b8` (8.25) | IBM Plex Mono 600 |
  | 4 RMH Deeplink | `#efeae0` | `#14110d` (15.70) | `#b92d14` (5.08) | `#5a544a` (6.25) | EB Garamond 600 |
  | 5 RMH PMC (as shipped) | `#000000` | `#ffffff` (21.00) | `#ffffff` | `#b8b8b8` (10.59) | Archivo 800 |
  | 6 RMH Elections | `#dfe7e4` | `#17231f` (12.87) | `#0b5c4d` (6.29) | `#44524c` (6.53) | Space Grotesk 700 |
  | 7 RMH Research | `#120d1c` | `#efe8f5` (15.94) | `#f0c75e` (11.85) | `#a99fbd` (7.62) | Playfair Display 700 |

  The order is the alternation rule, not a ranking. Values are those of each site's own design (index/overview palette);
  Capital and PMC are read from `components/rmh-capital` and `components/rmh-pmc`. Chips are re-read from each site's
  tokens when that site's chunk lands (chunk 2).
- **Typography.** The hub frame is set in the site's faces: the label in DM Mono 500 capitals 14px tracking 0.14em;
  descriptions in DM Sans 18/1.5 at a measure of 44ch, `text-wrap: pretty`; fact lines in DM Mono 13/1.3 with tabular
  figures. The names are the display: each in its own wordmark subset at `clamp(44px, 7vw, 84px)` / 0.95 at 1280 (36px at
  390), `text-wrap: balance`; the tab repeats the name at 22px. No display face is chosen for the hub itself: the seven
  names are the display, and the label is deliberately plain.
- **Signature element.** The staggered-tab stack, plus one scene per folder.
  - Stack: folder `i` (0 to 6) is `position: sticky; inset-block-start: calc(var(--vh-top) + var(--i) * 44px)`, its tab is
    44px high and sits at `margin-inline-start: calc((var(--i) mod 4) * 22%)` (third-cut stagger, four positions), its face
    has `min-height: 440px` at 1280 and `min-height: 360px` at 390. After the seventh folder is scrolled to, six tabs
    plus the seventh face stand stacked, each tab a link with the name in its own face. Built in CSS only. `--vh-top` is
    the shell's top bar height (49px desktop, 60px phone; to be read from the shell token or pinned in the scoped group
    and checked on the sheets).
  - Scenes (one inline SVG per folder, `aria-hidden`, 1.2 KB each, stroke 1.5px, driven by true facts of the brand):
    Capital, a 24-tick gilt seal; Adaptive, one spike drawn as a single polyline (a precomputed action-potential, 120
    points); Datacenter, six pins on a latitude/longitude graticule at the real coordinates of the six campuses (ASH, DUB,
    FRA, SIN, PDX, GRU from `lib/datacenter`), sodium on near-black; Deeplink, an eight-channel spike raster (eight regions
    of its atlas), vermilion ticks; PMC, three nested bars OPS, INTEL, LOG under one COMMAND node (the three arms its
    description names); Elections, a hundred-dot hemicycle (the Senate's seats), dots in the brand ink with the leaning
    side marked by a shape, not colour; Research, twelve stars (one per field) joined by citation lines, seeded and fixed.
  - Grain: `Cardboard002` greyscale at 12% `soft-light` over each face, 1 request shared.
- **Motion and the still path.** Scroll-linked, never autonomous. (a) Sticky stacking is layout, not animation. (b) Each
  scene draws in (`stroke-dashoffset`, 0 to complete) on `animation-timeline: view()` with `animation-range: entry 10% cover
  35%`, linear, inside `@supports (animation-timeline: view())`. (c) A hover or focus on a folder thickens the 3px accent
  rule under the name to 6px over 140ms `ease-out` (border-width, not a transform, because `lib/hover-css.ts` strips a
  host's own hover transform; see risks). Reduced motion, Globe motion Still and any browser without `view()`: folders are
  `position: static` and stacked as plain slabs, scenes fully drawn, no transitions. The page is complete in that state.
- **Assets.** Cardboard002 (§3); seven wordmark subsets (§3); Work Sans is not used here.
- **Must keep.** Every destination and link, in the same `<a href>` form as today (the router's `Link` renders a plain
  anchor in a static document). Every description's content. `?tab=`: `validateSearch` unchanged; a new `beforeLoad` turns a
  valid `?tab=x` into a 302 to `/ventures#x` (replace), where `x` is the folder's `id` (the existing tab ids), and the
  folder that is `:target` gets its 3px rule at 6px and `aria-current="location"` is not used (no JS); the folder's
  `scroll-margin-block-start` equals its stack offset so it lands under its predecessors' tabs. Head: unchanged
  (`buildMeta`, `buildCanonical('/ventures')`). `staticDocument: true`.
- **Copy.** Existing descriptions stay under their existing keys. New keys: the page's one-line subtitle (kept as
  `ventures-subtitle`), seven fact lines (`ventures-fact-<id>`: Capital "Long-horizon capital behind the group's operators"
  is not new content, it is the description's first clause; Datacenter "6 campuses, 148 MW contracted"; PMC "Operators,
  intelligence cell, logistics"; Research "12 fields, an archive, the r-index"; Adaptive "Applied AI across the platform";
  Deeplink "Neurotechnology"; Elections "Live results, forecasts, leagues"), the link label "Open {{name}}", and the drawer
  label "Ventures". Wording changed from shipped defaults gets new keys.
- **Mobile (390).** Same stack, tab height 44px, stagger kept (four positions inside 358px), the scene drops under the text at
  full width (aspect 3:1), min-height 360px. The globe dock inset (`pb-dock`) keeps the last folder clear. At 390 the stack
  at its deepest takes 60 + 7 x 44 = 368px of 844; that is the limit, not a target, so folders deeper than the fifth reuse
  the fifth offset (`min(var(--i), 4)`).
- **Param variation.** None (no param route). Variation is the seven folders themselves.

### 4.2 `/services`: the directory

- **Concept.** A page from a printed trade directory: every service is a listing under the verb a person would look it up by,
  and each has bought a display ad set in its own type and colours.
- **Layout grammar.** Ledger/classified directory: a heavy running head, a thumb index in the page edge, then seven entries
  in two columns (verb, listing and text on the start side; the ad box on the end side), separated by 3px ink rules. One
  column, no cards, no grid of equals.
- **Palette** (scoped `data-hub='services'`, two-colour print): stock `#f5c800`, ink `#121008` (11.91:1), secondary ink
  `#4b4100` (6.40:1 on stock), tint `#fff2a8` for the index strip (ink 16.78:1, secondary ink 9.01:1). The hover state
  inverts a row: stock `#f5c800` on ink `#121008` (11.91:1). The ads carry the destination chips; each is its own pair
  and sits inside a 2px ink border:

  | Ad | ground | ink (ratio) | accent (ratio) | wordmark face |
  | --- | --- | --- | --- | --- |
  | RMHHomes | `#ebe4d2` | `#1c2733` (11.94) | `#0b5f73` (5.71) | Familjen Grotesk 700 |
  | RMHLadder | `#0e0f0c` | `#f3efe3` (16.72) | `#f2b134` (10.17) | IBM Plex Sans Condensed 700 caps |
  | RMH Rideshare | `#f6f4ee` | `#1a1a18` (15.85) | `#b3261e` (5.94) | DM Mono 500 |
  | Rebar & Rutabaga | `#0b0907` | `#ece4d4` (15.73) | `#ffb45a` (11.29) | Alegreya 700, `&` in UnifrakturMaguntia |
  | RMH Med Schools (as shipped) | `#f6f1e7` | `#0b0d10` (17.28) | `#2563eb` (4.59, text only at 18px bold or as a rule) | DM Sans 700 |
  | RMH Cars | `#0f0c14` | `#f1e8d6` (15.93) | `#f6c667` (12.18) | Marcellus SC |
  | RMH Fashion | `#170B14` | `#F5EBDD` (16.27) | `#E2BC6E` (10.65) | Italiana |

  Yellow is used by no destination (checked against the sibling documents), so the directory is itself.
- **Typography.** Work Sans (OFL, §3). Page title "SERVICES" at 900, uppercase, `clamp(56px, 9vw, 96px)` / 0.88,
  tracking -0.01em, ink on stock, a 6px ink rule under it. Verbs 800 uppercase 40/0.95 at 1280, 30/1 at 390, tracking
  0.005em, `text-wrap: balance`, no widow. Listing names in their own wordmark face at 22px; descriptions DM Sans 16/1.45
  at 44ch; paths and the running head in DM Mono 13px, tabular. Under `:lang(ar)`, `text-transform: none` and the face
  falls back to the site's Arabic stack (Work Sans has no Arabic); the layout does not depend on caps.
- **Signature element.** The display ad: a 240x170 box (aspect 24:17, `100%` x 2:1 at 390) with a 2px ink border that is the
  destination's own chip: ground, its wordmark in its own subset at 20px, and a motif in inline SVG drawn from the
  destination's own facts, so the hub previews each site without a screenshot. Motifs (1.0 KB each, `aria-hidden`):
  Homes, a four-by-three plat of lots (the site's survey-sheet idea) with one lot filled teal; Ladder, seven rungs, the
  third lit amber (the seven-step pipeline); Rideshare, a route line with two pins and a meter readout drawn as a
  rectangle of seven-segment shapes with no digits; Rebar, nine spheres on a millimetre rule with diameters 2 to 38 mm to
  scale (the nine courses, the figures from its design); Med Schools, a twelve-tick cycle ring with one tick longer;
  Cars, seven coach-house door arches in a row; Fashion, a spotlight cone (a radial wash used here as a lit area, not
  decoration) on a gilt stitched line. Around them, the page's own devices: dot leaders between the listing name and its
  path (`flex: 1; border-block-end: 2px dotted`), and the thumb index (below).
  Thumb index: seven black semicircular notches cut into the inline-end edge of the sheet (desktop, 44px each, numerals
  1 to 7 in stock-on-ink DM Mono 13px, each an `<a href='#homes'>` and so on) and, at 390, a horizontal strip of seven
  44px squares under the head. The numerals are entry order, not data.
- **Motion and the still path.** Printed, so still: the page has no entry animation. States only: on `:hover` and
  `:focus-visible` the whole entry inverts to ink with stock type (background-color, 120ms `ease-out`), the ad's border
  turns stock, and the arrow glyph moves 8px toward the line end (mirrored under `dir=rtl`) on a child element's
  `translate`. Pressed: the entry dims 8%. Reduced motion: colours still switch, nothing moves. Target: `:target` entry
  shows a 6px ink bar on its start edge (a shape), which is how `?tab=` lands.
- **Assets.** Work Sans; Paper001 over the stock at 18% `multiply`; seven wordmark subsets; seven SVG motifs.
- **Must keep.** Every destination and link (`/homes`, `/rmhladder`, `/rmh-cars/rideshare`, `/rebar-rutabaga`, `/med`,
  `/rmh-cars`, `/rmh-fashion`), every description (existing keys), the `beforeLoad` redirects for `?tab=cars` and
  `?tab=fashion`, `validateSearch`, the head with `buildMeta` and `buildCanonical('/services')`, `staticDocument: true`.
  `?tab=homes|rmhladder|rideshare|restaurant` becomes a 302 to `/services#<tab>` so it lands on the entry. The entry
  `id`s are the existing tab ids (`medschools` for Med Schools).
- **Copy.** Verb headings are new (new keys, `services-verb-<id>`): Find a home; Find an early-career job; Get a ride, or
  drive one; Book a table; Check a med school; Look at a car; Dress a figure. Existing descriptions stay. The running head
  reads "Directory of services" and the count "7 listings" (true, from the array length, pluralised through `t`). Subtitle
  key `services-subtitle` stays but its default is wrong now (housing, career and transportation only): its new wording takes
  a new key.
- **Mobile (390).** One column: verb, the ad (full width, 2:1), then listing line with leader and path, then the text. Entry
  height about 380px. Thumb strip under the head. Everything inside the 358px column; no horizontal scroll.
- **Param variation.** None. Variation is seven different ads.

## 5. Cost, performance, accessibility, i18n (stated up front)

| | `/ventures` | `/services` |
| --- | --- | --- |
| JavaScript added | 0 KB (static document, no island) | 0 KB |
| CSS (gzip, estimate) | about 7 KB | about 6 KB |
| Images | `Cardboard002` WebP about 30 KB | `Paper001` WebP about 25 KB |
| Fonts | seven subsets about 18 KB; DM Sans/DM Mono already loaded | Work Sans about 30 KB plus seven subsets about 18 KB |
| Inline SVG | seven scenes about 8 KB of HTML | seven motifs about 7 KB |
| Frame time | sticky only; compositor-scrolled; no long tasks expected | none at rest |

The numbers are estimates to be replaced by `audit_url` measurements (frame time, long tasks) on our own build in the pull
request. No WebGL, no canvas, so no low-end fallback is needed; the `view()` draw-in is guarded by `@supports` and by
`motionStill()` is replaced by the `prefers-reduced-motion` media query only (a static document has no JS to read the Globe
setting; its CSS reads `[data-motion='still']` from the pre-paint script's attribute on `<html>` if the shell sets one, and
the implementer confirms which).

Readable: every pair is in §4 with its ratio. Focus ring on a folder or entry is an inset 2px `currentColor` ring at 6px
offset inside the object (current ink against its own ground is at least 11.9:1), because the shell's ring colour would
vanish on some folders; this is a scoped override documented in the CSS and in the pull request. Not colour alone: the
hover state also moves an arrow and inverts; `:target` is a bar. Touch: stretched links, folders 360px+ high, tabs 44px,
thumb squares 44px. Reader: one `<h1>`, `<h2>` per destination inside its `<a>`; the scene and motif SVGs are
`aria-hidden`; the order in the DOM is the reading order; the thumb index is a `<nav aria-label>`.

## 6. How the two pages differ (contact-sheet test)

| | Ventures | Services |
| --- | --- | --- |
| Grammar | sticky stacked folders | printed directory, two columns |
| Ground | near-black drawer, seven slabs of the brands' own colours | one flat yellow sheet |
| Type | the seven names in their own faces, DM Mono label | Work Sans 800/900 caps, DM Mono, the names in ads |
| Signature | staggered tab stack, scenes drawn from each brand's facts | display ads, thumb index, dot leaders |
| Motion | scroll-linked stack and draw-in | none at rest, row inversion |
| Mood | a quiet, physical archive | a loud, useful, printed page |

## 7. Implementation order

1. **Chunk 1, foundation and both pages** (`/ventures`, `/services`), one engineer, a few hours each:
   - Foundation: `components/hubs/` (`identities.ts`, `hubs.css` registry with the fourteen chips, `ventures.css`,
     `services.css`, scoped `data-hub` mechanism, `?url` stylesheet links in each `head()`); `scripts/subset-wordmarks.mjs`
     and the 13 subsets under `public/hubs/wordmarks/` with `CREDITS.md`; the two textures and `public/hubs/CREDITS.md`;
     Work Sans vendored at `app/fonts/vendor/@fontsource-variable/work-sans/` with a CSS file under `app/fonts/` and its
     record; `hub-identities.test.ts`.
   - `/ventures`: folders, stack, scenes, `?tab=` redirect, mobile.
   - `/services`: directory, ads, motifs, thumb index, `?tab=` redirects.
   - Both: new i18n keys then `pnpm i18n:extract`; run the static-documents integration test; check Day and Night, 390 and
     1280, Arabic; `pnpm check:consistency` with the lock.
2. **Chunk 2, reconcile with the sibling sites** (after their chunks land): re-read each site's final index palette and
   wordmark face, update the chips and regenerate subsets in one commit; swap Capital, PMC and Med Schools only if they
   are redesigned; update `lib/og/static-cards.ts` copy for the two cards if the owner wants them to match the new
   identities; the contact-sheet check against the fourteen destinations.

## 8. Risks

- **Depends on other sites' final looks.** Chips are copied from drafts that are still moving (Elections' overview is dark
  and its map is sage: the hub uses the map palette to alternate with its neighbours). The registry and test are built so a
  change is one CSS block and one regenerated subset.
- **Sticky inside the shell.** Needs no ancestor with `overflow` other than `clip` (`.site-main` uses `overflow-x: clip`,
  verified to be non-scrolling) and a correct `--vh-top`; the flyover shell must keep the column unclipped. To be proven on
  the sheets before anything else is built; fallback is `position: static` (a plain stack of slabs), which already is the
  reduced-motion path.
- **`lib/hover-css.ts`** strips a host's own hover transform, shadow and filter. The designs avoid them (border-width and
  background-color on hover, `translate` on a child). If a transform is later wanted, the plugin changes in the same commit
  (SR3).
- **Gates.** `ui-handrolled-ratchet` (boxed surfaces outside `components/ui/`): folders and ads live in the feature's own
  stylesheet under `components/hubs/`, as design.md §4 allows; confirm the ratchet accepts that or add the folder.
  `page-gutter.test.ts`: no `px-*` wrapper under the frame; folders are full column width inside the frame's padding.
  `local/no-raw-palette-color`: no hex in TS or class strings; all colours in the scoped CSS groups.
  `design-consistency.test.ts`: the tab shape on a folder is not a `Tabs` control and is documented as a link.
  `testing/integration/static-documents.test.ts`: zero module scripts, which this design keeps.
- **Font loading.** Subsets use `font-display: swap` (they are the preview; `optional` would hide them on a first visit),
  fallback metrics set with `size-adjust` per face to keep layout shift near zero; the first three names of each page are
  preloaded. Total fonts per page stay under 50 KB.
- **Wordmark licence.** Each family's OFL text is re-read on the day (SR5); only Work Sans has been read here. A subset is a
  modified version, so subsets are renamed and the OFL text ships with them.
- **Accessibility of text on scenes.** No text sits on a scene; scenes are beside or under the copy. Med Schools' accent
  (4.59:1) is used only for a rule and an 18px bold name.
- **i18n and RTL.** Brand names are fixed Latin; every other string is a `t()` key; stagger, arrows and the thumb index use
  logical properties and mirror; Work Sans has no Arabic so caps and face fall back. Hemicycle and graticule are symmetric
  decoration.
- **Shared registry files.** `lib/verticals.ts` also lists the hubs' members for the sitemap and menus: it is not edited,
  and the hub's `identities.ts` must stay in step with it (a test compares ids). `HubLinkRow` stays (the Toolbox hub still
  uses it). Descriptions keep their existing keys so the nine locales do not lose their translations.
- **`?tab=` behaviour changes from "opens the list" to "lands on its entry".** That is a deliberate, smaller promise kept:
  the link still resolves to the right page and now also to the right place. Canonical stays the bare path.

## 9. Programme decisions folded in, and as built (chunk 1, 2026-12-07)

Where the art director's programme notes (`program.md`, `faces.md`, the brief's IMAGERY section) differ from sections 3 to 8,
they win. What changed, and what was built:

- **Pictures are found, not drawn.** Anything pictorial is a licence-checked found image treated with `pnpm shelf:build`
  (recipes in `public/hubs/images.recipes.json`, rows in `public/hubs/CREDITS.md`, every file WebP):
  - Capital's folder: the gold solidus of Justinian I (Cleveland Museum of Art Open Access 1968.55.b, CC0), cut out, shown
    on the plum ground in place of the drawn seal.
  - RMH Cars' ad: a radiator and lamps detail from a CC0 Wikimedia Commons photograph of a 1927 Bentley, duotone in Cars'
    ink on its ground with grain and a vignette (the crop leaves out the auction signage and people), replacing the
    coach-house arches.
  - RMH Fashion's ad: a detail of a 16th-century brocaded velvet (Cleveland 2001.3, CC0) in a three-stop tone of Fashion's
    plum and gilt, replacing the spotlight cone.
  - Textures: ambientCG Cardboard002 (folders, soft-light 12%) and Paper001 (the directory sheet, multiply 12%), both CC0.
  Drawing stays for information only: the action-potential plot, the campus graticule, the spike raster, the PMC chain of
  command, the hundred-seat hemicycle, the field ring, the plat, the pipeline rungs, the route, the nine spheres to scale,
  the twelve-month ring.
- **Rideshare's wordmark is DM Mono 500** (Cutive Mono belongs to Cars' fares), as `faces.md` says. The Med Schools wordmark
  is DM Sans 700 from the site's own face. Rebar's ampersand is UnifrakturMaguntia in its own subset.
- **Faces and records.** (Superseded 2026-12-09: Work Sans is deleted and no wordmark font ships. The fourteen
  wordmarks are outlines in `components/hubs/wordmarks/outlines.gen.ts`, made by `scripts/outline-wordmarks.mjs`, with
  `CREDITS.md` and `OFL.txt` beside them; see "Read first".)
- **Data in the scenes is true.** Campus coordinates come from `lib/datacenter/network.ts`, field codes from
  `lib/rmh-research/fields.ts`, sphere diameters from the Rebar menu (a test compares each to its source). The hundred seats
  split fifty and fifty by shape (disc, square), the lit rung is also the thicker, longer one, the target entry has a bar.
- **`?tab=`.** On `/ventures` any valid tab redirects to `/ventures#<id>`; on `/services` the summary tabs redirect to
  `/services#<id>`; `cars` and `fashion` still go to their sites.
- **Chips.** Muted values for the chips whose design row had none were chosen to hold 4.5:1; the registry test checks every
  chip. Chip values are copied from the destinations' palettes as of this chunk and are reconciled in chunk 2.
- **Services' secondary ink** is `#3d3500` (darker than section 4.2's `#4b4100`) so the 12% paper multiply cannot take
  it below 4.5:1.
- **Mobile.** The Ventures tab stagger is 13% per position and the tab type 18px at 390 so the longest name fits.

### References added while building (SR1)

- [HELA Malta Online Directory](https://helamalta.com/), Awwwards Honorable Mention 2022 (via the Awwwards MCP; palette
  `#AB31AD` / `#72FF52`): took the idea that a directory can be two flat colours and a list, with the list as the whole
  interface. Left its colours, its filter and its illustration.
- Cleveland Museum of Art Open Access (CC0) coin and textile photography, and Wikimedia Commons: took crops that show a
  material's surface rather than the object; left the museum labels.

### Cost, measured

Script added: 0 KB on both routes (static documents). `audit_url` on our own dev build: `/ventures` no frames at rest, 1 long
task of 66 ms (the shell's own hydration); `/services` worst frame 59 ms, no long task (the shell's idle globe). The
accessibility census of the MCP needs Playwright in its own install and could not run; contrast, focus, RTL, 390px
overflow and reduced motion were checked in a browser instead (contact sheets under the scratchpad, not committed).
