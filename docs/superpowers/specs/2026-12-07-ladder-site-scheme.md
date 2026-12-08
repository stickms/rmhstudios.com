# RMH Ladder: one site scheme ("the pink pages")

Date: 2026-12-07 (built 2026-12-08, chunk 1). Status: chunk 1 shipped on `pi/ladder-scheme-1`; chunk 2 (the seven member
pages and the legacy sheet) is open. Supersedes the per-page identities in
[`2026-12-07-ladder-page-identities-design.md`](2026-12-07-ladder-page-identities-design.md) for grounds, inks, faces and
materials; that doc still owns each page's metaphor and layout grammar.

The owner's instruction: "ensure each venture/service that we touched has a consistent design scheme overall but distinct
from the others". Programme v2 (`program-v2.md`) overrides every value below that it names.

## 0. Programme v2 row and decisions folded in

| Site | Ground | Signal | Display | Reading | Mono | Surface | Ornament | Picture | Motion |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| **Ladder** | salmon `#f9dcc8`; sheet `#fdf4ec`; board `#121417` in bar and bands | signal orange `#ff7a3d` (ink `#963505`); oxford blue `#1f4e8c` for verified and links | IBM Plex Sans Condensed (board) / Source Serif 4 (paper heads) | Source Serif 4, Plex Sans UI | DM Mono | newsprint sheets with one shadow, board with flap cells | rail mark, rail rule, hatching means "probable" | oxford-blue spot print, no mat, DM Mono source line | the rung lights (rail-mark rung moves); no rule draw |

- Paper is the deeper salmon `#f9dcc8` (10.5 CIEDE2000 from Fashion, 8.9 from Research); meta, orange-ink and the control
  edge darken one step to hold their ratios.
