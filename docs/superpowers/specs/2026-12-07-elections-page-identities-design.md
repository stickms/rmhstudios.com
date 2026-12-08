# RMH Elections (/elections): design document, 2026-12-07

> **Superseded in part (2026-12-07):** the pages now share one scheme, "the returns edition"; where this file
> and `2026-12-07-elections-site-scheme.md` differ, the site scheme wins. The page concepts below still stand.


Scope: `app/routes/elections.tsx`, `app/routes/elections/**` (index and one `$section` route record for nine pages),
`components/elections/**`, `lib/elections/**`. This is the SR1 record for the elections page identities. Chunk 1
(overview, map, races, calendar) is built; the other six pages follow in later chunks.

## 0. What is there today (contact sheets taken before the redesign, 1280 and 390)

Ten templates, all one design: a cream "Rococo republic" ground, gilt-framed panels with corner filigree, a plum ribbon
eyebrow, a centred two-tone Rozha One title ("The _map_", "All the _races_", "Paint your _map_"), a filigree rule, a
centred lede, then a `Panel` with a centred h2 and a gold frame, alternating with a navy band. Same masthead, same
purple ticker, same swag at the top of every page, same rosettes at the sides of every title. What repeats: PageHead,
Panel `frame`, ribbon, filigree, rosette, navy band, centred everything. On a thumbnail sheet the nine sub-pages are one
page. The 390 layouts stack the same blocks. The data panels (tile map, explorer, predictor, wire) are good and stay;
the baroque dressing is what goes. Live data stays dense, fast and legible, so the data components keep their props,
hooks and polling; the pages around them change.

## 1. Page inventory

| #   | URL                        | Route / component                                            | Public (sitemap) | Components it keeps                                                                                            |
| --- | -------------------------- | ------------------------------------------------------------ | ---------------- | -------------------------------------------------------------------------------------------------------------- |
| 1   | `/elections`               | `routes/elections/index.tsx` -> `site/OverviewPage`          | yes              | Hero (countdown/headline), `Chamber`/`BalanceOfPower`, `NailBiters`, `MyStates`, bulletin, room list, `Ticker` |
| 2   | `/elections/map`           | `$section` -> `MapPage`                                      | yes              | `StateMap` (`tilegrid.ts`), `StateBallot`, `?state=`                                                           |
| 3   | `/elections/races`         | `$section` -> `RacesPage`                                    | yes              | `RaceExplorer`, `RaceCard`, `?race=` (id or `PA-G-S` key), facts counters                                      |
| 4   | `/elections/ballot`        | `$section` -> `BallotPage`                                   | yes              | `BallotMeasures`, `OtherOffices`, "reading a measure" explainer                                                |
| 5   | `/elections/forecast`      | `$section` -> `ForecastPage`                                 | yes              | `PredictionPainter`, `ShareBar`, `MarketsPanel`, `?p=` share links, general-election gate                      |
| 6   | `/elections/leagues`       | `$section` -> `LeaguesPage`                                  | yes              | `LeaguePanel`, `?league=` invites, three-step "how a league runs"                                              |
| 7   | `/elections/calendar`      | `$section` -> `CalendarPage`                                 | yes              | `PollClosings`, `CalendarPanel` (primaries/specials, cycle switch), three "acts"                               |
| 8   | `/elections/newswire`      | `$section` -> `NewswirePage`                                 | yes              | `AiDesk`, `NightTimeline`, `NewsWire`, `AlertsPanel`                                                           |
| 9   | `/elections/watch`         | `$section` -> `WatchPage`                                    | yes              | `WatchParty`, `ElectionChat`, `RoomLobby`, `?room=`                                                            |
| 10  | `/elections/methodology`   | `$section` -> `MethodologyPage`                              | yes              | PinnedSteps chain, flythrough sections, definition lists (calls, swing, grading, AI desk, limits)              |
| 11  | unknown `$section`, errors | `StatusPage` (`ElectionsNotFoundPage`, `ElectionsErrorPage`) | no               | Bare chrome, no data                                                                                           |

Not pages but overlays that stay: Briefing Room overlay (`room/RoomOverlay`), menu overlay, route curtain. Legacy links
(`?p=`, `?league=`, `?race=`, `?state=`, `#race-<key>`, `#markets`) resolve through `lib/elections/site.ts`
`legacyTarget` and must keep landing on the same pages with the same params. `?cycle=` and `?room=` keep travelling
through `ElLink`. The live store in `site/context.tsx` (one poll, one event stream) stays above the `<Outlet/>`.

## 2. Brand thread: what stays shared, and why

The visitor must know they are on RMH Elections while every page looks like itself. The thread is chrome plus a
vocabulary of meaning, not a look.

1. **The count bar (nav).** One slim ink bar, `#101418`, text `#f1ede2` (15.8:1), 44px tall, on every page and in the
   error pages. Left: wordmark "RMH Elections" in Space Grotesk 700, 15px, tracking 0, beside the **gate tally mark**
   (four vertical strokes and one diagonal, 20px SVG, `currentColor`). Middle: the nine pages as an index, `01 Map` to
   `09 Method`, Space Mono 12px tabular, the current page marked by a 2px underline and `aria-current`. Right: the cycle
   select and the Briefing Room button (existing controls), then a **count lamp**: a 10px amber `#ffb000` square plus
   the text `LIVE 214/470 called` (called/total from `buildFacts`) or `OPEN IN 701d` before polls. The lamp has a word,
   so state is never colour alone; it does not pulse under reduced motion and only updates on the poll tick. The bar
   replaces the masthead, the nav row, the swag and the ticker band. The headline `Ticker` survives as an opt-in strip
   _inside the Overview and Newswire pages_, not on every page.
