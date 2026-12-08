# RMH Ladder (/rmhladder): design document, 2026-12-07

> **Superseded in part (2026-12-08):** the grounds, inks, faces, materials and image recipe per page are replaced by one site scheme, [`2026-12-07-ladder-site-scheme.md`](2026-12-07-ladder-site-scheme.md). This document still owns each page's metaphor and layout.

Scope: design only. Nothing in the repo was edited. Sources read: `design.md`, `docs/design-sources.md`, the brief, every route in
`app/routes/rmhladder*`, the shell (`components/rmhladder/site/*`), the front pages (`components/rmhladder/front/*`), the app components
and `rmhladder.css`. Base screenshots: `/tmp/claude-0/s/499345330735/scratchpad/shots/ladder/base/` (sheets
`ladder-sheet-1280.png`, `ladder-sheet-390.png`).

## 0. The current site, and what repeats

Today the whole site is one design: **Carceri / Scala Regia**, a Piranesi-prison scheme. One parchment ground (`#efe6d2`) with a blueprint grid, Cinzel
capitals for every headline, a framed "Tav. N" cartouche with corner filigree on every page (front pages and app pages alike), rule-bordered boxes with
small caps labels, a sanguine-red primary button, a dark "vault" footer, the Carceri line-drawing hero, a pinned horizontal "stair" scroller on three
front pages, and accordion boxes on the FAQ. Identical across pages: the cartouche (`CornerFiligree`, `Plate`, `Rosette`), `SectionHead` with roman numeral,
`Engrave` reveal, Cinzel `h1`, one palette. On the 1280 sheet the home, how-it-works, rungs and FAQ pages are the same page four times: a framed title
box, then bands of centred headings and ruled rows. Jobs is the same parchment with chips. The app pages sit under the same `lx-app__cartouche` and tab bar.

What was seen and what was not. The four front pages, the jobs list (empty, the local DB has no jobs) and the footer rendered. The ten app pages
(`pipeline`, `offers`, `referrals`, `resume`, ...) redirect to `/login` for a signed-out visitor, and `/rmhladder/jobs/$jobId` has no instance in the
empty database, so for those the design is read from code (components, strings, data shapes listed per page) rather than from a screenshot. Chunk 1
should seed one local member and a handful of jobs to take the "after" screenshots.

## 1. Brand thread: what stays shared, and why

Only chrome is shared. The visitor must know in half a second that they are on RMH Ladder, whatever the page does below the bar.

1. **The rail mark.** A new emblem replaces the arch-and-stair `Emblem`: two vertical rails and seven rungs, inline SVG (original, drawn for the
   project), 20 by 28 at nav size. Seven rungs are the seven pipeline stages. One rung can be **lit** in the page's own accent colour: Jobs and Job detail
   light rung 1 (not applied), Resume and Settings rung 2 (planning), Alerts rung 3, Pipeline rung 4 (applied)... in short each member page lights the
   rung of the stage it serves; Offers lights rung 7; staff pages (Review, Companies, Health) draw the rails with no rung lit; the four front pages light none.
   The wordmark "RMH LADDER" sits beside it in IBM Plex Sans Condensed 700, uppercase, +0.08em. The lit rung is how the chrome picks up the page's accent
   without the chrome ever changing shape.
2. **The chrome bar.** One constant dark bar (`--lxc-bar: #121417`, text `#f2efe8`) 56px high on every page, sticky: rail mark, wordmark, four front links on
   the front tier, the desk tabs on the app tier (the existing `Tabs` component, restyled as a flat underlined strip with the lit-rung glyph as the active
   marker), sign-in / "Your pipeline" button, menu button. Because the bar is always dark and always the same height, every page can be light, dark or
   mid below it.
3. **The menu overlay.** The same `<dialog>`, redrawn: a tall ladder on the inline-start edge (two rails, seven rungs) with each destination as a rung
   label. Front pages hang off the lower rungs, desk pages off the upper ones, grouped as today (The ladder, Your desk, and admin for staff). Focus trap,
   Escape, and 44px targets as now.