- The signal is the redder orange `#ff7a3d` (20.1 from Datacenter's amber).
- The rule under titles is the rail rule: two 1px rails 5px apart with a 32px rung tick, first tick orange-ink. Research
  owns the double rule under titles.
- Picture recipe: oxford-blue `#14243d` spot-colour print, no mat, one DM Mono source line, no italic caption.
- Motion: the rung lights, and nothing else. The masthead draw-in is removed.

## 2. The site scheme: "the pink pages"

RMH Ladder is the jobs section of a markets paper, printed on salmon newsprint, with a live departures-style board in
the lobby. Every page is a page of the same paper (a table, an article, an exam, a document, a noticeboard), and the
few dark scenes are the board. One orange signal marks what is live or lit; one blue marks what is verified.

### 2.1 Grounds and inks (three grounds)

| Token | Hex | Role |
| --- | --- | --- |
| `--lx-paper` | `#f9dcc8` | G1, the salmon newsprint: main ground of every page except the board scenes |
| `--lx-sheet` | `#fdf4ec` | G2, an object on the paper: the specimen card, exam sheet, job document, offer sheets, slips, strips, cards, inputs, dialogs |
| `--lx-board` | `#121417` | G3, the board: bar, menu, foot, 404 and error, and the dark scene bands (index board, pipeline shelves, referral cabinet interiors, companies matrix) |
| `--lx-board-2` | `#1d2024` | raised panel on the board only (flap cells, shelf faces). Not a page ground |
| `--lx-inset` | `#f0ccb4` | a tint on paper, not a ground: table row hover, chip ground, the striped row |

Inks on paper (every text pair):

| Ink | Hex | on paper | on sheet | on inset | Use |
| --- | --- | --- | --- | --- | --- |
| ink | `#211a16` | 13.15 | 15.79 | 11.44 | text, headings, rules that are controls |
| ink-2 | `#4f433b` | 7.32 | 8.79 | 6.37 | secondary text, captions |
| meta | `#5c4f46` | 6.05 | 7.26 | 5.26 | labels, units, timestamps (floor for any text) |
| orange-ink | `#963505` | 5.73 | 6.88 | 4.99 | accent 1 as text or line on paper: "closes in 12 days", thresholds 60/85, the live mark |
| blue | `#1f4e8c` | 6.76 | 7.65 | 5.86 | accent 2: verified evidence bars, links, step numerals |
| control edge | `#78665a` | 4.19 | 5.02 | 3.64 | input, chip and button borders (3:1 boundary), never text |

Inks on the board:

| Ink | Hex | on board | on board-2 | Use |
| --- | --- | --- | --- | --- |
| text | `#f2efe8` | 16.07 | 14.24 | text, flap characters |
| muted | `#aeb2b8` | 8.66 | 7.68 | labels |
| orange | `#ff7a3d` | 7.12 | 6.31 | accent 1 on the board: lit rung, current tab rule, flap highlight, live count |
| blue-hi | `#9cc0ff` | 10.01 | 8.87 | accent 2 on the board: the verified mark in board rows |
| control edge | `#6b737c` | 3.84 | 3.40 | borders on the board |

The one button: ink `#121417` on orange `#ff7a3d`, 7.12, everywhere (bar Sign in and Your pipeline, Browse verified
jobs, Apply, Accept). A secondary button is an ink outline on paper or a text outline on the board. Focus ring, set
once by ground: 2px blue `#1f4e8c` offset 2px on paper and sheet (6.76 / 7.65), 2px orange on the board (7.87). It
replaces sanguine. Selection: blue with sheet text.

State is never colour alone, as now: verified carries the word and the solid bar; probable the word and the hatched
bar; expiring a glyph and "closes in n days"; offer statuses and pipeline stages their words and rung numbers.

### 2.2 Accents

1. **Signal orange** (`#ff7a3d` on the board and as a fill under ink, `#963505` as ink on paper): live, lit, the
   action. It comes from the rungs page's lit rung and replaces both the index amber and the chrome sanguine.
2. **Oxford blue** (`#1f4e8c`, `#9cc0ff` on the board): verified, evidence, links. It replaces the jobs teal, the
   how-it-works teal, the exam pen blue and the job document's eight accents.

Retired: amber `#f2b134`/`#f5b83d`, teals, sanguine, rust, plum, brass, red marks, and the job document's per-category
colours (the stamps are told apart by shape, as program.md asks).

### 2.3 Type (two families plus one mono)

- **IBM Plex Sans** (kept, vendored), with its **Condensed** width (kept, vendored `@fontsource/ibm-plex-sans-condensed`
  400/700), counted as one family: UI, body on app pages, tables, and every big headline. Headlines set in Plex Sans
  Condensed 700, uppercase on the board ("EVERY RUNG, VERIFIED.", station numerals, poster totals, stamp text, bell
  labels) and sentence case on paper pages where a page wants a loud head. Big figures (85, 30, offer totals, the
  index counts) are Plex Sans Condensed 700 with `tabular-nums`.
- **Source Serif 4** (kept, vendored `@fontsource-variable/source-serif-4`, wght, upright and italic): the paper's
  voice. Mastheads and article heads on paper (Jobs "40 verified jobs", How it works, Questions, Insights sentences),
  reading text on the front pages, the resume sheet text. 600-700 for heads with tracking -0.01em, 400 at 18/1.55 for
  reading.
- **DM Mono** 400/500 (vendored, today in `rmhladder-index.css`; moves into the site sheet): flap cells, the MRZ, strip
  fields, punch times, readouts, kicker labels in caps 12px +0.06em.

Dropped from the site: Fjalla One, Bona Nova, Smooch Sans, Libre Baskerville, Frank Ruhl Libre, Source Sans 3,
Cousine, Sometype Mono, Schibsted Grotesk, Vollkorn, and Cinzel from `app/fonts/rmhladder.css` (Cinzel stays vendored
for Dream Rift). The faces `faces.md` reserved for the unbuilt pages (Mohave, Mona Sans, Ultra, Castoro, Azeret Mono,
JetBrains Mono for health, Barlow Semi Condensed) are never added. This overrides `faces.md`'s Ladder rows: the site's
faces are IBM Plex Sans (with Condensed), Source Serif 4 and DM Mono.

Arabic: IBM Plex Sans Arabic for both roles (the Plex family's own Arabic), no letterspacing under `:lang(ar)`.

Scale, declared once in `rmhladder.css` as `--lx-fs-*`: board display `clamp(48px, 8vw, 104px)` Condensed 700 / 0.92;
paper display `clamp(40px, 6vw, 80px)` Source Serif 650 / 1.02; h2 `clamp(26px, 3vw, 36px)`; h3 20px; body 17px; data
14px DM Mono or Plex tabular; label 12px DM Mono caps.

### 2.4 Chrome (identical on every page)

- **Bar**: 56px, `--lx-board`, rail mark, "RMH LADDER" in Plex Sans Condensed 700, front links or desk tabs, the
  orange button, menu button. The current item's underline and the lit rung become orange `#ff7a3d` (`--lxc-lit`).
  Each member page still lights the rung of the stage it serves; that is the one per-page trace in the chrome.
- **Menu**: unchanged in shape (the tall ladder with destinations as rungs); rung labels in Plex Sans Condensed, the
  current one orange with `aria-current`.
- **Foot**: unchanged, `--lx-board`, wordmark, two directories, the run line, rails down its inline-start edge.
- **Page head** (one recipe): kicker in DM Mono caps 12px orange-ink; title in Source Serif 4 on paper pages or Plex
  Sans Condensed on board scenes; under it the **rail rule**, two 1px ink rails 5px apart with a 1px rung tick every
  32px and the first rung in orange-ink, drawn as one inline SVG background (the ladder's own mark, not a newspaper
  double rule; programme v2). Pages set size and placement only.
- **Desk tab strip** (app pages): flat on the board, orange underline for the current tab.
- **404 / error**: the rail mark with rung 4 missing (or snapped) on the board. Kept; only the button colour changes.

### 2.5 Material: newsprint

One material. G1 is flat salmon newsprint, no texture, no grid. G2 sheets are lighter stock, each with a 1px
control-edge rule and one shadow, `0 1px 0 #211a1622, 0 6px 14px -8px #211a164d`, used for every sheet on the site
(specimen card, exam sheet, job document, offer sheets, slips, referral cards, strips, time cards, the faceplate). The
only texture is `paper-grain.webp`, re-mapped to the sheet's own tones (`#f6e9de` to `#fdf4ec`; on the darkest grain pixel ink
still reads 14.40, meta 6.03, orange-ink 5.76 and blue 6.98), on sheets only, painted once. The board is flat `--lx-board` with `--lx-board-2`
cells. No metal, plaster, wood, rock or security-paper surfaces; no gloss, glass or gradients.

### 2.6 Ornament and marks

- **The rail mark** in the bar, menu, foot, 404, and as the list marker for any seven-step list (a rail pair with the
  step's rung filled).
- **The rail rule** under titles and above tables; single 1px ink rules between rows.
- **Hatching** (135deg, 1px in 3px) means "probable / partial" everywhere it appears (evidence bars, the specimen meter,
  insights), always with the word.
- **Numbering**: rung numbers 1-7 and step numbers in blue Source Serif 600; exam marks "[2]"; run times in DM Mono.
- **Stamps** (job detail, resume) are SVG shapes in ink or blue with Plex Sans Condensed caps text; they are page
  objects, not ornament.
- Banned: filigree, cartouches, Carceri drawings, roman numerals, brass and wood, pushpins, any second ornament set.

### 2.7 Image treatment (one recipe)

The site has one found picture, the rock face behind the rungs topo, and textures that the scheme removes. Recipe
"spot-colour print" (programme v2): greyscale, levelled, mapped from oxford-blue black `#14243d` (shadows) to sheet
`#fdf4ec` (highlights), as a markets paper prints a picture in its second ink. WebP q55-65 at 1x and 2x. No mat and no
frame: the picture runs to the sheet's edge, under a rail rule, with one DM Mono 12px meta line for the source (author,
holder, licence) and no italic caption. Research (ink on vellum in a mat) and Adaptive Intelligence (verdigris in a tick
frame) are the other greyscale prints, and they differ in ink, mount and caption. Any picture added later takes the same recipe. Applied:
`rock-strata.webp` is re-encoded from ambientCG Rock051 through the recipe (today a sand duotone) and becomes the topo
figure's ground inside its frame, not the page ground. `paper-grain.webp` is re-mapped (2.5). `plaster-wall.webp`,
`rack-metal.webp` and `security-paper.webp` are deleted with their CREDITS rows. The job document's guilloché stays
drawn in SVG, in blue at 18% and orange-ink at 12% (decorative, under no text darker than its own rule).

### 2.8 Motion signature

"The rung lights". On a route change inside the site the lit rung in the bar's rail mark moves from the old page's
rung to the new one (transform, 220ms) and fills orange; the rail rule is drawn at rest and does not animate (programme v2:
the rule draw-in is Research's). CSS only, once per navigation. The split-flap is the index board's own
motion and stays there: it flips only changed characters and rests when nothing changes. Each page keeps motion only in
its own figure as `designs/ladder.md` states (strip slide on the pipeline, the specimen meter filling, the bell flag
drop, the punch). Nothing loops at rest; off-screen work pauses. Still path (`prefers-reduced-motion` and the site
motion setting): rung shown lit, flaps at their final characters. Cost: one transform per navigation.

### 2.9 What a page may vary

- **Layout grammar**: board, specimen long-read, topo, exam paper, ledger table, document, shelves, pinned sheets,
  pigeonholes, desk, galley, bell board, data essay, matrix, card rack, faceplate. All kept.
- **Its one metaphor** from `program.md`, drawn on newsprint or the board.
- **Its figure types.**
- **Ground balance**: paper only, or paper with one board scene band (index, pipeline, referrals cabinet, companies,
  alerts bell panel).
- **Head voice**: Source Serif masthead or Condensed board head.
- **The lit rung** in the bar.

A page may not vary: grounds, inks, faces, chrome, the button, focus ring, the shadow, the image recipe.

### 2.10 Cross-site guard

- **Datacenter** owns graphite pages with amber `#ffb347` and IBM Plex Mono. Ladder's dark is used only in bands on a
  pink page, its signal is a redder orange (`#ff7a3d`, 20.1 CIEDE2000 from amber), and it sets no Plex Mono. The index, which today is a whole dark
  page with amber, becomes a board band above salmon paper so it no longer reads as Datacenter.
- **Adaptive Intelligence** owns green chart paper, verdigris and an indigo second pen. Ladder drops every teal and green
  (how-it-works sage, jobs teal, the security paper, celadon wall).
- **Research** owns warm vellum and wax; **Deeplink** vellum, lapis and gilt. Ladder's paper is pink, not yellow, and
  it has no gilt, no wax red and no serif display other than Source Serif 4.
- **Elections** owns cool grey newsprint with Franklin, PT Serif and a yellow highlighter. Both are newspapers; they
  differ by paper colour, faces and signal (orange and blue against yellow and party colours). Neither takes the other's
  paper or signal. Ladder's title rule is the rail rule, so it shares no rule with Elections' edition head or boxed
  double rule, and Ladder's oxford blue (2.5 CIEDE2000 from Elections' D blue) is used only for verification and links,
  never beside a red as a party pair.
- **Status** is cool blue-grey with blue links; Ladder's blue only marks verification and links on pink.
- **Cars** (`schemes/cars.md`) owns claret lacquer and gilt and retires its orange from its ownership page,
  so the orange is Ladder's alone. **Rebar** owns violet on steel; Ladder has no violet.
- **Fashion** (programme v2) moves to a cool rose paper `#f6dfe3` with a rose stitch; Ladder's salmon `#f9dcc8` is
  10.5 CIEDE2000 away and warmer, and Ladder's bar is dark where Fashion's is paper.
- **Homes** (programme v2) is atlas manila `#f1e5bc` with a light bar, navy ink footer, teal and survey red, and sets
  Sofia Sans Extra Condensed for figures. Ladder's salmon is 12.2 away, its bar is dark, and its figures are IBM Plex
  Sans Condensed; neither site sets the other's condensed face.

## 3. Per-page deltas

Common to every page: in each page sheet delete its `--p-bg/--p-paper/--p-ink/--p-muted/--p-accent/--p-teal/...`
group, its own `--site-*` rebinding and any `font-family` other than the three site tokens; the page root takes
`data-ground="paper|board"` and the foundation binds `--p-*` and the `--site-*` names the shared controls read. Remove
the page's font sheet link and preload from its route (`index.tsx`, `$page.tsx` `HEADS`, `jobs.tsx`, `jobs/$jobId.tsx`,
`pipeline.tsx`, `offers.tsx`, `referrals.tsx`). Content, data, URLs, i18n keys, behaviour and tests do not change;
wording changes only where a string named a colour or face, with a new key.

