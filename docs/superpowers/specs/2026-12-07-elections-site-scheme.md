# RMH Elections: the site scheme, "the returns edition" (2026-12-07)

This is the SR1 record for the Elections scheme pass. It supersedes the page-identities design
(`2026-12-07-elections-page-identities-design.md`) wherever the two differ: the pages keep their ideas (map, returns
table, optical-scan ballot, poster, programme, timetable, wire roll, monitor wall, evidence chain) and print them all in
one edition. Owner's instruction, verbatim: "ensure each venture/service that we touched has a consistent design scheme
overall but distinct from the others".

## Programme row (final, `program-v2`)

| Ground | Accent | Display | Text | Mono | Material | Mark / ornament | Image recipe | Motion signature |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| newsprint `#ebebe6` (neutral); sheet `#fafaf7`; ink bar `#16181b` | highlighter yellow `#f5c400` (band only); D `#1d4e9e` / R `#b3261e` as data | Libre Franklin | PT Serif | Space Mono | flat printed paper, radius 0, rules | tally gate, party patterns, highlighter band, one stamp | greyscale press photo multiplied on newsprint, 1px ink keyline, Space Mono caption | the count ticks (`steps(4)`), band wipe on a new call |

Decisions folded in from the programme comparison:

- Ground: newsprint stays; three neighbours moved away from it (Status to blue paper, Adaptive Intelligence to a greener
  chart paper, Rebar's card to lilac-white). Accepted near pair: Research vellum, 5.3 CIEDE2000, a different hue band;
  Elections uses no gilt, no serif headline and no wax red.
- It keeps its own rule: the 1+3+1 double rule around boxed items and the 3px edition rule. Ladder's rail rule and
  Research's ink-and-gilt rule are different structures.
- Bars: ink `#16181b` is near Datacenter graphite and Ladder's board. A bar is a strip; this one carries a yellow lamp.
- R `#b3261e` is 3.1 from Homes' survey red; both always travel with a letter or a word.
- Faces freed by this pass (Space Grotesk, Alumni Sans, Epilogue, Domine, Overpass, Inconsolata, Alfa Slab One, Podkova,
  Oswald, Noticia Text) had no other user; their vendor folders were deleted (`git grep` first).

## 1. Diagnosis

The chrome is shared but not consistent. Below it, the site is ten websites.

- **What every page shares.** The ink count bar (`components/elections/chrome.css`, `--ck-ink #101418`, amber lamp
  `#ffb000`), Space Grotesk for body and UI, Space Mono for numbers, and the party code (D blue, R red with hatch). On
  a sheet the bar is the only thing that repeats, and it is a thin strip.
- **The footer does not match the bar.** In every c2/c3 shot the footer is navy `#1f2340` with a radial glow (pixel
  read on `c3-elections_map-1280.png`, y 1171-1411: rgb 31,35,64). The colophon in `chrome.css` asks for flat ink.
  The leftover Rococo sheet `components/elections/elections.css` (2,082 lines, still linked by
  `app/routes/elections.tsx`) overrides it at `.el-root .el-foot` (around line 2035) with `--el-salon`. So the one shared
  band at the foot is a leftover from the retired design, and it puts an indigo slab under a yellow, sage or kraft page.
- **Grounds.** There are ten. Overview is charcoal `#15130f`, Map is sage `#dfe7e4`, Races is newsprint `#efe6d2`,
  Ballot is grey card `#e4e1d6` under a white sheet, Forecast is full yellow `#f4c430`, Leagues is cream `#efe9d6`,
  Calendar is white `#fdfdfb` with `#ffd100` bands, Newswire is a dark desk `#2b2a27` under a cream roll, Watch is
  indigo `#1a2140` and Methodology is kraft `#d8be96` with a cardboard photo texture. The 404 is grey-white.
- **Display faces.** There are eleven: Alumni Sans, Epilogue, Domine, Libre Franklin (with Inconsolata), Alfa Slab
  One, Podkova, Overpass, Inconsolata, Oswald, Noticia Text with PT Serif, and Rozha One. Two of the eleven are slabs
  (Alfa, Podkova), three are serifs (Domine, Noticia, Rozha), and the rest are grotesques of four different widths. The
  Overview hero "2028 PRESIDENT" renders in a fat serif fallback in every sheet, not the condensed Alumni Sans the
  page asks for, so even the front page is off-brief.
- **Material.** Every page brings its own material: a dark scoreboard (Overview), an atlas plate (Map), newsprint
  (Races), a form (Ballot), a poster (Forecast), a programme page (Leagues), a Swiss timetable (Calendar), copy paper on
  a desk (Newswire), a broadcast monitor (Watch) and cardboard (Methodology).
- **Pages that already share a scheme.** Races, Ballot, Leagues, Calendar and the 404 are printed matter: light paper,
  black ink, thin rules, red and blue only for party. On the c3 sheet they look like one publication. The Newswire roll
  and the Methodology body text are the same family placed on the wrong ground.
- **Worst offenders, in order.** (1) Watch: an indigo full-bleed screen in Oswald that looks like a TV channel's
  site. (2) Forecast: a full-yellow poster in Alfa Slab with a colour photo cut-out. (3) Methodology: kraft cardboard
  photo texture, Noticia display, and a hand-tag object. (4) Map: a sage atlas in Epilogue, the only green-grey page.
  (5) Overview: a charcoal board in a different weight and face from the bar, so the front door does not state the
  scheme the other pages use.
- **History.** Before #2125 the site was the "Rococo republic" (cream, gilt frames, plum ribbons, Rozha One), and
  before that a lavender neo-brutalist hub. Neither should come back: the gilt and plum are what the redesign rightly
  removed. One thing survives from the Rococo: a warm paper ground with black ink and real blue/red party colours.
  That is the base of the scheme below.

## 2. The site scheme: "the returns edition"

One identity: **an election-night edition of a newspaper of record, printed in black on newsprint, with the party
code in blue and red and a yellow highlighter marking what changed.** Every page is a page of the same edition. The
bar is the edition's flag. The pages differ in what they print: a table, a form, a coupon, a timetable, a wire.

### 2.1 Grounds and inks (three grounds)

| Token | Hex | Use |
| --- | --- | --- |
| `--el-paper` newsprint | `#ebebe6` | ground of every page (a cool grey newsprint, kept off Research's warm vellum `#f3ebdb`) |
| `--el-sheet` sheet | `#fafaf7` | printed objects placed on the page: ballot sheet, coupon, wire roll, tables, forms, the 404 ballot |
| `--el-ink` ink | `#16181b` | bar, footer, menu, and the one dark page (Watch). Also all text on paper |
| `--el-muted` | `#55565a` | secondary text on paper and sheet |
| `--el-d` | `#1d4e9e` | Democratic (always with the letter D or a solid fill) |
| `--el-r` | `#b3261e` | Republican (always with the letter R or the 135deg hatch) |
| `--el-i` | `#5b5b3c` | other / independent (dots pattern) |
| `--el-mark` yellow | `#f5c400` | the accent: highlighter band, live lamp, current-page rule, "new" marks. Never text on paper |
| `--el-rule` | `#7a7b7f` | control borders on paper (3.5:1, above the 3:1 boundary) |
| on ink: text `#ebebe6` (the paper), muted `#a9adb0`, D `#8fb4ff`, R `#ff8a7a`, control border `#8d969c` | | |

Computed contrast (WCAG 2.x, script `scratchpad/cr-schemes.py`):

| Pair | Ratio |
| --- | --- |
| ink `#16181b` on newsprint `#ebebe6` | 14.9:1 |
| muted `#55565a` on newsprint | 6.1:1 |
| D `#1d4e9e` on newsprint | 6.7:1 |
| R `#b3261e` on newsprint | 5.5:1 |
| ink on sheet `#fafaf7` | 17.0:1 |
| muted on sheet | 7.0:1 |
| D on sheet / R on sheet | 7.6:1 / 6.3:1 |
| ink on yellow `#f5c400` (text inside a highlighter band) | 10.8:1 |
| Forecast poster D `#12307a` / R `#8f1a12` on yellow | 7.4:1 / 5.5:1 |
| muted on yellow | 4.5:1 fails narrowly, so only ink goes on yellow |
| `#ebebe6` on ink | 14.9:1 |
| `#a9adb0` on ink | 7.9:1 |
| yellow `#f5c400` on ink (lamp word, current rule) | 10.8:1 |
| D `#8fb4ff` / R `#ff8a7a` on ink | 8.6:1 / 7.8:1 |
| control border `#8d969c` on ink | 5.9:1 |
| rule `#7a7b7f` on newsprint / sheet (control boundary) | 3.5:1 / 4.0:1 |
| yellow on newsprint | 1.4:1, so yellow is a band behind ink text, never a text or line colour on paper |

Focus ring on every ground: `outline: 2px solid currentColor; outline-offset: 2px` (ink on paper 14.9:1, paper on
ink 14.9:1). State is never colour alone: party has letter and pattern, "called" has a word and a filled shape, "new"
has the word NEW plus the band.

### 2.2 Type (two families and one mono)

- **Libre Franklin** (`@fontsource-variable/libre-franklin`, OFL, already vendored for Ballot) is the site's
  headline and UI face. It is the American newspaper and ballot gothic. Headlines use 800-900, tracking -0.01em,
  `text-wrap: balance`, sentence case except form headers (Ballot, coupon) which use uppercase 800 at +0.02em. The bar,
  labels, buttons and UI text use 500-600. It replaces Space Grotesk.
- **PT Serif** (`@fontsource/pt-serif`, OFL, already vendored for Methodology) is the reading face: dispatches, the AI
  desk bulletin, explainers, methodology clauses, race notes, ledes over 2 lines. 17-18px / 1.55, 66ch, italic for
  emphasis.
- **Space Mono** (vendored, OFL) is the data face: counts, percentages, times, postal codes, datelines and wire tags.
  It is tabular. Small labels are 12px uppercase +0.06em.
- Arabic: IBM Plex Sans Arabic for headline and body, no letterspacing under `[lang=ar]`, as before.
- **Kept:** Libre Franklin, PT Serif, Space Mono. **Dropped from the site:** Space Grotesk (it was the only user;
  remove the vendored package), Alumni Sans, Epilogue, Domine, Alfa Slab One, Podkova, Overpass, Inconsolata (both
  Ballot and Newswire entries), Oswald, Noticia Text, Rozha One (404). That is ten families out of the elections
  routes. `faces.md` rows for Elections change to "site faces: Libre Franklin / PT Serif / Space Mono". The freed
  faces may be claimed by other sites later.

Type scale (one scale for the site, declared once in `chrome.css` as `--el-fs-*`): display `clamp(48px, 8vw, 112px)`
Franklin 900 / 0.92; h2 `clamp(28px, 3.4vw, 40px)` Franklin 800 / 1.05; h3 20px Franklin 700; body 17px Franklin 400
/ 1.5; reading 18px PT Serif / 1.55; data 14px Space Mono; label 12px Space Mono caps.

### 2.3 Chrome (identical on every page, error pages included)

- **Bar** (`.el-cb`): ink `#16181b`, 44px. Tally mark and wordmark "RMH Elections" in Franklin 800 15px; section index
  `01 Map ... 09 Method` in Space Mono 12px; the current page gets a 2px yellow underline plus `aria-current`; cycle
  select and Briefing Room button keep their controls; the lamp becomes a 10px yellow `#f5c400` square plus the word
  (`LIVE 204/506 called` / `OPEN IN 701d`). The lamp changes from amber `#ffb000` to the site yellow.
- **Footer** (`.el-foot`): the same ink as the bar, flat, a 1px `#3a4148` top rule, Franklin 14px. Delete the navy
  salon gradient (`elections.css` `.el-root .el-foot`, `.el-foot a`, `.el-foot .el-eyebrow`, `.el-foot__links`
  overrides around lines 2035-2060). No glow, no page-tinted footer.
- **Menu** (`.el-menu`): ink sheet, nine numbered rows with live status, 56px rows, unchanged behaviour.
- **Route change**: 120ms opacity swap of `<main>`, as now.
- **Page frame**: every page starts with the same **edition head**: a 3px ink rule across the measure, a Space Mono
  12px caps line (`2028 PRESIDENTIAL ELECTION · <page name>` at the start, the cycle date at the end), then the page
  headline in Franklin 900. This is what makes ten pages read as one edition. Width: 1240px max, 12 columns, 24px
  gutters, left aligned (the 404 is the only centred page).

### 2.4 Material and surfaces: printed paper

Flat newsprint. Objects are printed sheets (`--el-sheet`) placed on it with a 1px ink keyline, no shadow, no radius
(`border-radius: 0` everywhere, controls included). Rules do the structuring: 1px ink hairline between rows, 3px ink
rule over a section, a double rule (1px + 3px gap + 1px) around a boxed item (pinned race, called measure). No
gradients, no paper-grain photos, no glass, no glow. The one dark page (Watch) is the same ink as the bar, read as
"the screen in the newsroom", with the same faces and the same yellow.

### 2.5 Ornament and marks

- The **tally gate** (four strokes and a diagonal) is the site mark: in the bar, as the bullet of the menu, and as the
  unit of the Overview wall.
- The **party code**: D solid, R 135deg hatch, I dots, toss-up cross-hatch, each with its letter. Same pattern sizes
  on every page (`chrome.css` `.el-pc-*`, already there).
- The **yellow highlighter band**: a `#f5c400` band behind a short run of ink text, used for (a) section labels in
  the edition head, (b) a race or measure called in the last poll tick, (c) the current row of a table. It is the
  only decoration the site has.
- The **stamp**: a 2px ink (or R red for FAILED) outline in Franklin 900 caps, rotated -4deg, for PASSED / FAILED /
  CALLED / SPOILED. One stamp style site-wide.
- Removed: filigree, rosettes, ribbons, the kraft tag photo, the sprocket and felt materials.

### 2.6 Image treatment (one recipe)

Every found picture (today: `public/elections/briefer-1..4.webp`) is printed like a newspaper photo: full greyscale
(luminance), levels black point 6% and white point 94%, shipped as WebP q80 at the display size x2, set with a 1px
ink keyline, never cut out from its background, never tinted. On paper it gets `mix-blend-mode: multiply` so the white
takes the newsprint tone; on the ink page it is shown as is. Caption under it in Space Mono 12px with the credit line
from `public/elections/CREDITS.md`. No halftone filter (it reads as a gimmick at screen size). The cardboard texture
`public/elections/method/cardboard.webp` leaves the site (remove the file and mark its CREDITS row as removed).
Drawing stays for information graphics only (tally wall, tile map, ovals, Marey chart, coupon grid).

### 2.7 Motion signature: the count ticks

Numbers change in steps (`steps(4)`, 240ms), squares and ovals fill once when their race is called, a new call gets
the yellow band wiped in from the start edge in 160ms and held for one poll interval. Nothing loops at rest, nothing
moves off-screen. Still path (reduced motion or `motionStill()`): final values written at once, the band is shown
without the wipe, the word NEW is always present. Cost: no canvas, no WebGL, no per-frame work at rest; Overview's wall
update stays under 4ms per snapshot diff.

### 2.8 What a page may vary

- Its layout grammar (table, form, coupon, timetable, wire, wall, monitor grid).
- Its one metaphor from `program.md` and `designs/elections.md` (and nothing else from that metaphor's world: no
  felt, no cardboard, no poster ground).
- Its figure types.
- Which ground carries it: paper (default), sheet for the printed object, ink only for Watch.
- A **tint within the family**: one page may use the yellow as a printed block (Forecast's poster, bounded by an ink
  keyline) or as table bands (Calendar). No new hues.

## 3. Per-page deltas

All page CSS lives in `components/elections/pages/<page>.css` and reads `--pg-*`. The scheme turns `--pg-*` into
aliases of the site tokens: `base.css` sets `--pg-bg: var(--el-paper); --pg-ink: var(--el-ink); --pg-muted:
var(--el-muted); --pg-d: var(--el-d); --pg-r: var(--el-r); --pg-accent: var(--el-mark); --pg-rule: var(--el-ink);
--pg-line: var(--el-rule); --pg-display: 'Libre Franklin', ...; --pg-body: 'Libre Franklin', ...; --pg-read: 'PT
Serif', ...; --pg-mono: 'Space Mono', ...`. Each page file then loses its own palette block and `--pg-display`, keeping
only layout and its figure.

| Page | Change to join the scheme | Keep unchanged |
| --- | --- | --- |
| Overview `/elections` (`overview.css`, `OverviewPage.tsx`, `TallyWall.tsx`, `Chamber.tsx`) | Ground charcoal `#15130f` -> newsprint. Hero "2028 PRESIDENT" from Alumni Sans (rendering as a serif fallback) to Franklin 900 at the display step, ink; countdown digits Space Mono 40px. Amber `#ffb000` counters -> ink with the yellow band on the "called" figure. Tally wall: empty squares as 1px ink outlines on paper, filled with the party code (D solid `#1d4e9e`, R hatch `#b3261e`), on a sheet panel. Hemicycles redrawn in the paper D/R values. "Still uncalled" rail: ink type, yellow band on the counts that changed. Edition head added. Room index stays a numbered list in Franklin. | Countdown/headline, CTAs, tally wall behaviour and keyboard model, hemicycles, NailBiters, MyStates, bulletin (PT Serif), nine-room index, error/retry, opt-in Ticker. |
| Map (`map.css`, `StateMap.tsx`, `TileGrid.tsx`) | Sage `#dfe7e4` -> newsprint; tile empty fill `#eef3f1` -> sheet `#fafaf7`; tile border `#4f5d57` -> `--el-rule`. Accent green `#0b5c4d` removed (folio links ink, current office tab gets the yellow band). Epilogue postal codes -> Franklin 800 at 28px. Running head becomes the edition head ("Plate 2. The fifty tiles" stays as the headline). | Tile positions, margin gauges and pending dots, office tabs, `?state=`, folio, StateBallot down-ballot panel. |
| Races (`races.css`, `RaceExplorer.tsx`, `RaceCard.tsx`) | Already nearest the scheme. Ground `#efe6d2` -> newsprint; Domine running head "Returns" -> Franklin 900; race names from Domine to Franklin 600 17px, incumbent notes PT Serif italic. Rule red `#8c1d18` (doubles as R) -> ink rules, R stays `--el-r`. Pinned race box: the site double rule. | Ledger columns, margin strip (CSS gradient), filters gutter, `?race=`, counters, empty state. |
| Ballot (`ballot.css`, `BallotMeasures.tsx`, `BallotOval.tsx`) | Page ground `#e4e1d6` -> newsprint, sheet stays `--el-sheet`. Inconsolata entry text -> Space Mono 14px. Dropout red `#b3261e` stays (it is the site R value and the real form ink; oval outlines and timing marks keep it). Stamps use the site stamp. | Optical-scan sheet, ovals filling to the vote, thresholds, timing marks, marginal notes, state filter. Franklin headers unchanged (it is now the site face). |
| Forecast (`forecast.css`, `ForecastPage.tsx`, `PredictionPainter.tsx`) | Full yellow ground `#f4c430` -> newsprint, with the poster as one yellow `#f5c400` printed block (title "CALL IT" and the button map) bounded by a 1px ink keyline, max 1240px, not full-bleed. Alfa Slab One "CALL IT" -> Franklin 900 uppercase at the display step. Paper panel `#fbf7ea` -> `--el-sheet` for markets and share bar. Inside the yellow block the buttons use D `#12307a` (7.4:1 on `#f5c400`) and R `#8f1a12` (5.5:1), each with its letter and pattern; outside the block the site D/R. Briefer photo: site recipe (greyscale, keyline, not cut out), moved beside the markets as a framed photo with caption. | Pin-back button map and its cycle, `?p=` decode and grading, vote bar with 270 marker, ShareBar, markets, GeneralOnly gate, league link. |
| Leagues (`leagues.css`, `LeaguePanel.tsx`, `MarqueeCoupon.tsx`) | Cream `#efe9d6` -> newsprint; coupon and table sheets -> `--el-sheet`. Podkova -> Franklin 800 (programme table headings in caps, the coupon header in caps). Programme red `#9c1c1c` accent -> ink rules with the yellow band on the user's own row; R remains the only red. Form marks (filled/empty squares) in ink. | Match-programme league table, pools-coupon grid, create/join, `?league=`, rules copy, "how a league runs". |
| Calendar (`calendar.css`, `MareyChart.tsx`, `PollClosings.tsx`, `CalendarPanel.tsx`) | White `#fdfdfb` -> newsprint; tables on `--el-sheet`. Yellow bands `#ffd100` -> `--el-mark #f5c400`. Overpass -> Franklin 800 (title) and Space Mono for times. The red train `#c8102e` -> 2px ink line (red would read as R); the NOW line yellow band with ink label. Called dots keep party fill and letter. | Marey chart and its data, now line behaviour, departures table, CalendarPanel cycle switch, three acts. |
| Newswire (`newswire.css`, `NewswirePage.tsx`, `NewsWire.tsx`, `AiDesk.tsx`, `NightTimeline.tsx`) | Dark desk `#2b2a27` -> newsprint; the roll becomes `--el-sheet` with the 1px keyline (sprocket holes kept as small ink-outline circles). Inconsolata datelines and tags -> Space Mono 12px caps; dispatch text PT Serif 17px. Urgent red `#a8001c` for FLASH -> the tag gets ink text on the yellow band plus the word FLASH (R red stays for party only). `AlertsPanel` on the desk side styled as a sheet card. | Wire-roll metaphor, AI desk, night timeline order, outside wires, alerts, type-in of the newest item, empty state. |
| Watch (`watch.css`, `WatchPage.tsx`, `WatchParty.tsx`, `ElectionChat.tsx`, `RoomLobby.tsx`) | Indigo `#1a2140` -> ink `#16181b` (the site's dark ground, same as the bar so the page reads as the bar extended). Oswald lower thirds -> Franklin 700 caps 20px; slate in Space Mono. Tally orange `#ff7a2e` -> yellow `#f5c400` square plus `ON AIR` word (STBY unchanged). Lower-third bar `#f4f6fb` -> `--el-paper` with ink text. Monitor black `#0b0e1a` -> `#0d0f11`. Muted `#aab3d6` -> `#a9adb0`. | Monitor grid, cuts, clock, chat, room lobby, Briefing Room panes, `?room=`. |
| Methodology (`methodology.css`, `MethodologyPage.tsx`) | Kraft `#d8be96` and `cardboard.webp` -> newsprint, flat. Noticia Text "How we count" -> Franklin 900 with no two-tone colour (italic key word in Franklin italic). Body stays PT Serif. Stamp red `#70160f` -> site stamp (ink). The custody tag object becomes a `--el-sheet` tag with a 1px ink keyline and eyelet; the string is a 1px ink line. Marginal custody lines Space Mono. | Five-step chain, scroll-drawn string (and its still path), all clauses and definitions. |
| 404 / error (`status.css`, `StatusPage.tsx`) | Ground -> newsprint, ballot fragment on `--el-sheet`. Rozha One "404" -> Franklin 900. SPOILED uses the site stamp in R red (it is a form mark here). | Spoiled-ballot idea, write-in line with the bad slug, links home and to the nine pages, retry. |
| Briefing Room overlay (`room/*`), menu | Overlay chrome on ink with paper panes; faces to Franklin/Space Mono; any amber -> yellow. | Panes, split, follow, behaviour. |

## 4. Implementation chunks

**Chunk A: tokens, chrome, faces (one PR).**
- `components/elections/chrome.css`: add the `--el-*` site tokens (2.1) and the type scale, retune the bar lamp and
  current rule to `#f5c400`, set the footer flat ink, wordmark/UI to Franklin.
- `components/elections/elections.css`: delete the Rococo blocks still applied (second `.el-root` group from line
  ~1596, `--el-salon`/gilt/plum tokens, `.el-root .el-foot*` overrides, swags, ribbons, filigree). Keep only rules a
  live component still needs, or fold them into `pages/base.css` and stop linking the file from
  `app/routes/elections.tsx`.
- `components/elections/pages/base.css`: the `--pg-*` aliases (section 3), edition head, rules, stamp, highlighter.
- `app/fonts/elections.css`: replace Space Grotesk with Libre Franklin (variable, Latin + Latin-ext) and PT Serif;
  keep Space Mono. `app/routes/elections.tsx`: preload the Libre Franklin Latin file instead of Space Grotesk.
- `components/elections/pages/assets.ts`: drop the per-page `font`/`latin` entries; set every `color` (theme-color)
  to `#ebebe6` except Watch `#16181b`.
- `scripts/gen-self-hosted-fonts.ts`: remove the elections entries for Alumni Sans (~l.394), Epilogue (~399), Domine
  (~404), Overpass (~409), the Ballot Inconsolata (~416), Alfa Slab One (~422), Podkova (~427), the Newswire
  Inconsolata (~432), Oswald (~437), Noticia Text (~443); move Libre Franklin and PT Serif into the site-wide
  `elections.css` entry; remove Space Grotesk (~387) once no file references it. Run `pnpm fonts:vendor` /
  regenerate; delete `app/fonts/elections-{overview,map,races,ballot,forecast,leagues,calendar,newswire,watch,
  methodology}.css` and the orphaned `app/fonts/vendor/@fontsource*/{alumni-sans,epilogue,domine,overpass,
  inconsolata,alfa-slab-one,podkova,oswald,noticia-text,space-grotesk,rozha-one}` folders (check `git grep` first:
  Research archive's Courier Prime etc. are unaffected; Rozha One must have no other user). Update `app/fonts/
  CREDITS.md` rows and `faces.md`.
- `lib/elections/site-head.ts` theme-color, tests in `components/elections/__tests__/site.test.tsx` that assert faces.

**Chunk B: the pages (one PR).** `components/elections/pages/{overview,map,races,ballot,forecast,leagues,calendar,
newswire,watch,methodology,status}.css` palette blocks removed and figures retuned per section 3;
`OverviewPage.tsx`, `TallyWall.tsx`, `Chamber.tsx` (paper values), `ForecastPage.tsx` (poster block, photo recipe),
`BriefingPortrait.tsx` (recipe), `MareyChart.tsx` (ink train), `NewswirePage.tsx`, `WatchPage.tsx`,
`MethodologyPage.tsx` (no texture), `StatusPage.tsx`. Remove `public/elections/method/cardboard.webp` and update
`public/elections/CREDITS.md`; `briefer-*.webp` are NOT re-exported (their licence is unrecorded, SR4): the pages show them in greyscale by CSS until the source is found. Contact sheets at
1280, 390, RTL, reduced motion; contrast run on every page against section 2.1.

## 5. Distinct from the other sites

Elections is the only site printed as a newspaper: cool grey newsprint `#ebebe6`, black ink, a Franklin gothic
headline face, blue/red party code and a yellow highlighter. Research (`schemes/research.md`) is warm vellum `#f3ebdb`
with walnut, wax red and gilt in serifs: the newsprint was moved cooler and greyer so the two light sites do not match
at thumbnail size, and Elections uses no gilt, no serif headlines and no wax red. Datacenter (`schemes/datacenter.md`)
is graphite with amber `#ffb347` in Anybody and Plex Mono; for that reason the Elections lamp leaves amber for
yellow `#f5c400`. Deeplink is lapis and gilt in EB Garamond.

Programme v2 (2026-12-07, `program-v2.md`) made no change to this scheme. The neighbours moved instead:

- Status's Day paper moved to blue `#E3ECF6` (7.7 CIEDE2000 from the newsprint; it was 3.7).
- AI's chart paper moved greener, to `#dbe9de` (7.6; it was 4.5).
- Rebar's card moved off `#ecebe6`, which was this newsprint to within 0.3.
- Ladder, the other newspaper, dropped its masthead double rule for a rail rule and moved its paper to a deeper salmon.

Accepted and kept, with reasons:

- The ink bar `#16181b` is near Datacenter's graphite and Ladder's board. Bars are a strip, and each carries its own
  signal: yellow here, amber there, orange-red at Ladder.
- R `#b3261e` is 3.1 from Homes' survey red. Both are a second colour that always travels with a letter or a word.