4. **The footer ("the foot of the ladder").** Constant dark band, same colour as the bar: wordmark, the two directories, the run line ("Sources are read
   again at 11:00 and 23:00 UTC", with the last-run line where the layout has data), the "← RMH Studios" link and copyright. Drawn once in the layout;
   no page restyles it. Hairline rails run down its inline-start edge as the visual foot of the ladder.
5. **The 404 and error pages.** The rail mark enlarged to 240px with **rung 4 missing** (a gap in the rail drawing), headline "That rung isn't here." and
   links to Jobs and the front page. The error page is the same drawing with the rung snapped and a "Try again" button. These two pages use the chrome
   palette (`#121417` ground) and nothing else.
6. **Chrome type and tokens.** Chrome and every control keep **IBM Plex Sans** (already self-hosted by the ladder) so shared controls from
   `components/rmhladder/ui/*` look at home on every page; the wordmark uses Plex Sans Condensed. Everything else is the page's.
7. **Voice.** Short, specific, true-in-world sentences (design.md section 6): times (11:00 and 23:00 UTC), the 100 evidence points, the 85-point bar, 30 days
   unseen, 300 own jobs, 10 MiB. No "unlock/seamless" copy; the existing copy is already specific and is kept wherever it is substantive.

**Scoped palette mechanism.** `components/rmhladder/rmhladder.css` shrinks to chrome, controls and tokens (the current 2,710 lines are split). Each page
owns a scope class on its root (`.lxp-board`, `.lxp-report`, `.lxp-topo`, ...) which defines a variable group `--p-*` (bg, surface, ink, muted, accent,
accent-ink, line, danger, ok) and re-binds the `--site-*` names the shared controls read (`--site-bg: var(--p-bg)` and so on, as `.lx-root` does today), so
`Button`, `Input`, `Select`, `Tabs`, `Dialog`, `EmptyState` inherit the page's colour. The per-page sheet and its fonts load only with the page
(`head().links` on the route file; for the three `$page` front pages, keyed by slug in `HEADS`). Colour never appears in class strings (lint
`no-raw-palette-color`).

**Fonts new to the site.** Each is OFL-1.1 via Fontsource (npm registry confirmed OFL-1.1 on 2026-12-07 for all but Special Elite, which is Apache-2.0):
Big Shoulders Display, Martian Mono, Young Serif, Bricolage Grotesque, Libre Baskerville, Source Serif 4 (already vendored, reused), IBM Plex Sans
Condensed, Red Hat Display and Red Hat Mono, Sometype Mono, Schibsted Grotesk, Special Elite, Literata (vendored already), Courier Prime, Vollkorn, Mona Sans,
Azeret Mono and Overpass Mono. Re-grep `app/fonts/` before each is added: three sibling designs were being written in parallel (Instrument Serif, Barlow Condensed, Abril
Fatface, Libre Caslon Display, Alfa Slab One, Atkinson Hyperlegible, Unbounded, B612 Mono, Cutive Mono, Anybody are already claimed there). Cinzel, Source Serif
and the old Carceri art leave the ladder; Cinzel stays in `app/fonts/` for `dream-rift`.

## 2. References (SR1)

Whole site:

- [Solari / split-flap departure boards, as reimplemented in open components such as qrion25/splitflap](https://github.com/qrion25/splitflap): took the idea that a
  list of live facts can be a mechanical board that flips only the characters that changed, and the rhythm of one row per fact with fixed-width cells. Left all
  of their code, themes and flap art; ours is own CSS and mono type, and it rests when nothing changes.
- [FAA, "A brief history of the air traffic system" (strip bays described), and SKYbrary's Flight Progress Strips](https://skybrary.aero/index.php/Flight_Progress_Strips):
  took the structure of a strip bay (rows by time, colour-coded strips, designator strips that subdivide a bay) as the model for a pipeline you rearrange by hand.
  Left real strip layouts and any government artwork; our strip fields are our own.
- [The Pudding](https://pudding.cool): took the scroll-narrated data essay as the model for Insights: one claim per screen, the chart doing the talking, figures
  in the text. Left their charts, layouts, copy and scrolly code.
- Whole-site stance: one role per page. [Hoverstat.es](https://www.hoverstat.es) as a reminder that a service site can have a distinct object per page.
  Took nothing concrete; left everything.

Per template:

- Index (instrument): Solari boards above; also [Interface In Game](https://interfaceingame.com) for how game HUDs set fixed-width numeric cells. Took cell
  proportions (about 0.6em wide, 1.5 line height) and a quiet unlit state. Left any screenshot.
- How it works (museum/print): museum condition reports as published by conservation departments (for example the Getty's
  [condition-reporting guidance](https://www.getty.edu/conservation/)): took the sheet furniture (object ID block, numbered observations, a diagram of the object
  with marked areas, a signed line at the foot). Left any report's text or diagrams.
- Rungs (print/map): climbing guidebook topos, as in the open [Mountain Project route pages](https://www.mountainproject.com): took the single line drawn over
  the rock face with numbered belay stations, grade labels and a legend. Left their photos, beta text and topo drawings.
- FAQ (print): UK GCSE and A-level exam papers as scanned in public past-paper archives (for example [Pearson Edexcel past papers](https://qualifications.pearson.com/en/support/support-topics/exams/past-papers.html)):
  took the question numbering "1 (a)", marks in brackets at the line end, the ruled answer space, and "Turn over" at the foot. Left their wording and layouts.
- Jobs (print, tables): the financial-press stock table, [Financial Times markets data pages](https://markets.ft.com/data/) as a viewer: took the dense ruled
  table with right-aligned tabular figures, a warm newsprint ground and small in-row bars. Left their colour exactly (ours is a different pink and a teal) and all code.
- Jobs, added in chunk 2 ([The Fold](https://thefold.news), Awwwards): took the broadsheet masthead (a heavy rule over a ruled dateline row, then a
  very large serif headline set tight) for the ledger's head. Left their 3D paper, colours, copy and code.
- Pipeline, added in chunk 2 ([Never Just a Building](https://neverjustabuilding.org), Awwwards): took the small mono data caption under a quiet dark
  ground and the single lit accent. Left the map, the film and all copy.
- Job detail (technical): component datasheets as published by chip makers (for example [Texas Instruments datasheets](https://www.ti.com/)): took the
  pin-configuration diagram with numbered pins, the "absolute maximum ratings" table, and the features list. Left their figures and part names.
- Pipeline (instrument): flight progress strips and bays (SKYbrary link above). Took the strip anatomy and shelf-by-shelf bay. Left real data blocks.
- Offers (poster): Swiss-style data posters from the [Information is Beautiful](https://informationisbeautiful.net) tradition and Müller-Brockmann concert
  posters: took one flat saturated field, a shared baseline, big numerals and bars that share an axis. Left their pieces.
- Referrals (object): Post-office sorting frames and pigeonhole units. [Wikimedia Commons "Pigeonholes" category](https://commons.wikimedia.org/wiki/Category:Pigeonholes):
  took the grid of labelled slots and the slip half in a slot. Left the photographs.
- Resume (document): redacted government releases (for example the [FOIA reading rooms](https://www.foia.gov)) and editors' margin comments: took the
  black bar as an honest, visible redaction and margin notes. Left the documents.
- Review (print): proofreader's marks (BS 5261 and the Chicago Manual's list): took the mark vocabulary (stet, delete, insert, query) as the resolution
  controls. Left any published chart image; marks are redrawn.
- Alerts (artefact): telegrams and stock-ticker tape; the [Smithsonian's telegram holdings](https://www.si.edu/openaccess) as a look-at: took the all-caps
  strip with STOP as separator and the perforated edge. Left images.
- Insights (web): The Pudding (above) plus [From Data to Viz](https://www.data-to-viz.com) to choose forms: funnel as stepped bars, time-to-response as a dot
  strip, weekly volume as a bar strip. Took the decision tree, no visuals.
- Companies (museum/specimen): the periodic table and the museum specimen cabinet. Took the symbol, number and weight cell and the idea that position carries
  meaning. Left any published table's styling.
- Health (instrument): laboratory oscilloscopes and seismograph drums; [NASA's mission-control consoles](https://www.nasa.gov/nasa-brand-center/images-and-media/) as
  a look-at: took trace on graticule, a tiny status legend in the corner. Left images.
- Settings (object): Dieter Rams for Braun (T3 radio, ET66 calculator) and the [Braun design archive](https://www.vitsoe.com/gb/about/good-design): took the off-white
  panel with a few round controls, an orange accent used once, and the dial as the primary control. Left their products' exact layouts.

## 3. Shelf assets: the whole list

Few and light. Each is committed (never hot-linked), recorded in `public/images/rmhladder/CREDITS.md` (one new folder, one record) and run through
`pnpm images:variants`. Fonts record: licence text is committed beside each vendored face under `app/fonts/vendor/` and each is a row in
`app/fonts/` generation (`pnpm fonts:generate`, `pnpm fonts:vendor`).

| Asset | Source (shelf row) | Item | Licence read | Used by | Cost |
| --- | --- | --- | --- | --- | --- |
| Slate-strata rock | [ambientCG](https://ambientcg.com/a/Rock051), `ship` | Rock051 (photogrammetry; layered strata, a crag-like face), colour map only, 1K | CC0-1.0 (the licence page did not open to the automated reader here; the API answer and the shelf say CC0; a person re-reads it on the day it is taken, SR5) | Rungs: topo ground | one 1600w AVIF, duotoned in the build step, about 90 KB |
| Warm cream paper | [ambientCG](https://ambientcg.com/a/Paper002), `ship` | Paper002 colour map, 1K | CC0-1.0 | FAQ: exam paper grain | tile 512px, about 35 KB WebP |
| White smooth paper | [ambientCG](https://ambientcg.com/a/Paper001), `ship` | Paper001 colour map, 1K | CC0-1.0 | Resume: the sheet | tile 512px, about 30 KB |
| Painted plaster | [ambientCG](https://ambientcg.com/a/PaintedPlaster017), `ship` | PaintedPlaster017 colour map, 1K, tinted celadon with multiply | CC0-1.0 | Referrals: the wall | tile 512px, about 40 KB |
| Fonts | Fontsource, `per item` | See each page; all OFL-1.1 except Special Elite (Apache-2.0, notice file beside it) | per package on npm | per page | 1 or 2 latin files per page, 15 to 60 KB |
| Everything else | original, drawn for the project | the rail mark, flap digits, IC packages, proofreader marks, dial, strips, tape, glyphs | project's own work, one row per file group in the CREDITS record | | SVG and CSS |

The preview thumbnails for these items were looked at on 2026-12-07 (cached under the scratchpad; not committed). Dataset: the live ledger and pipeline data
the app already serves; no static data asset is added.

## 4. Template inventory

| # | Template | URL(s) | Gate | File today |
| - | --- | --- | --- | --- |
| 1 | Index | `/rmhladder` | public | `app/routes/rmhladder/index.tsx`, `front/LandingPage.tsx` |
| 2 | How it works | `/rmhladder/how-it-works` | public | `$page.tsx`, `front/HowItWorksPage.tsx` |
| 3 | The rungs | `/rmhladder/rungs` | public | `$page.tsx`, `front/RungsPage.tsx` |
| 4 | Questions | `/rmhladder/faq` | public | `$page.tsx`, `front/FaqPage.tsx` |
| 5 | Jobs list | `/rmhladder/jobs` | public (save needs sign-in) | `jobs.tsx`, `JobsTable`, `FilterChips` |
| 6 | Job detail | `/rmhladder/jobs/$jobId` | public (track needs sign-in) | `jobs/$jobId.tsx`, `JobDetail` |
| 7 | Pipeline | `/rmhladder/pipeline` | member | `pipeline.tsx`, `PipelineLadder` |
| 8 | Offers | `/rmhladder/offers` | member | `offers.tsx`, `OfferCompare`, `OfferForm` |
| 9 | Referrals | `/rmhladder/referrals` | member | `referrals.tsx`, `ReferralBoard`, `InterviewReports` |
| 10 | Resume | `/rmhladder/resume` | member | `resume.tsx`, `AnswerBankPanel` |
| 11 | Review | `/rmhladder/review` | admin | `review.tsx` |
| 12 | Alerts | `/rmhladder/alerts` | member | `alerts.tsx` |
| 13 | Insights | `/rmhladder/insights` | member | `insights.tsx`, `InsightsView` |
| 14 | Companies | `/rmhladder/companies` | admin | `companies.tsx` |
| 15 | Health | `/rmhladder/health` | admin | `health.tsx` |
| 16 | Settings | `/rmhladder/settings` | member | `settings.tsx`, `SaveSearchDialog` |
| C | Chrome: bar, menu, footer, 404, error, app tab strip | every route | all | `site/Layout.tsx`, `site/StatusPage.tsx`, `site/AppFrame.tsx` |

Sitemap (`urls.txt`): `/rmhladder`, `/rmhladder/faq`, `/rmhladder/how-it-works`, `/rmhladder/jobs`, `/rmhladder/rungs`. Job details are not listed. Not in the sitemap:
the ten member and admin pages and `/rmhladder/jobs/$jobId`. The three front pages stay one route file (`$page.tsx`, `beforeLoad` 404 for an unknown slug) rendering three
unrelated components. Dialogs that belong to pages (own job, save search, offer form, prep sheet, application packet, answer bank) take their host page's scope.

### Grammar and palette at a glance (no two share either)

| # | Grammar | Ground | Accent | Display face |
| - | --- | --- | --- | --- |
| 1 | Instrument board, rows | `#0e0f0c` warm black | amber `#f2b134` | Big Shoulders Display |
| 2 | Specimen sheet: sticky record plus annotated long-read | `#edf0e8` pale sage | teal `#0e6f68` | Young Serif |
| 3 | Map-first vertical topo, sticky drawing plus pitch notes | `#d9c9a8` sandstone | burnt orange `#8f3405` | Bricolage Grotesque |
| 4 | Exam paper: numbered questions, single narrow column, mark scheme | `#f6f1e3` cream | blue pen `#1f3a9e` | Libre Baskerville |
| 5 | Ledger table with sticky filter rail | `#fbeee1` newsprint | teal `#0b5b57` | Source Serif 4 + Plex Sans Condensed |
| 6 | Datasheet: pinout figure plus ratings tables, two columns | `#eceff0` | green `#0a7a43` | Red Hat Display + Red Hat Mono |
| 7 | Seven shelves, strips slide on each | `#20262b` rack | strip paper `#e9e6da`, amber `#ffcf5a` | Sometype Mono |
| 8 | Poster: shared-axis stacked bars on one field | `#1736c4` cobalt | yellow `#ffd23f` | Schibsted Grotesk |
| 9 | Pigeonhole frame: grid of slots | `#cfd9d4` celadon | oxblood `#8c2f39` | Vollkorn |
| 10 | Document on a desk: sheet with margin notes | `#26262a` desk | highlighter `#ffe14d` | Special Elite |
| 11 | Master-detail galley proof | `#ebe9f2` lilac grey | proof red `#c8102e` | Mona Sans |
| 12 | Single perforated tape on a field | `#571a2a` burgundy | pink `#ffb3a1` | Courier Prime |
| 13 | Scroll-narrated data essay, one chart per screen | `#f6f3ee` | indigo `#2b2d8c`, rust `#b4441c` | Literata |
| 14 | Periodic cabinet: dense matrix with a drawer | `#14213d` midnight | mint `#7be0b0` | Azeret Mono |
| 15 | Scope: traces on a graticule | `#071a1f` blue-black | cyan `#5ce1e6` | Overpass Mono |
| 16 | Control panel faceplate with a dial | `#e8e5de` | LED green `#176a33`, orange `#a83a08` | IBM Plex Sans Condensed |

Faces are not shared between display treatments. IBM Plex Sans is the chrome and body face everywhere; IBM Plex Sans Condensed is the Settings display face and only the small-figure face on Jobs, Insights and Companies tables.

---

## 5. Pages

### 5.1 Index: `/rmhladder`

**Concept.** The board in the hall: today's verified postings as a departure board that flips when a run reads the sources again.

**Layout grammar.** Instrument board, full-bleed, left-aligned. No hero-plus-cards. Top 100svh is the board itself on a dark ground: a 6-column header block
(headline in the first 5, the next-run countdown in the last), then the board rows edge to edge. Below the fold, the page stays on the same dark ground in
three horizontal bands: "How a row gets on the board" (the six method steps as a single row of six labelled fixed-width cells, which link to How it works),
"Three numbers" (2x, 85, 30 as three oversized flap numerals, each with its true sentence), and the "desk" index as a plain two-column list of the six tools
with their one-line descriptions, each link a full row. Footer is the shared one.

**Palette.** Ground `#0e0f0c`, row surface `#181a15`, ink `#f3efe3` (16.7:1 on ground), muted `#a9a89a` (8.0 on ground, 7.3 on surface), amber `#f2b134`
(10.2 on ground; ground on amber 10.2 for the flipped "new" cell), "needs a person" tint `#ff8a73` (8.4), flap seam / grid `#6f7062` (3.8, non-text, above 3:1).
State is never colour alone: "NEW" and "EXPIRING" are words in the status column, and an expiring row also carries a glyph and an underline.

**Typography.** Headline "Every rung, verified." in Big Shoulders Display 800, uppercase, `clamp(64px, 11vw, 168px)`, line height 0.86, tracking +0.005em, three
lines max, `text-wrap: balance`; the board cells in Martian Mono 500 at 15px/22px (width axis 100), tabular; row heights 44px (a touch target as a link).
Body copy stays in IBM Plex Sans 17/1.55, measure 62ch. Section heads are 14px Martian Mono uppercase labels, not display faces.

**Signature element.** *The board.* A DOM list of rows (role `table` semantics: a real `<table>` with `<th scope>`), columns: STATUS (NEW, VERIFIED, EXPIRING),
COMPANY (14 chars), ROLE (22 chars), PROGRAMME (internship, new grad, analyst, rotational), CITY (12), SCORE (the 0 to 100 relevance or verification confidence, 3 digits)
and a 7-rung `RungMeter`-style pip (existing `RungMeter`, redrawn). Each character is a `<span class="flap">` with two stacked halves (top and bottom clip-path), a CSS
`rotateX` flip with `steps()` easing through a short alphabet before landing on the real character (max 6 intermediate glyphs), staggered 18ms per cell from the
left (mirrored under `dir=rtl` the stagger runs from the right but the character order stays LTR: board strings are `dir=ltr`). Data: `LedgerData.topRows` and
`expiringRows` (top matches and expiring soon, 8 rows of each at most), `overview` counts (new this week, verified active, expiring soon) as three big flap
numerals in the header block, and `lastRun` as the "LAST RUN 07:12 UTC" row. The **countdown** to the next 11:00 or 23:00 UTC run is computed on the client from the
clock (no server value), flaps once a minute. Built with CSS transforms on opacity-free layers, no canvas, no three.js, no GSAP. When data is `null` the board
shows the designed "could not be read just now" row instead of fake rows.

**Motion and still path.** On first view the rows flip in from blank over about 1.4 s, top to bottom, once. Afterwards a row re-flips only when its data changes
(a refetch after a run lands, or a minute tick on the countdown). An IntersectionObserver pauses flipping off-screen and the tab's `visibilitychange` stops the timer.
Under `prefers-reduced-motion` or `motionStill()` every cell renders its final character with no flip, no countdown tick animation (the number simply updates each minute).
Optional sound is not included (SR: nothing plays unasked).

**Assets.** Big Shoulders Display (variable, OFL-1.1, `@fontsource-variable/big-shoulders-display`, 1 latin file about 35 KB) and Martian Mono (variable, OFL-1.1,
`@fontsource-variable/martian-mono`, 1 latin file about 45 KB). Record rows: licence text beside each in `app/fonts/vendor/`; both are Fontsource `per item` rows with
their OFL read. No picture.

**Keeps.** The live ledger with its counts, `lastRun` line, top and expiring lists with links to the job, the admin's open-review and member's saved counts
(`openReviewTasks`, `savedCount` as two further numeric cells when present), the six-step method, the three figures (2x runs a day, 85 points, 30 days), the six
tool links (jobs, pipeline, resume, referrals, offers, insights), the CTAs "Browse verified jobs" (primary, an amber rectangle, 44px) and "How the ladder is built".
Head with `buildMeta` and the existing OG card stays.

**Cost.** Estimate: +80 KB fonts, about 6 KB CSS, 4 KB JS (flap hook), no long task (about 400 spans, transforms only). To be measured with `audit_url` on our build.

### 5.2 How it works: `/rmhladder/how-it-works`

**Concept.** A conservation condition report for one job posting, examined in seven steps from the feed to a person's review.

**Layout grammar.** Specimen sheet. Two columns above 960px: a sticky left-hand **record** (about 38%) and a scrolling right-hand column of seven numbered observations
with a rule and a margin ref; below 960px the record becomes a collapsible strip pinned under the bar (a 72px header with the score and the current step) and the
observations run full width. The right column has no card boxes: numbered paragraphs with hanging numerals in the margin, rules between, a table when the step has one.

**Palette.** Sheet `#edf0e8`, ink `#19221d` (14.2:1), muted `#4d5a52` (6.3), teal `#0e6f68` for links and the verified mark (5.2), pencil vermilion `#b8321a` for flags
(5.2), white on teal `#ffffff` 6.0 for the filled stamp. Hairlines `#9fb0a4` (3.0:1 on the sheet, borders only).

**Typography.** Display Young Serif 400 at `clamp(40px, 5.2vw, 76px)` / 1.02, sentence case, tracking -0.01em: "The stair is built twice a day." Observation titles Young Serif 28px.
Body Source Serif 4 18/1.6 at 62ch (the existing text face, the reading voice), tables and the record in IBM Plex Sans Condensed 14px with tabular figures, step labels
in small caps via `font-variant-caps: all-small-caps`. Hanging punctuation on quotes; `text-wrap: pretty`.

**Signature element.** *The specimen record.* A drawn card (SVG plus HTML) of one example posting: a title, company, platform, requisition ID, location and URL, with the
**eight evidence checks as a 100-point gauge**: a horizontal bar with eight labelled segments proportional to the points in `EVIDENCE_POINTS` (feed 40 or page 20, title 15,
company 10, US 15, apply 10, requisition 5, no closed language 5), and a threshold tick at 85 (verified) and 60 (goes to a person). As the reader scrolls steps 1 to 3 (read the
feed, keep the first rungs, verify against the live page) segments fill with a hatch pattern then solid (a pattern so it is not colour alone), and the running total
counts to 100; step 4 swaps the gauge to the relevance weights (`RELEVANCE_POINTS`, max 175 shown as raw points as the page says today); step 5 shows the record
stamped EXPIRED, BROKEN LINK, DUPLICATE, NOT IN THE US or NEEDS A PERSON; steps 6 and 7 show an alert envelope and a hand-written note. Built with an SVG sized to its viewBox,
GSAP ScrollTrigger (route chunk only) setting one `--step` custom property and `stroke-dashoffset`, and the numbers from `how-data.ts` (already the single source for the table
values, so the page cannot drift from `verification.ts` and `scoring.ts`).

**Motion and still path.** Scroll-linked (scrub, 0.4 s smoothing), no pin; the sticky record is plain `position: sticky`. Reduced motion: the gauge is rendered complete at 100
with all eight segments labelled and the step 5 stamp row printed as a static list; ScrollTrigger is not created.

**Assets.** Young Serif (`@fontsource/young-serif`, 400, OFL-1.1, about 25 KB). Everything else drawn. No picture.

**Keeps.** All seven steps with their copy (read the boards at the source with its three bullets and the 11:00 and 23:00 UTC schedule; keep only the first rungs with the seniority
penalties; verify against the live page with the evidence-points table; rank what survives with the relevance-rules table; recheck and retire with its five outcomes; tell you, sparingly;
a person reads the rest), both tables as real `<table>`s with captions, the closing link to the board, and the page head with the breadcrumb JSON-LD.

### 5.3 The rungs: `/rmhladder/rungs`

**Concept.** A climbing-guidebook topo of the pipeline: seven pitches from the foot of the stair to the light at the top, each with a belay, a grade and the tool you carry.

**Layout grammar.** Map-first, vertical scene. At 1280 a sticky drawing fills the inline-end 46% (rock face, one rope line zig-zagging up through seven numbered belay
stations, a legend), and the inline-start 54% scrolls through the seven pitch notes from bottom to top: the page is read upward, so the first note is at the **bottom** of
the scroll container and the page begins scrolled to the foot (a CSS `flex-direction: column-reverse` list with DOM order 1 to 7 preserved for readers). At 390px the drawing
becomes a 220px-tall sticky strip across the top showing only the current station; notes are full width.

**Palette.** Face `#d9c9a8` sandstone (the rock photograph is duotoned into this and `#1b2430`), ink `#1b2430` (9.6:1), muted `#43403a` (6.3), burnt orange `#8f3405` for text on the
ground (4.8), on the dark topo cartouche `#ff8a3d` on `#1b2430` (6.7) and `#f2e9d6` on `#1b2430` (13.0). Off-ladder routes (rejected, withdrawn) are dashed grey descents,
labelled in words.

**Typography.** Bricolage Grotesque variable (opsz and wdth axes, OFL-1.1): station numerals "1" to "7" at `clamp(96px, 14vw, 200px)`, width axis 75 (condensed), weight 800; pitch titles
at 40px, width 100, weight 700, tracking -0.02em, sentence case ("Applied: the first landing"); grade labels "5.6" as small mono-ish figures in tabular Bricolage at 18px. Body IBM
Plex Sans 17/1.6. No all-caps display; the figure scale (200px against 17px) is the hierarchy.

**Signature element.** *The route line.* An SVG overlay (viewBox 1000 by 1800) drawn over the duotoned Rock051 strata: the rope path is one `<path>` whose length is
measured at mount; a small marker (a diamond, not colour only: it also has a "you are here" label) rides it by `getPointAtLength` as the active pitch changes (IntersectionObserver
picks the pitch nearest viewport centre, no scroll listener). Seven station circles are numbered and carry the stage name and a grade (no invented climbing grades: the label at each station is the tool at that stage, from the existing page copy:
"job board", "answer bank and packet", "pipeline editor", "referral board", "prep sheets", "notes and dates", "offer comparison"). A dashed descent off to the side for
Rejected and Withdrawn with the existing "Off the ladder" copy. Built with SVG, one `will-change: transform` marker, and `ScrollTimeline`-free JS; no GSAP needed.

**Motion and still path.** The marker eases between stations over 600 ms (`cubic-bezier(0.2, 0.7, 0.2, 1)`), nothing loops. Reduced motion: the marker jumps, and the drawing is a complete static
route with all seven stations labelled.

**Assets.** [ambientCG Rock051](https://ambientcg.com/a/Rock051) (CC0-1.0, colour map 1K → 1600w AVIF, duotoned in the build, recorded in `public/images/rmhladder/CREDITS.md`, about 90 KB);
Bricolage Grotesque (`@fontsource-variable/bricolage-grotesque`, OFL-1.1, about 60 KB with the width axis). The picture is decorative (alt empty); every station is real text.

**Keeps.** The seven rungs with titles, descriptions and tool lines, the "Off the ladder" section (rejected, withdrawn), the closing prompt "Put your first foot on the stair" with the
link to the board, keyboard stepping between rungs (the old arrow-key behaviour moves focus between pitch notes and the marker follows).

### 5.4 Questions: `/rmhladder/faq`

**Concept.** An exam paper: every question numbered, marks in brackets, and the mark scheme under each.

**Layout grammar.** Exam paper. One narrow column (measure 64ch, centered on a wider cream sheet that is itself left-aligned in the viewport at 1280 with a margin gutter holding
question numbers and marks), three papers: "Paper 1: The board", "Paper 2: Your desk", "Paper 3: Your data" (the three existing groups), each opening with a front-sheet block
(candidate instructions: the "Answer all questions" convention rewritten as "Answers are short. Each says what it costs you." and a time allowance "2 minutes"). Questions
number 1 to 10 across the papers with sub-letters. At the foot of each paper "Turn over" is the link to the next paper (anchor).

**Palette.** Paper `#f6f1e3` with the Paper002 grain, ink `#14110f` (16.7:1), blue pen `#1f3a9e` for answers (8.6), red examiner marks `#b3261e` (5.8), muted `#5b5448` (6.6).
Answers are in the blue pen face and also carry a visible "Answer" label and an indent; a revealed state also changes the control glyph from "Show answer" to "Hide answer"
(not colour alone).

**Typography.** Libre Baskerville 400 and 700 (OFL-1.1): the paper title in 56px at the top, 0.95 leading, tracking -0.01em; questions 20/1.45 bold; answers 17/1.65 italic-free regular; marks
"[2]" in 14px tabular, hung into the inline-end margin. Papers get a headline "Asked on the stair." as the cover sheet title in 88px.

**Signature element.** *The mark scheme.* Each question is a `<details>` (native disclosure, keyboard and screen reader for free) whose summary is the printed question; opening it slides
in a ruled **answer space** with the answer written in blue pen, and a red tick or a bracketed mark appears at the line end for the question's weight (the weight is just the number of
sentences in the answer, so it is true to the data, not invented: "[3]" means three sentences). A running "marks" tally at the foot of a paper counts opened questions as "7 of 9 read".
Built with `<details>` plus a 220 ms height transition via `interpolate-size`/`grid-template-rows` and a CSS-drawn ruled background (`repeating-linear-gradient`, 32px).

**Motion and still path.** One height transition on open and close. Reduced motion: instant. All answers are present in the DOM and print stylesheet opens every `<details>` so the page prints as a
complete paper.

**Assets.** Libre Baskerville (`@fontsource/libre-baskerville`, 400 and 700, OFL-1.1, about 45 KB); [ambientCG Paper002](https://ambientcg.com/a/Paper002) grain tile (CC0-1.0, about 35 KB, row in the CREDITS record).

**Keeps.** All ten questions and answers (jobs sources, what "verified" means, why only US roles, a saved job disappearing, does Ladder apply for me, what happens to my resume, tracking a job found elsewhere,
how often it messages me, deadlines and interviews in my calendar, taking my data or deleting it), grouped as they are today, the closing links to the board and the pipeline.

### 5.5 Jobs list: `/rmhladder/jobs`

**Concept.** The markets page of a financial paper, listing verified roles like quoted prices: pay, freshness and evidence in ruled columns.

**Layout grammar.** Ledger table first. Desktop: a sticky inline-start **filter rail** (240px: program-type checkboxes, cities, pay floor, "highest pay first", sort, save-search) and a
full-width ruled table; the page title is not a headline but a masthead line "412 verified jobs · Tuesday 7 December" (count and date from the data) in a rule-bounded strip. Mobile: the
rail becomes a "Filters (3)" button opening the shared `Sheet`, and rows become two-line entries (company and role; pay and evidence bar) with the same columns recoverable on tap.

**Palette.** Newsprint `#fbeee1`, ink `#2a2623` (13.2:1), muted `#5f5650` (6.3), teal `#0b5b57` (7.0), expiring rust `#9a3412` (6.4), rules `#8c7a6b` (3.6, borders). Row hover `#f4e1cd`.
Expiring and "probable" are labelled words with a glyph; verified rows show a filled bar.

**Typography.** Masthead and company names in Source Serif 4 (600, optical sizes by weight), role titles 17px; the table's figures, pay and dates in IBM Plex Sans Condensed 14px with tabular
figures and right alignment; column heads small-caps 12px with 0.06em tracking; numbers use `font-variant-numeric: tabular-nums slashed-zero`. Sentence case throughout.

**Signature element.** *The evidence bar column.* Each row ends in a 10-segment bar (the verification confidence 0 to 100 in tens: `verified_active` is solid 9 to 10, `verified_probable` hatched 6
to 8) drawn in inline SVG, with the numeric score as text beside it, plus a tiny 30-day freshness tick row (a one-pixel sparkline of days since last seen). Above the table, a **weekly arrival
strip**: a 52px bar chart of postings found per week (derived client-side from the visible list's `postedAt`, no new endpoint) that doubles as a quick filter (click a week to filter to it, keyboard
operable as a radio group). Data: `JobRow.latestVerification.status`, `confidence`, the job's `postedAt`, `deadline`, pay fields (`PayBadge`).

**Motion and still path.** None at rest. Row hover is a background change. Sorting reorders without animation. A skeleton row set for loading (kept). Reduced motion: identical.

**Assets.** No new asset; Source Serif 4 and IBM Plex Sans Condensed (`@fontsource/ibm-plex-sans-condensed`, 400/600, OFL-1.1, about 30 KB).

**Keeps.** Every filter (program types, cities, search, sort by relevance, posted, deadline, pay; pay filter; "highest pay first"), save search (sign-in gated, `SaveSearchDialog`), "Add your own job"
(`AddOwnJobButton`, up to 300), the empty state "No verified jobs match", the "{{count}} verified jobs" count, links to each job, and the "Sign in to save jobs" prompt for visitors. Filter state stays in the URL.

### 5.6 Job detail: `/rmhladder/jobs/$jobId`

**Concept.** The job as a component datasheet: the posting is a part, the verification evidence is its pin configuration.

**Layout grammar.** Datasheet. A two-column sheet above 1000px: inline-start 62% is the part page (part number block, features list, "ratings" tables for role, location, pay, dates and the summary),
inline-end 38% is a sticky **pin configuration** figure and the apply/track controls under it. Numbered sections "1 Features, 2 Description, 3 Pin configuration, 4 Absolute ratings, 5 Ordering"
(Ordering is Apply and track). On mobile the figure leads, then the sections.

**Palette.** Paper `#eceff0`, ink `#101418` (16.0:1), muted `#4a5560` (6.6), signal green `#0a7a43` (4.7), chip body `#14181c` with silver text `#eceff0` (15.4) and gold pin `#d4a72c` (8.0 on the chip).
**Per instance**: a company accent drawn from a checked set of eight hues (all meet 4.5 on `#eceff0`) chosen by a stable hash of `company.name`, applied to the section numerals, the figure's
part-number text and the focus ring; so each company's page reads a little differently. The accent never carries meaning alone.

**Typography.** Red Hat Display 800 at 56px for the role title (sentence case, 1.0 leading), Red Hat Mono 500 13px for part numbers, labels, tables and ratings; body Red Hat Display 400 17/1.6. Section
numerals in Red Hat Mono 700 at 28px.

**Signature element.** *The pin configuration.* An SVG IC package whose 8 pins are the 8 evidence items (fetched, official feed, company, title, US, apply, requisition, no closed language) labelled with
text next to each pin. A pin is **solid with a check glyph** if the evidence is present and **hollow with a cross glyph** if not; the legend says so. The package silhouette varies with the
**programme type** (internship: DIP-8 with two rows of legs; new grad and analyst programmes: a square QFN with pins on four sides; rotational and others: SOIC wide), and the chip's printed markings carry
the company name, requisition ID (or "REQ ?" if absent) and the date-code of the last verification. The `VerificationBadge` text ("Verified role", "Probable") sits under it. Data: `JobDetail`'s `latestVerification`
evidence fields (the evidence object shown above in `VerificationEvidence`), programme type, company. SVG only, 12 KB.

**Motion and still path.** None except a 160 ms pin hover tooltip (also on focus; each pin is focusable with an accessible name "Official feed: present"). Reduced motion: unchanged.

**Assets.** Red Hat Display and Red Hat Mono (`@fontsource-variable/red-hat-display`, `@fontsource/red-hat-mono`, OFL-1.1, about 55 KB total). Package drawings original.

**Keeps.** Job title, company, location ("Location not listed" fallback), relevance, verification with "Last verified {{time}}", role summary, "Apply on {{domain}}" with `safeExternalUrl`, the unavailable-link
message, Save job, Mark as applied, Ignore job, Add your own, the sign-in prompt, back to jobs, and the own-job label `YoursLabel` and controls.

**Instances.** An internship at a bank (DIP-8, blue-grey accent) and a new-grad role at a software company (QFN, plum accent) differ in package, accent, and which pins are hollow; a job with no evidence
record shows the package greyed with all pins hollow and the text "No verification record yet".

### 5.7 Pipeline: `/rmhladder/pipeline`

**Concept.** Flight-progress strips on a seven-shelf rack: each application is a strip you slide up a rung.

**Layout grammar.** Seven shelves (bays) stacked top to bottom with Offer at the top, each shelf a horizontal track with strips sliding inline; a sticky strip-detail drawer on the inline-end (the existing
editor). Not a kanban: a shelf is a row, a strip is a wide one-line object. Rejected and withdrawn rest in a "dead strip" box at the foot, off the rack. Mobile: shelves are accordions with counts; the
editor is a bottom sheet.

**Palette.** Rack `#20262b`, strips `#e9e6da` with `#1a1d1f` text (13.6), shelf labels `#cfd6db` on rack (10.4), amber tab `#ffcf5a` for the selected strip, secondary text on strips `#5a5f63` (5.2),
quiet `#8fa0ad` (5.7). A strip's left tab shows its status pattern: solid (active), hatched (follow-up due), outlined (stale, no change in 14 days) plus a word in the strip.

**Typography.** Sometype Mono 500 (variable, OFL-1.1) at 13px/18px for strip fields; shelf names at 22px in Sometype Mono 700 uppercase +0.06em; counts in 40px tabular. Company in 700, role in 400.

**Signature element.** *The strip.* A 48px-high strip with fixed fields in a CSS grid: company, role (truncated, with title on focus), applied date, follow-up date (amber underlined if due), interview count
(a small chevron pip per interview), resume version, an "own" marker. Move by drag on the strip's grip with pointer events or the existing Arrow Up and Arrow Down keys (retained, with the live-region
announcement "Moved to {{stage}}" already in the code) and a "Move up" and "Move down" button visible in the drawer for touch. When a strip lands a rung, it slides on its shelf with a 180 ms snap and a
tick sound only if the reader has turned sound on (none by default). Data: `applications` with `status`, `appliedDate`, `followUpDate`, `interviews`, `job`.

**Motion and still path.** Drag and a 180 ms settle. Reduced motion: strips move without animation; drag still works, keys still work. No loops.

**Assets.** Sometype Mono (`@fontsource-variable/sometype-mono`, OFL-1.1, about 40 KB). None else.

**Keeps.** Everything: stage change by key and button, the editor (stage, applied date, follow-up date, resume version select, interviews with add and remove, referral name, notes), "Record the offer" and "View the
offer" (the `OfferForm`), exports of applications and calendar, the empty state, add-own-job, the save error line, own-job controls and prep sheet and packet launchers, auth gate redirect to login.

### 5.8 Offers: `/rmhladder/offers`

**Concept.** One poster, one axis: every offer's first-year pay stacked on the same baseline so the largest is plainly the largest.

**Layout grammar.** Poster. A cobalt field with a single horizontal shared axis in the currency (per-currency groups, nothing converted, as the page promises) and one stacked horizontal bar per offer
under it, sorted by first-year total; to the inline-end each offer's name and total in oversized numerals. Compare table (the existing `OfferCompare` details) opens below as a plain white sheet strip. Mobile:
bars become vertical segments in a horizontal scroller with snap, totals above.

**Palette.** Field `#1736c4`, ink white (8.9:1), yellow `#ffd23f` (6.2 on field; black on yellow 13.1), pale bar `#e8ecff` with `#111111` text (16.1), muted on field `#b9c6ff` (5.3). Segments
(base, bonus, sign-on, equity) are distinguished by **pattern and a letter label**: solid, diagonal hatch, dots, cross-hatch, each also labelled B, +, S, E in the bar, never colour alone.

**Typography.** Schibsted Grotesk (variable, OFL-1.1): totals at `clamp(56px, 9vw, 140px)` weight 800, tracking -0.04em, tabular; offer names 28px 700; axis labels 13px tabular; headline "Compare what each
offer pays in a year." in 44px 700 balanced. Body in IBM Plex Sans.

**Signature element.** *The shared-axis stack.* An SVG (one per currency) with a nice-number axis computed from the max total, hairline gridlines each step, one bar per offer made of the four annualised parts
from `lib/rmhladder/offers.ts` (base for a year, target bonus, sign-on, equity per year) with the posted range as a thin whisker where the posting states one; the highest total gets a bracket "Highest" label
(the existing `rb`-less string "Highest"). Hover or focus on a segment shows its dollar figure and basis ("per hour, 40 hours a week") in a tooltip also exposed as a visually-hidden table
(the real `<table>` stays and is the accessible form). No chart library: SVG and 60 lines of scale math.

**Motion and still path.** On load bars grow from the baseline in 400 ms, once, staggered 40 ms. Reduced motion: full-length at once.

**Assets.** Schibsted Grotesk (`@fontsource-variable/schibsted-grotesk`, OFL-1.1, about 45 KB). None else.

**Keeps.** Per-currency totals, nothing converted, status (Open, Accepted, Declined), base salary by hour, month or year with weekly hours, posting range, revised-base note, target bonus percent,
sign-on, equity grant over N years, first-year total, Export CSV, "Offers to record" list with Record the offer (the `OfferForm`), the error state with Try again, loading skeleton, empty state.

### 5.9 Referrals: `/rmhladder/referrals`

**Concept.** A sorting frame: each company is a pigeonhole, each spot a referral member offered, each request a slip half in the slot.

**Layout grammar.** Pigeonhole grid. A wall of slots in an auto-fit grid (min 200px) grouped by company initial band, each hole drawn as a recessed box with a label strip; below the grid two lists in two
columns: "Your offers" (with requests, accept and pass) and "Your requests" (withdraw, reach-out line). The "Offer a referral" action is a labelled hole at the start of the grid. Interview reports
(`InterviewReports`) are a drawer of slips beside the board. Mobile: single column of holes, lists as tabs.

**Palette.** Wall `#cfd9d4` (plaster tint), ink `#15211c` (11.5:1), muted `#3f4f47` (6.0), oxblood `#8c2f39` (5.6 on the wall, 7.8 on slip), slip `#fbfaf5` with `#15211c` text (15.9), oxblood-filled stamp with
`#fbfaf5` text (7.8). Slot states: open (empty slots drawn as lines), one slip in (1 spot left), full, closed (struck-through label).

**Typography.** Vollkorn (variable, OFL-1.1) 700 for company labels at 22px, headline "Open offers" at 64px 800 italic; slip text 15px Vollkorn 500; counts in Vollkorn tabular. Body Plex Sans.

**Signature element.** *The slot.* A recessed box (inset border using two layered gradients, no blur) with the company name on a paper label strip, then `spots` empty-slot lines (one per spot left, from the
data) and one slip per accepted request. Hover or focus lifts a slip 6px (transform only) to reveal "Ask for a referral"; clicking opens the request dialog. Pending requests show as slips half-inserted
(translate 40%) with the word "Waiting"; accepted show fully inserted with "Reach out to {{name}}". Built with CSS grid, transforms, and a PaintedPlaster017 tint as the wall.

**Motion and still path.** Slips slide 200 ms on state change only. Reduced motion: slips are drawn in final position with the status word.

**Assets.** Vollkorn (`@fontsource-variable/vollkorn`, OFL-1.1, about 55 KB); [ambientCG PaintedPlaster017](https://ambientcg.com/a/PaintedPlaster017) (CC0-1.0, multiply-tinted `#cfd9d4`, about 40 KB tile; row in CREDITS).

**Keeps.** Offer a referral, the board filter by company, your offers with open and close, requests with accept and pass, your requests with withdraw and the accepted "Reach out to" contact, the open-offer
list with spots left (`{{count}} spot left`), empty states, status words (Waiting, Accepted, Passed, Withdrawn), interview reports.

### 5.10 Resume: `/rmhladder/resume`

**Concept.** A document on a desk under review: the file is redacted in front of you before any model reads it.

**Layout grammar.** Document on a desk. A charcoal desk with the current resume version as a white sheet, large, centred-left; the margin to its inline-end holds review notes (the AI review: strengths, gaps,
extracted profile to confirm, best role matches) as margin comments connected by short leader lines to the sheet's lines. Older versions are a stack of sheet edges behind the top sheet (a list with
filename, size, version). Upload is a drop area drawn as an inbox tray at the foot of the desk. Mobile: sheet above, comments below as a numbered list.

**Palette.** Desk `#26262a` with text `#e6e4de` (11.9:1), muted `#a9a7a0` (6.3), sheet `#fdfcf8` with ink `#17181a` (17.3), redaction black `#000` on white (21.0), highlighter `#ffe14d` with ink (13.6). Redaction is also
labelled ("redacted: email") and the confirmed state is a "Confirmed" word and a tick, not colour.

**Typography.** Special Elite 400 (Apache-2.0, `@fontsource/special-elite`, about 25 KB, notice file beside it) for stamps and labels ("CONFIDENTIAL", "REDACTED", the page title "Resume" at 72px); the sheet's text and notes in Literata (variable, OFL-1.1, already
vendored) 15/1.5; margin notes 14px with a leader numeral.

**Signature element.** *The redaction pass.* After upload the sheet's text (the redacted extract the server already produces, `lib/rmhladder/resume/redact.ts`, not the original) is shown with black bars laid over
each redacted token (email, phone, address, links) with a label tab. The reader sees exactly what the model will and will not receive, which is the page's promise ("contact details are redacted before any model
reads it"). The AI consent checkbox sits on the sheet like a signature line; the "Review" button is disabled until it is ticked (kept). The bars draw left to right over 500 ms once on first display. Data: the
redacted-text spans from the service (`redact.ts` returns spans with kinds; if the API today returns only the redacted string the bars are derived from the `[REDACTED]` markers in it, which needs no API change).
Built with HTML text plus absolutely positioned `<mark>`-like spans, no canvas.

**Motion and still path.** One-time bar draw. Reduced motion: bars shown drawn. No loops.

**Assets.** Special Elite; Literata (vendored); [ambientCG Paper001](https://ambientcg.com/a/Paper001) as a subtle sheet grain (CC0-1.0, about 30 KB, row in CREDITS).

**Keeps.** Upload PDF or DOCX up to 10 MiB with encryption notice, the consent checkbox, review and review again, version list with download and delete (with confirm), confirm the extracted profile, best role matches, the
answer bank (`AnswerBankPanel`), empty state "No resumes yet", the toasts and error strings.

### 5.11 Review: `/rmhladder/review` (admin)

**Concept.** A galley proof: a queue of postings the pipeline would not decide, each marked up with a proofreader's symbol.

**Layout grammar.** Master-detail inbox, keyboard-first. A narrow list (300px) of open items on the inline-start with a "Open | Resolved" tab strip, and a wide detail galley on the right: the posting's title,
company and URL, the evidence text from the pipeline (`evidence`), opened and resolved metadata, and the resolution marks. Keys: J and K move, 1 to 4 pick a resolution, Enter confirms. Mobile: list then detail as a push.

**Palette.** Galley `#ebe9f2`, ink `#17151f` (15.0:1), muted `#55516a` (6.3), proof red `#c8102e` (4.9), white on red `#ffffff` (5.9), blue pencil `#2f4fd8` for links (5.4).

**Typography.** Mona Sans (variable with width axis, OFL-1.1) 700 at 48px for "Review" in a tight width 85, tracking -0.02em; list items 15px 500; evidence text in Mona Sans 16/1.6 at 70ch; marks' labels 13px uppercase.

**Signature element.** *The mark set.* Four resolution controls drawn as proofreader's marks in SVG (original): stet (dotted underline, "keep as verified"), dele (the curled delete, "retire"), insert caret ("needs more
evidence" if the existing resolutions include it) and query (a circled question mark, "leave open"). The actual resolution names come from the existing code's `resolutions` list; marks are assigned to whichever
resolutions exist, with the word beside each mark, so no meaning rides on the glyph alone. Resolving an item draws the chosen mark in proof red over the galley's title with a 240 ms stroke draw. Data: review tasks
from the route's loader, `resolution` strings, `openedAt` and `resolvedAt`.

**Motion and still path.** Stroke draw on resolve only. Reduced motion: mark appears. No loops.

**Assets.** Mona Sans (`@fontsource-variable/mona-sans`, OFL-1.1, about 70 KB with the width axis). Marks original.

**Keeps.** Open and Resolved tabs, the empty messages ("Queue is clear. Nothing needs a human right now." and "Nothing resolved yet."), resolve actions with their errors ("Could not resolve: {{error}}"), opened and resolved
timestamps, admin gate.

### 5.12 Alerts: `/rmhladder/alerts`

**Concept.** A telegraph tape: each alert is one perforated strip, read top to bottom, new ones punched.

**Layout grammar.** Single column tape. A 560px tape of ivory strips runs down a burgundy field, aligned to the inline-start at 1280 with a wide quiet gutter holding the page title and "Mark all as read" on the
inline-end; strips are separated by cut lines, sprocket holes run down both tape edges. Mobile: tape fills the width.

**Palette.** Field `#571a2a`, text on field `#f6e9e4` (11.2:1), pink `#ffb3a1` (7.7), tape `#f6f0e0` with `#1a1a1a` (15.3), tape muted `#6b5a44` (5.8), red `#b0001f` on tape (6.4) for NEW stamps.

**Typography.** Courier Prime 700 (OFL-1.1) all caps at 17px/1.5, tracking +0.02em, words separated by " STOP " for the alert types as a delimiter motif (the type word, not decoration: "NEW MATCH STOP", "REMINDER STOP");
page title "ALERTS" at 80px Courier Prime 700.

**Signature element.** *The tape.* Strips are `<li>`s with `border-image`-free sprocket holes drawn as a repeating radial-gradient on the strip edges. Unread strips have a row of **punched holes** (five circles) and the word
NEW in red; read strips have none, so state is shape and word. Each strip carries the alert line, the job link, a timestamp in tabular mono. Marking all read "feeds" the tape: the punched holes close left to right in
one 400 ms sweep. Data: the alerts list with `readAt`, job and message.

**Motion and still path.** One sweep on mark-all-read. Reduced motion: instant. A new alert arriving while open slides its strip in 200 ms.

**Assets.** Courier Prime (`@fontsource/courier-prime`, 400 and 700, OFL-1.1, about 30 KB).

**Keeps.** List, unread marking with "Unread" for screen readers, mark all read, per-alert link and read action, empty state "No alerts yet" with its description.

### 5.13 Insights: `/rmhladder/insights`

**Concept.** Your search as a data essay: one chart per screen, each introduced by the sentence it proves.

**Layout grammar.** Scroll-narrated editorial. A single wide column (up to 960px) where each section is a sentence of 56px type on the inline-start and its chart on the inline-end (or below on mobile), one per viewport:
Funnel, Time to first response, Per week, What works, Quiet applications. A sticky range control ("90 days, 1 year, All time") sits at the top. Not a dashboard grid.

**Palette.** Page `#f6f3ee`, ink `#1d1b19` (15.5:1), muted `#5c564f` (6.5), indigo `#2b2d8c` (10.2) for the primary series, rust `#b4441c` (5.0) for the one thing to look at in each chart. Series differ by position and direct labels,
and bars carry values as text.

**Typography.** Literata variable 600 with opsz at 56px for the sentences (the sentence is written from the data: "You sent 24 applications. 9 answered."), chart labels in IBM Plex Sans Condensed 13px tabular. Numbers
in the sentences are set in Literata 800 in indigo.

**Signature element.** *The stepped funnel.* Horizontal bars for Applied, Responded, Interviewing, Final round, Offer, each bar's width the count and a bracket between bars labelled with "{{share}} of the step before"; the
final bar if non-zero gets a rust outline. Beside it a **dot strip** for time to first response (one dot per application with median and 75th percentile ticks), a weekly bar strip with week-starting labels, the
"what works" table by programme and source as a ranked list with inline bars, and the quiet-application list. Built with SVG and the existing view-model in `InsightsView` (its computations stay; the chart
markup is replaced), `Select` for "Quiet after" retained. No library.

**Motion and still path.** Bars and dots draw on first intersection, 500 ms, once. Reduced motion: drawn. No loops.

**Assets.** Literata (vendored); IBM Plex Sans Condensed (added for jobs).

**Keeps.** Range tabs, funnel with step shares, median and 75th percentile response time, per-week counts, what-works breakdown, quiet applications with the "Quiet after" threshold and the patch action
(`QuietPatch`), the "Not enough applications yet" empty state, loading skeleton and error state with Try again.

### 5.14 Companies: `/rmhladder/companies` (admin)

**Concept.** A periodic cabinet: every company on the ladder is an element with a symbol, a priority number and a weight of active jobs.

**Layout grammar.** Dense matrix. A grid of fixed 112 by 96 px cells sorted by priority (rows are priority levels 1 to n, left to right inside the row), a search box and a filter by industry above; selecting a cell opens
a drawer on the inline-end (the old "Details": sources list, enabled, watchlist, priority up and down). A table view toggle ("Table") shows the original sortable table for accessibility and CSV-like scanning; the
default at 390px is the table. The seed list is large (many firms); the grid virtualises rows over 200 cells.

**Palette.** Midnight `#14213d`, cell `#1f2f52` (text `#f1f3f8` 11.9:1, `#a7b4d1` 6.4), mint `#7be0b0` (10.0 on ground, 8.3 on cell) for enabled and watched marks, text `#f1f3f8` on ground 14.4. Disabled cells use a dashed
border and the word OFF, not dimming alone.

**Typography.** Symbol (two letters from the name) in Azeret Mono 700 at 30px, priority number 12px top-left, active-job count 12px tabular bottom-right, name 11px (truncated, full in the drawer). Page title "Companies" in Azeret Mono
700 at 56px. Table view in Plex Sans 14px.

**Signature element.** *The cell.* Symbol, number and weight as above, plus up to four source pips (one per ATS: Greenhouse, Lever, Ashby, SmartRecruiters, Workday: five letters G, L, A, S, W shown as tiny letters in
a row if connected) and a watch star for the watchlist. Keyboard: arrow keys move across the grid (roving tabindex, `role="grid"`), Enter opens the drawer, `+` and `-` change priority with the existing
actions. Built with CSS grid and no chart library.

**Motion and still path.** None except the drawer slide (200 ms). Reduced motion: instant.

**Assets.** Azeret Mono (`@fontsource/azeret-mono`, OFL-1.1, about 30 KB). None else.

**Keeps.** Search, count, per-company priority up and down with the error line, sources, active jobs count, enabled switch, watchlist toggle, details drawer, and the admin gate.

### 5.15 Health: `/rmhladder/health` (admin)

**Concept.** A scope: scrape runs traced over time on a graticule, sources listed as channels with their last-ok times.

**Layout grammar.** Instrument. Top: an alert strip ("Health alerts", or "No active alerts: the pipeline is healthy"); then a row of three channel panels (Review queue with open count, Resume subsystem, Silent sources
over two scrape cycles) and a full-width trace area plotting the last runs; the "Scrape runs" table sits below. No cards in a grid: the panels are bordered cells of one instrument frame.

**Palette.** Ground `#071a1f`, text `#d6f3f4` (15.3:1), cyan trace `#5ce1e6` (11.4), muted `#8fb3b6` (7.9), alert `#ff6b6b` (6.4), graticule `#2f6a73` (2.9, decorative lines only; control and panel borders use `#5ce1e6`).
Alerts carry the word ALERT and a diamond glyph.

**Typography.** Overpass Mono (Fontsource, OFL-1.1) 600 uppercase 12px/16px, tracking +0.08em for labels; readouts 48px tabular; the page title is a 14px label ("RMH LADDER / HEALTH"), not a headline: the instrument is the page.

**Signature element.** *The trace.* An SVG (viewBox 1200 by 240) with a graticule and three overlaid traces from the `Scrape runs` data: found (cyan line), new (cyan dashed), errors (red stems, each a labelled
stem with the count at the top). Hover and focus reveal the run row; the table below is the accessible form. Runs older than 14 are collapsed to a left bracket. Data: run rows (`started`, `duration`, `found`,
`new`, `verified`, `expired`, `errors`).

**Motion and still path.** None after the first 600 ms line draw. No sweeping beam loop (that would be a loop for nothing). Reduced motion: drawn.

**Assets.** Overpass Mono (`@fontsource-variable/overpass-mono`, OFL-1.1, about 35 KB). None else.

**Keeps.** Health alerts and the healthy line, the review-queue count with link, the resume subsystem status ("Object storage and encryption key are configured", "missing: {{item}}"), silent sources
list ("Silent for two scrape cycles (8h)", last ok, last tried, consecutive failures), the runs table with all seven columns, admin gate.

### 5.16 Settings: `/rmhladder/settings`

**Concept.** A control panel faceplate: the alert threshold is a fader and the quiet hours are a 24-hour dial.

**Layout grammar.** Faceplate. One off-white panel with modules separated by screws-and-rules rather than cards: Relevance (fader), Hours (the dial), Places (cities, timezone), Programmes (type toggles), Alerts and digest
(switches), Channels, Saved searches (a list), Calendar. Modules sit on a 12-column grid with labels left and controls right, row heights 56px. Mobile: single column in the same order.

**Palette.** Faceplate `#e8e5de`, ink `#1b1b1a` (13.7:1), muted `#55524b` (6.2), LED green `#176a33` (5.3; white on green 6.7) for "on", orange `#a83a08` (5.1) for the one accent: the dial's quiet arc and the unsaved
marker. On and off are also labelled "On" and "Off" beside every switch.

**Typography.** IBM Plex Sans Condensed 700 for module titles at 22px uppercase tracking +0.06em, numerals in 40px tabular for the threshold readout and the quiet-hours times, body 15px. Page title "Settings" at 56px
Plex Sans Condensed 700 lowercase-initial.

**Signature element.** *The quiet-hours dial.* A 220px SVG 24-hour clock face: an orange arc from "quiet start" to "quiet end" with two draggable handles (pointer and arrow keys, 30-minute steps) beside the existing two
`Select` fields, which remain the accessible input and stay in sync; the arc is also written as text "Quiet 22:00 to 07:00 (America/New_York)". The relevance fader is a styled native `<input type=range>` with a tick
scale. Data: `prefs.quietStart`, `quietEnd`, `timezone`, `alertThreshold`, `resumeMatchMin`.

**Motion and still path.** Handle follow while dragging; no idle motion. Reduced motion: same (user-driven).

**Assets.** IBM Plex Sans Condensed. None else.

**Keeps.** Relevance and alert threshold, preferred cities, program types, timezone, quiet hours start and end ("Off" option), minimum resume match, alerts and digest switches, channels, saved searches (rename,
alerts toggle, delete), watchlist, the calendar-feed setting ("Show on my calendar", "Open the calendar"), save and error line, auth gate redirect.

---

## 6. Implementation order

**Chunk 1: foundation + index + How it works, The rungs, Questions (the four public pages).**
Brand thread: new rail mark, chrome bar, menu overlay, footer, 404/error pages, app tab strip restyle; split `rmhladder.css` into chrome plus per-page sheets; scoped-palette mechanism and shared control re-binding;
`CREDITS.md` for the new `public/images/rmhladder/` folder; fonts pipeline for Big Shoulders, Martian Mono, Young Serif, Bricolage, Libre Baskerville, Plex Sans Condensed; retire Carceri components (`CarceriHero`,
`CarceriScene`, `PinnedStair`, `ScalaFigure`, `StoneBand`, ornament). Pages: Index (flap board), How it works, Rungs, Questions. Takes about a day for one engineer; the board and the topo are the long parts.

**Chunk 2: Jobs, Job detail, Pipeline, Offers, Referrals.** The five that carry the product loop. Jobs and Job detail first (public), then Pipeline, Offers, Referrals with their dialogs restyled.

**Chunk 3: Resume, Review, Alerts, Insights, Companies.**

**Chunk 4: Health, Settings** plus clean-up: remove dead CSS and unused old components, run the nav-label and front-page tests, i18n extract, bundle-budget run, screenshots at 1280 and 390 in Day and Night and
Arabic for every template, contact sheet check.

## 7. Risks

- **Budgets.** The per-page CSS and fonts keep each route's weight proportional to the page; the site-wide entry must not grow, so nothing new is imported in `app/routes/rmhladder.tsx` beyond the chrome. The `$page` route's `head()` must name the three pages' sheets and fonts by slug without importing page code (the file's own comment says what a route touches outside its component lands in the entry bundle). Re-run `scripts/check-bundle-budget.ts` after chunk 1.
- **Performance.** Flap board: about 400 spans with transforms; measure frame time on a mid phone and cap flaps to the first 10 rows on `lib/low-end.ts` devices. Topo: one AVIF and an SVG path; no layout reads in scroll. Pipeline drag uses transforms only; the grid of Companies virtualises.
- **Accessibility.** Contrast pairs were computed (script in the scratchpad) and listed per page; graticule, rules and punched holes are non-text and decorative or reinforced by words. Every drawn state has a word and a shape. Dial, drag and grid have keyboard and native-control twins. Focus ring is `var(--site-text)` per page scope; on the cobalt page that is white (8.9), on the amber board it is the ink colour `#f3efe3`. 44px targets: flap rows 44px, strips 48px, grid cells 96px, dial handles have a 44px hit area.
- **i18n and RTL.** Every new string through `t('key', { defaultValue })` in `c-rmhladder`; changed wording gets new keys and `pnpm i18n:extract`. Logical properties throughout; flap strings, part numbers and the dial's clock numerals are `dir=ltr` islands; the rungs drawing and the funnel mirror horizontally in `ar`. Long German and Arabic labels must fit flap columns (truncate with title; the drawer shows full text).
- **Taste risk.** The metaphors (board, strip rack, tape, datasheet) could tip into costume. The mitigations are that each is driven by real data and has a plain accessible form; copy stays plain. Review the contact sheet next to the references before each chunk ships; if the tape or pigeonholes read as novelty, simplify to the grammar without the prop.
- **Gaps in what was seen.** App pages could not be screenshot while signed out; designs for them rest on code reading. Job detail instances need seeded data. The ambientCG licence page did not load for the automated reader; a person re-reads it before commit (SR5). Fonts were chosen by registry presence and name; each needs a look at weight and latin subset size on the day, and a re-grep against sibling sites' faces.
- **Shared registry files.** `app/fonts/*.css` generation (one sheet per page face set; avoid collisions with parallel agents), `lib/i18n/config.ts` (no new namespace needed: stay in `c-rmhladder`, `ladder-offers`, `ladder-insights`), `lib/api/route-sources.ts` untouched, `lib/__tests__/design-sources.test.ts` (new folder needs its CREDITS), `components/rmhladder/__tests__/front-pages.test.tsx` and `ladder-nav-labels.test.ts` (labels unchanged, markup changes need updating), `tsconfig.strict.json` unchanged (no new top-level module), and `lib/images/variants.gen.ts` via `pnpm images:variants`. Gate text: nothing here needs a gate changed; the frame-loop allowlist gains no entry (no rAF loops).
- **Brand thread vs per-page palettes.** Because the bar is a constant dark and the footer is the same dark, a light page like Jobs meets two dark bands; this is intended, but check the iOS Safari bars screenshot workflow since the bar colour (not the page) sets `theme-color` (the ladder writes none today; keep it that way).

## 8. Chunk 1 build record (2026-12-07)

Decisions folded in from the programme (`program.md`) and from building the four front pages.

- Ladder keeps the split-flap board for `/rmhladder` and gives the departure-board metaphor to no other site (the
  Fashion appointments page uses salon clocks).
- Fonts load per route: Fjalla One with DM Mono on the board, Bona Nova on the specimen report, Smooch Sans on the
  topo, Libre Baskerville on the exam paper; IBM Plex Sans and Plex Sans Condensed carry the chrome. All
  self-hosted with `font-display: optional`.
- Built differently from the plan above: the rungs notes read in normal order (top to bottom) while a marker climbs
  the fixed drawing, because a reversed column breaks reading order for keyboard and no-script users. Under 60rem the
  drawing becomes a strip pinned under the bar.
- The specimen gauge distinguishes empty, hatched and solid fills and repeats them in the legend, so state is never
  colour alone. With no script the specimen shows its finished state.
- Board motion: one 1.6 s shuffle of tile text when the board scrolls into view; none under reduced motion or the
  site's still-motion setting. Server HTML carries the final glyphs.
- The countdown is computed in the reader's browser from the 11:00 and 23:00 UTC run hours.
- FAQ marks equal the sentence count of each answer (`marksOf`), so the figures are true to the text. Printing opens
  every answer.
- Chrome: rail mark (two rails, seven rungs; the lit rung follows the app page, the 404 draws a missing rung, the
  error page a snapped one), ladder-style menu, footer with the run times.
- Textures: `rock-strata.webp` (ambientCG Rock051) and `paper-grain.webp` (ambientCG Paper002), both CC0, recorded in
  `public/images/rmhladder/CREDITS.md`.
- Research note: the Awwwards MCP timed out when this chunk was built (CONNECT_TIMEOUT), so no new Awwwards entries
  were added to section 2; the references there stand, and section 2 should be revisited when the server is back.

## 9. Chunk 2 build record (2026-12-07)

Jobs, job detail, pipeline, offers and referrals.

- Built differently from the plan: the job page is a passport data page rather than a datasheet (the plan's datasheet
  was kept as the vocabulary for the entry stamps: seven checks, each "seen" or "not seen", from the clauses
  `computeVerification` writes). The foot carries a two-line machine-readable zone with real ICAO 9303 check digits
  (`lib/rmhladder/job-document.ts`, tested against the specimen values). The company picks one of eight accents, the
  programme type the class letter, the job id the guilloche rosette.
- `/rmhladder/jobs` is now a layout over `jobs/index.tsx` (the ledger) and `jobs/$jobId.tsx`, so each loads only its own
  sheet and face and the list query does not run on a job's page. URLs, meta and canonical are unchanged.
- The four pages that bring their own ground (`ownsItsGround` in `site/nav.ts`) get only the dark desk strip of tabs from
  the app frame; each renders its own title. The neutral kit (`.lx-neutral`) takes the engraver's finish off the shared
  controls, and each page scope re-binds both the `--lx-*` and the `--site-*` names.
- Faces: Frank Ruhl Libre (jobs), Source Sans 3 and Cousine (job), Sometype Mono (pipeline), Schibsted Grotesk (offers),
  Vollkorn (referrals), all Latin-only, self-hosted, `font-display: optional`, loaded by their route.
- Offers: the comparison table became sheets on a subgrid, so a field's row lines up across every offer; it keeps one
  list item per offer and a definition list per row. Referrals: the board's rows became pigeonholes; "N spots left" is
  always words.
- Textures: `rack-metal.webp`, `plaster-wall.webp`, `security-paper.webp` (ambientCG, CC0), recorded in
  `public/images/rmhladder/CREDITS.md`.
- audit_url on the ledger and a job page: 0 dropped frames, 1 long task (the dev server's own), no layout thrash; the one
  infinite-animation finding is the global shell sheet, not a Ladder sheet. `analyze_accessibility` needed Playwright in
  the MCP server and was not available, so contrast, focus rings and overflow were measured with the repo's own
  Playwright: no horizontal overflow, no console errors, a visible 2px ring on the first twelve tab stops of every page,
  solid CTAs 7.3:1 to 10:1.