| Page / files | Change | Keep |
| --- | --- | --- |
| **Index** `front/LandingPage.tsx`, `Board.tsx`, `flap.tsx`, `front/index.css` | The page becomes a board band (hero, next-run clock, counts, top-matches flap rows, expiring rows) on `--lx-board` followed by salmon paper for "How a row gets on the board" and "Three numbers hold it up". Fjalla One becomes Plex Sans Condensed 700 caps for "EVERY RUNG, VERIFIED." Flap cells `--lx-board-2` with text `#f2efe8`; amber digits and highlights become orange; the verified mark in rows blue-hi with the word. On paper, step numbers blue, the big numerals 2x / 85 / 30 Plex Sans Condensed 700 ink with a 2px orange-ink rule above each. Primary button orange with ink label. | Split-flap board, change-only flips, next-run countdown, live counts, top matches, expiring list, empty-board copy |
| **How it works** `front/HowItWorksPage.tsx`, `Specimen.tsx`, `front/how.css` | Sage `#edf0e8` becomes paper; the specimen card is a sheet with the shadow. Teal `#0e6f68` becomes blue for numerals, the hatched meter and link underlines; the red threshold marks (60, 85) become orange-ink with their numbers. Bona Nova becomes Source Serif 4 650 for the title and step heads; tables Plex Sans. | Sticky specimen with live meter and evidence checklist, seven annotated steps, evidence/points table |
| **Rungs** `front/RungsPage.tsx`, `RouteDrawing.tsx`, `front/rungs.css` | Sandstone `#d9c9a8` becomes paper. The rock photo is re-encoded through the recipe and sits inside the topo figure's frame; the route line and current station orange on it, station markers ink with numbers. Smooch Sans becomes Plex Sans Condensed 700 for station numerals and pitch heads; the "Not applied" chip a board chip. Burnt orange `#8f3405` becomes orange-ink. | Sticky topo, seven belay stations, pitch notes, keyboard stepping |
| **Questions** `front/FaqPage.tsx`, `front/faq.css` | The desk `#d8d0bb` becomes paper; the exam paper is a sheet with the re-mapped grain. Libre Baskerville becomes Source Serif 4 (question text 400, paper heads 650). Pen blue `#1f3a9e` becomes blue; mark-scheme red `#b3261e` becomes orange-ink, marks in brackets kept. | Exam layout, numbered questions "1 (a)", marks, time/total/papers box, show-answer disclosure, "Turn over" |
| **Jobs** `jobs/LedgerTable.tsx`, `FilterRail.tsx`, `ArrivalStrip.tsx`, `jobs/ledger.css` | The scheme's source page. `#fbeee1` becomes `--lx-paper`, hover `#f4e1cd` becomes `--lx-inset`. Teal bars and the selected filter become blue (verified solid, probable hatched); rust closing dates become orange-ink with the glyph. Frank Ruhl Libre becomes Source Serif 4 700 for "40 verified jobs" and job titles 600; figures Plex Sans tabular. Apply buttons orange; save/track icon buttons ink outline. | Ledger table, sticky filter rail, arrival strip by week, pay normalisation, the 390 card layout, all filters |
| **Job detail** `jobs/JobDocument.tsx`, `jobs/document.css` | Security paper `#e6eee9`, sheet `#f1f6f3` and `security-paper.webp` go: the document is a sheet on paper. Eight category accents and the plum company go: field labels meta, values ink, company Source Serif 650 ink; the guilloché in blue and orange-ink at low alpha. Each check stays a stamp in its own shape, in blue (passed) or ink outline (not yet), with its word. Source Sans 3 becomes Plex Sans; Cousine becomes DM Mono 500 for the MRZ. Apply button orange. | Travel-document page, bio-data fields, dated stamps per check, MRZ with real check digits, interview reports, save/mark/ignore |
| **Pipeline** `pipeline/Rack.tsx`, `pipeline/rack.css` | `#12161a` ground and `rack-metal.webp` go: the shelves are a board band (`--lx-board`, shelf faces `--lx-board-2`) under a paper head. Amber `#f5b83d` becomes orange (stage header, counts, the current shelf); strips become sheets with ink text and DM Mono fields; the stage glyph per strip stays with its word. Sometype Mono becomes DM Mono for strip fields and Plex Sans Condensed 700 caps for shelf labels. | Seven shelves, strips that slide, cold shelf, export buttons, add-own-job dialog |
| **Offers** `OfferCompare.tsx`, `offers/posters.css` | Celadon plaster wall and `plaster-wall.webp` go: the wall is paper, offers are pinned sheets with the shadow (no pins drawn). "Highest" red `#a3301a` becomes orange-ink with the word kept. Schibsted Grotesk becomes Plex Sans Condensed 700 for first-year totals and Source Serif 650 for "Pin them up and read across". | Side-by-side sheets on a shared baseline, per-currency totals, export CSV, offer form, accept/decline |
| **Referrals** `ReferralBoard.tsx`, `referrals/holes.css` | Room `#e8dcc4` becomes paper; the walnut cabinet `#3a2518` becomes a board band with pigeonholes as `--lx-board-2` openings; cards are sheets; brass tabs become orange labels on the board with ink text; seal red becomes orange-ink. Vollkorn becomes Source Serif 4 for heads and card names. | Pigeonhole frame, "your offers / your requests / open offers", accept/pass, ask for a referral |
| **Resume** (c3, `resume.tsx`, `AnswerBankPanel.tsx`) | Built in scheme: desk is paper (not the dark desk of `designs/ladder.md`), the resume a sheet with grain, margin notes in ink-2 Source Serif italic, redaction bars ink, stamps SVG in blue with Plex Condensed caps (not Mohave), highlighter as `--lx-inset` band behind ink. | Its design-doc functions and copy |
| **Review** (admin, `review.tsx`) | Galley proof on a sheet; proof marks in orange-ink with their words (stet, delete, insert, query); Source Serif galley text, Plex UI (not Mona Sans). | As designed |
| **Alerts** (`alerts.tsx`) | Bell board as a board panel on paper; bell labels Plex Sans Condensed 700 caps on sheet plates (not Ultra); the dropped flag orange with glyph, count and word. | As designed |
| **Insights** (`insights.tsx`, `InsightsView.tsx`) | Paper data essay; sentences in Source Serif 4 600 (not Castoro); charts ink with blue for the member's series and hatching for partial; indigo and rust go. | As designed |
| **Companies** (admin, `companies.tsx`) | Periodic cabinet as a board band; cells `--lx-board-2` with Plex Condensed symbols and DM Mono numbers (not Azeret Mono); mint goes, health shown by blue-hi/orange with glyph and word. | As designed |
| **Health** (admin, `health.tsx`) | Punch-clock rack on paper; time cards are sheets; punches in DM Mono (not JetBrains Mono); late or failed punches orange-ink with glyph and word; the pulled card's readouts in Plex tabular. | As designed |
| **Settings** (`settings.tsx`, `SaveSearchDialog.tsx`) | Faceplate is a sheet; engraving caps Plex Sans Condensed 700 (not Barlow Semi Condensed); the dial in ink with its pointer orange, the one orange use; LED green goes (state by word and position). | As designed |
| **Chrome** `site/Layout.tsx`, `AppFrame.tsx`, `RailMark.tsx`, `StatusPage.tsx`, `rmhladder.css` | `--lxc-lit` `#f2b134` becomes `#ff7a3d`; the bar button becomes orange with ink label; legacy `.lx-root` `--site-accent`, `--focus-ring` and `accent-color` move from sanguine to blue (paper) and orange (board). | Bar, menu, foot, rail mark, desk tabs, 404 and error drawings |

