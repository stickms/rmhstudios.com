# RMH Type: the proof (2026-12-09)

The owner asked for "a full UI and visual redesign overhaul" of RMH Type, using the shelf and the Awwwards MCP. This
file is the design and the build plan. It binds the four chunks in section 10.

Sources:

- [design.md](../../../design.md) sections 1 (what every page owes, with the app's own colours and controls), 3 (type),
  6 (words), 7 (link previews, for the public `/rmhtype`), 8 (sources) and 9 (a full-screen app: RMH Type is an app-tier
  route, `AppShell` sets `app-theme rmhtype-theme` and `data-tier="app"`, and its colours are `--app-*` plus its own
  `--rt-*`), with [design-sources.md](../../design-sources.md) SR1 to SR7,
  [design-language.md section 0](../../design-language.md#0-definition-of-done-for-a-ui-commit) and
  [page consistency](../../page-consistency.md).
- The map of the product before this redesign (every screen, state, contract, gate entry and weakness), the reference
  dossier and 93 before shots, all outside the repository in the session scratchpad (`design/rmhtype/map.md`,
  `design/rmhtype/refs.md`, `shots/before/rmhtype/`).
- Ratios are WCAG 2.x, computed by the scratch scripts `rt-design/palette.mjs`, `warn.mjs` and `cvwell.mjs` (a
  translucent token is composited over its ground first, then measured). Glyph widths and metrics were measured from the
  Fontsource files with `rt-design/fm.ts`; the specimen is `rt-design/specimen.png`.
- Builders read design.md themselves. This file names the sections; it does not summarise them.

What does not change: the socket events and their payloads (`lib/rmhtype/events.ts`), the server handler, every
client-safe contract (`daily`, `progress`, `texts`, `challenges`, `ghost`, `keystats`, `lessons`), the run rules (paste,
copy and cut blocked; Esc restarts practice but never a challenge; Enter on results retries unless focus is on a typing
target or a control; one daily attempt and its 15-minute clock; lessons' Esc leaves without saving), the ghost and
key-stat rules, member text rendered with `dir="auto"` and `isolate()`, the auth gate and the noindex heads. The
redesign is the skin, the layout, the motion, the words and four fixes the map found (the accent split, contrast, typing
on a phone in daily and lessons, the dialog leaving the theme).

---

## 1. Direction

### 1.1 Three directions

**A. Specimen.** The passage is a foundry specimen: one monospaced variable face, the line set large between hairline
rules on a sheet of warm paper (or warm black), and the typist inks it. Each committed letter steps up the weight axis
(400 to 640) and lifts a hair; untyped text stays light. Because the face is monospaced, the weight step never moves a
letter. The result is a proof: the passage re-set small with errors marked, and the figures placed beside it. Strength:
the motion lives in the letters, where the eye already is. Risk: quiet screens elsewhere.

**B. Instrument.** The app as a measuring device: a hairline frame on a four-column grid, small numbered keys over large
values (`01 WPM` over `124.4`), a readout band across the frame, a block caret, labels typed in once. Strength: the
figures (WPM, accuracy, time, ghost) get a grammar, and every screen (settings, lobby, progress) can be built from the
same frame. Risk: cold; a dashboard around a passage.

**C. Lanes.** The race as a track: each typist a lane, carets running left to right, standings sliding as places change,
a finish line. Strength: multiplayer reads at a glance. Risk: it is the shape of the best-known typing race site, and
lanes push the passage, the thing you read, into a corner.

### 1.2 Choice

**A, with B's frame and readouts grafted on, and two ideas from C.** The direction is named "the proof": a type proof
that the typist inks.

- From A: the specimen passage, the inking weight step, the proof as the result.
- From B: the frame and grid on every screen, numbered keys over values for every figure, the readout band during a run,
  labels typed in once with a block caret, the split of one view into the next.
- From C: rival carets drawn inside the passage itself (thin bars tagged with initials) in place of lanes, and standings
  rows that slide when places change, with an arrow and a figure for the change.
- Rejected as a whole: C's lane layout, and a full-screen ground inversion for the result (a bright flash at Night). The
  result arrives in a band of the signal colour instead (section 6.6).

Why it fits RMH Type: the product is text. A typing app that looks like a type foundry's proof, and treats each typed
letter as ink, gives the run itself the motion and keeps the passage where the reader's eyes are. The instrument frame
gives the eleven screens one grammar, which today they lack (the map's landing is five cards and three identical
tables).

---

## 2. References

Found with the Awwwards MCP (`list_categories`, six `search_sites` by award and tag, one batched `get_site_details` on
eight candidates, one `compare_sites`), then measured with a computed-style census of each public home page in Chromium
at 1280 by 800 (no clicks, typing or forms). Shortlist of five; four chosen from four different sites. Ideas and
measurements only (SR2). Nothing from Awwwards or these sites enters the repository; the record is
`components/rmhtype/REFERENCES.md`.

### 2.1 PP Neue Montreal (https://neuemontreal.com/): letters as the moving unit

Taken, with measurements:

- Letters move one at a time: 40 per-letter transitions at **400 ms `cubic-bezier(0.76, 0, 0.24, 1)`**, delays in **30
  ms steps** (0 to 420 ms over 14 letters). Here: the passage arrives word by word with a 30 ms step on that curve, the
  cascade capped at 600 ms in total (`--rt-ease-inout`, `--rt-stagger-letter`).
- The weight axis as a state: nav items transition `font-variation-settings` over 500 ms `ease`, with `wght` 200, 400
  and 900 live. Here: each typed letter steps 400 to 640, shortened to 180 ms so it lands before the next keystroke at
  100 wpm (one character every 120 ms).
- A two-beat arrival: structure at **400 ms `(0.44, 0, 0.56, 1)`**, then content over **750 ms `(0.65, 0, 0.15, 1)`**
  from 400 ms. Here: the frame and rules first, then the content (`--rt-ease-arrive`).
- Specimen rhythm: display type at line-height 0.9 and **-0.04 to -0.07 em** tracking, every row of display type between
  1 px rules. Here: the result figure at -0.04 em, the passage on ruled lines.
- Alternates chosen on purpose for legibility: here a slashed zero and distinct `1`, `l` and `I`, which Martian Mono has
  by default (checked in `rt-design/glyphs.png`).

Not taken: its smooth-scroll runtime (**207 frame callbacks a second at rest**), 23 infinite wave loops, the red field,
the doubled-letter roll (it doubles text for screen readers), the face (commercial), copy and pictures.

### 2.2 Soo (https://soofonts.com): the hidden input and the placed letter

Taken:

- The architecture: a 0 by 0 hidden input drives rendered letters. RMH Type already works this way in daily and lessons;
  here the solo run joins it, and the input becomes typeable on a phone (section 5.4).
- The placed letter: **900 ms `(0.3, 0.7, 0.2, 1)`**, from **scale 1.6 and a tilt of -10 to +13 deg**, opacity in the
  first 20%, **90 ms** apart. Here: result figures, lesson stars and a new best (`rt-place`, `--rt-ease-place`).
- The hop: **200 ms `(0.3, 1.6, 0.5, 1)`** (100 of its 410 transitions). Here: the committed letter's lift and the
  on-screen key press (`--rt-ease-hop`), shortened to 180 ms.
- The needle pulse, 210 ms `ease-in-out`. Here: the idle caret at a quarter of that tempo (840 ms), only after a second
  with no input, and capped (section 6.8).
- A glyph as fill over a line, in two colours. Here: an error keeps its target letter and gains a wavy underline, so an
  error is a shape as well as a colour.
- Rhythm: side padding **95 px (7.4% of 1280)**, 10 px uppercase monospace labels as the most-used text.

Not taken: the craft theme, its rounded text face and the Soo faces, its colours, its loops at rest (a 6 s colour cycle,
an 80 s marquee, five infinite stroke loops) and the `drop-shadow` filters inside its animation.

### 2.3 M-MODE (https://m-mode.cam): the instrument

Taken:

- Labels at **9 to 10 px, +0.053 to 0.06 em, line-height 1.5 to 1.65**, numbered (`001 / CAMERA SYSTEM`), with values
  large under short keys. Here: `--rt-t-label` at 11 px, +0.08 em (a little larger for 4.5:1 legibility at the app's
  ink-3), every figure a key over a value.
- The typed label: a block caret **6 by 12 px on 11 px text (0.55 by 1.1 em)**, removed once the label completes. Here:
  `RtLabel` and the wordmark, typed in once with CSS `steps()`.
- Frame and grid: **1135 px frame, 72 px outer margins (5.6% of 1280)**, four columns of about 284 px, 1 px rules at
  about 1.3:1 (decorative), a **54 px** readout band. Here: `RtFrame` at `max-inline-size: 71rem` with
  `clamp(1rem, 5.6vw, 4.5rem)` margins, and a 56 px band.
- Timings: 86% of transitions at 150 to 260 ms on `ease` or `ease-out`; hovers **180 ms** and **150 ms**; accordions
  **700 ms `(0.16, 1, 0.3, 1)`**; rule draws **520, 700 and 900 ms `(0.3, 0, 0.2, 1)`**, staggered. Here: the same hover
  times, `--rt-ease-panel` and `--rt-ease-draw`.
- One view becoming the next: its hero parts into two halves to **-133.333vw and +133.333vw** on a view timeline. Here,
  driven by time and not by scroll: the finished passage splits and the result takes its place.

Not taken: film grain and canvases (**75 frame callbacks a second at rest**), all-caps running text, the face
(commercial), its orange, photography and copy.

### 2.4 FieldRank (https://www.fieldrank.run): the standings

Taken: rows at a **52 px pitch** with a **40 px** head; heads at 10 px mono 700 uppercase +1.4 px; figures 14 px with
`tabular-nums` (79 elements); a **28 by 28 px** initials chip; movement as an arrow plus a figure; row hover at **150 ms
`(0.4, 0, 0.2, 1)`** (all 41 of its transitions). Here: `RtStandings` for the landing board, the daily board, round and
final results.

Not taken: its layout, Geist (this app uses Martian Mono), its 10 to 14 px radii, and its hover-only motion.

### 2.5 Runners-up

ARS Type (a 6 s `steps(180)` counter loop, 8 frame callbacks a second at rest) and Setform (60 a second from eight
canvases): both run at rest, which this app does not.

---

## 3. Scheme tokens

### 3.1 Where they live

- `components/rmhtype/styles/tokens.css`, on `.rmhtype-theme` (Night, the default), `.rmhtype-theme.app-light` (Day) and
  `.rmhtype-theme.app-high-contrast` (High contrast). Names start `--rt-`.
- The same file maps the app contract onto them, so `app-theme.css` chrome (toaster, banner, peer overlay, scrim,
  `surface-card`, Tabs) wears the scheme:

  | App token                                                      | Maps to                                              |
  | -------------------------------------------------------------- | ---------------------------------------------------- |
  | `--app-bg`                                                     | `--rt-ground`                                        |
  | `--app-bg-subtle`, `--app-surface`                             | `--rt-sheet`                                         |
  | `--app-surface-hover`, `--app-surface-active`                  | `--rt-well`                                          |
  | `--app-border`                                                 | `--rt-rule` (decorative hairline)                    |
  | `--app-border-bright`                                          | `--rt-edge` (control boundary)                       |
  | `--app-text`, `--app-text-muted`, `--app-text-dim`             | `--rt-ink`, `--rt-ink-2`, `--rt-ink-3`               |
  | `--app-accent`, `--app-accent-hover`, `--app-accent-fg`        | `--rt-signal`, `--rt-signal-hover`, `--rt-on-signal` |
  | `--app-danger`, `--app-success`, `--app-warning`, `--app-info` | `--rt-danger`, `--rt-ok`, `--rt-warn`, `--rt-ink-2`  |
  | `--app-focus-ring`                                             | `--rt-ink`                                           |
  | `--app-radius`, `--app-radius-sm`, `--app-radius-lg`           | `8px`, `6px`, `2px`                                  |
  | `--app-font-mono`                                              | `--rt-font-mono`                                     |

- **The accent split is fixed here.** The app tier's `:where(.app-theme[data-tier='app'])` block in
  `components/shared/app-theme.css` sets `--site-accent` to `#2997ff` at Night and `#000` by Day, so the kit `Button`
  and `CopyButton` paint blue beside the app's green. `.rmhtype-theme` (specificity 0,1,0, above `:where()`) re-points
  the kit tokens: `--site-accent: var(--rt-signal)`, `--site-accent-fg: var(--rt-on-signal)`,
  `--site-surface: var(--rt-sheet)`, `--site-border: var(--rt-edge)`, `--site-text: var(--rt-ink)`,
  `--site-text-muted: var(--rt-ink-2)`, `--site-danger: var(--rt-danger)`, `--site-success: var(--rt-ok)`,
  `--site-warning: var(--rt-warn)`, `--site-radius: 8px`, `--site-radius-sm: 4px`, `--site-radius-control: 8px`. Kit
  Button, CopyButton, Tabs, Switch, Input, Select and Dialog then wear the scheme with no change to the kit.
- **ChatPanel.** `ChatPanel themePrefix="rmhtype"` reads eight variables that are not defined today. tokens.css defines
  them: `--rmhtype-accent: var(--rt-signal)`, `--rmhtype-bg: var(--rt-ground)`, `--rmhtype-border: var(--rt-edge)`,
  `--rmhtype-info: var(--rt-ink-2)`, `--rmhtype-surface: var(--rt-sheet)`, `--rmhtype-text: var(--rt-ink)`,
  `--rmhtype-text-dim: var(--rt-ink-3)`, `--rmhtype-text-muted: var(--rt-ink-2)`.
- **Colour-vision retints.** The site's `html[data-color-vision=…] :where(.app-theme[data-tier='app']:not(.app-light))`
  sets `--site-success/danger/warning` at specificity 0,1,1, and would beat `.rmhtype-theme`. tokens.css adds
  `html[data-color-vision='deuteranopia'] .rmhtype-theme`, `…='protanopia'` and `…='tritanopia'` blocks (0,2,1), plus
  their `.app-light` and `.app-high-contrast` forms, that set `--rt-ok` and `--rt-danger` to the values in 3.2 and
  re-point the three `--site-*` tokens to `--rt-*` again.
- The old `--rmhtype-cursor/correct/incorrect/untyped/ghost` tokens and the `.rmhtype-*` passage classes
  (`.rmhtype-passage`, `-char-*`, `-cursor`, `-progress-*`, `-typing-view`, the short-viewport rules) move in chunk 1 to
  `styles/legacy.css`, re-pointed to `--rt-*` so the contrast fixes reach the old pages at once. Their users are
  `RmhTypeSoloPage`, `daily/DailyTyper` (chunk 2), `RmhTypeRoomPage` (chunk 3) and `lessons/LessonRunner` (chunk 4). The
  chunk that removes the last user deletes `legacy.css` and its `@import` (check with
  `rg -n 'rmhtype-(passage|char|cursor|progress-|typing-view|wpm-display|round-info)' components/rmhtype`).
- **Exposing High contrast.** The store type `rmhtype-settings.theme` widens from `'dark' | 'light'` to
  `'dark' | 'light' | 'high-contrast'` (AppShell already maps `'high-contrast'` to `app-high-contrast`). A stored
  `'dark'` or `'light'` still parses, so no migration. The masthead gains the appearance control (section 5.1). The app
  had no theme control before.

### 3.2 Colours

Warm paper and warm black, one magenta signal. Hues: signal about 327 deg, danger about 19 deg, ok about 140 deg, warn
about 42 deg.

| Token               | Night (default)                                | Day (`.app-light`)                             | High contrast                               | Role                                      |
| ------------------- | ---------------------------------------------- | ---------------------------------------------- | ------------------------------------------- | ----------------------------------------- |
| `--rt-ground`       | `#0e0e0c`                                      | `#f1ede4`                                      | `#000000`                                   | page                                      |
| `--rt-sheet`        | `#171714`                                      | `#fbf9f4`                                      | `#0b0b0b`                                   | the proof sheet, panels                   |
| `--rt-well`         | `#23231f`                                      | `#e5e0d4`                                      | `#1d1d1d`                                   | insets, hover, the readout band at rest   |
| `--rt-ink`          | `#f3f1ea`                                      | `#16140f`                                      | `#ffffff`                                   | text, typed letters, focus ring           |
| `--rt-ink-2`        | `#b6b2a7`                                      | `#47433b`                                      | `#ededed`                                   | untyped passage, secondary text           |
| `--rt-ink-3`        | `#949086`                                      | `#686359`                                      | `#d2d2d2`                                   | labels, keys, ghost caret                 |
| `--rt-edge`         | `#7a766c`                                      | `#7d776b`                                      | `#cfcfcf`                                   | control boundary (3:1)                    |
| `--rt-rule`         | `color-mix(in srgb, #f3f1ea 13%, transparent)` | `color-mix(in srgb, #16140f 14%, transparent)` | `color-mix(in srgb, #fff 22%, transparent)` | hairlines, ruled lines (decorative)       |
| `--rt-signal`       | `#ff5fae`                                      | `#bd0f78`                                      | `#ff7cc4`                                   | caret, live value, primary fill, the band |
| `--rt-on-signal`    | `#14060d`                                      | `#ffffff`                                      | `#000000`                                   | text on signal                            |
| `--rt-signal-hover` | `#ff85c1`                                      | `#a00b65`                                      | `#ffa0d4`                                   | primary hover                             |
| `--rt-signal-press` | `#e8459a`                                      | `#850853`                                      | `#ff5fb5`                                   | primary press                             |
| `--rt-danger`       | `#ff8b55`                                      | `#a63500`                                      | `#ffa274`                                   | errors                                    |
| `--rt-ok`           | `#62d68c`                                      | `#17703a`                                      | `#7dffa2`                                   | met targets, ready                        |
| `--rt-warn`         | `#e9b949`                                      | `#7f5200`                                      | `#ffd36b`                                   | slow keys (heatmap), clock under a minute |
| `--rt-selection`    | signal at 30%                                  | signal at 22%                                  | signal at 40%                               | `::selection`                             |
| `--rt-wash`         | signal at 14%                                  | signal at 9%                                   | signal at 22%                               | your row, the current nav item            |

Translucent tokens are written `color-mix(in srgb, var(--rt-signal) 30%, transparent)` and so on. Composited over the
sheet they are: rule `#343330` / `#dbd9d4` / `#414141`; wash `#37212a` / `#f5e4e9` / `#412434`; selection `#5d2d42` /
`#edc6d9` / `#6d3855`.

Colour-vision retints (`--rt-ok`, `--rt-danger`):

| Mode                     | Night                          | Day                            | High contrast                  |
| ------------------------ | ------------------------------ | ------------------------------ | ------------------------------ |
| deuteranopia, protanopia | ok `#56b4e9`, danger `#ff9a6b` | ok `#005f9e`, danger `#b03000` | ok `#7cc8f2`, danger `#ffad85` |
| tritanopia               | ok `#4ade80`, danger `#ff8080` | ok `#12682f`, danger `#b80015` | ok `#7dffa2`, danger `#ff9a9a` |

The signal is used for six things only: the caret, the live readout value, a new best, the primary button fill, the band
at the end of a run, and the wash on your own row. Never for passage text.

### 3.3 Contrast

Text pairs need 4.5:1 (all text here is under 18.66 px bold or used at body sizes, so the small-text rule applies
throughout). Boundaries and graphics need 3:1. Night / Day / High contrast.

**Text on the three surfaces**

| Text          | on ground             | on sheet              | on well               |
| ------------- | --------------------- | --------------------- | --------------------- |
| `--rt-ink`    | 17.10 / 15.75 / 21.00 | 15.89 / 17.49 / 19.68 | 13.95 / 13.97 / 16.86 |
| `--rt-ink-2`  | 9.12 / 8.42 / 17.94   | 8.48 / 9.35 / 16.81   | 7.45 / 7.47 / 14.40   |
| `--rt-ink-3`  | 6.07 / 5.11 / 13.89   | 5.64 / 5.67 / 13.02   | 4.95 / 4.53 / 11.15   |
| `--rt-signal` | 6.90 / 5.13 / 8.93    | 6.42 / 5.70 / 8.37    | 5.63 / 4.55 / 7.17    |
| `--rt-danger` | 8.35 / 5.74 / 10.67   | 7.76 / 6.38 / 10.00   | 6.82 / 5.09 / 8.57    |
| `--rt-ok`     | 10.60 / 5.26 / 16.70  | 9.85 / 5.84 / 15.65   | 8.65 / 4.67 / 13.40   |
| `--rt-warn`   | 10.58 / 5.78 / 14.78  | 9.84 / 6.42 / 13.85   | 8.64 / 5.13 / 11.87   |

**Text on fills and tints**

| Pair                                                                             | Night / Day / HC      |
| -------------------------------------------------------------------------------- | --------------------- |
| `--rt-on-signal` on `--rt-signal`                                                | 7.06 / 5.99 / 8.93    |
| `--rt-on-signal` on `--rt-signal-hover`                                          | 8.83 / 7.69 / 11.23   |
| `--rt-on-signal` on `--rt-signal-press`                                          | 5.42 / 9.74 / 7.56    |
| `--rt-sheet` on `--rt-ink` (a chosen Tabs capsule drawn in ink, the inverse key) | 15.89 / 17.49 / 19.68 |
| `--rt-ink` on wash over sheet                                                    | 13.12 / 15.04 / 13.79 |
| `--rt-ink-2` on wash over sheet                                                  | 7.00 / 8.04 / 11.78   |
| `--rt-ink-3` on wash over sheet                                                  | 4.65 / 4.88 / 9.12    |
| `--rt-ink` on selection over sheet                                               | 9.73 / 11.96 / 8.95   |

**The passage on ruled lines (a bound).** Text never sits on the rule: with line-height 1.9 the rule is about 0.35 em
below the lowest descender. The bound is measured as if it did:

| Pair                                         | Night / Day / HC      |
| -------------------------------------------- | --------------------- |
| untyped (`--rt-ink-2`) on sheet + rule       | 5.95 / 6.97 / 8.76    |
| typed (`--rt-ink`) on sheet + rule           | 11.15 / 13.04 / 10.26 |
| error letter (`--rt-danger`) on sheet + rule | 5.45 / 4.75 / 5.21    |

**Boundaries and graphics (3:1)**

| Pair                                               | Night / Day / HC      |
| -------------------------------------------------- | --------------------- |
| `--rt-edge` (input, outline button, key) on ground | 4.27 / 3.81 / 13.48   |
| `--rt-edge` on sheet                               | 3.96 / 4.23 / 12.63   |
| `--rt-edge` on well                                | 3.48 / 3.38 / 10.82   |
| signal fill (primary button) on ground             | 6.90 / 5.13 / 8.93    |
| signal fill on sheet                               | 6.42 / 5.70 / 8.37    |
| signal hover fill on ground                        | 8.63 / 6.58 / 11.23   |
| signal press fill on ground                        | 5.29 / 8.33 / 7.56    |
| caret (`--rt-signal`) on sheet                     | 6.42 / 5.70 / 8.37    |
| ghost caret (`--rt-ink-3`) on sheet                | 5.64 / 5.67 / 13.02   |
| focus ring (`--rt-ink`) on ground                  | 17.10 / 15.75 / 21.00 |

**Colour-vision retints** (text, 4.5:1)

| Pair             | on ground            | on sheet             | on well             |
| ---------------- | -------------------- | -------------------- | ------------------- |
| deut/prot ok     | 8.37 / 5.74 / 11.40  | 7.78 / 6.38 / 10.69  | 6.83 / 5.09 / 9.15  |
| deut/prot danger | 9.28 / 5.50 / 11.57  | 8.63 / 6.11 / 10.84  | 7.57 / 4.88 / 9.29  |
| trit ok          | 11.09 / 5.90 / 16.70 | 10.31 / 6.55 / 15.65 | 9.05 / 5.23 / 13.40 |
| trit danger      | 7.96 / 5.90 / 10.34  | 7.40 / 6.55 / 9.69   | 6.50 / 5.23 / 8.30  |

**Decorative, exempt:** sheet against ground 1.08 / 1.11 / 1.07; rule against sheet 1.42 / 1.34 / 1.92. Neither is a
control boundary: every control carries `--rt-edge` or a signal fill. Zero pairs fail.

### 3.4 State, never by colour alone

| State                            | Colour                     | Shape, glyph or word                                                                                                              |
| -------------------------------- | -------------------------- | --------------------------------------------------------------------------------------------------------------------------------- |
| Untyped letter                   | `--rt-ink-2`               | weight 400                                                                                                                        |
| Typed, correct                   | `--rt-ink`                 | weight 640 (inked)                                                                                                                |
| Typed, wrong                     | `--rt-danger`              | weight 400, 2 px wavy underline (`text-decoration: underline wavy 2px`, offset 0.18 em), and the run's error count in the readout |
| Current letter                   | caret in `--rt-signal`     | a 2 px bar (or a 0.55 em block, the existing setting) before it                                                                   |
| Ghost (your best)                | `--rt-ink-3`               | dotted 2 px bar, and the readout line "Against best +1.2"                                                                         |
| Rival in a race                  | `--rt-ink-2`               | thin bar tagged with the rival's initials                                                                                         |
| New best                         | `--rt-signal` band         | the words "New best" in the band                                                                                                  |
| Your row on a board              | `--rt-wash`                | a 3 px inline-start bar and "(you)"                                                                                               |
| Rank 1                           | `--rt-ink`                 | a 3 px inline-start bar, weight 640, and the rank figure "1" (no medal emoji)                                                     |
| Rank moved (rooms, from round 2) | `--rt-ok` or `--rt-danger` | `▲ 2` or `▼ 1`, with sr-only "Up 2 places"                                                                                        |
| Ready in a room                  | `--rt-ok`                  | check icon and the word "Ready"                                                                                                   |
| Connection                       | dot                        | a word: "Live", "Connecting" or "Offline"                                                                                         |
| Chosen option (Tabs)             | capsule                    | the kit's raised capsule (a shape) and `aria-selected`                                                                            |
| Current nav item                 | `--rt-wash`                | 2 px underline and `aria-current="page"`                                                                                          |
| Clock under a minute (daily)     | `--rt-warn`                | the key changes from "Time left" to "Under a minute"                                                                              |
| Lesson star                      | `--rt-signal`              | filled vs outline star; `role="img"` label "2 of 3 stars" (kept)                                                                  |
| Heatmap key                      | success, warning, danger   | the figure on the key and the existing legend and sr-only readings (kept)                                                         |

### 3.5 Radii, depth and materials

| Token                 | Value                                                                                                     | Used by                                                                                 |
| --------------------- | --------------------------------------------------------------------------------------------------------- | --------------------------------------------------------------------------------------- |
| `--rt-radius-frame`   | `0`                                                                                                       | the frame, the proof sheet, the readout band                                            |
| `--rt-radius-tag`     | `4px`                                                                                                     | keycaps, initials chips, rival tags, the room-code chip                                 |
| `--rt-radius-control` | `8px`                                                                                                     | buttons, inputs, Tabs, dialogs (via `--site-radius*` and `--app-radius`)                |
| `--rt-hairline`       | `1px solid var(--rt-rule)`                                                                                | frame rules, row rules                                                                  |
| `--rt-depth-night`    | none                                                                                                      | Night separates by value steps (ground, sheet, well) plus hairlines                     |
| `--rt-depth-day`      | `0 1px 0 var(--rt-rule), 0 24px 48px -32px rgb(20 18 14 / 0.28)`                                          | the proof sheet by Day                                                                  |
| `--rt-depth-hc`       | none; `--rt-edge` 1 px outline on the sheet                                                               | High contrast                                                                           |
| `--rt-ruled`          | `repeating-linear-gradient(to bottom, transparent 0 calc(1lh - 1px), var(--rt-rule) calc(1lh - 1px) 1lh)` | ruled passage lines; `background-position-y` aligns the rule 0.35 em under the baseline |

Materials: paper (sheet), ink (text and inked letters), rule (hairline), signal (the one colour). No blur, no glass, no
grain, no gradients except the ruled lines.

---

## 4. Type

### 4.1 Families (two counted, plus the reader's own face)

- **Martian Mono** (variable, `wdth` 75 to 112.5, `wght` 100 to 800), for the passage, figures, labels, headings,
  buttons and the wordmark. Measured advance: **0.60 em at `wdth` 75, 0.65 at 87.5, 0.70 at 100, 0.75 at 112.5,
  identical at every weight from 100 to 800**, so the inking weight step never moves a letter. Slashed zero; `1`, `l`
  and `I` distinct. Geist Mono and JetBrains Mono were checked: both have one width only (0.60 em), so they cannot carry
  three widths in one family.
- **Vazirmatn** (variable, `wght` 100 to 900), Arabic subset only, as the second face in both stacks, so Arabic labels
  and sentences get a face drawn with the same open forms instead of whatever the OS supplies.
- **The reader's own face** (`var(--site-font-body)`, chosen in site settings) for sentences: notes, empty states,
  intros, chat, member text. Not counted by the ratchet (it is a `var()`), and it respects the reader's choice.

Stacks, in `styles/tokens.css`:

```css
--rt-font-mono: 'Martian Mono', 'Vazirmatn', 'Martian Mono Fallback', ui-monospace, monospace;
--rt-font-text: 'Vazirmatn', var(--site-font-body);
```

Vazirmatn carries only the Arabic `unicode-range`, so Latin in `--rt-font-text` falls through to the reader's face.

Widths, always literal (the type ratchet counts a `var()` inside `font-stretch` as one "dynamic" width): `75%` for
labels and keycaps, `87.5%` for the passage, headings, data and buttons, `112.5%` for display figures. Three widths, two
counted families: inside design.md section 3's cap of three and three, with no ratchet entry. DM Sans and DM Mono leave
the unit.

### 4.2 Loading

- **Packages.** `@fontsource-variable/martian-mono` 5.3.1 and `@fontsource-variable/vazirmatn` 5.3.1, both OFL-1.1.
  Licence text read in each package: "Copyright 2020 The Martian Mono Project Authors
  (https://github.com/evilmartians/mono)" and "Copyright 2015 The Vazirmatn Project Authors
  (https://github.com/rastikerdar/vazirmatn)". Vendored the repo's way: `pnpm add -D` each, `pnpm fonts:vendor`,
  `pnpm fonts:generate`, then remove both from `package.json` (the files live under `app/fonts/vendor/`).
- **CSS file.** A new group in `scripts/gen-self-hosted-fonts.ts` writes `app/fonts/rmhtype.css`, linked only by
  `app/routes/rmhtype.tsx`:

  ```ts
  {
    out: 'app/fonts/rmhtype.css',
    usedBy: 'app/routes/rmhtype.tsx (Martian Mono at three widths for the whole app, Vazirmatn for Arabic; the Martian Mono Latin file is preloaded)',
    sources: [
      { pkg: '@fontsource-variable/martian-mono', css: ['wdth.css'], family: 'Martian Mono', display: 'swap' },
      { pkg: '@fontsource-variable/vazirmatn', css: ['wght.css'], family: 'Vazirmatn', display: 'swap', omit: ['-latin-'] },
    ],
    fallback: {
      family: 'Martian Mono Fallback',
      local: ['Courier New', 'Liberation Mono', 'Cousine'],
      sizeAdjust: '108.32%',
      ascent: '92.32%',
      descent: '18.46%',
      lineGap: '0.00%',
    },
  }
  ```

  `wdth.css` carries both axes (`font-weight: 100 800; font-stretch: 75% 112.5%`). Martian Mono keeps Fontsource's
  subsets by `unicode-range` (Latin 38,492 B, Latin-ext 24,660 B, Cyrillic); `omit: ['-latin-']` drops Vazirmatn's Latin
  and Latin-ext faces, leaving Arabic (46,308 B), which downloads only when an Arabic glyph renders.

- **font-display.** `swap` for both.
- **Metric fallback.** Measured on 2026-12-09: Martian Mono upem 1000, ascent 1000, descent -200, lineGap 0, advance 650
  at `wdth` 87.5; Liberation Mono (the metric clone of Courier New) upem 2048, advance 1229. The fallback matches the
  passage width (87.5), where a swap would move the most text: size-adjust 0.65 / 0.6001 = 108.32%, ascent 92.32%,
  descent 18.46%. Labels (75) and figures (112.5) sit in boxes with fixed block sizes, so their swap moves nothing
  outside them. Chunk 1 adds a `martian-mono` entry to `REAL_FONTS` in `scripts/gen-font-metrics.ts` with the mono
  `local()` list and an `advanceUnits: 650` override (the `hmtx` table holds the default instance, `wdth` 100, advance
  700), so the numbers are reproducible. If the calculator's chunk has already added a mono candidate list (Liberation
  Mono) and a `geist-mono` entry, reuse its list.
- **Preload.** The route preloads the Martian Mono Latin `wdth` file only (38,492 B), in `head().links`, with the
  pattern of `app/routes/rmh-capital.tsx`:
  `import martianLatin from '@/app/fonts/vendor/@fontsource-variable/martian-mono/files/martian-mono-latin-wdth-normal.woff2?url'`
  and `preloadFont(martianLatin)` from `lib/fonts/self-hosted.ts`. Vazirmatn is not preloaded.
- **CREDITS.** `app/fonts/CREDITS.md` gains a section "RMH Type (the proof, `/rmhtype`)" with two rows in the existing
  table shape: Martian Mono (`@fontsource-variable/martian-mono`, 5.3.1, OFL-1.1, The Martian Mono Project Authors,
  licence in `LICENSE` beside the files; used by `app/fonts/rmhtype.css`; subsets by `unicode-range`, Latin preloaded;
  taken 2026-12-09) and Vazirmatn (`@fontsource-variable/vazirmatn`, 5.3.1, OFL-1.1, The Vazirmatn Project Authors;
  Arabic subset only; not preloaded; taken 2026-12-09).

### 4.3 Scale

Named classes in `components/rmhtype/styles/type.css`, used by name (never `text-[…]`, which
`local/no-arbitrary-type-size` refuses). Kit controls (Button, Input, Select, Tabs, Dialog) keep the kit's own size and
take the family from `--rt-font-mono` through `.rmhtype-theme [data-slot]` (sentences in a Dialog body use
`--rt-font-text`).

| Class                  | Family, width, weight     | Size / line-height                                | Tracking           | Used for                                                      |
| ---------------------- | ------------------------- | ------------------------------------------------- | ------------------ | ------------------------------------------------------------- |
| `.rt-t-display`        | mono 112.5% 760           | `clamp(4rem, 2rem + 8vw, 9rem)` / 0.9             | -0.04em            | the result WPM, the landing specimen line's first word        |
| `.rt-t-count`          | mono 112.5% 800           | `clamp(8rem, 30vh, 18rem)` / 0.85                 | -0.04em            | countdown numerals                                            |
| `.rt-t-figure`         | mono 112.5% 700           | `clamp(2rem, 1.5rem + 2vw, 3rem)` / 1             | -0.02em            | readout values, result figures, stats                         |
| `.rt-t-title`          | mono 87.5% 640            | `clamp(1.75rem, 1.2rem + 2vw, 2.75rem)` / 1.05    | -0.02em            | screen titles (h1)                                            |
| `.rt-t-head`           | mono 87.5% 600            | 1.125rem / 1.3                                    | 0                  | section heads (h2)                                            |
| `.rt-t-passage`        | mono 87.5% 400, typed 640 | `clamp(1.25rem, 0.95rem + 1.1vw, 1.875rem)` / 1.9 | 0                  | the passage; measure `max-inline-size: 44ch`                  |
| `.rt-t-passage-lesson` | mono 87.5% 400, typed 640 | `clamp(1.5rem, 1rem + 2vw, 2.5rem)` / 1.6         | 0                  | the one-line lesson passage                                   |
| `.rt-t-data`           | mono 87.5% 450            | 0.875rem / 1.4                                    | 0                  | table cells, meta lines; `font-variant-numeric: tabular-nums` |
| `.rt-t-button`         | mono 87.5% 600            | 0.9375rem / 1                                     | 0                  | applied to kit Button through `[data-slot='button']`          |
| `.rt-t-label`          | mono 75% 600              | 0.6875rem / 1.5                                   | +0.08em, uppercase | keys over values, column heads, the nav                       |
| `.rt-t-key`            | mono 75% 600              | 0.8125rem / 1                                     | 0                  | keycaps (LessonKeyboard, KeyHeatmap)                          |
| `.rt-t-mark`           | mono 87.5% 700            | 1rem / 1                                          | -0.01em            | the wordmark                                                  |
| `.rt-t-body`           | `--rt-font-text` 400      | 0.9375rem / 1.55                                  | 0                  | sentences                                                     |
| `.rt-t-small`          | `--rt-font-text` 400      | 0.8125rem / 1.45                                  | 0                  | notes, footnotes                                              |

`:lang(ar)` drops `text-transform` and tracking on `.rt-t-label` (Arabic has no case, and tracking breaks joining). At
390 the passage is 20 px (0.65 em is 13 px a character; 26 characters a line in a 346 px column); at 1280 it is 29.3 px
(44 characters fill 838 px). The result figure "250.0" at 390 is 5 by 0.75 by 64 px = 240 px, which ends the clipping
the map found ("123.07").

---

## 5. Layout

Every screen below is specified at 390 and 1280. Rules that hold everywhere:

- Logical properties only (`margin-inline`, `padding-block`, `inset-inline-start`, `text-align: start`). The physical
  `text-left`, `ml-auto`, `text-right` and `paddingLeft` the map found are replaced.
- Targets: 44 px on coarse pointers (`pointer-coarse:h-11` on the kit Button already; rows, nav links, keys and chips
  that act are at least 44 px tall). Fine pointers may use the kit's 36 px.
- Keyboard: every control reachable in order; the focus ring is the app's `:focus-visible` outline in `--rt-ink`
  (`--app-focus-ring`); Esc and Enter keep their run meanings.
- Screen reader: one h1 per screen; figures are `<dl>` with the key as `<dt>`; the live WPM is not announced on every
  keystroke (an `aria-live="polite"` summary is spoken at the end of the run).
- Controls are the kit's: `Button`, `IconButton`, `CopyButton`, `Input`, `Textarea`, `Select`, `Switch`, `Tabs` (every
  switcher, including Difficulty and Length, per components/CLAUDE.md), `Slider`, `Dialog` (with `container` from
  `useDialogHost('.rmhtype-theme')`), `useConfirm`, `usePrompt`, `Skeleton`. No new shared kit component.
- Short viewports (`@media (max-height: 32rem)`): the readout band shows only WPM, the ruler and round line hide, and
  the passage fuses with the capture layer, as today. The typing view keeps
  `height: calc(100dvh - var(--kb-inset, 0px))`.
- Full-screen rules (components/CLAUDE.md, design-language section 12): landing, lobby, results, progress, texts,
  challenges and the lesson index are `.app-page` (the document scrolls); the typing views are `.app-viewport`.

### 5.1 Shell: `RtMasthead` (every screen)

`components/rmhtype/kit/RtMasthead.tsx`, rendered by `RmhTypeHeader`, which keeps its current props so pages need no
change in chunk 1. `AppHeader` (shared with RMH Study and RMH Tube) is not modified.

- **1280:** a 56 px bar inside the frame, on the ground, with a hairline under it that draws in on first paint.
  - Inline-start: the wordmark "RMH Type" (`.rt-t-mark`), a link to `/rmhtype`, typed in once on the first visit of the
    session (`RtLabel`).
  - Centre: the numbered nav, `<nav aria-label="RMH Type sections">`: `01 Solo`, `02 Race`, `03 Daily`, `04 Lessons`,
    `05 Texts`, `06 Challenges`, `07 Progress` (`.rt-t-label`, numbers in `--rt-ink-3`). The current item has the wash,
    a 2 px underline and `aria-current="page"`. This is the first inbound link to Texts and Challenges.
  - Inline-end: the connection state (dot plus a word: "Live", "Connecting", "Offline"), shown only on screens that use
    the socket (landing, solo, race, room), so daily and progress no longer show a grey "offline" dot; the appearance
    control, three `IconButton`s (Moon, Sun, Contrast) in `role="group" aria-label="Appearance"`, the chosen one
    `aria-pressed="true"` with a 2 px underline; and an "Apps" link back to the site.
  - In a room: the nav is replaced by the room code in a `CopyButton` chip (`--rt-radius-tag`) and a "Leave room" ghost
    Button that keeps the current leave behaviour.
- **390:** a 56 px bar: the wordmark, the connection dot with its word in a `sr-only` span (shown visibly when not
  "Live"), and a "Menu" Button. Menu opens the kit `Dialog` (`mobileFullscreen`, `container` from `useDialogHost`): the
  seven nav items as 52 px rows with their numbers, the appearance group with words beside the icons, and "Apps".
  Closing returns focus to Menu.
- **Focus mode:** while a run is typing, the nav fades to 0 and is `inert`; the wordmark and Esc hint stay. It returns
  at the end of the run. The masthead reads `runActive` from the store, which `RtCapture` sets on the first keystroke
  and clears when the run ends or the view unmounts.
- `RmhTypeShell` also shows store notices as toasts (5.12).

### 5.2 Frame: `RtFrame`

`components/rmhtype/kit/RtFrame.tsx`:
`max-inline-size: 71rem; margin-inline: auto; padding-inline: clamp(1rem, 5.6vw, 4.5rem)`. At 1280 a four-column grid
(`grid-template-columns: repeat(4, 1fr)`, column rules as 1 px `--rt-rule` lines drawn by `::before` per column,
decorative); at 390 one column. Sections inside are numbered (`01 / Solo`) with an `RtLabel` over a `.rt-t-title`.
Section spacing: 96 px at 1280, 56 px at 390.

### 5.3 Landing (`RmhTypeLanding`)

- **Hero (1280):** across all four columns, the specimen line (`t('rmhtype-race:hero-line')`, "Type the passage. Beat
  your best.") in `.rt-t-title` on two ruled lines, inked letter by letter on arrival (the signature, played once).
  Under it the primary "Start a run" Button (signal fill, to `/rmhtype/solo`) with a `kbd` "Enter" beside it, and a
  ghost "Race a friend" (to `/rmhtype/multiplayer`). Enter on the landing starts a run unless focus is on a control.
- **Index:** a numbered list of the modes as 72 px rows on rules (01 Solo, 02 Race, 03 Daily, 04 Lessons, 05 Texts, 06
  Challenges, 07 Progress), each a link with a one-line description in `.rt-t-small` and, at the inline end, its status:
  Daily shows `DailyEntry`'s "Done today, 56 wpm" or "Not done today"; Lessons shows the next lesson. At 1280 the label
  sits in column 1, the description across columns 2 and 3, the status in column 4. At 390 each row stacks. This
  replaces the five cards and the orphan.
- **Board:** one `RtStandings` with kit `Tabs` "Easy", "Medium", "Hard" (translated names), in place of three tables.
  Columns at 1280: rank, player (initials chip plus name in the reader's face, `dir="auto"` + `isolate()`), score, best
  wpm, accuracy, runs. At 390: rank, player, best wpm, score; accuracy and runs move to a meta line under the name. Rank
  1 by bar, weight and figure; no emoji. Connecting: six skeleton rows at the 52 px pitch. Empty: "No scores yet." plus
  a "Start a run" link.
- **Redirect** to a held room: unchanged.

### 5.4 The passage (`Passage`, every run)

`components/rmhtype/kit/Passage.tsx` renders the text for solo, room, daily and lesson runs.

- **Tokens:** the text is split into words (a run of non-space characters plus its trailing space) and forced breaks.
  Each word is `<span class="rt-word">` (`display: inline-block; white-space: pre`), each letter
  `<span class="rt-ch" data-s="u|c|x">` (untyped, correct, wrong), inline-block inside its word so the lift can
  translate it. Line breaks fall between words, never inside one. A newline renders `↵` (`--rt-ink-3`) and a `<br>`.
  Leading indentation in code is its own space-only word.
- **Joined scripts:** if the passage holds Arabic or another joining script, letters stay `display: inline` (no lift,
  weight step only) so shaping survives; detected once per passage.
- **Direction:** `dir="auto"` on solo and member texts (as today), `lang="en" dir="ltr"` on daily and lessons.
- **Ruled lines:** the passage block has `background-image: var(--rt-ruled)`; the line-height is 1.9.
- **Caret:** one absolutely positioned bar (`PassageCaret`, 2 px by 1.2 em, `--rt-signal`, or a 0.55 em block if the
  setting asks), not a border on a span. On each keystroke it reads the current letter's `offsetLeft`, `offsetTop` (and
  `offsetWidth` in RTL) once, and sets `transform: translate(x, y)`. It glides on the same line (90 ms ease-out) and
  jumps with no glide when the line changes.
- **Ghost and rivals:** the ghost is a dotted 2 px bar in `--rt-ink-3`; room rivals are thin bars in `--rt-ink-2` with
  initials drawn by `::after { content: attr(data-rival) }` in a 4 px-radius tag above the line (`.rt-t-key`). Both are
  positioned like the caret, from `PlayerProgress.charsTyped`.
- **Capture:** `RtCapture` (`components/rmhtype/kit/RtCapture.tsx`) is the input that takes the typing: a real `<input>`
  (or `<textarea>` for code) laid over the passage block (`position: absolute; inset: 0; opacity: 0; font-size: 16px` so
  iOS does not zoom; `caret-color: transparent`;
  `autocomplete="off" autocorrect="off" autocapitalize="off" spellCheck={false} enterKeyHint="done"`, `aria-label` "Type
  the passage"). It is not readOnly, so a tap on the passage opens the soft keyboard; this fixes daily and lessons on
  phones. It reads `beforeinput` (`e.data` for text, `inputType === 'deleteContentBackward'` for Backspace) and resets
  its value, so Android keyboards, whose `keydown` reports `Unidentified`, work. `keydown` stays for Esc, Enter and
  hardware Backspace, and is ignored while `isComposing` or when `key === 'Unidentified'`. Paste, copy, cut and drop are
  blocked as today. Solo keeps its value model (the input's value is what you typed) with the same layer, so the visible
  echo input is gone: the passage is the only thing you read.
- **Focus ring:** `.rt-passage-frame:has(.rt-capture:focus-visible)` draws the ring (2 px `--rt-ink`, offset 4 px)
  around the passage block, as components/CLAUDE.md asks for a bare field inside the box that is the field.
- **Lost focus mid-run:** the block dims to `--rt-ink-3` and a kit Button "Keep typing" sits centred over it; activating
  it refocuses the capture. Daily's existing refocus button becomes this.
- **Scroll:** the existing logic keeps the caret near 40% of a short container; `behavior: 'auto'` under Still.
- **Speech:** daily's `aria-live` current word stays; solo and rooms gain the same polite region, updated per word, not
  per letter.

### 5.5 Solo (`RmhTypeSoloPage`)

- **Settings, the job ticket (1280):** a sheet across columns 1 to 3, numbered rows on rules, key in column 1 and
  control in columns 2 and 3: `01 Difficulty` (kit `Tabs`: Easy, Medium, Hard), `02 Length` (`Tabs`: Short, Medium,
  Long), `03 Source` (`SoloSourcePicker`, unchanged Tabs), `04 Topic` (kit `Input`, placeholder "Deep sea creatures",
  with the practice hint under it), `05 Ghost` (`GhostSwitch`), `06 Key stats` (`RecordKeyStatsSwitch`). Column 4 holds
  a large "Start" Button (signal fill, full column width, 64 px tall) with `kbd` "Enter" and, below it, the last run's
  figures if any. **390:** one column, the same rows, Start full width at the end of the sheet (in the flow, not fixed).
- **Challenge refused / challenge ready / text loading / text not found:** the same sheet with a single numbered row and
  its action (the existing components and refusal text, restyled). The text run names the saved text it is typing
  ("Text: {title}", `dir="auto"`), which the map found missing.
- **Countdown:** the frame stays; the number fills the passage block in `.rt-t-count`, `aria-live="assertive"` once per
  second. The passage is not known yet (it arrives with `SOLO_STARTED`), so the block shows ruled lines only.
- **Typing (1280):** `.app-viewport`. The masthead (focus mode), then the readout band (56 px, `--rt-well`, rules above
  and below): `RtReadout` with `01 WPM` (live, `--rt-signal`), `02 Accuracy`, `03 Time`, `04 Characters`
  (`correct / total`), and `05 Against best` when racing the ghost (`+1.2` or `-0.8`, with the sign and a word for
  screen readers). Then the passage block in the frame, centred, 44 ch, on ruled lines. Then `RtRuler`: a 2 px line in
  `--rt-rule` with the typed share drawn in `--rt-ink` and the ghost's share as a tick. Under it `RunReasonLine` and the
  Esc hint ("Esc restarts", hidden in a challenge). **390:** the band shows WPM and Accuracy only (others in a
  `<details>` under the ruler); the passage fills the width.
- **Live WPM:** net (correct characters / 5 / minutes), one decimal, capped at `MAX_WPM`, from the new `netWpm()` in
  `lib/rmhtype/typing-run.ts`. It updates on each keystroke and on a 1 s interval while typing and the tab is visible,
  so it no longer freezes when you stop. Text runs cap at `MAX_WPM`, not 300.
- **Results, the proof (1280):** the band at the top of the frame in `--rt-signal` with `--rt-on-signal` text: `RtLabel`
  "Run complete", the WPM in `.rt-t-display` (one decimal), and "New best" when it is one. Under the band, columns 1 to
  3 hold the proof: the passage re-set at `.rt-t-data` size with errors marked (wavy underline) and a key line "Errors
  3". Column 4 holds the figures as a `<dl>`: Accuracy, Time, Characters, Against best, and the notes (practice,
  reasons, challenge result, ghost line). Actions in a row under the proof: "Try again" (primary, `kbd` Enter), "Change
  settings", "Challenge someone" (opens `ChallengeDialog` inside the theme), `CopyButton` "Copy result". **390:** band,
  figures, actions, then the proof (it is long), so actions are reachable without scrolling past the text.
- **Results pending:** if `soloResult` has not arrived, the band and the `<dl>` show skeletons at their final sizes
  (`aria-busy`, "Scoring your run"), and the figures place when it arrives.

### 5.6 Race lobby (`RmhTypeMultiplayerPage`)

- **1280:** three numbered sections across the grid. `01 Create` (columns 1 and 2): Difficulty and Length `Tabs`, Rounds
  as the kit `Slider` (1 to 10, value shown as a figure), "Create room" primary. `02 Join` (column 3): kit `Input`
  labelled "Room code" (`autoCapitalize="characters"`, `maxLength={6}`, no literal placeholder), "Join" (disabled until
  six characters), and "How it works" as a numbered `<ol>`. `03 Public rooms` (column 4 at 1280, a full row below at
  widths under 1024): rows on rules with the room's host, difficulty (translated), players and a "Join" Button; refresh
  is an `IconButton` "Refresh rooms"; empty: "No public rooms. Create one." **390:** the three sections stack in the
  order Join, Create, Public (joining by code is the common phone path).

### 5.7 Race room (`RmhTypeRoomPage`)

- **WAITING:** columns 1 and 2: `01 Players (n/8)` as `RtStandings` rows without figures: initials chip, name, host
  crown icon with the word "Host", "(you)", and "Ready" with a check. Host-only kick and ban are `IconButton`s with
  aria-labels "Remove {name}" and "Ban {name}" (they carried `title` only). Column 3: `02 Settings` (host: Tabs, Slider,
  public or private `Switch`, the invite link `CopyButton` built on `hooks/useLobbyLink` with `path`, the ban list
  button; guest: the same rows read-only as a `<dl>`). Column 4: chat (`ChatPanel`, now themed). The action ("Ready",
  "Start race" for the host) is a primary Button at the end of the players list. **390:** players, action, settings,
  chat.
- **Ban confirm:** the hand-rolled `app-scrim` modal becomes `useConfirm` (with a reason through `usePrompt`).
  `BanListModal` renders in place with `--app-*` tokens, so it already follows the scheme.
- **COUNTDOWN:** as solo's countdown, plus "Round 1 of 3" (the "Round 0 of 2" bug is fixed by showing round index + 1
  only once the server sends the round).
- **TYPING:** as solo's typing view; rivals are carets in the passage (5.4). The readout band adds `Place 2 of 5`. The
  per-player bars become a compact `RtStandings` under the ruler: rank, name, progress as a figure (`64%`), wpm (one
  decimal, translated unit), in tabular columns, so names never run into figures at 390.
- **ROUND_RESULTS:** `RtStandings` with rank, name, wpm, accuracy, points (translated "{n} pts"), and from round 2 the
  movement column (`▲ 2`, `▼ 1`, `=` none, with sr-only words), computed on the client from the previous round's order.
  Rows slide to their new places (6.4). DNF shows its reason in the row's meta line. "Next round in 5" counts down as a
  figure.
- **FINAL_RESULTS:** the band in signal with the winner's name and total; then the final standings; "Play again" for the
  host.

### 5.8 Daily (`DailyPage`, `DailyTyper`, `DailyBoard`)

- **Ready (1280):** columns 1 to 3: title "Daily", the date in words (`Intl.DateTimeFormat`, not the raw ISO), "Today's
  passage is 224 characters long.", the rule text, and a large "Start" primary (signal, the accent split gone). Column
  4: streak as a figure ("Streak" key over "4 days"). **390:** one column.
- **Running:** the solo typing layout with `Passage`, `RtCapture` (typeable on phones), and the band showing Accuracy,
  `48 / 224`, and Time left (warn under a minute). The board hides while you type (it stayed visible under the passage
  before) and returns at the end.
- **Sending / failed / rejected / missed:** a numbered row with the state in words and its action ("Try again").
- **Done:** the band with the WPM, the `<dl>` of accuracy, time and rank today, `CopyButton`, "Practise this passage"
  (ghost). Then `DailyBoard` as `RtStandings` with its two `Tabs` (Today, Yesterday; Everyone, Friends), rows with
  `aria-current` for you.
- **Practice typing / done:** as running and done, with "Practice, not on the board." in the band.

### 5.9 Lessons (`LessonsIndex`, `LessonRunner`, `LessonResult`)

- **Index (1280):** `LayoutPicker` (kit `Select`) at the top of column 4; the six units as numbered sections, each
  lesson a 52 px row link: "Lesson 3", new keys as `RtKeycap`s, "Recommended" as a kit `Badge`, `LessonStars`, best wpm
  or "Not tried" at the inline end. **390:** rows stack name over keys and stars.
- **Run:** the one-line passage (`.rt-t-passage-lesson`) in the frame, the guidance line ("Next key: left ring finger",
  a label and its value), the band with Accuracy and `9 / 37`, and `LessonKeyboard` built from `RtKeycap` (44 px keys,
  `--rt-radius-tag`, `--rt-edge` boundary; the next key filled in `--rt-ink` with `--rt-sheet` text, which is a shape
  change, plus the guidance line in words). The keyboard is `dir="ltr"` with logical indents (`padding-inline-start` per
  row in `em`, not `pl-[2%]`), so Arabic no longer mirrors it. It stays `aria-hidden`; the guidance line is the
  accessible name of what to press. At 390 the keyboard scales to the column width (keys at least 28 px wide, rows
  scrollable never; the board is a reading aid, not a target).
- **Result:** the band with stars placed (`rt-place`, 90 ms apart), the `<dl>` of figures, targets met or missed in
  words with a check or a cross, missed keys as keycaps, save state, and Next (primary), "Try again", "All lessons" as
  kit Buttons (the hand-rolled PRIMARY and SECONDARY strings go).

### 5.10 Progress, Texts, Challenges

- **Progress (`ProgressPage`):** numbered sections in the frame: `01 Summary` (`ProgressSummary` as a readout band of
  five figures, two rows at 390), `02 Speed`, `03 Accuracy` (the two `LineChart`s side by side at 1280, stacked at 390;
  `--chart-ink`, `--chart-ink-2`, `--chart-rule` map to `--rt-ink`, `--rt-signal`, `--rt-rule`), `04 Bests`, `05 Keys`
  (`TypingStats`, `KeyHeatmap` `dir="ltr"`, `CustomTestPanel`), `06 Runs`, `07 Challenges`, `08 Ghosts`. The range and
  mode `Tabs` sit in one row at the top (not sticky); at 390 "All time" no longer clips because the range Tabs scroll
  horizontally inside the kit. Each section keeps its skeleton, error and empty state. The accuracy axis ends at 100%.
- **Texts (`TextsPage`):** column 1 to 2 the list (rows on rules: title button `dir="auto"`, meta line in `.rt-t-data`,
  Practise, Edit and Delete as `IconButton`s with names), columns 3 and 4 the selected text (title, body in `.rt-t-data`
  `dir="auto"`, `TextRuns` chart). "Add a text" opens `TextForm` in place. At 390 the selected text replaces the list
  with a "Back to texts" ghost Button. The test-pinned strings and attributes stay (section 9).
- **Challenges (`ChallengesPage`, `ChallengeDialog`):** the "Accept challenges" `Switch` and "Challenge someone"
  (signal) at the top; Received, Sent and Settled as `RtStandings`-style rows on rules. `ChallengeDialog` gets
  `container` from `useDialogHost('.rmhtype-theme')` and kit `Select`s in place of the two native selects, so it stays
  inside the theme.

### 5.11 Right to left

Checked with `dir="rtl"` and `lang="ar"` at both widths: the frame, masthead and grids mirror by logical properties; the
passage keeps its own direction (`dir="auto"` or `ltr`), so an English passage stays left to right inside an Arabic
page; keyboards are `dir="ltr"`; figures with units render in an element with `dir="auto"` so "85 ms" stays in order in
English and follows the translation in Arabic; `.rt-t-label` drops case and tracking; the caret reads `offsetWidth` to
sit on the inline-end side of a letter in RTL.

### 5.12 Notices out of `socket.ts`

`lib/rmhtype/socket.ts` raises two English toasts. They become store notices (`pushNotice('ai-fallback')`,
`pushNotice('kicked')` on the store), and `RmhTypeShell` shows them through `t()`, so the lib file holds no words.

### 5.13 RMH Type parts (no shared kit additions)

In `components/rmhtype/kit/`, each composed from kit primitives: `RtFrame`, `RtMasthead`, `RtLabel` (typed-in label),
`Passage` with `PassageCaret`, `RtCapture`, `RtReadout`, `RtRuler`, `RtStandings`, `RtKeycap`, `RtProofSplit`, and the
hook `useHeldView`. Nothing is added to `components/ui` or `components/shared`.

---

## 6. Motion

### 6.1 Tokens

In `components/rmhtype/styles/motion.css` on `.rmhtype-theme`, mirrored for script in `components/rmhtype/motion.ts`
(`RT_MS` numbers and `RT_MOTION` framer-motion transition objects, so no JSX holds literal numbers;
`local/no-inline-motion`). RMH Type is in `FULLSCREEN_TIER_DIRS`, so it may define its own curves (the raw
`cubic-bezier` gate covers the site tier).

| Token                   | Value                                                    | Source                               | Used by                              |
| ----------------------- | -------------------------------------------------------- | ------------------------------------ | ------------------------------------ |
| `--rt-ease-inout`       | `cubic-bezier(0.76, 0, 0.24, 1)`                         | PP Neue Montreal                     | word arrival, the split              |
| `--rt-ease-arrive`      | `cubic-bezier(0.65, 0, 0.15, 1)`                         | PP Neue Montreal                     | content arrival, the band flood      |
| `--rt-ease-place`       | `cubic-bezier(0.3, 0.7, 0.2, 1)`                         | Soo                                  | figures, stars                       |
| `--rt-ease-hop`         | `cubic-bezier(0.3, 1.6, 0.5, 1)`                         | Soo                                  | the inked letter, key press          |
| `--rt-ease-panel`       | `var(--ease-out-expo)` (`cubic-bezier(0.16, 1, 0.3, 1)`) | M-MODE                               | panels, `<details>`, the menu dialog |
| `--rt-ease-draw`        | `cubic-bezier(0.3, 0, 0.2, 1)`                           | M-MODE                               | rule draws                           |
| `--rt-ease-row`         | `cubic-bezier(0.4, 0, 0.2, 1)`                           | FieldRank                            | row hover, rank slide                |
| `--rt-ease-glide`       | `ease-out`                                               | M-MODE                               | the caret                            |
| `--rt-dur-glide`        | `90ms`                                                   | under one keystroke at 130 wpm       | caret                                |
| `--rt-dur-ink`          | `180ms`                                                  | Soo hop, shortened                   | inked letter                         |
| `--rt-dur-hover`        | `150ms`                                                  | M-MODE, FieldRank                    | colour on links and rows             |
| `--rt-dur-hover-edge`   | `180ms`                                                  | M-MODE                               | border colour on controls            |
| `--rt-dur-slide`        | `260ms`                                                  | top of M-MODE's band                 | rank slide, nav fade                 |
| `--rt-dur-arrive-frame` | `400ms`                                                  | PP Neue Montreal                     | frame and rules on arrival           |
| `--rt-dur-arrive`       | `750ms`                                                  | PP Neue Montreal                     | content on arrival (from 400 ms)     |
| `--rt-dur-split`        | `520ms`                                                  | M-MODE first rule draw               | the split, the band flood            |
| `--rt-dur-panel`        | `700ms`                                                  | M-MODE                               | panels                               |
| `--rt-dur-place`        | `900ms`                                                  | Soo                                  | placed figures                       |
| `--rt-dur-draw-1/2/3`   | `520ms` / `700ms` / `900ms`                              | M-MODE                               | staggered rules                      |
| `--rt-stagger-letter`   | `30ms`                                                   | PP Neue Montreal                     | words, hero letters                  |
| `--rt-stagger-figure`   | `90ms`                                                   | Soo                                  | figures, stars                       |
| `--rt-stagger-row`      | `40ms`                                                   |                                      | board rows on arrival                |
| `--rt-cascade-cap`      | `600ms`                                                  |                                      | longest a cascade may run            |
| `--rt-type-step`        | `32ms` per character, at most 480 ms                     | M-MODE (labels done inside a second) | `RtLabel`                            |
| `--rt-dur-idle`         | `840ms`                                                  | Soo needle at a quarter tempo        | idle caret                           |
| `--rt-idle-after`       | `1000ms`                                                 |                                      | idle starts after this               |

### 6.2 Keyframes (ten, each registered)

Declared in `styles/motion.css`, each applied only under `html:not([data-jelly-motion='still'])`. Each gets an entry in
`lib/__tests__/keyframes-sanctioned.test.ts`; `rmhtype-blink` is deleted from the CSS and the register.

| Keyframe        | What it does                                                                               | Register text                      |
| --------------- | ------------------------------------------------------------------------------------------ | ---------------------------------- |
| `rt-ink`        | `font-weight` 400 to 640 and `translateY(0.08em)` to 0 (overshoots on the hop)             | RMH Type typed letter inks         |
| `rt-caret-idle` | opacity 1 to 0.35 and back                                                                 | RMH Type idle caret beat           |
| `rt-word-in`    | opacity 0 and `translateY(0.3em)` to rest                                                  | RMH Type passage arrival           |
| `rt-arrive`     | opacity 0 and `translateY(0.75rem)` to rest                                                | RMH Type screen arrival            |
| `rt-draw`       | `scaleX(0)` to 1 from the inline start                                                     | RMH Type frame rules draw          |
| `rt-type-in`    | `clip-path: inset(0 100% 0 0)` to `inset(0)` in `steps(var(--rt-chars))` (mirrored in RTL) | RMH Type label typed in            |
| `rt-type-caret` | the block caret's `inset-inline-start` 0 to 100% in the same steps, then opacity 0         | RMH Type label caret               |
| `rt-split`      | `translateX(calc(var(--rt-dir) * 110%))` and opacity to 0 in the last 40%                  | RMH Type passage splits at the end |
| `rt-band-flood` | `scaleY(0.04)` to 1 from the block end                                                     | RMH Type result band floods        |
| `rt-place`      | from `scale(1.6) rotate(var(--rt-tilt))` and opacity 0 to rest                             | RMH Type figures placed            |

The rank slide uses framer-motion `layout` with `RT_MOTION.rowSlide` (260 ms, `--rt-ease-row`), not a keyframe.

### 6.3 Arrival

Two beats on every screen: frame, masthead hairline and section rules draw (`rt-draw`, 520, 700 and 900 ms on
`--rt-ease-draw`, staggered by column); from 400 ms the content arrives (`rt-arrive`, 750 ms `--rt-ease-arrive`, rows 40
ms apart, capped at 600 ms of stagger). Section labels type in once (`RtLabel`). The passage arrives word by word
(`rt-word-in`, 400 ms `--rt-ease-inout`, 30 ms a word, the step shrunk so the cascade ends within 600 ms) and the
capture takes focus when the cascade starts, so typing is never held. The site's `arrive` class and `useArrival` are
removed from RMH Type components in favour of these.

### 6.4 Pointer and keyboard

- Links and rows: colour and background at 150 ms `ease` (rows on `--rt-ease-row`); control borders 180 ms `ease`. Kit
  controls keep their own feedback.
- Keystroke: the letter inks (`rt-ink`, 180 ms `--rt-ease-hop`); the caret glides (90 ms `ease-out`); a wrong letter
  gets its underline with no motion. The on-screen lesson key presses (`translateY(1px)` on the hop, 180 ms).
- Rank change: rows slide to their new places (260 ms) and the movement figure appears with them.
- Panels and `<details>`: 700 ms `--rt-ease-panel`.

### 6.5 How one view becomes the next

- Settings to countdown: the sheet's rows leave (`rt-arrive` reversed, 260 ms) and the count is placed (`rt-place`).
- Countdown to typing: the count's last numeral leaves; the passage arrives word by word.
- Typing to results: the signature (6.6).
- Results to a new run ("Try again"): the band shrinks back into the ruler (`rt-band-flood` reversed, 520 ms) and the
  new passage arrives.
- Route to route: the masthead stays; the content area arrives (6.3).
- `useHeldView(view, ms)` keeps the outgoing view mounted for the length of its exit, then swaps; under Still `ms` is 0.

### 6.6 Signature: inking, and the proof

1. **Inking.** Each committed letter steps 400 to 640 on Martian Mono's weight axis and lifts by about 2 px on the hop
   curve, in 180 ms. The face is monospaced at every weight, so nothing reflows. The caret, a separate bar, glides to
   the next letter in 90 ms. The run reads as ink going onto a proof.
2. **Idle.** After a second with no input the caret beats softly at 840 ms; the first keystroke stops it.
3. **The end.** On the last letter: the passage block splits (two `aria-hidden` copies from `RtProofSplit`, one clipped
   to its upper half and moving toward the inline start, one to its lower half moving toward the inline end, 520 ms
   `--rt-ease-inout`); at the same moment the ruler floods upward into the signal band (`rt-band-flood`, 520 ms
   `--rt-ease-arrive`) and the results view mounts under it; the WPM and the figures are placed (`rt-place`, 900 ms
   `--rt-ease-place`, tilts of -6, +4, -3 and +5 deg, 90 ms apart); the label "Run complete" types in. A new best adds
   the words "New best" in the band, typed in.
4. If the result is late, skeletons hold the exact boxes and the figures are placed when it arrives.

### 6.7 The still path (Globe motion: Still)

Keyed on the site's Still setting (`html[data-jelly-motion='still']`, read in script with `motionStill()` from
`lib/appearance/prefs.ts`), with no separate reduced-motion branch, as components/CLAUDE.md asks.

- Every keyframe in 6.2 is declared only under `html:not([data-jelly-motion='still'])`, so under Still each element is
  drawn in its final state: letters inked instantly, labels whole, rules drawn, figures in place, the band full.
- The caret is solid, does not glide (`transition: none`) and has no idle beat.
- `useHeldView` swaps views at once; the split and the flood do not run.
- Rank rows take their places with no slide (`layout={false}`).
- Passage scrolling uses `behavior: 'auto'`; `scroll-behavior: smooth` is removed from the passage.
- Hover colour changes stay (they are not motion).

### 6.8 Loops and when they stop

| Loop                                 | Runs while                       | Stops                                                                                                                              |
| ------------------------------------ | -------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------- |
| Idle caret (`rt-caret-idle`, 840 ms) | a run is open and no key for 1 s | on the next keystroke, after 12 beats (about 10 s, then solid), at the end of the run, under Still; a hidden tab renders no frames |
| Live WPM clock (1 s `setInterval`)   | typing, tab visible              | at the end of the run, on `visibilitychange` to hidden                                                                             |
| Ghost tick (250 ms, existing)        | racing your best                 | at the end of the run, when hidden (kept)                                                                                          |
| Public rooms poll (10 s, existing)   | the lobby is open                | on leaving the lobby (kept)                                                                                                        |
| Next-round count (1 s, existing)     | round results                    | at the next round (kept)                                                                                                           |

No `requestAnimationFrame` and no canvas, so no `raf-loop-allowlist` entry.

### 6.9 Cost and dependencies

- Per keystroke: one class change on one letter (a 180 ms animation of `font-weight` and `transform` on one inline-block
  span: one small layout and paint of that span), one forced layout read for the caret (`offsetLeft`/`offsetTop`), one
  compositor transform. At 130 wpm that is about 11 a second. No other work per keystroke changes.
- Arrival: one animation per word, at most 600 ms in total, once per passage.
- End of run: two copies of the finished passage, mounted for 520 ms (a 600-character passage is about 720 spans per
  copy), one transform each; the band is one `scaleY`.
- Nothing paints every frame at rest.
- Fonts: 38,492 B preloaded (Martian Mono Latin), Latin-ext and Cyrillic on demand, Arabic 46,308 B on demand. DM Sans
  and DM Mono are no longer loaded by the route.
- Dependencies: none new. framer-motion (already used by the kit Tabs) for the rank slide.

---

## 7. Words

design.md section 6 binds every string. Budgets: a button three words at most, a heading eight, a label four, a toast or
empty state two short sentences, an error two sentences. No em dashes, no exclamation marks, no mid-sentence colons, no
emoji in the chrome.

**Namespaces.** Existing keys whose wording does not change stay where they are (their translations on `i18n/catalogs`
keep working). New keys go into three new namespaces, one per chunk, so chunks do not edit the same catalog:
`rmhtype-shell` (chunk 1), `rmhtype-solo` (chunk 2), `rmhtype-race` (chunk 3). Chunk 1 registers all three in
`NAMESPACES` in `lib/i18n/config.ts` (sorted) and creates `locales/en/rmhtype-solo.json` and `rmhtype-race.json` as `{}`
(empty namespaces already exist, e.g. `api-games.json`). Chunk 4 adds its keys to the namespaces it already owns
(`rmhtype-lessons`, `rmhtype-progress`, `type-texts`, `type-challenges`, `weak-keys`). A component that reads two
namespaces aliases the second `t` with a name in `T_FUNCTIONS` (`ts`, `tr`, `tl`, `tn`), as `i18next.config.ts`
explains.

**The extractor is additive** (`removeUnusedKeys: false`). Each chunk deletes the keys it replaces from
`locales/en/*.json` by hand (and checks with `pnpm i18n:coverage`), then runs `pnpm i18n:extract` and
`WORDS_RATCHET_WRITE=1 pnpm test lib/__tests__/words-ratchet.test.ts`, so the baseline shrinks.

### 7.1 Chunk 1, `rmhtype-shell`

| Key                                                                                                  | English                                                 |
| ---------------------------------------------------------------------------------------------------- | ------------------------------------------------------- |
| `wordmark`                                                                                           | RMH Type                                                |
| `home-link`                                                                                          | RMH Type home                                           |
| `nav-label`                                                                                          | RMH Type sections                                       |
| `nav-solo`, `nav-race`, `nav-daily`, `nav-lessons`, `nav-texts`, `nav-challenges`, `nav-progress`    | Solo, Race, Daily, Lessons, Texts, Challenges, Progress |
| `nav-apps`                                                                                           | Apps                                                    |
| `menu`                                                                                               | Menu                                                    |
| `appearance`                                                                                         | Appearance                                              |
| `appearance-night`, `appearance-day`, `appearance-contrast`                                          | Night, Day, High contrast                               |
| `status-live`, `status-connecting`, `status-offline`                                                 | Live, Connecting, Offline                               |
| `room-code`                                                                                          | Room code                                               |
| `leave-room`                                                                                         | Leave room                                              |
| `difficulty-easy`, `difficulty-medium`, `difficulty-hard`                                            | Easy, Medium, Hard                                      |
| `length-short`, `length-medium`, `length-long`                                                       | Short, Medium, Long                                     |
| `capture-label`                                                                                      | Type the passage                                        |
| `keep-typing`                                                                                        | Keep typing                                             |
| `esc-restarts`                                                                                       | Esc restarts                                            |
| `readout-wpm`, `readout-accuracy`, `readout-time`, `readout-chars`, `readout-ghost`, `readout-place` | WPM, Accuracy, Time, Characters, Against best, Place    |
| `unit-wpm`                                                                                           | {{value}} wpm                                           |
| `unit-seconds`                                                                                       | {{value}} s                                             |
| `unit-ms`                                                                                            | {{value}} ms                                            |
| `unit-points`                                                                                        | {{value}} pts                                           |
| `place-of`                                                                                           | {{place}} of {{count}}                                  |
| `rank-up`, `rank-down`, `rank-same`                                                                  | Up {{count}} places, Down {{count}} places, Same place  |
| `notice-ai-fallback`                                                                                 | Could not write that passage. Here is a standard one.   |
| `notice-kicked`                                                                                      | The host removed you from the room.                     |

### 7.2 Chunk 2, `rmhtype-solo` (and `rmhtype-daily`)

| Key                                                                                                      | English                                                                                              | Replaces                                           |
| -------------------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------- | -------------------------------------------------- |
| `title`                                                                                                  | Solo                                                                                                 | literal "Solo Practice" heading                    |
| `ticket-difficulty`, `ticket-length`, `ticket-source`, `ticket-topic`, `ticket-ghost`, `ticket-keystats` | Difficulty, Length, Source, Topic, Ghost, Key stats                                                  |                                                    |
| `start`                                                                                                  | Start                                                                                                | "Start Typing"                                     |
| `topic-placeholder`                                                                                      | Deep sea creatures                                                                                   | "e.g. deep sea creatures…"                         |
| `topic-hint`                                                                                             | Written for you, so practice only. It stays off the board.                                           | `c-rmhtype:topic-practice-hint` (em dash)          |
| `practice-note`                                                                                          | Practice run on a passage written for you. It is not posted to the board.                            | `c-rmhtype:practice-run` (em dash)                 |
| `not-posted`                                                                                             | Score not posted. Boards need 90% accuracy.                                                          | `c-rmhtype:score-not-posted` (em dash)             |
| `prompt-start`                                                                                           | Start typing.                                                                                        | `c-rmhtype:start-typing-prompt` (exclamation)      |
| `time-up`                                                                                                | Time is up.                                                                                          | `c-rmhtype:time-ran-out` (exclamation)             |
| `challenge-ready`                                                                                        | Beat {{wpm}} wpm on '{{title}}'. You get one attempt. Leaving or reloading counts as did not finish. | `type-challenges:challenge-ready-body` (mid colon) |
| `text-run`                                                                                               | Text: {{title}}                                                                                      | (new; the run names the saved text)                |
| `run-complete`                                                                                           | Run complete                                                                                         | Trophy + "Results"                                 |
| `new-best`                                                                                               | New best                                                                                             |                                                    |
| `scoring`                                                                                                | Scoring your run                                                                                     |                                                    |
| `errors`                                                                                                 | Errors {{count}}                                                                                     |                                                    |
| `proof-label`                                                                                            | Your run, marked                                                                                     |                                                    |
| `date-heading` (`rmhtype-daily`)                                                                         | {{date}}                                                                                             | raw ISO date                                       |
| `streak-days` (`rmhtype-daily`)                                                                          | {{count}} days                                                                                       | "Streak: 0 days"                                   |
| `practice-band` (`rmhtype-daily`)                                                                        | Practice, not on the board.                                                                          |                                                    |
| `under-minute` (`rmhtype-daily`)                                                                         | Under a minute                                                                                       | colour-only warning                                |

Dead key: `c-rmhtype:practice-ready` has no caller; chunk 2 deletes it (em dash).

### 7.3 Chunk 3, `rmhtype-race`

| Key                           | English                           | Replaces                                     |
| ----------------------------- | --------------------------------- | -------------------------------------------- |
| `hero-line`                   | Type the passage. Beat your best. | Keyboard icon + literal "RMH Type" h2        |
| `start-run`                   | Start a run                       |                                              |
| `race-friend`                 | Race a friend                     |                                              |
| `board-title`                 | Best runs                         | three difficulty headings                    |
| `board-empty`                 | No scores yet.                    | `c-rmhtype:no-scores-yet` (exclamation)      |
| `rooms-empty`                 | No public rooms. Create one.      | `c-rmhtype:no-public-rooms` (exclamation)    |
| `get-ready`                   | Get ready.                        | `c-rmhtype:get-ready` (exclamation)          |
| `ready`                       | Ready                             | `c-rmhtype:ready-done` (exclamation)         |
| `invite-copied`               | Invite link copied.               | `c-rmhtype:invite-link-copied` (exclamation) |
| `start-race`                  | Start race                        | "Start Game"                                 |
| `create-room`                 | Create room                       | "Create Room"                                |
| `round-of`                    | Round {{round}} of {{total}}      |                                              |
| `next-round-in`               | Next round in {{count}}           | "Next round starting in 5..."                |
| `remove-player`, `ban-player` | Remove {{name}}, Ban {{name}}     | `title`-only icons                           |
| `host`                        | Host                              | crown only                                   |
| `refresh-rooms`               | Refresh rooms                     | refresh icon                                 |
| `winner`                      | Winner                            | 🏆                                           |

### 7.4 Chunk 4 (existing namespaces)

| Key                             | Namespace         | English                                                                                                  | Replaces                              |
| ------------------------------- | ----------------- | -------------------------------------------------------------------------------------------------------- | ------------------------------------- |
| `custom-note-2`                 | `weak-keys`       | You choose the text, so custom and practice runs stay off the boards. Your key stats still count.        | `c-rmhtype:custom-note` (em dash)     |
| `keys-empty-body-2`             | `weak-keys`       | Finish a test on this layout to see each key's speed and error rate. The words you typed are never kept. | `c-rmhtype:keys-empty-body` (em dash) |
| `next-key`                      | `rmhtype-lessons` | Next key                                                                                                 | label for the guidance line           |
| `targets-met`, `targets-missed` | `rmhtype-lessons` | Target met, Target missed                                                                                | colour-only marks                     |
| `back-to-texts`                 | `type-texts`      | Back to texts                                                                                            |                                       |

The strings pinned by `typing-stats.test.tsx` and `texts-page.test.tsx` keep their keys and wording.

---

## 8. Link preview

- `/rmhtype` keeps `appRouteHead('rmhtype', { links: [rmhtype.css, app/fonts/rmhtype.css] })` from `lib/seo-catalog.ts`:
  title "RMH Type | RMH Studios", the catalog description "Test your typing speed solo or race friends in real time.",
  canonical, breadcrumb JSON-LD and the card `ogCardPath('app', 'rmhtype')`, rendered from the catalog entry by
  `lib/og/api/og.app.$appId.server.ts`. Every sub-route keeps its `noindexHead`.
- The catalog entry (`lib/catalog/apps/rmhtype.ts`) is not changed in this redesign, so the catalog-contract snapshot
  stays. Its emerald gradient no longer matches the app; changing the gradient, the card and the catalog images together
  to the proof scheme is a follow-up that needs `-u` on `catalog-contract.test.ts.snap` and new images with their
  CREDITS rows.
- `/rmhtype` is auth-gated, so a crawler is redirected to the login page and sees the login page's preview. Making
  `/rmhtype` public for previews is an owner decision and is not part of this work.

---

## 9. Gates and baselines

| Gate                                                                                   | Effect of this redesign                                                                                                                                           | Chunk              |
| -------------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------ |
| `design-references.test.ts` + `design-references-baseline.json`                        | `components/rmhtype/REFERENCES.md` added; `"rmhtype"` deleted from the baseline                                                                                   | this spec's commit |
| `keyframes-sanctioned.test.ts`                                                         | `rmhtype-blink` removed; ten `rt-*` entries added (6.2)                                                                                                           | 1                  |
| `type-ratchet.test.ts`                                                                 | no entry; the unit counts two families (Martian Mono, Vazirmatn) and three widths (75, 87.5, 112.5)                                                               | 1                  |
| `words-ratchet-baseline.json`                                                          | `c-rmhtype` loses its 6 em-dash and 7 exclamation keys and `type-challenges` its mid-colon key as each chunk deletes the replaced keys and re-writes the baseline | 2, 3, 4            |
| `css-split-contract.test.ts`                                                           | `rmhtype.css` becomes an entry of `@import`s; each file under `styles/` stays under 1500 lines                                                                    | 1                  |
| important-ratchet                                                                      | no new `!important` (the still path works by selector, not by override)                                                                                           | all                |
| `local/no-arbitrary-type-size`, `local/no-raw-palette-color`, `local/no-inline-motion` | type by class, colour by token, motion from `motion.ts`                                                                                                           | all                |
| `game-viewport-consistency.test.ts`                                                    | `.app-page` and `.app-viewport` used as in 5; no `aspect-ratio` beside a `max-*` clamp                                                                            | all                |
| `bare-field-focus-ring.test.ts`                                                        | the capture never sets `outline: 0`; the frame draws the ring                                                                                                     | 1                  |
| `realtime-auth`, `bare-socket-io-ratchet`, `scheduler-ratchet`                         | unchanged (socket wiring untouched)                                                                                                                               |                    |
| `texts-page.test.tsx`, `typing-stats.test.tsx`                                         | pinned text, `dir="auto"` and `useConfirm` kept                                                                                                                   | 4                  |
| `rmhtype-result-text.test.ts`                                                          | `formatSoloResult` unchanged                                                                                                                                      |                    |
| `catalog-contract` snapshot                                                            | unchanged                                                                                                                                                         |                    |
| `lib/rmhtype/__tests__/typing-run.product.test.ts`                                     | gains cases for `netWpm` (`pnpm test:product`)                                                                                                                    | 1                  |
| `eslint-local-rules/design-scope.js`                                                   | no change (RMH Type stays app tier); if a rule changes, `pnpm lint:config`                                                                                        |                    |

Visual baselines: after shots under `shots/after/rmhtype/` for each before shot (Night, Day, High contrast; 390 and
1280; `-390-h360`; Arabic), outside the repository.

---

## 10. Implementation plan

Four chunks. Chunk 1 is the foundation; chunks 2, 3 and 4 depend only on chunk 1 and own disjoint files, so they can be
built in parallel after it merges. Every chunk ends with `pnpm typecheck` (one at a time, under the shared lock),
`pnpm lint`, the tests named below, `pnpm check:consistency`, and shots at 390 and 1280 in Night, Day and High contrast,
with Still on once, and Arabic.

### Chunk 1: foundation (scheme, type, motion, shell, parts)

Files owned:

- `components/rmhtype/rmhtype.css` (becomes the entry: `@import` of `../shared/app-theme.css` and the six files below;
  the old passage classes and `rmhtype-blink` deleted, the short-viewport rules moved)
- `components/rmhtype/styles/tokens.css`, `type.css`, `motion.css`, `frame.css`, `passage.css`, `kit.css`, and
  `legacy.css` (the old passage classes, re-pointed; deleted later, see 3.1)
- `components/rmhtype/motion.ts`
- `components/rmhtype/kit/RtFrame.tsx`, `RtMasthead.tsx`, `RtLabel.tsx`, `Passage.tsx`, `PassageCaret.tsx`,
  `RtCapture.tsx`, `RtReadout.tsx`, `RtRuler.tsx`, `RtStandings.tsx`, `RtKeycap.tsx`, `RtProofSplit.tsx`,
  `useHeldView.ts`, with unit tests in `components/rmhtype/kit/__tests__/` (Passage tokenising words and newlines and
  joined scripts; RtCapture handling `beforeinput` and `Unidentified` keydown; RtStandings movement figures)
- `components/rmhtype/RmhTypeShell.tsx`, `components/rmhtype/RmhTypeHeader.tsx` (renders `RtMasthead`, same props)
- `lib/rmhtype/store.ts` (theme widened, notices, `runActive`), `lib/rmhtype/socket.ts` (toasts to notices),
  `lib/rmhtype/typing-run.ts` (`netWpm`) and `lib/rmhtype/__tests__/typing-run.product.test.ts`
- `scripts/gen-self-hosted-fonts.ts`, `scripts/gen-font-metrics.ts`, `app/fonts/rmhtype.css` (generated),
  `app/fonts/vendor/@fontsource-variable/martian-mono/**`, `app/fonts/vendor/@fontsource-variable/vazirmatn/**`,
  `app/fonts/CREDITS.md`
- `app/routes/rmhtype.tsx` (font CSS link and preload)
- `lib/__tests__/keyframes-sanctioned.test.ts`
- `lib/i18n/config.ts`, `locales/en/rmhtype-shell.json`, `locales/en/rmhtype-solo.json` (`{}`),
  `locales/en/rmhtype-race.json` (`{}`)

Screens covered: the masthead and menu on every route, the appearance control, the scheme on every existing screen (the
old pages now wear the new tokens and fonts through `--app-*` and `--site-*` before their own chunk lands, so nothing is
left half-styled), the chat theme.

Verify:
`pnpm test components/rmhtype/kit lib/rmhtype lib/__tests__/keyframes-sanctioned.test.ts lib/__tests__/type-ratchet.test.ts lib/__tests__/css-split-contract.test.ts lib/__tests__/design-references.test.ts`
and `pnpm test:product lib/rmhtype/__tests__/typing-run.product.test.ts`; `pnpm fonts:generate` leaves no diff; the
network panel shows one preloaded woff2 and no DM fonts on `/rmhtype`; the contrast pairs of 3.3 spot-checked in the
browser in all three schemes; the masthead at 390 and 1280; kit Button and CopyButton are magenta, not blue.

### Chunk 2: solo and daily

Files owned: `components/rmhtype/RmhTypeSoloPage.tsx`, `SoloSourcePicker.tsx`, `GhostControls.tsx`, `RunReasonLine.tsx`,
`RecordKeyStatsSwitch.tsx`, `DailyPage.tsx`, `daily/DailyTyper.tsx`, `daily/DailyBoard.tsx`,
`locales/en/rmhtype-solo.json`, `locales/en/rmhtype-daily.json`, and the deletion of its replaced keys from
`locales/en/c-rmhtype.json` and of `challenge-ready-body` from `locales/en/type-challenges.json`.

Screens: solo settings, challenge refused and ready, text loading and not found, countdown, typing (ghost, code, short
viewport, lost focus), results (pending, done, new best, practice, challenge); daily loading, error, ready, running,
sending, failed, rejected, missed, done, practice.

Verify: `pnpm test lib/rmhtype lib/__tests__/rmhtype-result-text.test.ts lib/__tests__/words-ratchet.test.ts`;
`pnpm test:product lib/rmhtype/__tests__/daily.product.test.ts lib/rmhtype/__tests__/ghost.product.test.ts`; type a run
on a phone-sized viewport with a soft keyboard emulated (`beforeinput` only); Esc in a challenge does nothing; Enter
retries; the signature end of run with Still off and on.

### Chunk 3: landing and race

Files owned: `components/rmhtype/RmhTypeLanding.tsx`, the three landing entries `daily/DailyEntry.tsx`,
`lessons/LessonsEntry.tsx` and `progress/ProgressEntry.tsx` (they become index rows), `RmhTypeMultiplayerPage.tsx`,
`RmhTypeRoomPage.tsx`, `locales/en/rmhtype-race.json`, and the deletion of its replaced keys from
`locales/en/c-rmhtype.json`.

Screens: landing (connecting, connected, empty, redirect), lobby (create, join, public rooms, empty), room (waiting as
host and guest, ban confirm, ban list, chat, countdown, typing with rivals, round results with movement, final results).

Verify: `pnpm test server/socket-server/handlers/__tests__/rmhtype-scoring.test.ts lib/__tests__/words-ratchet.test.ts`;
two browser sessions in one room through a full two-round race at 390 and 1280; the invite link from `useLobbyLink`; the
rank slide with Still off and on.

### Chunk 4: lessons, progress, texts, challenges

Files owned: `components/rmhtype/lessons/*` except `LessonsEntry.tsx`, `components/rmhtype/ProgressPage.tsx` and
`progress/*` except `ProgressEntry.tsx`, `components/rmhtype/useLayoutPref.ts`, `KeysSection.tsx`, `TypingStats.tsx`,
`KeyHeatmap.tsx`, `CustomTestPanel.tsx`, `LayoutPicker.tsx`, `ChallengesPage.tsx`, `ChallengeDialog.tsx`,
`TextsPage.tsx`, `components/rmhtype/__tests__/texts-page.test.tsx` and `typing-stats.test.tsx` (only if a pinned
attribute moves; the pinned text stays), `locales/en/rmhtype-lessons.json`, `rmhtype-progress.json`, `type-texts.json`,
`type-challenges.json`, `weak-keys.json`, and the two em-dash keys deleted from `c-rmhtype.json`.

Screens: lessons index, run (with the on-screen keyboard, Arabic), result; progress (every section with skeleton, error
and empty); texts (empty, list, form, selected, runs); challenges (empty, lists) and the challenge dialog inside the
theme.

Verify:
`pnpm test components/rmhtype/__tests__ lib/rmhtype/__tests__/lesson-progress.test.ts lib/__tests__/rmhtype-keystats.test.ts lib/__tests__/words-ratchet.test.ts`;
`pnpm test:product lib/rmhtype/__tests__/lessons.product.test.ts lib/rmhtype/__tests__/texts.product.test.ts`; a lesson
typed on a phone-sized viewport; the keyboards in Arabic are not mirrored; the dialog at Night is dark.

**Shared files across chunks 2 to 4:** `locales/en/c-rmhtype.json` (each deletes only its own keys),
`locales/en/type-challenges.json` (chunk 2 deletes one key, chunk 4 adds keys), `components/rmhtype/styles/legacy.css`
(whoever removes its last user deletes it) and `lib/__tests__/words-ratchet-baseline.json` (regenerated). Whichever
merges second rebases, re-runs `pnpm i18n:extract` and
`WORDS_RATCHET_WRITE=1 pnpm test lib/__tests__/words-ratchet.test.ts`, and commits the result.