2. **The party code.** Democratic, Republican, other and toss-up keep a fixed grammar everywhere: a letter (`D`, `R`,
   `I`, `T`), a pattern (solid, diagonal hatch, dots, cross-hatch), and a hue tuned per page ground (every pair is in
   the page's contrast table). This is what lets a result read on a tile, a row, a flap and a button without a legend.
   It also meets "not colour alone". The old purple "Dem" is retired from results; blue/red is the real-world code and
   the tile legend already uses it.
3. **The footer: a colophon, one plain row.** Ink bar like the nav: provenance sentence ("Results, ratings and race
   calls come from a free public results feed and can lag... Calls are projections, not certifications"), the nine
   links, the `vote.gov` line, "RMH Studios" link. No filigree, no gilt. Space Grotesk 14px, 4.5:1 or better.
4. **The menu overlay (mobile).** Full-height ink sheet with the nine pages as a numbered list, each line showing a
   one-line live status from the store (`02 Map  214/470 called`, `07 Calendar  next close 7:00 pm ET`), 56px rows.
   Inert background and focus return stay as in `Layout.tsx`.
5. **The 404 and error page**: a spoiled ballot, see section 13.
6. **Scoped palettes mechanism.** `components/elections/elections.css` today defines one `--el-*` group on `.el-root`.
   Replace it with: (a) a thin `--el-*` chrome group (bar, footer, focus ring `outline: 2px solid currentColor`, party
   hues as `--el-d`, `--el-r`, `--el-i`), and (b) one **page group** per template, bound by a `data-page` attribute set
   on the `<main>` wrapper by `SectionPage` (`data-page="map"` etc.):
   `.el-root [data-page="map"] { --pg-bg; --pg-ink; --pg-muted; --pg-accent; --pg-d; --pg-r; --pg-rule; --pg-display; --pg-body; --pg-mono }`.
   Page CSS only reads `--pg-*`, so no colour is typed into a class string. Each page's stylesheet is its own file
   (`components/elections/pages/<page>.css`) delivered through `head().links` for that section only (the `$section`
   route already switches on `params.section` in `head`), together with that page's font CSS. The `bg-site-*` day/night
   tokens do not reach this microsite and are not meant to: it stays a light-or-own-ground microsite outside the site
   shell, as today (`theme-color` meta moves per page).
7. **Body and data faces stay: Space Grotesk (body) and Space Mono (numerals).** Continuity of reading. Display faces
   are per page (below). Rozha One and its preload leave the root layout; only the pages that need a face load it.
8. **Motion vocabulary in the chrome**: nothing but the lamp and a 160ms underline slide. The route curtain (plum sweep)
   is removed; a page change is a 120ms opacity swap of `<main>`.

### Contact-sheet test

At thumbnail size: Overview = amber on charcoal; Map = sage atlas; Races = newsprint columns; Ballot = white form with
red dropout ink; Forecast = yellow poster; Leagues = green felt board; Calendar = white Swiss timetable with yellow
bands; Newswire = teletype paper; Watch = indigo monitor wall; Method = kraft envelope; 404 = a ballot with a stamp.
Only the bar and footer repeat.

## 3. References (SR1)

- NYT Election Night live board and "needle" lineage,
  https://www.nytimes.com/interactive/2024/11/05/us/elections/results-president.html : took the idea that the board's
  first job is _what is still uncalled_, and the discipline of showing remaining votes beside the lead. Left its layout,
  its needle, its type and its colours.
- Chicago Daily News / 1948 election-night newsroom returns boards (Library of Congress Free to Use sets,
  https://www.loc.gov/free-to-use/elections/ ): took the physical returns board, a wall of tallied columns in condensed
  capitals, chalk-and-lamp feel, called races pinned at the top. Left period photographs (not shipped; look only).
- Awwwards Nominee, Shelter Dog Wait Times (furlyo.com, found through the Awwwards MCP, slug `shelter-dog-wait-times`,
  https://furlyo.com/t/shelter-dog-wait-times/ ): took the pattern of one counted dataset carrying the whole page, with
  counts as the typography rather than as a widget. Left its illustration and layout.
- The Pudding, https://pudding.cool : took the habit of annotating a chart in the margin in sentences (used on Races and
  Method) and tabular figures at display size. Left its scrolly-telling shells.
- E. J. Marey's train-schedule graph (the "Marey chart", as redrawn in Tufte, _The Visual Display of Quantitative
  Information_, 1983, p. 31): took the form for Calendar: stations on one axis, time on the other, trains as diagonal
  lines. Left the book's drawing; the chart is redrawn from our own closing-time data.
- Solari split-flap departure boards (Santa Maria Novella / Milan Centrale, as seen on Fonts In Use,
  https://fontsinuse.com/ ): took the flap as the unit for a name and a score, the 14:7 flap proportion and the half-
  second turn. Left their typeface (Akzidenz derivative); we set Space Mono.
- Optical-scan ballots (Hart/ES&S style, public sample ballots from county election offices): took the oval targets,
  timing marks along the edge and the drop-out red form ink. Left every real jurisdiction's wording and marks.
- 1960s AP teletype copy and the Model 15 printing telegraph: took the wire format (dateline, `BULLETIN`, `URGENT`,
  `FLASH`, five-bar end-of-take marks) and the bell. Left the Baudot glyph set.
- Müller-Brockmann concert posters (Zurich Tonhalle, 1950s-60s), Museum für Gestaltung Zurich collection,
  https://www.emuseum.ch/ : took the single-colour ground with one black geometry that carries the idea (for Forecast).
  Left the arcs and the Akzidenz setting.
- Evidence envelopes and chain-of-custody tags (US National Archives record-handling pictures): took the manila/kraft
  ground, the string-and-eyelet tag, and numbered custody lines. Left real form numbers.
- Smithsonian NMAH political button collection, https://www.si.edu/collections (e.g. "Vote Button", nmah_1182175): took
  the proportions of a pin-back button (diameter to rim ratio, 1.0 : 0.88), the rim lettering and the curl of the
  lithographed edge. Left any candidate's name, face or slogan.
- Broadcast multiview monitor walls (TV control rooms, "tally" lights, lower-third bars): took the one-bar lower-third
  and a tally light that is on only for the channel on air. Left any network's graphics.

Every page template has at least one reference above of a different medium (print, instrument, museum object,
film/broadcast, form).

## 4. Fonts (all loaded per page via `app/fonts/elections.css` extensions; Fontsource, self-hosted, `font-display: optional` on the display face with the Latin file preloaded by that section's `head()`)

Checked: not used by any other venture file in `app/fonts/` (grep of `font-family` there on 2026-12-07 shows Spectral,
Playfair Display, EB Garamond, Lora, Alegreya, Source Serif 4, Great Vibes, Cormorant (SC), Bodoni Moda, Newsreader,
Fraunces, Cinzel, Press Start 2P, IBM Plex Sans and Mono, JetBrains Mono, Archivo, Marcellus, IM Fell, Italiana, Rozha
One, Pinyon, Patrick Hand, UnifrakturMaguntia). Shared deliberately: Space Grotesk, Space Mono (this site's own), Source
Serif 4 and IBM Plex Mono (already vendored; used only as text/mono on Method).

| Page        | Display face                                                                             | Source / licence (read on the Fontsource page)                                                                 | Also                                  |
| ----------- | ---------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------- | ------------------------------------- |
| Overview    | Big Shoulders Display 800/900                                                            | `@fontsource-variable/big-shoulders-display`, OFL-1.1 (Google Fonts, Chicago's signage face)                   | Space Mono numerals                   |
| Map         | Anybody (variable wght; use the wdth file if the package ships it, else weights 300-900) | Fontsource `anybody`, OFL-1.1 (page checked: weights 100-900; wdth axis not confirmed, fall back to wght only) | Space Mono                            |
| Races       | Old Standard TT 400/700/italic                                                           | `@fontsource/old-standard-tt`, OFL-1.1 (checked)                                                               | Space Grotesk for filters             |
| Ballot      | Libre Franklin 800/900                                                                   | `@fontsource-variable/libre-franklin`, OFL-1.1 (Google Fonts)                                                  | Courier Prime 400/700 for entries     |
| Forecast    | Alfa Slab One 400                                                                        | `@fontsource/alfa-slab-one`, OFL-1.1 (Google Fonts)                                                            | Space Grotesk                         |
| Leagues     | Space Mono 700 at flap size                                                              | already vendored, OFL-1.1                                                                                      | Space Grotesk                         |
| Calendar    | Overpass 800 + Overpass Mono                                                             | `@fontsource-variable/overpass`, `overpass-mono`, OFL-1.1 (Highway Gothic descendant)                          | none                                  |
| Newswire    | Special Elite 400 (datelines only)                                                       | `@fontsource/special-elite`, **Apache-2.0** (checked; shelf row "Google Fonts": `credit`)                      | Literata (vendored) for dispatch text |
| Watch       | Barlow Semi Condensed 600/700                                                            | `@fontsource/barlow-semi-condensed`, OFL-1.1 (Google Fonts)                                                    | Space Mono                            |
| Methodology | Instrument Serif 400 + italic                                                            | `@fontsource/instrument-serif`, OFL-1.1 (Google Fonts)                                                         | Source Serif 4 text, IBM Plex Mono    |
| 404         | Libre Franklin 900 (from Ballot) + Courier Prime                                         | as above                                                                                                       | none                                  |

Licence text for each new family ships beside the files; the Anybody wdth axis and the Libre Franklin / Overpass
variable package names must be confirmed against Fontsource at install (a name that differs only changes the import).
Arabic: display faces are Latin only; `[lang=ar]` falls back to IBM Plex Sans Arabic (OFL-1.1, already in the reader's
catalogue per `docs/design-sources.md`) for display and body; no letterspacing is applied under `[lang=ar]`. Each face
adds roughly 20-45 KB woff2 for its Latin subset, loaded only on its page; the root layout loses Rozha One (about 18 KB)
and gains none.

New asset rows go in a new `app/fonts/CREDITS.md` section for Elections (this folder has no record today) and in
`public/elections/CREDITS.md` for pictures (the folder has `briefer-*.webp` and `fx/` with no record: the gate lists it
as baselined, so adding files means adding rows and a note that the older files are unchecked).

## 5. Page 1: Overview `/elections`

- **Concept.** The returns board on a newsroom wall: what has been called, what is still open, who has the chambers.
- **Layout grammar.** Instrument/dashboard on a 12-column board with hard rows (no panels): a full-width **board
  header** row (title, countdown or headline), then a two-column body where the left 8 columns hold the chambers and the
  called/open ledger and the right 4 columns are a sticky "uncalled" rail. Rows divided by 1px rules, not frames.
  Left-aligned throughout.
- **Palette** (`data-page="overview"`): ground `#15130f`, ink `#eef0f2` (16.2:1), muted `#a4aeb8` (8.2:1), accent amber
  `#ffb000` (10.1:1), D `#7aaeff` (8.2:1), R `#ff8277` (7.7:1), rule `#3a352c` (3.6:1 on ground, decorative; control
  borders use `#8a8374`, 4.9:1).
- **Typography.** Big Shoulders Display 900, uppercase, 15vw clamp(88px, 15vw, 224px), line-height 0.84, tracking
  -0.01em, for the year and office ("2028 PRESIDENT" on two lines, `text-wrap: balance`); counters in Space Mono tabular
  at 40px; body Space Grotesk 17px/1.5, 62ch. Section labels Space Mono 12px uppercase, tracking 0.08em (allowed again
  since 2026-12-06).
- **Signature: the tally wall.** A single SVG/CSS element that is the page: all races as a **grid of tally gates**, one
  gate per called race grouped by office (President 1, Senate 35, Governors 36, House 435 as small squares in a
  `shape-rendering: crispEdges` grid), each square filled with the party code (solid D, hatched R, dotted I), uncalled
  squares as outlined empty boxes. It _is_ the counter: 214 filled of 470 reads at a glance. Built as one inline SVG
  `<rect>` field (about 520 nodes, written in a single pass from `snapshot.races`, `React.memo` per office group), no
  canvas. Driven by `ElectionsLiveProvider` snapshot; when a race is called the square flips fill with a 240ms
  `steps(4)` change and the board header's counters tick. Hover/focus on a square shows race name + margin in a
  fixed-position caption (keyboard: squares are in a roving-tabindex group per office, `aria-label` "Pennsylvania
  Senate, called, Republican hold"). The hemicycle (`Chamber.tsx`) stays as the balance-of-power instrument beside it.
  Pre-election: the wall is empty boxes and the countdown (days/hrs/min/sec in Big Shoulders at 96px) sits in the
  header.
- **Motion + still path.** On load the wall fills row by row at 4ms per square once (about 2s), GSAP `stagger` already
  in the bundle chunk of this page. Reduced motion or `motionStill()`: fully drawn, counters change without tween, no
  fill animation. Countdown updates once a second only while the tab is visible.
- **Assets.** Big Shoulders Display (above). John Kiriakou briefing portrait stays (existing, `BriefingPortrait`), now a
  96px duotone (ink and amber, CSS `mix-blend-mode: multiply` on `#ffb000`) beside the bulletin, not a hero cutout. No
  new picture. Record row: `app/fonts/CREDITS.md` Big Shoulders Display.
- **Must keep.** Countdown or live headline, hero CTAs (the board, paint your map, share, bet coins) as one row of text
  links with arrows, chamber hemicycle, races to watch (`NailBiters`, `MyStates`), the bulletin from the AI desk, links
  to all nine rooms (as an index list `01..09` with the one-line description and a status, replacing the carousel),
  error state with retry, `Ticker` as an opt-in strip.
- **Cost.** About 22 KB gz page chunk plus 38 KB font; 520 SVG rects update only on snapshot diff (target under 4ms per
  update, no long tasks); fallback is static SVG already (no WebGL).

## 6. Page 2: Map `/elections/map`

- **Concept.** An atlas plate where every state is one equal tile, so a vote in Wyoming weighs the same as California.
- **Layout grammar.** Map-first: tile map fills the viewport width at the left 7 of 12 columns, an index "legend and
  folio" on the right; below the fold the down-ballot panel as an atlas gazetteer (a ruled table). Page titled by a
  running head ("Plate 2. The fifty tiles") in small caps, not a hero.
- **Palette** (`data-page="map"`): ground `#dfe7e4`, ink `#17231f` (12.9:1), muted `#44524c` (6.5:1), accent `#0b5c4d`
  (6.3:1), D `#1d4e9e` (6.3:1), R `#a62a22` (5.6:1), tile empty fill `#eef3f1`, tile border `#4f5d57` (above 5:1, for
  the 3:1 control boundary).
- **Typography.** Anybody 800 for the state postal codes at 28px inside tiles and the plate title at 64px; Space Mono
  11px for folio numbers; Space Grotesk body 16px. No two-tone titles.
- **Signature: the margin-weighted tile.** Each tile (existing `tilegrid.ts` positions, existing selection logic)
  carries inside it a **vertical margin gauge**: a 4px column whose height is the lead (0 to 20 points) and whose fill
  is the party pattern, plus a pending count as a row of up to 5 dots for uncalled counties' share. So two states both
  "Lean D" differ by gauge and dots. Built as an SVG `<g>` per tile (51 tiles, about 300 nodes), driven by
  `snapshot.races` filtered by the office tab (President / Senate / House / Governors); selecting a state opens the
  folio on the right with the state's races (`StateBallot` content) and writes `?state=`. House tab shows the share of
  districts called as a stacked bar inside the tile.
- **Motion + still path.** Switching the office tab re-lays the gauges with a 200ms `cubic-bezier(.2,.7,.2,1)` height
  transition; the page-entry `ClipReveal` curtain is dropped. Still path: gauges snap, same content.
- **Assets.** Anybody (font). No picture. A 2px paper-grain `feTurbulence` filter is NOT used (cost); ground is flat.
- **Must keep.** Four office tabs, the tile board with keyboard selection, legend (all six states), click or tap to open
  a state, `?state=` deep link, `setWireState` coupling to the wire, down-ballot panel (`StateBallot`): statewide
  measures, local city and county questions and local races with live yes/no counts and the "needs to pass" threshold.
- **Cost.** Under 20 KB gz; no new dependencies; tile update below 2ms.

## 7. Page 3: Races `/elections/races`

- **Concept.** The printed returns table of a broadsheet, every contest in dense ruled columns, sortable by closeness.
- **Layout grammar.** Ledger/table-first, newspaper column grid: a 12-col page with a 3-col sticky left "filter gutter"
  (search, office, status, sort as underlined text toggles) and a 9-col multi-column table (`column-count: 2` at 1280, 1
  at 390) of race rows. Pinned race (`?race=`) opens as an inline expanded entry (a _box item_ with a double rule), not
  a modal.
- **Palette** (`data-page="races"`): ground `#efe6d2` newsprint, ink `#1b1712` (14.4:1), muted `#5a5040` (6.4:1), rule
  red `#8c1d18` (7.3:1), D `#1d4e9e` (6.4:1), R `#8c1d18` (7.3:1, the same as rule red; R is always hatched too).
- **Typography.** Old Standard TT 700 at 56px for the running head ("Returns"), roman 17px/1.35 for race names, italic
  for incumbent notes; figures in Space Mono 14px tabular, right-aligned on decimal points; body copy 15px. Headlines
  sit flush left with hanging quotes.
- **Signature: the margin strip.** Every row ends in a **fixed-length bar centered on zero** (a 120px diverging "margin
  strip", D left, R right, scaled to a 30-point domain, with an uncounted-share hatch at the outer edge), so a
  thousand-row ledger scans as a vertical spine of colour. A header row of the same strip type aggregates the filtered
  set ("filtered: 41 races, net R+3 seats"). Built as plain CSS (`linear-gradient` bars with CSS variables `--m`, `--u`
  set inline from each race), no per-row SVG, so 435+ rows stay cheap; the list is virtualised only if the existing
  explorer already is (keep as is).
- **Motion + still path.** None at rest. Rows whose call changes get a 1.2s underline highlight (not a flash). Still
  path: the highlight is a static marker "NEW" plus the underline. Sorting is an instant reorder.
- **Assets.** Old Standard TT. A newsprint texture is a CSS `repeating-linear-gradient` at 3% alpha, no file.
- **Must keep.** `RaceExplorer` search, office filter, status filter, sort by closest, pinned race via `?race=` (id or
  short key), `RaceCard` details, counters (on the ballot, called, flipped), empty state "Ballots for this election
  aren't published yet" in the ledger voice.
- **Cost.** No new dependency; font 40 KB (2 cuts).

## 8. Page 4: Ballot `/elections/ballot`

- **Concept.** A real optical-scan ballot, so a reader sees a measure the way they will see it in the booth, with live
  yes and no totals printed in the margin.
- **Layout grammar.** Form: a letter-proportioned sheet (max 880px) with a column of **ruled contests** (each a boxed
  row with an oval target), timing marks (a column of black rectangles) down both margins; the sheet sits on a pale
  ground. Two-column inside the sheet at 1280 (measures | offices), one column at 390. Left-aligned.
- **Palette** (`data-page="ballot"`): sheet `#fbf9f1`, ink `#1a1a1a` (16.5:1), muted `#555555` (7.1:1), dropout red
  `#b3261e` (6.2:1) for rules and oval outlines, page ground `#e4e1d6`.
- **Typography.** Libre Franklin 900 uppercase for contest headers at 28px with 0.02em tracking; Courier Prime 15px for
  the measure text and entries (forms are typed); numerals tabular.
- **Signature: the live-filled ovals.** Each measure has two ovals, YES and NO. The oval **fills in proportion to the
  vote**, drawn as a vertical fill from the bottom inside an SVG `clipPath` ellipse (yes 62% fills 62% of the yes oval),
  with the threshold drawn as a tick on both ("needs 50%+1", "needs 60%") and the printed count beside it. Called
  measures stamp "PASSED" or "FAILED" in a rotated, ink-red outline text rubber stamp (CSS `rotate(-4deg)`, 2px border,
  Libre Franklin 900). Data: `lib/elections/measures.ts`, `downballot.ts`. Local-races list under "Down the ballot" is
  the same ovals pattern with candidate names.
- **Motion + still path.** Ovals fill 600ms ease-out once when a row first scrolls in (IntersectionObserver), stamps
  land with a 120ms scale from 1.15 to 1. Still path: filled and stamped, no animation.
- **Assets.** Libre Franklin, Courier Prime (fonts). No picture. Optical-scan style is drawn in SVG.
- **Must keep.** "Reading a measure" explainer (yes / no / threshold) as three marginal notes with hairline leaders, all
  measures list with state filter, local and down-ballot races, live yes/no, passing thresholds, state select
  (`?state=`).
- **Cost.** Under 14 KB gz; one inline SVG per oval (about 60 on screen at most).

## 9. Page 5: Forecast `/elections/forecast`

- **Concept.** A campaign poster that you paint: the electoral map as a field of pin-back buttons you flip red, blue or
  toss-up, then share and be graded.
- **Layout grammar.** Poster: a full-bleed single-colour ground with the map as the one black-ink geometry (Müller-
  Brockmann logic), a vertical stack: oversized call stamp title at the top left, the painter map in the centre bleeding
  off the right edge, a bottom strip with the tally and the share bar; markets sit below the fold as a ledger. At 390
  the map is full-width, the title above.
- **Palette** (`data-page="forecast"`): ground `#f4c430` (11.4:1 with ink `#14120b`), D `#12307a` (7.4:1 on ground), R
  `#8f1a12` (5.5:1 on ground), paper panel `#fbf7ea` for the markets and share bar (17.5:1 with ink), button rim
  `#14120b`.
- **Typography.** Alfa Slab One at clamp(64px, 13vw, 200px), uppercase "CALL IT", line-height 0.88, tracking -0.01em,
  `text-wrap: balance`; body Space Grotesk 18px; counters Space Mono.
- **Signature: the button map.** The painter tiles (existing `PredictionPainter` state model, `predict.ts` encoding for
  `?p=`) are rendered as **pin-back buttons**: circles with a lithograph rim ring (inner circle 0.88 of the outer, as
  measured from the NMAH button), the postal code on the face, the face in solid D, solid R (with the diagonal rim
  hatch), toss-up (split half and half, so it is not colour alone) or unpainted. Tapping cycles the call, with a 90ms
  squash (`scaleY(.9)` then back) and a tick sound from ZzFX (shelf: MIT, `ship`), muted by default and off under
  reduced motion. A running electoral-vote bar spans the bottom: 270 marker line, D from left, R from right, built in
  SVG from the painted state. Shared maps decode `?p=` and show "Their call" plus the live grade when races are called.
- **Motion + still path.** Squash on press only; the vote bar tweens 200ms. Still path: instant state change, no squash,
  no sound.
- **Assets.** Alfa Slab One (font). ZzFX (code, MIT, a few parameter arrays, no audio file). Optional lithograph rim
  reference: NMAH "Vote Button" nmah_1182175 is looked at only (button is drawn in SVG), so no picture is committed. If
  an NMAH item's media is later committed it needs its own page checked for CC0 (the search snippet said some pages
  carry reuse notes) and a `public/elections/CREDITS.md` row.
- **Must keep.** Painter, share bar (`ShareBar`), `?p=` shared maps and grading, league cross-link ("Start or join a
  friends league"), the markets (`MarketsPanel`, coins, odds) with the "open a few weeks before election day" state, the
  general-election gate (`GeneralOnly`) and its back link, the coin-flick `Flip3D` toy can go (decorative): if the owner
  wants it, keep it behind a user toggle; markets content remains.
- **Cost.** About 18 KB gz; no three.js on this page (the coin 3D in `venture-fx` is dropped), which saves about 140 KB
  of a lazy chunk.

## 10. Page 6: Leagues `/elections/leagues`

- **Concept.** A pub's fixture board: friends, their scores and one rank order, flipped letter by letter.
- **Layout grammar.** Scoreboard: a centered-in-viewport board (not centered text) of split-flap rows, 4-8 rows, each
  row `rank | name | score | called right`, over a felt-green ground; "how a league runs" as three numbered chalk lines
  down the right margin; create/join forms below as plain ruled fields. Left-aligned inside a fixed-width board.
- **Palette** (`data-page="leagues"`): ground `#12301f`, chalk `#f2efe4` (12.4:1), muted `#b9c9bb` (8.3:1), gold
  `#f2b705` (7.9:1), flap tile `#1b1b1b` with chalk `#f2efe4` (15.0:1), flap hinge line `#000`.
- **Typography.** Space Mono 700 at 32px inside flaps (28px cap-height, 0.75 em wide cells so 12 letters fit 390px at
  16px mono), all caps; chalk notes in Space Grotesk 16px.
- **Signature: the split-flap rank board.** `LeaguePanel` data (members, ranks, scores) renders as flaps, each character
  a two-halves CSS element (top half `clip-path: inset(0 0 50% 0)` rotating on X with `perspective`, 3D CSS only). When
  a score changes the affected digits cycle through the alphabet at 40ms per flap and land (max 8 flips per cell). Rank
  changes reorder rows with a FLIP transition and a `+2`/`-1` text delta, so movement is never colour alone. Optional
  soft click per flap via ZzFX, muted by default.
- **Motion + still path.** Flap cycle only on data change and first reveal (about 1.2s). Still path: the final
  characters are written immediately; rank deltas show as text.
- **Assets.** Space Mono (existing). No picture. ZzFX (MIT).
- **Must keep.** Create a league, join by code, `?league=` invite links, paint-your-map prompt ("Paint or change your
  map first"), maps lock at first poll close, grading rules (right calls score, blanks and toss-ups never cost), the
  Whip/Teller/Clerk agent trio can go (decorative) but their roles may stay as short chalk lines if the content
  mattered.
- **Cost.** About 9 KB gz plus 0 new fonts. Flap DOM per row is at most 16 cells; max rows 20.

## 11. Page 7: Calendar `/elections/calendar`

- **Concept.** The railway timetable of election night: when each state's last polls close, drawn as trains on a Marey
  chart, and the year's election days as a departures board.
- **Layout grammar.** Timeline/timetable on a Swiss grid: a full-width chart at the top (time on x: 6 pm to 1 am ET, 50
  state lines on y grouped by time zone), a three-column "departures board" below (date, election, state/kind), then the
  three acts as a numbered strip. A white ground with yellow header bands (a `#ffd100` band behind every table heading,
  black text).
- **Palette** (`data-page="calendar"`): ground `#fdfdfb`, ink `#0d0d0d` (19.1:1), muted `#4d4d4d` (8.3:1), signal yellow
  `#ffd100` (13.3:1 with ink), line red `#c8102e` (5.8:1 on ground).
- **Typography.** Overpass 800 uppercase at 64px for the title "Poll closings", Overpass Mono 15px for all times, 24h-
  style `19:00 ET` with am/pm in aria-label; body Overpass 16px.
- **Signature: the Marey closing chart.** 50 horizontal lines (one per state, labelled in 11px left gutter, sorted by
  closing time), each a _station_ with a dot at its close time, joined by a **red diagonal "train"** that runs across
  the chart from the first to the last close (the "wave" of polls closing as the nation turns). A vertical "now" line
  (`#c8102e`, 2px with a label `NOW 20:31`) moves in real time on election night using the store's clock. Called states
  get a filled dot, with the party letter beside it; uncalled hollow. SVG, data from `lib/elections/calendar.ts`
  `PollClosings` times, `D3 scale` (already a dependency: `d3-scale`, `d3-shape`). Hover/focus on a line shows state and
  time.
- **Motion + still path.** The red train draws left-to-right once (900ms, stroke-dashoffset); the "now" line steps once
  a minute. Still path: fully drawn, now line at the current time. Hidden-tab pause.
- **Assets.** Overpass and Overpass Mono. No picture.
- **Must keep.** Poll closings by state with times, `CalendarPanel` (primaries and specials, cycle switch with the
  back-to-general link), the three "acts" copy (polls open, count, call; the three SVG pictures in
  `public/elections/fx/act-*.svg` are replaced by three typeset numerals and may be deleted later), `?cycle=`.
- **Cost.** About 12 KB gz; SVG only.

## 12. Page 8: Newswire `/elections/newswire`

- **Concept.** A teletype running on a roll of copy paper, bulletins at the top, the night's log below.
- **Layout grammar.** Editorial long-read on a vertical paper roll: a single 66ch column on a wide grey desk, the roll
  edges with sprocket holes (CSS radial dots at the margins), items stacked in reverse chronological order; a left
  gutter holds datelines and the right gutter the five-bar end-of-take marks. Three sections on the roll: the AI desk
  (the plain-English bulletin), the Night timeline (calls, flips, closings in order), and the Wire (outside headlines).
  A desk (page ground) wider than the roll shows `AlertsPanel` controls on the right at 1280.
- **Palette** (`data-page="newswire"`): roll `#e8e0c8`, ink `#1d1d1b` (12.8:1), muted `#5a5545` (5.7:1), urgent red
  `#a8001c` (5.9:1), desk ground `#2b2a27` with text `#e8e0c8` (10.9:1; the desk carries chrome only).
- **Typography.** Special Elite 400 for datelines and `BULLETIN`/`URGENT`/`FLASH` tags at 14px uppercase, tracking
  0.06em; dispatch text Literata 17px/1.55 at 64ch; headline of the page "THE WIRE" Special Elite 64px, left.
- **Signature: the live bell.** New items type themselves on the roll as it advances (the existing items render, only
  the newest takes the type-in): a **FLASH** item (a called race or flip from `events.ts`) slides in with its tag in
  red, a text bell glyph `[BEL]` and the five-bar mark; the roll's right-hand mark column counts flashes tonight. The
  user can switch on the sound (ZzFX bell, off by default). Built in CSS with `steps()` for the type-in; no canvas; the
  roll edge is a repeating `radial-gradient` mask.
- **Motion + still path.** Type-in of one new item at 22 characters per second (not looped), roll advance 180ms; still
  path: item appears whole with a "NEW" tag and an `aria-live="polite"` announcement, no sound.
- **Assets.** Special Elite (Apache-2.0, `credit` in the font record), Literata (vendored). ZzFX (MIT).
- **Must keep.** `AiDesk` summary with "From the Briefing Room" lead, `NightTimeline`, `NewsWire` sources (NPR, PBS,
  Politico, the Guardian...), `AlertsPanel` (follow states and push alerts), the empty state.
- **Cost.** About 11 KB gz plus a 30 KB font.

## 13. Page 9: Watch `/elections/watch`

- **Concept.** A control-room monitor wall: streams as tiles with tally lights and lower-third captions, the chat riding
  the side.
- **Layout grammar.** Split-screen wall: a 2x2 monitor grid taking 8 of 12 columns, chat and the room lobby in a
  4-column rail; full-bleed to the viewport edges below the bar (no max-width). At 390 the rail becomes a bottom tab
  (`Chat | Rooms`), one monitor at a time with prev/next.
- **Palette** (`data-page="watch"`): ground `#1a2140`, text `#f4f6fb` (14.5:1), muted `#aab3d6` (7.6:1), tally orange
  `#ff7a2e` (6.1:1 on ground; `#10131f` text on it is 7.1:1), lower-third bar `#f4f6fb` with `#1a2140` text (14.5:1),
  monitor black `#0b0e1a`.
- **Typography.** Barlow Semi Condensed 700 at 28px uppercase in lower thirds, 600 at 16px for chat names; Space Mono
  for the clock and timestamps; no oversized title: the page's name is a small slate "WATCH: CAM 1-4" at 12px.
- **Signature: the tally light.** The monitor that is "on air" (the stream the user has focused, or the one with audio)
  shows a solid orange square plus the word `ON AIR` in its lower-third; the others show `STBY`. Switching sets a 160ms
  cut (instant swap, no cross-fade, like a vision mixer). A **clock** at the wall's top edge shows ET and "polls
  closing: 3 states in 14 min" from calendar data. All driven by `WatchParty` focus and `useLiveStreams`. Built from CSS
  grid and an overlay `div`; no WebGL.
- **Motion + still path.** Cuts only; nothing else moves. Reduced motion identical (cuts are instantaneous).
- **Assets.** Barlow Semi Condensed. No picture; the embedded streams are third-party and unchanged.
- **Must keep.** `WatchParty` (add a stream, follow), `ElectionChat` (live chat and moderation affordances),
  `RoomLobby`, Briefing Room four-pane split (the same four `room/panes`), `?room=` deep link, the Briefing Room
  overlay.
- **Cost.** Chat and streams unchanged; page chunk about 10 KB gz.

## 14. Page 10: Methodology `/elections/methodology`

- **Concept.** The chain of custody: a count travels from the state's feed to your screen in a numbered evidence
  envelope.
- **Layout grammar.** Editorial/long-read with a pinned spine: a kraft evidence-envelope ground, a left 4-column sticky
  column holding the **custody tag** (numbered steps 1-5), the right 7 columns the text for each step in Source Serif at
  66ch, with marginal notes (Plex Mono) in the gutter. Below the chain, the five definition sections (what a call means,
  swing and ratings, grading, the AI desk, limits) as numbered clauses.
- **Palette** (`data-page="methodology"`): kraft `#cdb28a`, ink `#1b140b` (9.0:1), muted `#4a3a22` (5.4:1), stamp red
  `#7a1a14` (5.2:1), tag `#f3ead7` with ink (15.3:1).
- **Typography.** Instrument Serif 400 at clamp(56px, 9vw, 140px), italic for the key word ("How we _count_"), line-
  height 0.95, `text-wrap: balance`; body Source Serif 4 18px/1.6 at 66ch, `text-wrap: pretty`; hashes, feed names and
  timestamps in IBM Plex Mono 13px.
- **Signature: the string tag.** An SVG tag with an eyelet and a **string path** that connects the five numbered steps
  down the sticky column; as the reader scrolls, the string is drawn to the current step (GSAP ScrollTrigger, already in
  `components/elections/motion/gsap.ts` and `PinnedSteps`) and the step's custody line ("Received 20:31:04 ET, feed to
  server, checksum matches") is stamped. The existing flythrough sections are removed (a CSS 3D flythrough here is
  spectacle, not meaning).
- **Motion + still path.** String draws with scroll (scrubbed, 1:1). Reduced motion: the full string is drawn, all five
  custody lines visible, the ScrollTrigger is not created.
- **Assets.** ambientCG "Cardboard 001" (https://ambientcg.com/view?id=Cardboard001, CC0, `ship`; licence read on the
  item's page on 2026-12-07; shelf row "ambientCG"): take the 1K colour map, crop to 512x512 and re-encode as a
  greyscale-multiply WebP (about 50 KB) for the ground texture, tiled; place at `public/elections/method/cardboard.webp`
  with a row in `public/elections/CREDITS.md`. Instrument Serif, Source Serif 4, IBM Plex Mono. Texture is optional at
  weak devices (`lib/low-end.ts`): flat `#cdb28a`.
- **Must keep.** Every clause: the results feed, our server, the cross-check, events, your screen; what a call means;
  swing from 2024, ratings, control; your grade, league ranks, coin markets; the AI desk; limits stated plainly.
- **Cost.** About 12 KB gz plus a 50 KB texture and 60 KB of fonts on this page only.

## 15. Page 11: 404 and error `/elections/<anything-else>`, route errors

- **Concept.** A spoiled ballot: an overvote with a rubber stamp, because the address is wrong.
- **Layout grammar.** Poster of a single object: a ballot sheet fragment centred in the viewport (the only centred
  layout on the site) with two ovals both filled and the stamp "SPOILED" across it; the way home is the line below.
- **Palette** (`data-page="status"`): ground `#f6f6f2`, ink `#111111` (17.4:1), dropout red `#b3261e` (6.2:1 on ground,
  computed with the ballot palette).
- **Typography.** Libre Franklin 900 at 96px for "404" or "ERROR"; Courier Prime for the line; links Space Grotesk.
- **Signature.** The stamp lands once. Still path: stamped.
- **Must keep.** Both pages in bare chrome with no data, a link to the overview and the nine pages, a retry on the error
  page. Instance variance: the 404 shows the bad slug in the ballot's write-in line (escaped).

## 16. Param routes

`/elections/$section` is the only parameterised route, and each of the nine slugs is a different template with its own
`data-page` group. Within a page the instance varies by data: Overview, Map and Races by the selected cycle (the wall's
size and the tile office), Races by the pinned race (the open entry takes the race's party hue and its margin strip),
Map by `?state=` (folio and tile outline), Forecast by the painted `?p=` (a shared map decodes to that button pattern
and the title becomes "THEIR CALL"), Leagues by the league (name set in the flaps) and Calendar by the cycle (primary
days draw a shorter chart; a general election draws the full 50 lines).

## 17. Implementation order

Chunk 1: foundation, Overview and three data pages (one engineer, a few hours each; bundle first).

- Foundation: new count bar, footer, menu overlay, `data-page` palette mechanism and per-section CSS/font loading in
  `head()`, font CSS entries and `app/fonts/CREDITS.md` rows, removal of the curtain, the swags and the ticker from
  chrome. Routes: `/elections` (Overview), `/elections/map`, `/elections/races`, `/elections/calendar`. Chunk 2:
  `/elections/ballot`, `/elections/forecast`, `/elections/leagues`, `/elections/newswire`, `/elections/watch`. Chunk 3:
  `/elections/methodology`, the 404 and error pages, the cleanup (delete `ornament.tsx`, Rozha One files, the three act
  SVGs, the old `PageHead`/`Panel` frame styles), i18n extraction pass and RTL pass, audits and screenshots.

## 18. Risks

- **Budgets.** Each page's chunk and fonts load only for that section. The site-wide entry gains nothing; fonts add
  20-45 KB per page. The wall on Overview is 520 SVG nodes: update only on snapshot diff; verify `audit_url` frame time
  and long tasks and `pnpm check:bundle`. Calendar and Newswire have no WebGL; no page needs three.js, so the cost is
  lower than today's (coin 3D and flythrough removed).
- **Perf.** Polling every 20s plus event stream stays above the outlet; keep memoised per-office groups so one call
  re-renders one group. Races ledger is the heaviest list (435 House rows): keep the existing explorer's windowing.
- **a11y.** Tallies and gauges are SVG: each interactive square is a focusable element with a text name; party never by
  colour alone (letter and hatch); focus ring `2px solid currentColor` on every page ground, checked against each
  palette; 44px targets (tiles on mobile are 44px minimum, so the map becomes a scrollable 8-column board at 390 with
  the same ordering); ovals and flaps have text equivalents; `aria-live="polite"` only for the Newswire and Overview
  "called" counter, throttled to one announcement per 10s.
- **i18n.** Every string through `t('key', { defaultValue })` in `c-elections`; titles are currently split
  (`title1`/`title2` with `<em>`): the new pages use a single key per title, so those keys change and need new keys
  (changed wording = new key) and `pnpm i18n:extract`. Logical properties throughout; the Marey chart and the margin
  strips mirror under `dir=rtl` (the time axis does not mirror, a numeric axis; the margin strip does, D right to left
  per locale convention is NOT assumed: D stays on the left, labelled, in both directions). Display faces are Latin
  only; Arabic falls back as in section 4.
- **Shared registry files.** `lib/elections/site.ts` (section list stays), `lib/elections/site-head.ts` (OG cards:
  `theme-color` per page), `lib/i18n/config.ts` (no new namespace), `app/fonts/elections.css` and
  `lib/fonts/self-hosted.ts` (new preloads per section), `components/venture-fx` (`ClipReveal`, `Flip3D`,
  `MomentumField`, `AgenticBuild`, `Disintegrate` imports are removed from `SectionPage`; the kit itself is untouched),
  `lib/__tests__/design-sources.test.ts` and the asset-provenance baseline (new files under `public/elections/` need
  rows), the sitemap and `route-sources` are unchanged because no URL changes.
- **Open items to confirm at build.** Fontsource package names and the Anybody wdth axis; ZzFX is not yet a dependency
  (inline the 1 KB function instead and note MIT in the record); the Smithsonian button photos are not used.
- **Design risk.** Ten palettes is a lot for one microsite. The bar, footer and party code are the guard rail: every
  page keeps D/R/I/T meaning and the same bar, so no page feels like a different product.

## 20. Programme decisions folded in (2026-12-07)

The cross-site programme deduplicated metaphors and faces. What it changed for Elections:

- `/elections/leagues` is a match programme's league table and a pools coupon, not a split-flap board (the split-flap
  belongs to Ladder's index). Heading face Podkova; Space Mono stays only as the site numeral face.
- `/elections/newswire` is a wire-service roll set in a clean mono (Inconsolata). No distressed typewriter face
  anywhere.
- Display faces: overview Alumni Sans (replaces Big Shoulders Display), map Epilogue (replaces Anybody), races Domine
  (replaces Old Standard TT), calendar Overpass 800 with tabular figures (Overpass Mono dropped), ballot Libre Franklin,
  forecast Alfa Slab One, watch Oswald, methodology Noticia Text, 404 Rozha One. Chrome and body stay Space Grotesk and
  Space Mono.
- Each face is self-hosted (Latin subset, OFL text beside it in `app/fonts/vendor`, a row in `app/fonts/CREDITS.md`) and
  loaded only by the route that uses it, with `font-display: optional` and a preload.

## 21. Chunk 1 as built

Shared chrome (`components/elections/chrome.css`, `site/Layout.tsx`): one dark count bar replaces the masthead, route
curtain, headline ticker and the swag. It carries the nine numbered pages, the cycle select, the Briefing Room link and
a lamp (`LIVE 204/506 called`). The phone menu is a numbered list with one live status line each. The footer is one
band. The marquee is gone: nothing moves while idle.

| Page                  | Identity                                                                                                                                                                                                                                                                                       | Data that stays                                                                                  |
| --------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------ |
| `/elections`          | A scoreboard. Alumni-like giant year, one square per race (`TallyWall`: 35 senate, 36 governors, 435 house, sorted D, R, I, counting, upcoming, roving tabindex, Enter opens the state), three hemicycles, a sticky "Still uncalled" rail, a numbered index of the nine pages with live stats. | polling, `NailBiters`, `MyStates`, `PathPanel`, share, countdown (paused when the tab is hidden) |
| `/elections/map`      | A survey atlas plate on sage. Fifty equal tiles; each carries a lead column (0 to 20 points, in the leader's pattern) and up to five dots of vote still out; a folio aside holds the open state's races or the key.                                                                            | `?state=`, `StateBallot`, room panes sharing `TileGrid`                                          |
| `/elections/races`    | A broadsheet returns table. Newsprint ground, Domine race names, two ruled columns, a margin strip on every row (D left, R right, uncounted vote hatched), filters in a left gutter, a NEW flag for races that changed, an aggregate net strip.                                                | `?race=` (id or short key) auto-opens and scrolls, search, 60 per page                           |
| `/elections/calendar` | A railway timetable. White Swiss grid, signal-yellow bands, a Marey chart (rows are states, x is the closing time ET, a red train path joins them, a NOW line) with the hour table as its text alternative.                                                                                    | `PollClosings`, `CalendarPanel`, cycle switch, the three acts                                    |

Party and result are never colour alone: a letter, a pattern (D solid, R diagonal hatch, I dots, toss-up cross-hatch,
lean dashed outline) and a hue. R and D keep physical left and right in the strips, also in RTL.

## 22. References (SR1)

Ideas and measurements only; no code or assets taken.

| Source                                                                                                                                                                      | What was taken                                                                                                         |
| --------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------- |
| Marey's train schedule (Paris-Lyon, 1885) and Tufte's account of it                                                                                                         | Stations as rows, time as x, one path for the whole night; the chart stays readable as a table                         |
| Swiss and Dutch railway timetables, US highway signage                                                                                                                      | Hour by hour grid, strong yellow headings, tabular figures                                                             |
| Newspaper election-night returns tables                                                                                                                                     | Two ruled columns, margin figures, a double rule under the running head                                                |
| Tile grid cartograms (equal-weight states)                                                                                                                                  | Fifty equal squares so small states are readable and tappable at 44px                                                  |
| Awwwards, Data Visualization tag: Creative Intelligence 2026, Never Just a Building, Jan Decker, Fountain, Shelter Dog Wait Times (taxonomy search, 76 matches, 2026-12-07) | Dense data pages that lead with one number and a rule system; chart captions as plain sentences; restraint with motion |

Awwwards `audit_url` (dev server, loaded machine, 4 s): map page 0 long tasks, 0 layout thrash; calendar page, no data,
25 fps with 8 long tasks (max 179 ms) during dev hydration. `analyze_accessibility` was unavailable (no Playwright in
the MCP); keyboard order, focus ring, 44px targets and reduced motion were checked with our own Playwright probes.

## 23. Chunk 2 as built (ballot, forecast, leagues, newswire, watch)

Chunk-1 fixes first. The map at 390 now fits all eleven columns (about 30px tiles, 2px gaps) with the postal code and
the gauge only; the pending dots moved to a folio line under the plate. The 44px rule is met by an equivalent control
(WCAG 2.5.8): a "Jump to a state" select above the plate. The Overview toss-up column no longer repeats the state name
and reads "{{pct}}% in" or "not counting".

| Page                  | Identity                                                                                                                                                                                                                                                         | Data that stays                                                                    |
| --------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------- |
| `/elections/ballot`   | An optical-scan ballot sheet: timing marks down both edges, a worked sample ("Reading a measure"), contests as ovals that fill from the bottom with the pass threshold as a tick, a stamp (Passed, Failed, Called) once decided. Libre Franklin and Inconsolata. | measures and down-ballot filters, search, polling, 60-per-page behaviour           |
| `/elections/forecast` | A yellow poster. Alfa Slab One "Call it" (or "Their call" when a `?p=` link is open), the John Kiriakou briefing portrait with the honest caption, a pin-back button map, a tally bar with a 270 marker, a scoreboard and the share bar.                         | `?p=` decoding, localStorage picks, fill from ratings, reset, share links, markets |
| `/elections/leagues`  | A match programme: a table (Pos, Player, P, W, L, Pts, Form) plus a pools coupon (1, X, 2 boxes per race). No split-flap, no chalk. Podkova on cream and green.                                                                                                  | create, join, close league, invite link, submit picks                              |
| `/elections/newswire` | A wire roll in clean Inconsolata on a dark desk: the AI desk, the night as takes with FLASH, BULLETIN and ADVISORY tags and a five-bar mark, outside wires, an end mark, "[BEL] n flashes tonight", alerts beside it. No distressed type.                        | event stream, news, summary, alert prefs                                           |
| `/elections/watch`    | A control-room monitor wall in Oswald: a program monitor, preview monitors that cut on click, a tally (ON AIR, STBY), an add-source bar, a slate and an Eastern clock, the next poll closing, chat and rooms in a rail. No iframe loads until a cut.             | rooms, chat, streams, host, join by code                                           |

Deviations, with reasons:

- Ballot sheet is wider than 880px and sets two columns (A measures, B offices) because the contest cards need 420px.
- Forecast: no ZzFX sound; a tap squash only. Sound would add a dependency for no information.
- Leagues: the coupon shows only the viewer's own picks (the API exposes no others) and there is no rank-delta history,
  so no rank arrows.
- Newswire: no type-in effect and no sound; the existing "Chime" preference stays. Text is in the page from the first
  byte.
- Watch: one program monitor plus previews instead of a 2x2 wall; at 390 the previews stack (no prev/next control).
- Controls on the new pages are 44px high; in the forecast map the 31px pin buttons at 390 are covered by the "Call a
  state" select (equivalent control).

New faces: Libre Franklin and Inconsolata (ballot), Alfa Slab One (forecast), Podkova (leagues), Inconsolata (newswire),
Oswald (watch); all SIL OFL, vendored with a CREDITS row each. No new image assets.

## 24. References, chunk 2 (SR1)

Ideas and measurements only; no code or assets taken. The Awwwards MCP returned metadata (title, palette count, tags,
awards), not full design DNA, for these entries, and `incite` returned 503; what is listed is what the tags and
descriptions support.

| Source                                                                                  | What was taken                                                                         |
| --------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------- |
| Awwwards, Poster tag: Poster Co (Honorable Mention, 2025), Skullpture, Lokal Poster Co. | One loud ground, one slab headline, minimal furniture (forecast)                       |
| Awwwards, Sportclub Cambuur (Nominee, 2026)                                             | Fixtures and standings as a plain table with club colour as accent (leagues programme) |
| Awwwards, Never Just a Building (Nominee)                                               | Quiet data captions as sentences, one number per section (ballot "Reading a measure")  |
| Optical-scan (Scantron style) ballots and printed sample ballots                        | Timing marks, oval answers, a printed threshold (ballot)                               |
| Football match programmes and pools coupons                                             | League table with form marks; 1, X, 2 boxes (leagues)                                  |
| Press wire copy (AP, Reuters) and teletype rolls                                        | FLASH, BULLETIN, ADVISORY tags, "[BEL]", "-30-" end mark (newswire)                    |
| Broadcast control rooms, tally lights and camera numbering                              | ON AIR and STBY tally, program and preview monitors (watch)                            |

Checks: `audit_url` (dev server, loaded machine, 4 s): forecast 28 fps, 1 long task (57 ms), 0 layout thrash; watch 23
fps, 5 long tasks (max 250 ms, hydration of chat and rooms), 0 layout thrash. `analyze_accessibility` could not run
(Playwright is not installed for the MCP); our own Playwright probe checked text contrast (no text under 4.5:1), tab
order with a visible focus ring on every stop, target sizes, reduced motion and Arabic at 390.

## 19. Chunk 3 record (2026-12-07): what was built and what changed from the sections above

Where this section and sections 10 to 15 differ, this section is what shipped.

- **Leagues (section 10).** A programme's league table (position, player, P, W, L, points, form as five letters R, W or
  a dash, column heads in small capitals, ruled rows) with a labelled, muted, `aria-hidden` specimen when signed out or
  empty, and a pools coupon: numbered boxes for the marquee races (`lib/elections/marquee.ts`: the closest statewide
  races from the data, else the seven battleground states in a presidential cycle, else the offices), each crossed when
  the painted map calls it, ending in a 48px link to the painter. The store keeps counts, not the order races were
  called in, so form is the counts scaled to five marks and the key says so. The full 1/X/2 coupon stays below the table
  when races exist. Table on the left two thirds; coupon and "how a league runs" on the right.
- **Forecast (section 9).** A snapshot with no races is a ghost painter (fifty dashed tiles, `aria-hidden`, one line in
  Alfa Slab One); the hatch stays only for a snapshot still loading. Baselines of the league line and the share row align.
- **Newswire (section 12).** The controls are a labelled panel level with the roll's top edge: a mode selector on the shared
  `Tabs` (Big moments, Every call, My states), toggles on the shared `Switch`, a state select with chips, all at 44px
  and 13px or more. The roll is 68ch wide and the two read as one machine.
- **Watch (section 13).** Lower-third names break only between words (two lines, then an ellipsis, full name in `title`).
- **Methodology (section 14).** Shipped as a kraft envelope with a luggage tag whose string is drawn to the link being read
  (scrubbed ScrollTrigger on the DOM, no React render per frame), five stamped custody lines, then clauses 6 to 10 on a
  typed form. Faces: Noticia Text (display) and PT Serif (reading text, per the face registry), Space Mono for stamps; the
  doc's Instrument Serif, Source Serif and Plex Mono are not used. The texture is ambientCG Cardboard001 (CC0) compressed
  to a 5 KB shading layer, skipped under Data Saver. The flythrough and tunnel effects are gone.
- **404 and error (section 15).** A spoiled ballot with both ovals filled and the stamp across the contest; the 404 prints
  the bad address on the write-in line. Rozha One is retired from the programme (the face and its vendored files are
  deleted), so these pages use the chrome face (Space Grotesk) and Space Mono. No new face.
- **Cleanup.** Deleted `site/ornament.tsx`, `site/PageHead.tsx` (`Skel` moved to `site/Skel.tsx`), `motion/PinnedSteps.tsx`,
  `motion/useStage.ts`, the venture-fx stylesheet link, Rozha One, and 240 rules (130 classes) of the older gilt layer in
  `elections.css`. The act and damask SVGs were already gone.
- **New references (SR1).** Awwwards Nominee Grafiche Turato (https://graficheturato.it, found through the Awwwards MCP):
  took full-width hairline rows with small labels sitting on the rules, for the league table and the clauses; left its
  colour bars and type. Matchday football programmes and pools coupons (print, 1950s to 1970s): took the table page and the
  numbered-box coupon. Luggage and evidence tags: took the cut corners, eyelet and string.