## 4. Implementation chunks

**Chunk 1 (done, see section 5): foundation, chrome, fonts, and every page built so far.** Lands on top of chunk 2 (fold it into
`pi/ladder-2` before that PR if it has not merged; otherwise a follow-up branch from `main`).
- `components/rmhladder/rmhladder.css`: the scheme tokens (2.1), `data-ground` bindings with the `--site-*` rebinding
  for shared controls, focus and selection by ground, the sheet shadow and grain, the head recipe and rail rule,
  the type tokens and scale, `--lxc-lit`, the orange button; move the legacy `.lx-root` accent and focus off sanguine.
- `site/Layout.tsx`, `AppFrame.tsx`, `RailMark.tsx` (rung transition), `StatusPage.tsx`.
- Pages: `front/index.css`, `how.css`, `rungs.css`, `faq.css`, `jobs/ledger.css`, `jobs/document.css`,
  `pipeline/rack.css`, `offers/posters.css`, `referrals/holes.css` and their components (`LandingPage`, `Board`,
  `flap`, `HowItWorksPage`, `Specimen`, `RungsPage`, `RouteDrawing`, `FaqPage`, `LedgerTable`, `FilterRail`,
  `ArrivalStrip`, `JobDocument`, `Rack`, `OfferCompare`, `ReferralBoard`).
- Routes: `app/routes/rmhladder.tsx` (site sheet gains DM Mono; preload Plex Sans and Plex Sans Condensed 700 as now),
  `rmhladder/index.tsx`, `$page.tsx` (`HEADS`), `jobs.tsx`, `jobs/index.tsx`, `jobs/$jobId.tsx`, `pipeline.tsx`,
  `offers.tsx`, `referrals.tsx`: drop the page font links and preloads.
- Fonts: in `scripts/gen-self-hosted-fonts.ts` add `@fontsource/dm-mono` 400/500 to the `app/fonts/rmhladder.css` entry
  and remove Cinzel from it; delete the entries and sheets `rmhladder-index.css`, `-how.css`, `-rungs.css`, `-faq.css`,
  `-jobs.css`, `-job.css`, `-pipeline.css`, `-offers.css`, `-referrals.css`; delete vendored
  `@fontsource/{fjalla-one,bona-nova,cousine}`, `@fontsource-variable/{smooch-sans,libre-baskerville,frank-ruhl-libre,
  source-sans-3,sometype-mono,schibsted-grotesk,vollkorn}` after `rg` confirms no other importer (Cinzel stays for
  Dream Rift; Source Serif 4 stays, `choice-rules.css` also uses it). Run the generator and commit its output.
- Images: re-encode `rock-strata.webp` through the recipe, re-map `paper-grain.webp`, delete `plaster-wall.webp`,
  `rack-metal.webp`, `security-paper.webp`; update `public/images/rmhladder/CREDITS.md` and the faces record.
- Tests: a palette test (`components/rmhladder/__tests__/palette.test.ts`) for every pair in 2.1, and that no page
  sheet sets a ground or a `font-family`; keep `pipeline/stages.test.ts` and the MRZ tests unchanged.

**Chunk 2: the seven remaining pages, built in the scheme, and the legacy sheet.**
- Resume, Review, Alerts, Insights, Companies, Health, Settings as in section 3, each with its metaphor from
  `program.md` and `designs/ladder.md`, using only the site faces and tokens (no page font sheets at all).
- Delete the Carceri layer of `rmhladder.css` (`--lx-paper` legacy values, sanguine, gilt, vault tokens, `.lx-app__
  cartouche`, filigree rules) once no page uses it; rename the new tokens if they clashed during the transition.
- Docs: the repo copy of `designs/ladder.md` gets a "Site scheme" section superseding its section-4 palette table and
  per-page faces (with the owner's instruction and date); `faces.md` Ladder rows collapse to IBM Plex Sans (with
  Condensed), Source Serif 4 and DM Mono, freeing the reserved faces.
- Gates for both: contact sheets at 1280, 390 and Arabic, Day and Night (the site keeps its own palette in both; check
  that nothing reads the main site's tokens), `pnpm typecheck`, `pnpm lint`, `pnpm test components/rmhladder`,
  `pnpm check:consistency`, and a thumbnail check: every page shows the dark bar with its orange lit rung, salmon paper
  or a board band, and Source Serif or Plex Condensed heads; no two pages share a layout grammar.

## 5. As built (chunk 1)

Branch `pi/ladder-scheme-1`, from `origin/main` with Ladder chunk 2 merged.

- **Tokens.** The scheme lives in new `--lxs-*` tokens on `.lx-root` (`rmhladder.css`), not in the legacy `--lx-paper`
  names, because the seven unrebuilt member pages still read the Carceri values. **Chunk 2 renames `--lxs-*` to `--lx-*`
  when it deletes the Carceri layer.** `data-ground="paper|board"` binds one vocabulary (`--p-bg`, `--p-sheet`,
  `--p-inset`, `--p-ink`, `--p-ink2`, `--p-muted`, `--p-orange`, `--p-blue`, `--p-edge`, `--p-hair`, `--p-on-fill`,
  `--p-focus`) plus the legacy `--lx-*` and `--site-*` names the shared controls read. A page sheet aliases its own old
  names to those and sets no hex ground and no `font-family` other than `var(--lxs-*)` (enforced by
  `components/rmhladder/__tests__/palette.test.ts`). The foundation rule on `[data-ground]` sets no `color` or
  `font-family`, because it out-ranked page-root rules.
- **Chrome.** Bar button, `--lxc-lit`, desk strip, focus, selection and `accent-color` moved from sanguine and amber to
  orange and blue. `RailMark` draws all seven rungs and one extra lit rung that slides by `translateY`, 220ms.
- **Fonts.** DM Mono 400/500 joined `app/fonts/rmhladder.css`; the nine `rmhladder-*.css` page sheets and the vendored
  Fjalla One, Bona Nova, Cousine, Smooch Sans, Libre Baskerville, Frank Ruhl Libre, Source Sans 3, Sometype Mono,
  Schibsted Grotesk and Vollkorn folders were deleted after `rg` found no other importer. Cinzel and Source Serif 4 stay.
  Page routes preload the Source Serif latin face only.
- **Images.** `scripts/rmhladder-textures.py` makes `rock-strata.webp` (oxford-blue spot print, 114 KB) and
  `paper-grain.webp` (darkening-only, at most 5 percent, 1.4 KB; the darkest pixel `#e9dfd7` still gives ink 13.07, meta
  6.01, orange-ink 5.70, blue 6.33, ink-2 7.28). `plaster-wall`, `rack-metal` and `security-paper` are deleted.
- **Not done in chunk 1.** The job document's per-category accents were removed (`companyAccent` and its test); stage
  shapes tell the pipeline strips apart. The 404 keeps its drawing and takes only the orange button.

## 6. SR1 record (docs/design-sources.md)

References were looked for with the Awwwards MCP (`search_sites`, tags and free text). Several free-text queries
(departures board, risograph, ladder, document, data dashboard) matched nothing in the local index and are not cited.
What was found and used, taking ideas and measurements only, never code or assets:

| Reference | Found by | Taken |
| --- | --- | --- |
| The Fold (`the-fold`, thefold.news) | tag `magazine-newspaper-blog` | A newspaper masthead set as a big serif sentence with hairline rules and tiny caps meta lines; ink blocks used as emphasis. Used for the Jobs masthead ("40 verified jobs"), How it works and the kicker-plus-rule head recipe. |
| Coping With Capitalism (`coping-with-capitalism`) | same tag | One restrained blue on a warm off-white, a sentence-case headline with a single coloured phrase. Used to hold blue to "verified" and links only, and for the Questions and Offers heads. |
| Michael Bay Studio (`michael-bay-studio`) | tag `typography` | Heavy condensed caps display against tiny mono meta lines at the corners. Used for the board band on the index and the pipeline shelf plates (Condensed 700 caps, DM Mono labels). |

Per page:

| Page | References | What it took |
| --- | --- | --- |
| Index | Michael Bay Studio; The Fold | Condensed caps head over mono meta on the dark band, then a paper band under hairline rules |
| How it works | The Fold; Coping With Capitalism | Serif sentence head, one blue for numerals, a sheet card for the specimen |
| Rungs | The Fold (picture under a rule, source in small mono) | The spot-colour picture runs to the sheet edge under the rail rule with a DM Mono credit line |
| Questions | Coping With Capitalism | Sentence-case serif head, blue marks and numerals on a sheet |
| Jobs | The Fold | Serif masthead, dense ruled table, single hairlines between rows |
| Job detail | The Fold | A sheet on paper, mono field labels, serif company name |
| Pipeline | Michael Bay Studio | Caps plates and orange counts on the board band |
| Offers | Coping With Capitalism | Condensed totals, orange-ink only on the highest |
| Referrals | Michael Bay Studio | A board band with condensed caps labels |

## 7. Verification (chunk 1)

- Mobile audit (`audit.cjs` with a signed-in cookie, 390 and 360): no horizontal overflow on any of the ten pages; no
  target under 44px except inline links in running text; no text under 11px (the MRZ minimum is 11px); the only
  "clipped" items are `.sr-only` spans; no fixed layer covers more than 25 percent of the screen. The neutral kit's
  `.lx-btn` sizes were raised to 44px on every pointer.
- Contact sheets: `scratchpad/shots/ladder/c1/s-sheet-1280.png`, `s-sheet-390.png`, and Arabic (`rmh-lang=ar`)
  `rtl-sheet-390.png` for the index, Questions, Jobs and Pipeline. The sheets include an earlier-chunk member page
  (Resume, still Carceri) to show the transition.
- Awwwards `audit_url` on the local dev server (desktop 1280): `/rmhladder/jobs` 28 fps, 90 dropped frames, 1 long task,
  0 layout thrash; `/rmhladder` 0 fps measured (the page is idle; the flap board animates only on a change), 1 long
  task, 0 layout thrash. The anti-pattern list (blur-heavy, css-var-keyframes, infinite-animation) is all in the shared
  site stylesheet (`css:3`), not in the Ladder sheets. `analyze_accessibility` could not run (it needs the optional
  Playwright dependency, which is not installed for the MCP), so contrast was checked by the palette test and the
  scratchpad probes instead.
