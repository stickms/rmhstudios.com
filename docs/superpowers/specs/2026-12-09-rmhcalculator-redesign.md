# RMH Calculator: the plotting bench (2026-12-09)

The owner asked for "a full UI and visual redesign overhaul" of RMH Calculator, using the shelf and the Awwwards MCP.
This file is the design and the build plan. It binds the three chunks in section 10.

Sources:

- [design.md](../../../design.md) sections 1 (what every page owes), 3 (type), 6 (words), 8 (sources) and 9 (a
  full-screen app; the calculator is a site-tier full-screen route, so section 1 binds it whole, its colours come from
  `--site-*` through a scoped group, and the lint rules of the site tier apply), with
  [design-sources.md](../../design-sources.md) SR1 to SR7 and
  [design-language.md section 0](../../design-language.md#0-definition-of-done-for-a-ui-commit).
- The map of the product before this redesign (every screen, state, contract, gate entry and weakness), the reference
  dossier, and the before shots, all outside the repository in the session scratchpad (`design/rmhcalculator/map.md`,
  `design/rmhcalculator/refs.md`, `shots/before/rmhcalculator/`).
- Ratios are WCAG 2.x, computed from the `color-mix(in oklab, ...)` formulas below with the scratch script
  `calc-revise/palette2.mjs` (each mix resolved in OKLab, premultiplied against `transparent`, alpha composited in sRGB
  over its ground, then measured) over Day, Night, the sixteen official site themes and the three colour-vision modes.
  In the build the committed test `components/rmhcalculator/__tests__/scheme-contrast.test.ts` (3.3) is the source of
  truth; the script only chose the numbers.
- Builders read design.md themselves. This file names the sections; it does not summarise them.
- Revised on 2026-12-09 after an adversarial review. What changed and what was rejected is in "Review notes" at the end.

What does not change: the wire contracts (`/api/rmhcalculator/compute`, `/graph`, the saved-graph and notebook
contracts, the graph link), the rule that the model does all the maths for Scientific and Graphing and the Notebook is
computed on the device, the path builder that lifts the pen at every `null` y, history kept in memory (newest first,
twenty, successful answers only) and the model choice stored in `rmhcalc:model`.

---

## 1. Direction

### 1.1 Three directions

**A. Pocket LCD.** The catalog key art taken literally: a cream calculator body, a green reflective LCD with
seven-segment digits, charcoal and beige keys, the orange `=`. It is charming in a thumbnail and wrong for the product.
Seven segments cannot set an expression, a word problem, a fraction or the reasoning; a green LCD needs its own palette
that ignores Day, Night, the bought themes and the colour-vision modes; and it makes the reasoning model, the reason the
product exists, a pocket toy. Rejected. Two things survive: the orange `=` and the letterspaced mono status words
("THINKING") of the key art.

**B. Cyanotype.** One saturated blueprint field for the whole app (The Exponential Edition's single-hue page): white ink
at alpha steps, hairline wires joining the inputs to the plot, the graph full bleed. It is striking, but a single
saturated field in Day fights the reader's chosen Day theme, white text at 60 to 70% alpha fails 4.5:1 on any field
light enough to be blue, and a keypad on a blueprint reads as a poster, not a tool. Rejected as a whole. Two things
survive: the Night sheet is a blueprint (the accent mixed 11% into the ground, on a bench that takes only 4%, so the
sheet reads blue against a near-neutral bench), and leader lines and wires join a thing to its value.

**C. The plotting bench.** The calculator is a drafting bench where a model works in front of you. The page ground is
the bench (the reader's ground tinted a few percent toward the accent). On it lie two kinds of paper: square **sheets**
of graph paper, one for the readout and one for the plot, and a printing-calculator **tape** that feeds out the
reasoning as it is written and keeps the ledger of answers under a tear line. The keys are instrument keys with travel.
A pen draws every returned curve along its length. One hot **signal** orange is kept for "live" and for the `=` key, and
for nothing else. Everything moves on one curve.

### 1.2 Choice

C, with A's orange `=` and mono status words, and B's blueprint Night sheet and wires.

Why C: it gives each part of the product a physical role a reader already understands (paper is where the answer and the
curve appear, the tape is where the working is, the keys are where the input is), it fixes the inverted hierarchy of the
old page (34 equal keys louder than the answer) by putting the answer on the sheet at the largest size on the screen, it
makes the long wait of a reasoning run legible (the tape advances, the live chip blinks and counts), and its signature
motion (the pen) is drawn from data the model returned, so the motion is the content arriving.

What the reader sees, in one line per surface:

- **Rail.** The mark (a square of graph paper with a curve on it), the name in Geist Mono, the three tabs, the way back
  to Builds. Nothing else: the model choice moves to where a run starts (the readout sheet's top strip in Scientific,
  above Plot in Graphing), and so it is absent from the Notebook, which uses no model.
- **Scientific.** A sheet with the angle and model choices, the expression, its typeset echo, a perforated rule and the
  answer in light Geist Mono, sized to fill the line up to 64px; the keypad below it as one block of 7 by 5 keys on
  desktop; the tape beside it on desktop and as a strip under the keypad on a phone.
- **Graphing.** The function rows, the model choice and the Plot button beside a large sheet of graph paper with
  registration marks, the window the model chose written along its top, the pen drawing each curve, a reticle that reads
  the model's points.
- **Notebook.** One sheet with line numbers, the editor and a column of results printed on tape, row for row, marked "On
  this device".

---

## 2. References

Found through the Awwwards MCP (six `search_sites` calls by tag and technology, one batched `get_site_details`) and
measured with a computed-style census of each live public page in Chromium at 1280 by 800 (the page scrolled in 400 px
wheel steps, the pointer swept across it; no form, shop or sign-in touched). Ideas and numbers only (SR2). The committed
record is [components/rmhcalculator/REFERENCES.md](../../../components/rmhcalculator/REFERENCES.md).

### 2.1 Marble Imaging (https://www.marble-imaging.de/): the instrument

Taken, with measurements:

- **One curve.** 348 of 349 transition declarations use `cubic-bezier(0.16, 1, 0.3, 1)`. It is already the site token
  `--ease-out-expo`; the calculator's `--calc-ease` names it.
- **Duration ladder.** Declarations: 240 ms (175), 450 ms (51), 600 ms (25), 220 ms (23), 500 ms (22), 400 ms (21), 2.4
  s (3). Running: 200 and 240 ms for hover and opacity, 450 ms for reveals (146 instances of a 450 ms clip-path wipe),
  600 to 900 ms for a block's first arrival. Gives `--calc-t-answer` 240 ms, `--calc-t-wipe` 450 ms, `--calc-t-arrive`
  600 ms.
- **Staggers.** Heading lines 120 ms apart (delays 150, 270, 390 ms; 600 ms each); list rows 40, 80, 120 ms. Gives
  `--calc-stagger-line` 120 ms and `--calc-stagger-row` 40 ms.
- **The drawn line.** Rules draw from `stroke-dasharray: 1280px` and an offset of 1280 px to 0 over 2400 ms on the
  expo-out curve, staggered 0, 200, 400 ms. Gives the pen: `--calc-t-draw` 2400 ms, 200 ms between series. On this curve
  about 80% of the length is down in the first quarter of the time, so the curve is readable almost at once and the pen
  creeps to the end.
- **The live mark.** A tracking marker blinks by `visibility` on `steps(2, start)` every 1.6 s: hard on, hard off. Gives
  the live chip's dot, always beside its word.
- **The pointer bracket.** A box follows the pointer and fades in 200 ms. Gives the plot reticle's readout fade.
- **Registration marks and leader lines.** L-shaped corner marks frame the view; a hairline joins an object to its
  value. Gives the sheet's corner marks and the reticle's leader to its readout.
- **Mono labels** at 11 px, uppercase, +0.08 em. Gives `--calc-type-label`.
- **Colour relationship.** One ink with an alpha ladder for hierarchy and hairlines; one hot signal under 1% of the area
  for "live" and the one action. Gives the scheme's single signal.

Not taken: the satellite imagery, renders and WebGL orbit scene; the 4 s preloader (a calculator is ready at once);
uppercase display headings and nav (controls stay in sentence case by design.md section 6); its palette values;
scroll-jacked pinned scenes (scroll stays native).

### 2.2 AI for Devs (https://aifordevs.org/): the live tape

Taken, with measurements:

- **The trace that writes itself.** Each new row of the agent trace lands under a full accent fill that fades to
  transparent in 300 ms (`cubic-bezier(0.22, 1, 0.36, 1)`). Gives the tape's newest-row wash, 300 ms (`--calc-t-wash`),
  at a strength every text pair holds under (the signal at 14% in Day, 18% in Night, 3.3). The calculator runs it on its
  one curve, not a second one.
- **The caret.** Opacity steps between 1 and 0.15 every 1.1 s (`steps(2, jump-none)`); it never vanishes. Gives the
  tape's write head.
- **The ticker.** In: 400 ms from `translateY(8px)` and opacity 0 after 120 ms. Out: 140 ms `ease-in` to
  `translateY(-8px)`. Gives `--calc-t-land` 400 ms and `--calc-t-exit` 140 ms on `--ease-exit-in`: the old answer leaves
  fast, the new one lands slower.
- **70 ms linear fills** (96 declarations). Gives `--calc-t-press`, the key's pressed fill.
- **Accent as a fill behind dark text, never thin text on white.** Gives the rule for the signal: the `=` key and the
  live chip carry `--calc-signal-fg` ink on the signal; the signal is never text.
- **Tabular figures everywhere** (88 nodes). The calculator gets this from a monospaced face.

Not taken: the isometric 3D illustrations and halftone dividers; the news layout and copy; the lime; ambient loops at
rest (the calculator at rest is still); the timer bar that fills over a fixed time (the calculator has no honest
denominator for a run, so it counts elapsed seconds instead); the hard-start travel curve
`cubic-bezier(0.75, 0, 0.1, 0.99)` (nothing in the calculator travels across the screen).

### 2.3 The Exponential Edition (https://www.shopify.com/editions/fall2026): the drawn graph and the wires

Taken, with measurements:

- **The travelling pulse.** 245 dashed paths carry `stroke-dasharray: 3.6px 200px` with `stroke-dashoffset` animated
  from 3.6 px to -96.4 px over 4 s `linear`, in two phases (delays 0 and -2 s). Gives `rmhcalc-travel`: while a graph is
  being computed, pulses travel along the parked pen's guide lines (first plot) or along the previous curves (re-plot),
  saying "still computing" without a spinner.
- **The corner sweep.** A corner mark sweeps in over 450 ms on `cubic-bezier(0.65, 0, 0.35, 1)` after 550 ms. That curve
  is the site's `--ease-in-out`. Gives the registration marks' draw (450 ms, after 150 ms, not 550: a tool should not
  wait).
- **The tooltip flip.** Max width 268 px, flipping to the pointer's other side with `translateX(-100%)` near the edge.
  Gives the reticle readout.
- **The three-dot mark.** Three dots 150 ms apart on a 1.1 s loop, opacity 0.4 to 1 with a 1 px rise. Gives
  `rmhcalc-dots`, the waiting state before the first token and for Chat.
- **The blueprint field.** One hue, white ink at 90, 70 and 60%, hairlines at 10, 20 and 70%. Gives the Night sheet (the
  accent 11% into the ground) and the Night grid (ink 7% and 13% into the sheet, as opaque tones). The 60% ink is not
  used for text: it fails 4.5:1.

Not taken: the WebGL graph, the product renders, the commercial faces, the copy; Lenis smooth scrolling; the page-long
scroll choreography; the 700 ms expo in-out panel slide (a tab change in a tool must not take 700 ms; the incoming panel
lands in 400 ms instead).

### 2.4 Runners-up

Productivity (2021 to 2026) (https://xianzhaoduan.com/undergrad-vis/): figure captions in small mono capitals; set aside
because it is a scroll-jacked three.js desk whose rhythm could not be measured. RuntimeWire (https://runtimewire.com): a
360 ms value flash; the tape's wash already does that job.

---

## 3. Scheme tokens

### 3.1 Where they live

- **Four fixed colours** go at `:root` in `app/palettes/rmhcalculator.css`, a token group beside the site's that only
  this route's sheet imports (they hold in every theme, so they are not per theme; they are not in
  `app/globals/tokens-themes.css` because only this route paints with them, and there they would cost every page's
  render-blocking sheet and every island's sheet, which the bundle budget caught; `light-dark()` is keyed on each
  theme's `color-scheme`, Day `light` and `.style-graphite` `dark`, as in `app/globals/loader-print-access.css`; the
  pre-paint sets `color-scheme` from a bought theme's ground the same way):

  ```css
  --calc-signal: #ff7a2e;
  --calc-signal-fg: #0b0d10;
  --calc-pen-2: light-dark(#b02a73, #f28cc4);
  --calc-pen-3: light-dark(#00786a, #45c9a8);
  ```

- **Everything else** is mixed from `--site-*` in `components/rmhcalculator/styles/base.css`, in three formula sets:
  - the **Day set** on `.rmhcalc`: Day (`:root`, `.style-default`) and every bought theme with a light ground;
  - the **Night set** on `.style-graphite .rmhcalc`: Night, and every bought theme with a dark ground. The pre-paint
    adds `.style-graphite` itself when an applied theme's ground has a luminance under 0.5 (`lib/prepaint/theme.ts`, the
    `utOn` branch; `editionForBackground` in `stores/themeStore.ts` at runtime), so a dark official or community theme
    takes the Night formulas;
  - the **plain set** on `html[data-user-theme='community'] .rmhcalc` (specificity 0,2,1, so it wins over both): every
    ground is the theme's own `--site-bg` or `--site-surface`, and every word and every line is `--site-text` (section
    3.3, rule 7).
- **The kit inside the unit.** `.rmhcalc` also sets `--site-border: var(--calc-edge)` and
  `--site-text-muted: var(--calc-ink-2)`. Every kit control in the calculator that draws `border-site-border` (Button
  `default`, Input, Select, Textarea, the Tabs rule) then has a 3:1 boundary on the bench, the sheet and the tape, and
  every kit placeholder and inactive tab label is ink-2, without a class string reading a calculator colour. Neither
  `--calc-edge` nor `--calc-ink-2` is derived from the token it replaces, so there is no cycle. The kit Checkbox and
  Radio are platform controls drawn in `accent-color`, and IconButton's ghost has no border, so the remap does not touch
  them. Dialogs and toasts portal outside `.rmhcalc` and keep the site's tokens.
- **`data-user-theme`** is new (chunk 1): the pre-paint theme step sets it on `<html>` when it applies a stored theme
  (`official` when the stored id starts with `official:`, else `community`), and the runtime applier in
  `components/Providers.tsx` sets and clears it where it writes and clears the theme's variables (`clearThemeTokens`).
  No other page reads it.
- No hex appears in any calculator stylesheet (its `CSS_DEBT` stays at `hex: 0` until the entry is deleted, section 9)
  and no colour in any class string. Nothing binds these in `@theme inline`: no class string reads a calculator colour.
  If one ever must, it is bound there first.

### 3.2 Colours

`mix(a, p, b)` means `color-mix(in oklab, a p%, b)`; `T` is `transparent`. Day and Night values are the resolved
colours; the plain set is in 3.3, rule 7.

| Token                 | Role                                                                           | Day formula (`.rmhcalc`)                | Day              | Night formula (`.style-graphite`)      | Night                 |
| --------------------- | ------------------------------------------------------------------------------ | --------------------------------------- | ---------------- | -------------------------------------- | --------------------- |
| `--calc-bench`        | the page ground                                                                | `mix(--site-accent, 5, --site-bg)`      | `#eff3fa`        | `mix(--site-accent, 4, --site-bg)`     | `#0e1217`             |
| `--calc-sheet`        | graph paper (readout, plot, notebook)                                          | `mix(--site-accent, 2, --site-surface)` | `#fafcff`        | `mix(--site-accent, 11, --site-bg)`    | `#151b25` (blueprint) |
| `--calc-tape`         | printing tape (reasoning, ledger, notebook results)                            | `mix(--calc-signal, 5, --site-surface)` | `#fff9f5`        | `mix(--site-text, 8, --site-bg)`       | `#191b1e`             |
| `--calc-ink`          | text, the answer, pen 4, focus ring                                            | `var(--site-text)`                      | `#0b0d10`        | same                                   | `#eef1f4`             |
| `--calc-ink-2`        | all secondary text, tick labels, indices; the kit's muted inside the unit      | `mix(--site-text, 80, --site-surface)`  | `#333537`        | `mix(--site-text, 84, --site-bg)`      | `#c4c7ca`             |
| `--calc-edge`         | control and sheet boundaries, registration marks; the kit's border in the unit | `mix(--site-text, 60, --site-bg)`       | `#5f6063`        | `mix(--site-text, 62, --site-bg)`      | `#8e9094`             |
| `--calc-rule`         | hairlines, tear line, perforation (decorative)                                 | `mix(--site-text, 14, T)`               | `#0b0d10` at 14% | same                                   | `#eef1f4` at 14%      |
| `--calc-grid-minor`   | graph paper minor lines, an opaque tone of the sheet                           | `mix(--site-accent, 8, --calc-sheet)`   | `#e9f1ff`        | `mix(--site-text, 7, --calc-sheet)`    | `#212731`             |
| `--calc-grid-major`   | major lines (every fifth, and the model's ticks), opaque                       | `mix(--site-accent, 16, --calc-sheet)`  | `#d7e5ff`        | `mix(--site-text, 13, --calc-sheet)`   | `#2c323c`             |
| `--calc-axis`         | plot axes                                                                      | `mix(--site-text, 74, --site-surface)`  | `#404244`        | `mix(--site-text, 76, --site-bg)`      | `#b0b3b6`             |
| `--calc-pen-1`        | first series                                                                   | `var(--site-accent)`                    | `#2563eb`        | same                                   | `#6ea8fe`             |
| `--calc-pen-2`        | second series                                                                  | fixed (3.1)                             | `#b02a73`        | fixed                                  | `#f28cc4`             |
| `--calc-pen-3`        | third series                                                                   | fixed (3.1)                             | `#00786a`        | fixed                                  | `#45c9a8`             |
| `--calc-pen-4`        | fourth series                                                                  | `var(--site-text)`                      | `#0b0d10`        | same                                   | `#eef1f4`             |
| `--calc-signal`       | the `=` key fill, the live chip fill                                           | fixed                                   | `#ff7a2e`        | fixed                                  | `#ff7a2e`             |
| `--calc-signal-fg`    | ink on the signal (never `--site-text`: it fails in Night, 2.29)               | fixed                                   | `#0b0d10`        | fixed                                  | `#0b0d10`             |
| `--calc-signal-line`  | the signal as a line: `=` key edge, pen head, caret, pulses                    | `mix(--calc-signal, 70, --site-text)`   | `#ad582c`        | `mix(--calc-signal, 82, --site-text)`  | `#ff925c`             |
| `--calc-signal-press` | a pressed `=` key                                                              | `mix(--calc-signal, 85, --site-text)`   | `#d5692e`        | same                                   | `#ff8e55`             |
| `--calc-wash`         | the newest tape row and a changed notebook result, fading out                  | `mix(--calc-signal, 14, T)`             | `#ff7a2e` at 14% | `mix(--calc-signal, 18, T)`            | `#ff7a2e` at 18%      |
| `--calc-key`          | digit key fill                                                                 | `var(--site-surface)`                   | `#ffffff`        | `mix(--site-text, 10, --site-surface)` | `#23262a`             |
| `--calc-key-press`    | a pressed digit key                                                            | `mix(--site-text, 10, --site-surface)`  | `#e3e3e4`        | `mix(--site-text, 20, --site-surface)` | `#36393d`             |
| `--calc-key-fn-press` | a pressed function (membrane) key                                              | `mix(--site-text, 8, --calc-bench)`     | `#dadee5`        | `mix(--site-text, 10, --calc-bench)`   | `#202429`             |
| `--calc-key-op`       | operator key fill, the chosen option of a choice group                         | `var(--site-text)`                      | `#0b0d10`        | same                                   | `#eef1f4`             |
| `--calc-key-op-fg`    | legend on an operator key or chosen option, pressed or not                     | `var(--site-bg)`                        | `#fafafa`        | same                                   | `#0b0d10`             |
| `--calc-key-op-press` | a pressed operator key                                                         | `mix(--site-text, 82, --site-bg)`       | `#2e3033`        | same                                   | `#bfc2c5`             |
| `--calc-danger`       | error glyph and rule                                                           | `var(--site-danger)`                    | `#c40016`        | same                                   | `#f2555a`             |
| `--calc-success`      | done glyph, copied glyph                                                       | `var(--site-success)`                   | `#167d3a`        | same                                   | `#3fb26b`             |

There is no `--calc-muted`. The old row (muted for hints on the bench and the tape) is gone: inside `.rmhcalc` the kit's
`--site-text-muted` is `--calc-ink-2` (3.1), and bought themes only promise 3:1 for their muted ink.

Function keys have no fill of their own: they are membrane keys, the bench with an edge, so the keypad reads in three
tones (membrane, digit, operator) plus the one signal key.

The colour-vision modes retint `--site-danger` and `--site-success`, and the calculator's danger and success follow. Pen
1 follows the accent of whatever theme is chosen. Pens are told apart by dash pattern and index number as well as hue
(3.4), so no theme or colour-vision mode depends on telling pen 2 from pen 3 by colour (they are 1.14 apart by luminance
in Day and 1.09 in Night).

### 3.3 Contrast

Text needs 4.5:1, graphics and control boundaries 3:1. Every pair is measured at its worst point. On graph paper that is
a major grid line (rule 2), and under the newest tape row it is the wash's first frame. The last column is the lowest
value over the sixteen official site themes, each under no colour-vision mode, deuteranopia or protanopia, and
tritanopia, with the theme that sets it.

| Pair                                                           | Need | Day                   | Night                 | Lowest, official themes and modes |
| -------------------------------------------------------------- | ---- | --------------------- | --------------------- | --------------------------------- |
| ink on bench                                                   | 4.5  | 17.48                 | 16.56                 | 8.73 (Latte)                      |
| ink-2 on bench                                                 | 4.5  | 11.12                 | 11.08                 | 5.19 (Latte)                      |
| ink on sheet                                                   | 4.5  | 18.96                 | 15.23                 | 8.64 (Campfire)                   |
| ink-2 on sheet                                                 | 4.5  | 12.06                 | 10.20                 | 5.76 (Latte)                      |
| ink on a major grid line (`#d7e5ff` / `#2c323c`)               | 4.5  | 15.34                 | 11.33                 | 6.43 (Campfire)                   |
| ink-2 on a major grid line (secondary text, the placeholder)   | 4.5  | 9.76                  | 7.58                  | 4.53 (Latte)                      |
| ink-2 on a minor grid line                                     | 4.5  | 10.87                 | 8.83                  | 5.12 (Latte)                      |
| ink on tape                                                    | 4.5  | 18.62                 | 15.19                 | 8.89 (Fjord)                      |
| ink-2 on tape                                                  | 4.5  | 11.84                 | 10.17                 | 5.70 (Latte)                      |
| ink on tape under the wash (first frame)                       | 4.5  | 16.39                 | 11.43                 | 6.87 (Campfire)                   |
| ink-2 on tape under the wash (the ledger's model tag and time) | 4.5  | 10.43                 | 7.65                  | 4.97 (Campfire)                   |
| ink on a kit field's fill (`--site-surface`)                   | 4.5  | 19.46                 | 16.29                 | 8.74 (Fjord)                      |
| ink-2 on a kit field's fill (a kit placeholder)                | 4.5  | 12.38                 | 10.90                 | 5.93 (Latte)                      |
| signal-fg on signal (`=` key, live chip)                       | 4.5  | 7.48                  | 7.48                  | 7.48 (all)                        |
| signal-fg on a pressed `=` key                                 | 4.5  | 5.45                  | 8.59                  | 5.45 (Day)                        |
| ink on digit key                                               | 4.5  | 19.46                 | 13.43                 | 6.86 (Fjord)                      |
| ink on a pressed digit key                                     | 4.5  | 15.16                 | 10.24                 | 5.36 (Fjord)                      |
| ink on a pressed function key                                  | 4.5  | 14.38                 | 13.76                 | 7.59 (Latte)                      |
| op legend on op key, chosen option                             | 4.5  | 18.64                 | 17.16                 | 9.39 (Latte)                      |
| op legend on a pressed op key                                  | 4.5  | 12.74                 | 10.89                 | 5.97 (Latte)                      |
| edge vs bench (keys, choice track, kit fields and chips)       | 3    | 5.65                  | 5.88                  | 3.21 (Latte)                      |
| edge vs sheet (sheet border, field line, chips on paper)       | 3    | 6.13                  | 5.41                  | 3.57 (Latte)                      |
| edge vs tape                                                   | 3    | 6.02                  | 5.40                  | 3.53 (Latte)                      |
| edge vs a kit field's fill                                     | 3    | 6.29                  | 5.79                  | 3.67 (Latte)                      |
| edge vs digit key fill                                         | 3    | 6.29                  | 4.77                  | 3.11 (Fjord)                      |
| op key fill vs bench (its boundary is its fill)                | 3    | 17.48                 | 16.56                 | 8.73 (Latte)                      |
| signal fill vs bench (the `=` key also has an edge, below)     | n/a  | 2.34                  | 7.22                  | n/a                               |
| signal-line (`=` key edge) vs bench                            | 3    | 4.49                  | 8.51                  | 3.17 (Latte)                      |
| signal-line (pen head, caret, pulses) vs sheet                 | 3    | 4.87                  | 7.83                  | 3.52 (Latte)                      |
| signal-line vs tape                                            | 3    | 4.79                  | 7.81                  | 3.49 (Latte)                      |
| axis vs sheet / at a major grid line                           | 3    | 9.87 / 7.99           | 8.19 / 6.09           | 4.92 / 3.87 (Latte)               |
| pen 1 vs sheet / at a major grid line                          | 3    | 5.04 / 4.08           | 7.15 / 5.32           | 4.95 / 3.52 (Nocturne)            |
| pen 2 vs sheet / at a major grid line                          | 3    | 5.97 / 4.83           | 7.67 / 5.70           | 4.55 / 3.31 (Fjord)               |
| pen 3 vs sheet / at a major grid line                          | 3    | 5.25 / 4.25           | 8.37 / 6.22           | 4.93 (Latte) / 3.61 (Fjord)       |
| pen 4 at a major grid line                                     | 3    | 15.34                 | 11.33                 | 6.43 (Campfire)                   |
| danger glyph vs sheet / tape / bench                           | 3    | 6.09 / 5.98 / 5.62    | 5.12 / 5.10 / 5.56    | 3.04 / 3.04 / 3.45 (Fjord)        |
| success glyph vs sheet / tape                                  | 3    | 5.08 / 4.99           | 6.41 / 6.39           | 3.80 / 3.80 (Fjord)               |
| focus ring (ink) vs bench / sheet / tape                       | 3    | 17.48 / 18.96 / 18.62 | 16.56 / 15.23 / 15.19 | 8.73 (Latte)                      |

Rules that fall out of the table:

1. Secondary text is `--calc-ink-2` on every ground. Hierarchy between ink and ink-2 is small by design (12.06 against
   18.96 on the Day sheet); size, weight and case carry the rest.
2. **Grid tones are opaque and never stack.** `--calc-grid-minor` and `--calc-grid-major` are mixed into `--calc-sheet`,
   not laid over it at an alpha, and the major layer is painted above the minor one (it is listed first in
   `--calc-grid`; in the plot SVG the minor lines are drawn first). So a pixel shows one tone: a major line over a minor
   one, or two major lines crossing, is exactly `--calc-grid-major`. That tone is the darkest (Day) or lightest (Night)
   point any word or pen meets on paper, and the table is measured there. Text may sit on the grid, the expression field
   and the Notebook editor included: they are transparent over it.
3. The signal is a fill with `--calc-signal-fg` on it, or a line in `--calc-signal-line`. It is never text and never
   carries `--site-text`.
4. The `=` key is the one control whose fill does not hold 3:1 on the Day bench, so it carries a 1px
   `--calc-signal-line` edge (4.49).
5. **Each key tone has its own pressed fill** (`--calc-key-press`, `--calc-key-fn-press`, `--calc-key-op-press`,
   `--calc-signal-press`) and keeps its own legend colour when pressed. No pressed key borrows another tone's fill: an
   operator's inverse legend on the digit press fill was 1.23 (Day) and 1.68 (Night).
6. **The test.** `components/rmhcalculator/__tests__/scheme-contrast.test.ts` (chunk 1) reads the three formula sets
   from `styles/base.css` and the four fixed colours from `app/palettes/rmhcalculator.css`, resolves them with a small
   OKLab `color-mix` resolver (premultiplied against `transparent`, composited in sRGB), and asserts every row above
   over Day, Night and every `OFFICIAL_SITE_THEMES` entry derived through `themeCssVars` (the Night set when the theme's
   ground luminance is under 0.5, as the pre-paint chooses), each under no colour-vision mode and the two retints in
   `tokens-themes.css`. A formula change that puts any pair under its need fails the commit. `appearance-contrast` and
   `color-vision-a11y` still run, but neither resolves a `--calc-*` formula, so neither could catch this.
7. **Community themes take the plain set.** A theme authored in the studio is held only to `--site-text` at 4.5:1 and
   `--site-text-muted` at 3:1 against its worst backdrop (`lintThemeContrast` in `lib/themes/tokens.ts`); its accent and
   its border are not held at all, so no mix of them can be promised. Under
   `html[data-user-theme='community'] .rmhcalc`: bench and tape are `--site-bg`, the sheet is `--site-surface`; ink,
   ink-2, edge, axis, signal-line and pens 1 to 4 are all `--site-text`; the grid and the wash are not drawn
   (`--calc-grid: none`, and the plot skips its grid lines); the key fills are `--site-surface` (digit) and `--site-bg`
   (function), each pressed key shows by its 2px travel alone, the operator key stays ink with `--site-bg` on it, and
   the signal pair and danger and success are unchanged (they always sit beside a glyph and a word). Series are told
   apart by dash pattern and index alone, which 3.4 already requires. Hierarchy is carried by size, weight and case. The
   kit's accent inside the unit (Plot and every primary button) is `--site-text` with `--site-bg` on it, for the same
   reason: a community accent with white on it measured just under 4.5:1. Official themes are measured above and keep
   the Day or Night set.
8. **Rows are named by their words, not their rules.** A History ledger row, a saved graph's row and the Points table's
   scroll box are text-identified: each is a line of words (an expression and its answer, a title, a caption), the row's
   rule between them is a reading aid, and the 3:1 boundary need is not asked of it. Their focus ring (ink, 15.23 or
   more) is their drawn edge when focused.

### 3.4 State, never by colour alone

| State                            | Colour                             | Also shown by                                                                                 |
| -------------------------------- | ---------------------------------- | --------------------------------------------------------------------------------------------- |
| Live (Reasoner streaming)        | signal chip                        | the word "Live", a square dot that blinks hard, elapsed seconds                               |
| Working (waiting, or Chat)       | signal chip                        | the word "Working", three dots, elapsed seconds                                               |
| Done                             | ink outline chip                   | a check glyph, the word "Done", the final seconds                                             |
| Stopped (chip, request error)    | edge outline chip, ink-2 text      | a hollow square glyph (`Square`), the word "Stopped", the seconds when it stopped             |
| Not computed (the answer slot)   | danger glyph and a 2px danger rule | `CircleAlert` glyph, the label "Not computed", the message in ink, Try again                  |
| No answer (the model refused)    | ink-2 glyph                        | `CircleSlash` glyph, the label "No answer", the model's sentence in ink                       |
| Chosen option (model, angle)     | inverse ink fill                   | weight 600, a check glyph before the word, `aria-checked`                                     |
| Second functions on (phone)      | the digit press fill               | the four keys' legends and names change, the `2nd` key is pressed in, `aria-pressed`          |
| Current tab                      | ink underline (kit)                | weight, `aria-selected` (kit `Tabs`)                                                          |
| Open saved graph                 | none                               | a filled square at the row's start (others hollow), weight 600, `aria-current`                |
| Series 1 to 4                    | pen 1 to 4                         | dash pattern (solid, `8 5`, `2 4`, `10 4 2 4`) and an index number                            |
| Re-plotting over a previous plot | none (curves stay at full ink)     | the words "Previous plot" in the window strip, the "Working" chip, the pulse along the curves |
| Newest tape row                  | wash, fading in 300 ms             | it is the last row, and the caret sits at its end while it is written                         |
| Notebook line error              | danger glyph                       | `CircleAlert` glyph and the message, with the line number                                     |
| Notebook result changed          | wash, fading in 300 ms             | the new value itself                                                                          |
| Notebook has unsaved changes     | none                               | the words "Not saved" with a hollow dot beside the title, and Save enabled                    |
| Copied (answer, link)            | success glyph                      | the glyph changes from Copy to Check, the label "Copied", and the toast                       |
| Bad domain (Graphing)            | danger rule on the fields          | `aria-invalid` on both fields, the sentence under them, joined by `aria-describedby`          |

### 3.5 Radii, depth and materials

Defined on `.rmhcalc` in `styles/base.css`:

| Token                 | Value                                                                                                                                                                                                                                                                                                                                                          | Use                                                                                                                                                                                                                                                                                                                                                                                                                                                                             |
| --------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `--calc-radius-key`   | `var(--site-radius-sm)` (4px)                                                                                                                                                                                                                                                                                                                                  | keys, choice groups, chips: crisp instrument corners                                                                                                                                                                                                                                                                                                                                                                                                                            |
| `--calc-radius-paper` | `0`                                                                                                                                                                                                                                                                                                                                                            | sheets and tape: paper has square corners                                                                                                                                                                                                                                                                                                                                                                                                                                       |
| `--calc-lift`         | `0 1px 0 var(--calc-rule), 0 18px 32px -24px mix(--site-text, 28, T)`; Night `0 0 0 1px var(--calc-rule)`                                                                                                                                                                                                                                                      | a sheet or the tape lying on the bench. In Night the paper lifts by value (it is lighter than the bench), so the shadow, which would not show, becomes a hairline.                                                                                                                                                                                                                                                                                                              |
| `--calc-key-skirt`    | `0 2px 0 0 var(--calc-edge)`                                                                                                                                                                                                                                                                                                                                   | a key's travel: the 2px skirt under a key at rest; pressed it is `0 0 0 0` and the key moves 2px down                                                                                                                                                                                                                                                                                                                                                                           |
| `--calc-grid`         | `linear-gradient(var(--calc-grid-major) 1px, T 1px), linear-gradient(90deg, var(--calc-grid-major) 1px, T 1px), linear-gradient(var(--calc-grid-minor) 1px, T 1px), linear-gradient(90deg, var(--calc-grid-minor) 1px, T 1px)` with `background-size` of `var(--calc-grid-major-pitch)` for the first two layers and `var(--calc-grid-pitch)` for the last two | graph paper on the readout sheet (`--calc-grid-pitch: 8px`, `--calc-grid-major-pitch: 40px`) and the Notebook sheet (`1.5rem`, the Notebook's line height, and `7.5rem`, every fifth line, anchored at the top of the first text line so each line of text sits between two rules). The colours are opaque, so the first two layers hide the last two where they meet (3.3, rule 2). The plot draws its own grid in the SVG at the model's ticks, so its sheet has no CSS grid. |
| `--calc-sprocket`     | `radial-gradient(circle, var(--calc-bench) 3px, T 3.5px)` at a 16px pitch in a 14px strip                                                                                                                                                                                                                                                                      | the tape's tractor-feed margin at its inline-start edge, with a `--calc-rule` dashed line beside it                                                                                                                                                                                                                                                                                                                                                                             |
| `--calc-marks`        | four 12px L-shapes, 1px `--calc-edge`, inset 6px (drawn by `Paper`, section 5.6)                                                                                                                                                                                                                                                                               | registration marks at a sheet's corners                                                                                                                                                                                                                                                                                                                                                                                                                                         |

A sheet's boundary is its 1px `--calc-edge` border (6.13 / 5.41 on the sheet side, 5.65 / 5.88 on the bench side);
`--calc-lift` is depth, never the boundary.

---

## 4. Type

### 4.1 Families (two counted, plus the reader's own face)

| Family                 | Package                                                                           | Weights / axes                       | Sets                                                                                                                                                                                                |
| ---------------------- | --------------------------------------------------------------------------------- | ------------------------------------ | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| **Geist Mono**         | `@fontsource-variable/geist-mono` 5.3.0, vendored                                 | `wght` axis; 300, 400, 500, 600 used | the instrument: the expression, the answer, key legends, labels, chips, tape indices, the ledger, tick labels, the reticle readout, function fields, the notebook editor and results, the brand     |
| **STIX Two Math**      | `upstream/stix-two-math` 5.3.1, vendored (the Deeplink file, OpenType MATH table) | 400                                  | the typeset echo of the expression, the exact form when it can be typeset, the plot's axis letters _x_ and _y_, the `y =` of a function row (italic letters are the math italic code points, below) |
| the reader's main face | `var(--site-font-body)` (DM Sans by default, or the reader's choice)              | as the site                          | sentences: the reasoning tape's text, steps, notes, hints, empty states, dialogs, saved graph titles                                                                                                |

Why: a monospaced face is the instrument (every figure the same width, so an answer that changes does not jitter, and
columns of the ledger and notebook align without `tabular-nums`). Geist Mono was chosen over JetBrains Mono and IBM Plex
Mono on a rendered specimen: its zero is slashed by default (Plex and JetBrains dot theirs, which at 12px reads as `8`),
its light weight holds at 64px for the answer, and its Latin file is 23,128 bytes against JetBrains Mono's 40,404. The
Plex pairing was set aside because only Plex Mono 400 and 600 are vendored. Geist with Geist Mono was set aside because
it is the pairing of two of the references. STIX Two Math is the one vendored face with a MATH table, so MathML
radicals, fraction bars and superscripts are drawn by the font's own metrics. Sentences stay in the reader's face, so a
reader's font choice still reaches everything they read.

Only STIX Two Math 400 upright is vendored, so no letter in the unit is set by `font-style: italic` (that would be a
synthetic oblique). The plot's axis letters are the code points U+1D465 and U+1D466 (mathematical italic small x and y)
in an SVG `<text>` set in `--calc-font-math`, and a function row's prefix is `<math><mi>y</mi><mo>=</mo></math>`, whose
single-letter `mi` maps to U+1D466. Both code points are inside the vendored file's `unicode-range` (`U+1D400-1D467`),
so they are the font's own italic glyphs.

What moves onto the calculator's faces in the build, so no other face shows: the saved-graph functions line
(`rmhcalc-saved__fns t-meta`, which set DM Mono or the reader's mono face) becomes `--calc-type-data` in
`--calc-font-mono` (chunk 3); the saved-graphs heading (`t-label`) becomes `--calc-type-label` (chunk 3); the Notebook's
`font-mono text-sm leading-6` grid becomes `--calc-type-data` at a 1.5rem line (chunk 3).
`SkeletonText variant="t-meta"` in the saved list sets a skeleton's size, not a face, and stays. `NotebookFallback`
draws no text.

**Readable font.** The site's accessibility setting `html.readable-font` (`app/globals/comfort-suite.css`) swaps
`--site-font-body` and `--site-font-reading`, so the tape's prose, steps, notes and hints follow it already. Labels are
the instrument's only small mono text that is read as words, so `base.css` adds
`html.readable-font .rmhcalc { --calc-font-label: var(--site-font-body); }` and drops their uppercase and tracking, as
under `:lang(ar)`. Figures stay in Geist Mono under the setting (the expression, the answer, key legends, the ledger,
tick labels, the reticle readout, the Notebook editor and results): fixed advances are what keep an answer from
jittering and the Notebook's columns aligned, and the setting's own rule leaves `--site-font-mono` alone for the same
reason.

Widths: none. No `font-stretch` and no `wdth` anywhere in the unit.

Type ratchet: the unit counts 2 families (`Geist Mono`, `STIX Two Math`) and 0 widths, under the cap of 3 and 3. The
literal `ui-monospace, SFMono-Regular, Menlo, monospace` stack (counted today as `SFMono-Regular`) is replaced by
`var(--calc-font-mono)` in chunk 1. `var(--site-font-body)` is not counted (it is not a `--font-*` variable), and
`var(--calc-font-*)` uses are not counted again (the gate counts the stacks where the custom properties are defined).

### 4.2 Loading

- **CSS file.** A new group in `scripts/gen-self-hosted-fonts.ts` writes `app/fonts/rmhcalculator.css`, loaded only by
  `app/routes/rmhcalculator.tsx`:

  ```ts
  {
    out: 'app/fonts/rmhcalculator.css',
    usedBy: 'app/routes/rmhcalculator.tsx (Geist Mono for the instrument, STIX Two Math for the typeset echo; the Geist Mono Latin file is preloaded)',
    sources: [
      { pkg: '@fontsource-variable/geist-mono', css: ['wght.css'], family: 'Geist Mono', display: 'swap' },
      { pkg: 'upstream/stix-two-math', css: ['400.css'], family: 'STIX Two Math', display: 'swap' },
    ],
    fallback: {
      family: 'Geist Mono Fallback',
      local: ['Courier New', 'Liberation Mono', 'Cousine'],
      sizeAdjust: '99.98%',
      ascent: '100.52%',
      descent: '29.50%',
      lineGap: '0.00%',
    },
  }
  ```

  Geist Mono keeps Fontsource's subsets by `unicode-range` (no `latinOnly`), so a Latin-extended, Cyrillic or Vietnamese
  reader gets Geist Mono for translated labels; each subset downloads only when a glyph in it is used.

- **font-display.** `swap` for both, as design.md section 3 asks.
- **Metric-matched fallback.** `Geist Mono Fallback` above, measured on 2026-12-09 with the measurement in
  `scripts/gen-font-metrics.ts` against Liberation Mono (the metric clone of Courier New): Geist Mono upem 1000, ascent
  1005, descent -295, advance 600; Liberation Mono upem 2048, ascent 1705, descent -615, advance 1229. Chunk 1 adds a
  `geist-mono` entry to that script's `REAL_FONTS` with a mono `local()` list (`Courier New`, `Liberation Mono`,
  `Cousine`, all metric-compatible), so the numbers are reproducible. Stacks:
  `--calc-font-mono: 'Geist Mono', 'Geist Mono Fallback', ui-monospace, monospace;` and
  `--calc-font-label: var(--calc-font-mono);` (the body face under `html.readable-font`, 4.1).
- **STIX Two Math has no metric fallback, on purpose.** MathML layout is driven by the MATH table of whichever math face
  renders it, so size and ascent overrides on a text face cannot match it. Instead the echo line reserves its block size
  (`min-block-size: 1.9em`) whether or not anything is typeset, so the swap cannot move the page. Stack:
  `--calc-font-math: 'STIX Two Math', math;`
- **Preload.** The route preloads the Geist Mono Latin file only (23,128 bytes), in `head().links`, with the pattern of
  `app/routes/rmh-capital.tsx`:
  `import geistMonoLatin from '@/app/fonts/vendor/@fontsource-variable/geist-mono/files/geist-mono-latin-wght-normal.woff2?url'`
  and `preloadFont(geistMonoLatin)`. STIX Two Math (86,604 bytes) is not preloaded: it is fetched the first time an echo
  is typeset, and the reserved line absorbs the swap.
- **CREDITS.** `app/fonts/CREDITS.md` gains a section "RMH Calculator (the plotting bench, `/rmhcalculator`)" with two
  rows in the existing table shape: Geist Mono (`@fontsource-variable/geist-mono`, 5.3.0, OFL-1.1, The Geist Project
  Authors, licence text in `LICENSE` beside the files; used by `app/fonts/rmhcalculator.css`; subsets by
  `unicode-range`, Latin preloaded; taken 2026-12-09; note: vendored earlier as a reader choice face, licence read for
  this row) and STIX Two Math (the same files and record as the Deeplink row; used here for the typeset echo; not
  preloaded).

### 4.3 Scale

Named steps on `.rmhcalc` in `styles/base.css`, read by the calculator's stylesheets (never typed into a class string;
`local/no-arbitrary-type-size`). Kit controls inside the calculator (Button, Input, Select, dialogs) keep the kit's own
type.

| Step                 | Size / line                                                              | Face, weight, tracking                      | Use                                                                                 |
| -------------------- | ------------------------------------------------------------------------ | ------------------------------------------- | ----------------------------------------------------------------------------------- |
| `--calc-type-answer` | `clamp(1.375rem, calc(100cqi / (var(--answer-len) * 0.6)), 4rem)` / 1.05 | mono 300, 0                                 | the answer: sized from its slot so it fills one line, then wraps at the floor       |
| `--calc-type-expr`   | `clamp(1.25rem, 1.1rem + 0.6vw, 1.625rem)` / 1.35                        | mono 400, 0                                 | the expression field (now quieter than the answer)                                  |
| `--calc-type-math`   | `1.15em` of the expression / 1.4                                         | STIX 400                                    | the typeset echo                                                                    |
| `--calc-type-key`    | `1.125rem` / 1                                                           | mono 500                                    | digit and operator legends                                                          |
| `--calc-type-key-fn` | `0.9375rem` / 1                                                          | mono 500; superscripts 0.68em raised 0.45em | function legends (`sin`, `sin` with a superscript `−1`, `x` with a superscript `y`) |
| `--calc-type-label`  | `0.6875rem` / 1.2                                                        | `--calc-font-label` 500, uppercase, +0.08em | labels and chips: RAD, DEG, LIVE, DONE, WINDOW, tape indices, the tear-line label   |
| `--calc-type-data`   | `0.8125rem` / 1.45                                                       | mono 400                                    | the ledger, tick labels, the reticle readout, notebook results, the window readout  |
| `--calc-type-prose`  | `0.9375rem` / 1.55                                                       | reader's face 400                           | tape text, steps, notes (up from 13px muted on a scroller)                          |
| `--calc-type-brand`  | `0.9375rem` / 1                                                          | mono 500, -0.01em                           | "RMHCalculator" in the rail                                                         |

**How the answer is sized.** Geist Mono's advance is 600 units of 1000, so a line of _n_ characters is `0.6n` em wide.
The value's wrapper is a size container (`container-type: inline-size`), the component sets `--answer-len` to the
value's length (with the `= ` before it, inside the same box), and the font size is the one that makes the value fill
the line, between 22px and 64px. At 1280 the slot is about 640px wide after the Copy button, so values up to 16
characters set at 64px and up to 48 characters on one line; on a 390 phone the slot is about 290px, so up to 7
characters set at 64px and up to 21 on one line. A longer value sets at the 22px floor and wraps with
`overflow-wrap: anywhere` (the only case where a result can add a line to the sheet). The `-0.02em` tracking of the
first draft is dropped: it would break the `0.6n` sum. `--calc-type-answer-long` is gone.

Arabic and other scripts: `--calc-type-label` drops its uppercase and its tracking under `:lang(ar)` (tracking breaks
Arabic joining; Arabic has no case). Geist Mono has no Arabic, so translated Arabic labels fall to the system Arabic
face at the same size; the figures beside them stay in Geist Mono because they sit in LTR islands (5.7).

Superscripts in key legends are real elements (`<sup>` with `−1` written with U+2212, which Geist Mono's Latin subset
carries), not the Unicode superscript letters `⁻` and `ʸ`, which no Geist Mono subset carries and which fell back to
another face at a smaller size in the old keypad.

---

## 5. Layout

Breakpoints: phone below 640px, tablet 640 to 1023px, desktop 1024px and up. Shots are taken at 390 and 1280. Everything
uses logical properties (`padding-inline`, `margin-block`, `inset-inline-start`, `border-inline-start`,
`text-align: start`). The document scrolls (Safari's bars collapse); nothing is `position: fixed` and nothing sticks
flush to the top or bottom edge. The frame is `max-inline-size: 76rem`, centred, padded by `clamp(0.75rem, 2vw, 2rem)`
plus `var(--safe-*)` on each side, on `--calc-bench`.

### 5.1 Shell (every tab)

DOM order: the skip link, the rail, one `<main id="main-content">` holding three `role="tabpanel"` panels.

- **Skip link.** `components/shell/SkipLink.tsx` as it is (it targets `#main-content` with `common:skipToContent`), the
  first focusable element. Today the calculator has none. Its `.site-skip` rule lives in
  `components/shell/site-shell.css`, which only `SiteShell` imports. On the dev server a hard load of `/rmhcalculator`
  has the rule (checked 2026-12-09), but the dev server loads modules that a production build splits, so chunk 1 checks
  a hard load of the built app (`pnpm build`, then the preview server). If the rule is missing there, chunk 1 moves the
  two `.site-skip` rules into `app/globals/base-interaction.css`, the sheet every tier loads, beside the focus ring.
- **Rail.** At 1280: one row, 56px. Start: the mark (a 20px inline SVG, a square of graph paper with a parabola on it,
  `aria-hidden`, credited in `components/rmhcalculator/CREDITS.md` as the project's own work, SR4) and `<h1>`
  "RMHCalculator" in `--calc-type-brand`. Then the kit `<Tabs>` (Scientific, Graphing, Notebook;
  `idBase="rmhcalc-mode"`) at their content width, so the tabs sit in the rail beside the name. The site tier has no
  equal-width mode and no sheet (both are app-tier only), so no `sheet` prop is passed. End: Builds, a kit
  `Button variant="ghost"` with an `ArrowLeft` glyph (mirrored in RTL) and the existing `back-to-builds` label. Below
  640px: still one row, 44px: the mark; the `<h1>` kept for readers and visually hidden (`sr-only`); the tabs at their
  content width (about 236px in English; a longer translation scrolls inside the strip, as the kit does); Builds as a
  kit `IconButton` with the same label as its name and tooltip (44px). 44px before content, against 130px today.
- **Panels.** Scientific renders at load. Graphing and the Notebook mount the first time their tab is opened (Graphing
  as a plain conditional mount, since its first paint is the empty form; the Notebook in `ArrivalSuspense` with
  `NotebookFallback`, as today), so a visit that never opens Graphing never fetches the saved graphs. Once mounted, a
  panel stays mounted and is toggled with `hidden`, so the expression, answer, history, function rows, plot and an
  in-flight run survive a tab change (the old unmount dropped them and left the stream running against the rate limit).
  While a panel is hidden its `LiveMark` clock is paused (`useElapsed` takes `paused`), and a graph that lands there is
  drawn when the panel is next shown (6.6). Each calculator aborts its own run in its unmount cleanup
  (`abortRef.current?.abort()` returned from an effect in `ScientificCalculator` and `GraphingCalculator`), which covers
  the whole app unmounting and a graph-link remount alike.
- **Model choice** is no longer in the rail. It is a `ChoiceGroup` where a run starts: in the readout sheet's top strip
  in Scientific (5.2) and directly above Plot in Graphing (5.4), both bound to one state in `RmhCalculatorApp` through a
  small context, so the two copies agree and the Notebook shows none.
- **Graph link.** As today it opens Graphing with the form filled and never plots. Because the panel stays mounted, a
  new link remounts Graphing by `key` so the form is filled afresh; the remount's unmount cleanup aborts any plot in
  flight.

### 5.2 Scientific

**1280.** Two columns: `minmax(0, 1fr) minmax(22rem, 26rem)` with a 1.5rem gap.

- Left column, top: the **readout sheet** (`Paper`, grid on, marks on). Its rows, in order, each of a fixed block size
  unless said:
  - the top strip (32px; 44px under a coarse pointer): the angle choice (RAD, DEG) and the model choice (Reasoner,
    Chat), two `ChoiceGroup`s (5.6) at the inline start, the model's hint as that group's description (read, not
    painted: the strip is one line, and the tape says the same in a sentence; Graphing does the same); at the inline end
    the model tag and the seconds of the shown answer ("REASONER 12.4 S", `--calc-type-label`, ink-2), empty until a
    result;
  - the expression field: the kit `Textarea` with `rows={1}` and the unit's own growth rule (`field-sizing: content` in
    `styles/scientific.css`, kept from today with its `@supports not (field-sizing: content)` JS fallback; the kit's
    `autosize` is not used, because its `textarea-autosize` class has no stylesheet rule on this branch), up to five
    lines, then it scrolls (`max-block-size: calc(1.35em * 5)`). It is transparent over the grid. Its boundary is a 1px
    `--calc-edge` writing line along its block end (6.13 against the sheet), the kit's other three borders set to 0.
    `--calc-type-expr`. Its focus ring is the kit's 2px ink outline (15.23 or more on the sheet). This row grows as the
    reader types more lines, and only then;
  - the typeset echo (`MathEcho`, 5.6), `--calc-type-math`, ink-2, in a line of one fixed block size (`2.2em` at
    `--calc-type-expr`, 64px; 40px on a phone with `math-style: compact`), empty or holding a built-up fraction, so
    typing a fraction never moves the keypad (a deeper nest is clipped: the field holds the text);
  - a perforated rule (a `--calc-rule` dashed line, 1px);
  - the answer line (`<output>` with the label "Answer"), one line of the answer's top size: `= ` then the value in
    `--calc-type-answer` (container-fit, 4.3), ink, selectable, in `<bdi dir="ltr">`, with a kit `IconButton` "Copy
    answer" at the inline end;
  - the meta line (1.5rem): at the inline start EXACT and the exact form (STIX if `typeset` can set it, else mono,
    `--calc-type-data`); at the inline end a kit ghost `Button` "Show steps" or "Hide steps" (`aria-expanded`,
    `aria-controls`) when the result has steps. Before the first result it is empty and keeps its block size;
  - the steps, only while opened: an `<ol>` of up to eight in `--calc-type-prose`, each `dir="auto"`, its number shown
    as visible text in `--calc-type-label`. Closed by default, and closed again when a new result lands (6.5), so a
    result never moves the keypad; opening them is the reader's act, the one time the keypad moves down.
- Left column, below the sheet: the **keypad** (5.3) as one 7 by 5 block, keys 56px tall, 8px gaps.
- Right column: the **tape** (5.5, column variant), `position: sticky` at `inset-block-start: 1rem` with
  `max-block-size: calc(100dvh - 2rem)`, holding the reasoning above a tear line and the **ledger** (history) below it,
  each its own scroller with `overscroll-behavior: contain`.
- **It fits 1280 by 800 with a result.** Frame padding 26, rail 56, gap 24, sheet 304 (padding 40, strip 32, field 44
  for one line, echo 64, rule 17, answer 67, meta 24, gaps 16), gap 24, keypad 312, padding 26: 772px. The steps are
  closed and the answer fits its line, so a result changes no row's size.

**390.** One column, in this order: the readout sheet, the keypad (the function block, then the main block), the tape
strip (5.5), the ledger. The angle and model choices are in the sheet's top strip, so everything a run needs is above
the keypad.

The sheet's rows on a phone: the top strip (44px, the two choice groups; the model tag moves to the ledger row), the
field (one line, 44px, a touch target), the echo (40px, fixed, with `math-style: compact`), the rule, the answer line
(44px: the value fits it by 4.3, and the Copy button is 44px), the meta line (1.5rem). In the Empty state the answer
line holds "Try" and the four example chips in one row (the kit `HorizontalScroller`, chips 44px), so the line is 44px
in every state. While a run waits or streams, the answer line shows `LiveMark` and the meta line shows a ticker: the
last line of the newest tape row, `--calc-type-prose` in ink-2, `aria-hidden` (the tape is the record), in a one-line
box whose content is aligned to its block end, so the newest wrapped line is the one in view.

**The phone budget (390 by 664, Safari's bars out).** Padding 12, rail 44, gap 8, sheet 222 (padding 8, strip 44, field
44, echo 40, rule 9, answer 44, meta 24, gaps 9), gap 8, function block 94 (two rows of 44 and a 6px gap, 5.3), gap 6,
main block 264 (five rows of 48 and 6px gaps): 658px, measured. The field, the answer line and the whole keypad, `=`
included, are on screen in every state of a one-line expression, with 6px to spare, and no keystroke moves a key. A
second line in the field, or opened steps, scroll the document, as the reader expects.

**Tablet.** One column; the two key blocks sit side by side as the 7 by 5 block from 720px up; the tape strip and the
ledger under the keypad, as on a phone.

**States.**

| State                                                     | Readout sheet                                                                                                                                                                                                                                                                                                                                                                                                                     | Tape                                                                                                                                                                                                                                                                                                                                           |
| --------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Empty                                                     | Placeholder "Enter an expression..." (existing key; ink-2 through the kit remap, 9.76 at a major line); the answer line shows "Try" (`--calc-type-label`, ink-2) and four example chips (kit `Button size="sm" variant="default"`, 44px under coarse pointers; worded examples `dir="auto"`, maths examples in `<bdi dir="ltr">`), in one row that scrolls below 640px. A chip fills the field and focuses it; it never computes. | The model's hint as a sentence (Reasoner: "Reasoner writes out its working as it computes." Chat: "Chat shows no reasoning. Its answer arrives in one piece."). The ledger shows "Your calculations will appear here." (existing `history-empty`, prose, ink-2): at 1280 under the tear line, on a phone as the first line of the ledger tape. |
| Typing                                                    | The field grows by lines; the echo typesets what it can parse, else stays empty.                                                                                                                                                                                                                                                                                                                                                  | unchanged                                                                                                                                                                                                                                                                                                                                      |
| Waiting                                                   | The answer line shows `= ` and `LiveMark` (three dots, "Working", elapsed seconds); the previous answer, if any, has left (6.5). Below 640px the ticker is empty until a row arrives.                                                                                                                                                                                                                                             | Chip "Working"; for Reasoner the tape waits for its first row; for Chat it shows the Chat sentence and the dots.                                                                                                                                                                                                                               |
| Streaming                                                 | As Waiting, with "Live"; below 640px the ticker shows the newest line.                                                                                                                                                                                                                                                                                                                                                            | Rows land as paragraphs arrive; the caret writes at the end of the newest row; the chip says "Live".                                                                                                                                                                                                                                           |
| Result                                                    | The answer wipes in, then the exact form lands on the meta line with "Show steps"; the top strip's model tag and seconds fill. Copy answer: its glyph changes to Check and its name to "Copied" for 2s, and the toast "Copied to clipboard" shows.                                                                                                                                                                                | The caret stops; the last row stays; the chip says "Done" with the final seconds; the ledger gains the row (it lands with the wash, 6.5).                                                                                                                                                                                                      |
| No answer (`result.error`)                                | The answer line shows the `CircleSlash` glyph and "No answer"; the model's sentence in ink on the meta line (it may wrap). No ledger row.                                                                                                                                                                                                                                                                                         | as Result                                                                                                                                                                                                                                                                                                                                      |
| Request error (401, 429, 400, 503, stream error, network) | The answer line shows the `CircleAlert` glyph in danger, "Not computed" and kit `Button` "Try again", which runs the same expression with the same model and angle; the server's sentence (or "Something went wrong.") in ink on the meta line, wrapping if it must; a 2px danger rule at the inline start of both lines.                                                                                                         | Chip "Stopped" (3.4) with the seconds when it stopped; the rows written so far stay.                                                                                                                                                                                                                                                           |

**Keyboard.** `Enter` computes, `Shift+Enter` is a newline (as today). `Escape` in the field clears it when it has text
and no composition is in progress (`event.isComposing` is false): the field's text is selected and
`document.execCommand('delete')` removes it, so the browser's undo (Ctrl+Z, Cmd+Z) brings it back; where that command
returns false, the value is set directly. The AC key clears the same way. Ledger rows are kit `ListRow`s whose
accessible name is their visible text (the expression, `= answer`, the model and the seconds; no `aria-label`, so the
name contains what a voice-control user reads off the screen); activating one fills the field and focuses it.

### 5.3 The keypad

- Keys are the new kit **`Keycap`** (`components/ui/keycap.tsx`, 5.9): a `<button>` with `data-slot="keycap"`, a legend
  (text or nodes, for superscripts), `tone` (`membrane`, `digit`, `op`, `signal`), an optional `span` of 2, and the
  pressed state.
- Tones: function keys `membrane` (bench fill, edge, ink legend; pressed `--calc-key-fn-press`); digits and the point
  `digit` (key fill, edge, skirt; pressed `--calc-key-press`); `%`, `÷`, `×`, `−`, `+` `op` (ink fill, inverse legend;
  pressed `--calc-key-op-press`, legend unchanged); AC and `⌫` `membrane` with weight 600; `=` `signal` (signal fill,
  signal-fg legend, signal-line edge; pressed `--calc-signal-press`), `0` spans two.
- Layout comes from a table in `components/rmhcalculator/keys.ts`, with one matrix per layout so the visual order and
  the arrow-key order are the same. From 720px: 3 by 5 functions beside 4 by 5 main
  (`sin cos tan / sin⁻¹ cos⁻¹ tan⁻¹ / ln log √ / xʸ π e / ( ) n!` then
  `AC ⌫ % ÷ / 7 8 9 × / 4 5 6 − / 1 2 3 + / 0 0 . =`). Below 720px: 6 by 2 functions with a second-function layer
  (`2nd sin cos tan ln log / √ xʸ ( ) π e`; with `2nd` on, `sin cos tan √` become `sin⁻¹ cos⁻¹ tan⁻¹ n!`) above the same
  main block, so all fifteen functions fit two rows. `2nd` is a toggle `Keycap` (`aria-pressed`, named "Second
  functions") that turns off after the next function key, as on a hand calculator; the four keys change their legends
  and their accessible names with it. Placement is by `grid-template-areas` per breakpoint.
- The keypad is `dir="ltr"` in every language: a keypad keeps its order in Arabic interfaces, and `n!` must not read
  `!n`.
- Each block is a `role="toolbar"` (the WAI-ARIA toolbar pattern; screen readers in browse mode pass arrow keys to it)
  with a translated label ("Functions", "Numbers and operators") and one tab stop: arrow keys move through the block's
  matrix, `Home` and `End` go to the row's ends. That is 2 tab stops where there were 34.
- Typing reaches the field from the keypad: a printable character typed while focus is on a key is inserted at the
  field's caret (and presses its matching key, 6.4), Backspace acts as `⌫`, and Enter or Space presses the focused key
  (the button's own behaviour). Focus stays on the key.
- Every key has a translated accessible name (section 7); digits are named by their legend.
- A pointer press keeps the caret in the field: `onMouseDown` prevents the default (that stops the focus move in every
  engine; preventing `pointerdown`'s default does not, in Safari and Firefox), the insert happens at the selection, and
  the caret is restored in a `useLayoutEffect` after the commit, which is the guarantee. This replaces the one-shot
  `requestAnimationFrame`, so the raf allowlist entry goes (section 9). A keyboard press keeps focus on the key.
- On a coarse pointer, the first on-screen key press sets the field's `inputMode` to `none` so the system keyboard
  closes and the keypad is usable; tapping the field itself sets it back to `text`.
- Sizes: from 720px every key is 56px tall (the two blocks share five rows), 8px gaps; below 720px function keys are
  44px and main keys 48px, 6px gaps. No key is under 44px.

### 5.4 Graphing

**1280.** Two columns: `minmax(20rem, 24rem) minmax(0, 1fr)`, 1.5rem gap.

- Left column (controls, then saved graphs):
  - function rows, up to four, each 44px: a pen sample (a 24 by 12 SVG of the series' colour and dash pattern with its
    index number), the prefix `<math><mi>y</mi><mo>=</mo></math>` (STIX, 4.1), the kit `Input` (`dir="ltr"`, Geist
    Mono), and a remove `IconButton` when there are two or more rows;
  - "Add function", a kit `Button variant="ghost"` with a `Plus` glyph (replaces the raw underlined button);
  - "Try" and the eight example chips as kit `Button size="sm"`, each in `<bdi dir="ltr">`, wrapping;
  - the domain: the kit `Checkbox` "Auto domain" and, when unticked, the x min and x max kit `Input`s (`dir="ltr"`);
  - the model choice (`ChoiceGroup`, Reasoner and Chat, with the model's hint as its description, read and not painted,
    as in Scientific: the tape under the plot says the same in a sentence), bound to the same state as the Scientific
    copy (5.1);
  - Plot, a kit `Button variant="primary"`, full width, with its loading state;
  - Copy link, a kit `Button variant="ghost"` (it works from the form, before any plot); after a copy its glyph is a
    Check and its label "Copied" for 2s (existing `calc-graphs` keys), with the toast "Link copied";
  - the saved graphs section (5.4, states).
- Right column: the **plot sheet** (`Paper`, marks on, no CSS grid) with a top strip (WINDOW and the model's window, "x
  −6 to 6, y −2 to 40", in `--calc-type-data`, ink-2; the run chip at the inline end), the plot
  (`block-size: clamp(18rem, 58cqi, 34rem)` from a `container-type: inline-size` wrapper, so no `aspect-ratio` sits
  beside a clamp), the legend (index, dash sample, the function typeset by `MathEcho` or in mono), "Show points"
  (below), and a footer with Save graph (kit `Button`), which exists only once there is a plot. Under the sheet: the
  notes in `--calc-type-prose` and the tape strip (5.5).

**390.** One column, in DOM order: function rows, Add function, the example chips in the kit `HorizontalScroller`, the
domain as a disclosure (a kit ghost Button "Domain" showing "Auto" or "−10 to 10", opening the checkbox and fields), the
model choice, Plot, the plot sheet, the tape strip, the notes, Copy link, saved graphs. The model choice and Plot are
together above the sheet, and the plot sits directly under Plot. Pressing Plot scrolls the sheet into view with
`scrollIntoView({ block: 'nearest' })` (`behavior: 'auto'` under Still) when it is off screen, so a phone always sees
the change it asked for.

**The plot** (`GraphPlot`, with `PlotReticle` and `lib/rmhcalculator/plot-geometry.ts`):

- A `ResizeObserver` sets the `viewBox` to the plot's real pixel size, so tick labels are a true 13px
  (`--calc-type-data`) at every width (the old fixed 660 by 440 box made them 6px on a phone).
- The paper is `--calc-sheet`. Minor grid lines at five divisions between the model's ticks (`--calc-grid-minor`) are
  drawn first, then major lines at the ticks (`--calc-grid-major`), both opaque, so a crossing is one tone (3.3, rule
  2). Axes in `--calc-axis` at 1.5px, drawn only when 0 is inside the view (as today); when it is not, there is no axis
  and the tick labels along the sheet's edges give the position. The axis letters are U+1D465 and U+1D466 in STIX at the
  axes' positive ends (4.1). Tick labels in Geist Mono, ink-2, negatives with U+2212.
- Series in pens 1 to 4 at 2px with dash patterns solid, `8 5`, `2 4`, `10 4 2 4`, and an index tag at each series' last
  finite point in the view, nudged apart by a minimum of 14px (pure function in `plot-geometry.ts`). Every series and
  its pen head are clipped to the plot rectangle (`clipPath` with a `useId()` id, as today).
- The path builder is unchanged in meaning: one run per stretch of finite y, the pen lifted at every `null`. Each run is
  one visible `<path>` in user units, with no `pathLength`, so its `stroke-dasharray` keeps its pixel pattern. Only the
  run's copy inside the draw mask carries `pathLength="1"` (6.6). A component test,
  `components/rmhcalculator/__tests__/graph-plot.test.tsx` (chunk 3, `renderToStaticMarkup` of a four-series plot with a
  break, as `group-conversions.test.tsx` renders), asserts that no visible path has `pathLength`, that series 2 to 4
  keep their dash arrays, and that only the mask copies carry `pathLength="1"`.
- The SVG root is `direction="ltr"` with `unicode-bidi: isolate`, so `-6` never renders `6-` in Arabic. The SVG is
  `aria-hidden`; its wrapper carries the name.
- **Reticle.** A pointer over the plot shows a hairline at the pointer's x, a ring on the nearest returned point
  (nearest x, then nearest y among the series), and a readout ("y1 at x 1.25, y 1.5625") joined to the ring by a leader,
  at most 268px wide, flipping to the pointer's other side within 268px of the edge. It reads only points the model
  returned; nothing is interpolated. Transforms are written in the `pointermove` handler (pointer events are
  frame-aligned; no `requestAnimationFrame`). A fine pointer hides it on `pointerleave`. On touch the plot has
  `touch-action: pan-y`, so a vertical swipe scrolls the page and a horizontal drag moves the reticle; it stays at the
  last point when the finger lifts and hides on a tap outside the plot.
- **Keyboard.** The plot's wrapper is focusable (`tabIndex=0`), `role="application"` with `aria-roledescription="graph"`
  (translated), named "Graph of {{fns}}" as today and described by "Arrow keys step through the points. Page Up and Page
  Down jump further." The application role is what makes screen readers in browse mode pass the arrow keys through. Left
  and Right step to the previous and next returned point, Up and Down change series, Page Up and Page Down move a tenth
  of the series' points, Home and End go to the first and last point. A polite live region announces the reading,
  debounced by 150ms. The reticle shows at the focused point.
- **Points** (`PointsTable.tsx`). Under the legend, a kit ghost `Button` "Show points" or "Hide points"
  (`aria-expanded`) opens a table (caption "Points"; one row per returned x; columns x and y1 to y4 in Geist Mono,
  `--calc-type-data`; a lifted pen is an empty cell) in a scroller of at most 20rem. It is the equivalent of the reticle
  for anyone who cannot point or step, and for anyone who wants the numbers.

**States.**

| State                       | Plot sheet                                                                                                                                                                                                                                                                                                                         |
| --------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Empty                       | The paper, the marks and a parked pen at the centre (a small crosshair in `--calc-edge`), with "Enter a function and press Plot." (existing key) in prose.                                                                                                                                                                         |
| Graph link, waiting         | The functions typeset as a list (`MathEcho`, read by its plain-text twin, 5.6) and "This graph was shared with you. Press Plot to draw it."                                                                                                                                                                                        |
| Plotting, first plot        | The chip says "Working" with elapsed seconds; pulses travel along the parked pen's guides. The controls stay usable except Plot, which shows its loading state.                                                                                                                                                                    |
| Plotting over a plot        | The previous curves stay at full strength (dimming them took every pen under 3:1 for as long as a run takes, 45s or more). The window strip reads "Previous plot" before the old window, the chip says "Working" with the seconds, and the pulse travels along the previous curves.                                                |
| Result                      | Marks, grid and axes draw, then each series is drawn by the pen (6.6); the window readout fills; Save graph appears. If the Graphing panel is hidden when the graph lands, the draw starts when it is next shown.                                                                                                                  |
| Opening a saved graph       | The stored result is drawn by the pen as a new result is (it is what the model returned), with the window readout and the legend; under Still it is drawn at once.                                                                                                                                                                 |
| Request error               | `CircleAlert` in danger, "Not computed", the sentence in ink, Try again (plots the same request). Chip "Stopped".                                                                                                                                                                                                                  |
| Bad domain                  | Not a plot state: nothing is sent and the sheet is unchanged. Both domain fields get `aria-invalid` (the kit draws a danger border), the existing sentence "Enter a valid domain (min < max)." sits under them with `CircleAlert`, joined by `aria-describedby`, and focus moves to x min. No Try again: the fix is in the fields. |
| Saved graph needs a re-plot | The existing notice and its Plot again button, inside the sheet.                                                                                                                                                                                                                                                                   |
| Saved list loading          | Two kit `Skeleton` rows.                                                                                                                                                                                                                                                                                                           |
| Saved list error            | The kit `Notice` with "Could not load your saved graphs." and Try again.                                                                                                                                                                                                                                                           |
| Saved list empty            | The existing sentence.                                                                                                                                                                                                                                                                                                             |
| Saved list                  | Kit `ListRow`s on rules: a square at the start (filled for the open graph, hollow otherwise), the title (prose), the functions (mono, `<bdi dir="ltr">`), Rename and Delete `IconButton`s. Dialogs are the kit prompt and confirm, unchanged.                                                                                      |

### 5.5 The tape (`ReasoningStream`)

- A strip of `--calc-tape` with `--calc-lift`, square corners, the sprocket margin at its inline start (14px), and two
  variants: `column` (Scientific from 1024px: full height beside the sheet) and `strip` (Scientific below 1024px, under
  the keypad; Graphing at every width, under the plot sheet).
- The strip's block size is fixed until it is opened: its 44px header, two lines of `--calc-type-prose` and its padding,
  `calc(2.75rem + 2 * 1.55 * 0.9375rem + 1rem)`, about 106px at 390. Opened, it grows to `max-block-size: 50dvh` and
  scrolls inside.
- Header row: the label "Reasoning" (`--calc-type-label`), the run chip (`LiveMark`) with its seconds, and in the strip
  variant a chevron kit `IconButton` named "Show reasoning" or "Hide reasoning" (the name is also its tooltip;
  `aria-expanded`, `aria-controls`), 44px. The model choice is not here (5.1). The old raw toggle goes.
- Rows: the reasoning is split into paragraphs at blank lines; the rows are an `<ol>`, each paragraph an `<li>` with its
  index (`01`, `02`, in `--calc-type-label`, ink-2, `aria-hidden` because the list already gives the position) in a 3ch
  column and its text in `--calc-type-prose`, ink, `dir="auto"`. A row has no `aria-label`: its text is its content. The
  newest row's text ends in the caret (a 0.55em by 1.1em block in `--calc-signal-line`) while it streams.
- **The ledger slot.** `ReasoningStream` takes `ledger?: ReactNode`. In the column variant it is drawn below the
  reasoning after a tear line (a dashed `--calc-rule` with the label HISTORY, the existing `history` key), in its own
  scroller. Chunk 2 passes `HistoryLedger` into it; on a phone `HistoryLedger` renders as its own tape below the strip.
  Ledger rows: the expression (`--calc-type-data`, ink-2, `<bdi dir="ltr">`), `= answer` (Geist Mono 500, ink,
  `<bdi dir="ltr">`) and the model tag with its seconds (`--calc-type-label`, ink-2: 10.43 / 7.65 under the wash's first
  frame). A row's accessible name is that visible text (5.2). With no history the ledger shows "Your calculations will
  appear here."
- **Run state.** The props are `text`, `active`, and the optional `runState`, `startedAt`, `variant` and `ledger`. When
  `runState` is absent it is derived: `active` without text is `working`, `active` with text is `live`, text without
  `active` is `done`, neither is `idle`. So the tape shows correctly with the callers' two props alone; `stopped` needs
  the caller's `runState`, which chunk 1 passes.
- Keeps `useStickToBottom`: no scroll writes per delta, and a reader who scrolled up is not pulled down.
- **What a screen reader hears.** The tape is not a live region (a token stream would flood a screen reader). Each panel
  has one visually hidden polite status region of its own that says "Working" when a run starts and "Done" or "Stopped"
  when it ends; it never says "Live" and never the seconds. Every visible `LiveMark` is `aria-hidden`, because its word
  repeats that region and its seconds and dots tick. The answer's `<output>` (implicitly a status region) holds only the
  answer, "No answer" or "Not computed" with the sentence, so it announces once per result; while a run waits its
  visible content is the `aria-hidden` `LiveMark`, so it says nothing.

### 5.6 Shared parts (chunk 1)

- **`ChoiceGroup`**, a new kit primitive (`components/ui/choice-group.tsx`, `data-slot="choice-group"`): a
  `role="radiogroup"` of kit `Button`s with `role="radio"` and `aria-checked`, one tab stop, arrows and `Home`/`End`
  move and choose (the radio pattern). Options are equal width (`grid-auto-columns: 1fr`) on a track with an edge; the
  chosen option is a thumb moved by `translateX(calc(var(--choice-index) * 100%))` (negated under `:dir(rtl)`), with
  weight 600 and a check glyph. 44px tall under a coarse pointer, 32px on a fine one with a 44px hit area on `::before`.
  Its colours come from `--choice-*` custom properties whose defaults hold 3:1 on any site ground (track `--site-bg`,
  edge `color-mix(in oklab, var(--site-text) 60%, var(--site-bg))`, thumb `--site-text`, thumb ink `--site-bg`); the
  calculator sets them from its scheme (bench, edge, `--calc-key-op`, `--calc-key-op-fg`). It goes in the kit because
  design.md section 1 asks a design that needs a control the kit lacks to add it there. It is not a `<Tabs>`: these are
  values sent with the request (radio semantics), not views, which `components/ui/__tests__/group-conversions.test.tsx`
  already sanctions as Buttons in a labelled group; the view switch stays on `<Tabs>`. Its own test,
  `components/ui/__tests__/choice-group.test.tsx` (one radiogroup, one checked, arrows and Home and End choose, the
  thumb index), and a line in `docs/design-language.md` section 5 come with it. Both calculator choices use it, and
  `ModelToggle` becomes a `ChoiceGroup` that keeps its markup contract (one `radiogroup`, two `radio`, one checked).
- **`Paper`** (`Paper.tsx`): the sheet surface (a `<section>` or `<div>` with `rmhcalc-paper`, `data-grid`,
  `data-marks`), drawing the four corner marks as one `aria-hidden` SVG. The calculator's one boxed surface, built once.
- **`LiveMark`** (`LiveMark.tsx`, with `useElapsed`): the run chip. States `idle` (renders nothing), `working`, `live`,
  `done`, `stopped` (3.4); elapsed seconds from `performance.now()` at the run's start, shown to one decimal, updated
  every 100ms while running (every 1000ms under Still), paused while the document is hidden and while its panel is
  hidden (`useElapsed(startedAt, { paused })`). The whole chip is `aria-hidden` (5.5).
- **`MathEcho`** (`MathEcho.tsx`) with **`lib/rmhcalculator/typeset.ts`**: a pure parser from the expression grammar the
  keypad produces (numbers, names, `+ − * / ^ ! %`, `sin cos tan asin acos atan ln log sqrt abs`, `pi`, `e`, brackets)
  to a MathML Core tree (`mrow`, `mi`, `mn`, `mo`, `mfrac` when both sides of `/` are single groups, `msup`, `msqrt`),
  declared through `components/deeplink/mathml.d.ts`. It never evaluates, simplifies or reorders: it is a
  syntax-to-markup transform, and on any doubt (words, unbalanced brackets, more than 200 characters) it returns nothing
  and the line stays empty. `<math dir="ltr">`. A `decorative` prop decides what a screen reader gets: `true` only for
  the echo under the field, which is `aria-hidden` because the field holds the same text; everywhere else (the exact
  form, the plot legend, the graph-link list) the `<math>` is `aria-hidden` and a visually hidden (`sr-only`) plain-text
  twin carries the source string, because MathML support differs from reader to reader. Tested by
  `lib/rmhcalculator/__tests__/typeset.product.test.ts`.
- **`useOnScreen`** (`useOnScreen.ts`): an `IntersectionObserver` boolean that follows the element in and out (unlike
  `hooks/useNearViewport`, which latches true). It sets `data-offscreen` on a looping element's host so its animation
  pauses.
- **`NotebookFallback`** moves out of `RmhCalculatorApp.tsx` into its own file so chunk 3 owns its look.

### 5.7 Right to left

The shell mirrors (rail, tabs, columns, the tape's sprocket margin moves to the right). Maths does not: the expression
field is `dir="auto"` (a worded question in Arabic goes right to left, an expression left to right), the echo is
`<math dir="ltr">`, the answer and exact form are in `<bdi dir="ltr">` so `= 9` never becomes `9 =`, function and domain
inputs are `dir="ltr"`, the keypad is `dir="ltr"`, the plot SVG is `direction="ltr"`, the legend and the plot's figure
caption are `dir="ltr"` so series 1 to 4 read in the plot's order, example chips are `<bdi dir="ltr">`, ledger and saved
graph functions are `<bdi dir="ltr">`, and every model paragraph, step and note is `dir="auto"`. Mono labels lose their
tracking and uppercase under `:lang(ar)`.

### 5.8 Notebook

**1280.** One `Paper` across the frame, ruled on the Notebook's own pitch (1.5rem, its line height, with a major line
every fifth line, 3.5), so each line of text sits between two rules. Header strip: the kit `Select` of saved notebooks
(a new notebook shows the existing "Unsaved notebook" option), the title kit `Input`, the mark "Not saved" (a hollow dot
and the words, `--calc-type-label`, ink-2) while there are unsaved changes, New, Save (disabled until dirty), Delete
(`IconButton`), and at the inline end the chip "On this device" (`--calc-type-label`, ink outline, no live state:
nothing here calls a model). If the list fails to load, the kit `Notice` under the header says "Could not load your
notebooks." with Try again, which refetches; the editor stays usable.

Body: `[gutter 3.5ch] [editor 1fr] [results minmax(14rem, 32%)]`, `dir="ltr"`.

- The gutter numbers lines in Geist Mono, ink-2, with a 1px `--calc-edge` rule between it and the editor.
- The editor is the kit `Textarea` with `wrap="off"` and `rows={Math.max(lines, 12)}` as today (the kit passes `rows`
  through), `overflow-y: hidden`, and no `autosize`: the kit's `autosize` class has no rule on this branch, and the rule
  it describes stops at `--textarea-max-block` and scrolls inside, which would break the row-for-row alignment. So the
  editor never scrolls vertically on any engine; it grows by its rows. `--calc-type-data` at a 1.5rem line, transparent
  over the ruling. Its boundary is the gutter's rule at its inline start, the results tape's edge at its inline end and
  the sheet's border above and below, all `--calc-edge`; the kit's own border is set to 0, and the kit's focus ring
  shows.
- The results column is tape (`--calc-tape`), an `<ol>` labelled "Results" whose rows are exactly 1.5rem, so each result
  sits on its line: `= value` in Geist Mono 500, ink; an error row has the `CircleAlert` glyph and its message in ink-2,
  cut with an ellipsis by CSS only, so the whole message stays in the DOM and a screen reader reads all of it. The row
  keeps today's `title` for a mouse. No row has an `aria-label`. The column is not a live region (today's
  `aria-live="polite"` read the whole column out on every keystroke).
- A status line closes the sheet, under the body: when the line with the caret has an error it shows "Line {{n}}"
  (`--calc-type-label`) and the whole message in ink, wrapping if it must; otherwise the hint sentence (existing
  `calc-hint`, ink-2). It is a polite status region that updates 500ms after typing stops, so a screen reader hears the
  error of the line being edited once, and it is where a sighted reader reads a cut message in full.
- A changed result prints in: 500ms after typing stops, each line whose value changed since the last print lands
  (`rmhcalc-land`, 4px, `--calc-t-land`) under the wash (`--calc-t-wash`), and the results tape's sprocket margin feeds
  one pitch, the same grammar as the reasoning tape (6.5). Under Still the values change in place.

**390.** Header stacked: the `Select` full width; the title `Input` full width with "Not saved" under it when needed;
New, Save, Delete and the chip in one row. Body `[gutter 2.5ch] [editor 1fr] [results minmax(7.5rem, 38%)]`; the editor
column scrolls sideways on its own (`overflow-x: auto`) and rows stay aligned because neither column scrolls vertically
(the editor grows by its rows). This fixes the clipped editor and crushed toolbar of the old phone layout.

Delete now asks first (kit `useConfirm`, danger), as graphs do.

### 5.9 Kit addition: `Keycap`

`components/ui/keycap.tsx` (chunk 2), with `data-slot="keycap"`, a `cva` for `tone` and `span`, a `pressed` prop for the
keystroke echo and for a toggle key's `aria-pressed`, a minimum of 44 by 44px, the kit focus ring, and its colours from
`--keycap-*` custom properties: fill `--site-surface`, ink `--site-text`, pressed fill
`color-mix(in oklab, var(--site-text) 10%, var(--site-surface))`, and edge
`color-mix(in oklab, var(--site-text) 60%, var(--site-bg))`. The edge is not `--site-border`, which is 1.25:1 against
the surface: a kit control's boundary holds 3:1 by default (60% gives 3.45 or more against the ground and the surface of
Day, Night and every official theme). The calculator sets the four properties per tone from its scheme (3.2). Added to
the kit list in `docs/design-language.md` section 5 in the same commit. It cuts the calculator's hand-rolled count
(section 9).

---

## 6. Motion

Motion is the content arriving: the pen draws what the model returned, the tape advances as the model writes, the key
answers the finger. At rest the calculator is completely still.

### 6.1 Tokens

CSS custom properties on `.rmhcalc` in `components/rmhcalculator/styles/base.css`. Every curve is an existing site
token; no new curve is added and no raw `cubic-bezier` appears in a calculator stylesheet.

| Token                 | Value                         | From                                                   | Used by                                                              |
| --------------------- | ----------------------------- | ------------------------------------------------------ | -------------------------------------------------------------------- |
| `--calc-ease`         | `var(--ease-out-expo)`        | Marble Imaging, 348 of 349 declarations                | everything that settles, lands, wipes or draws                       |
| `--calc-ease-exit`    | `var(--ease-exit-in)`         | AI for Devs, the ticker's ease-in exit                 | the old answer leaving                                               |
| `--calc-ease-sweep`   | `var(--ease-in-out)`          | The Exponential Edition, the corner sweep              | registration marks                                                   |
| `--calc-t-press`      | `70ms` (linear)               | AI for Devs, 70 ms linear fills                        | a key's pressed fill and travel                                      |
| `--calc-t-exit`       | `140ms`                       | AI for Devs, the ticker out                            | the old answer leaving                                               |
| `--calc-t-hover`      | `200ms`                       | Marble Imaging, the pointer bracket                    | key hover edge, reticle readout fade                                 |
| `--calc-t-answer`     | `240ms`                       | Marble Imaging, 175 declarations                       | key release, choice thumb, sprocket advance, strip open              |
| `--calc-t-wash`       | `300ms`                       | AI for Devs, the trace row fill                        | newest tape row, a changed notebook result                           |
| `--calc-t-land`       | `400ms`                       | AI for Devs, the ticker in                             | a new answer's lines, a ledger row, a tab's panel, a notebook result |
| `--calc-t-wipe`       | `450ms`                       | Marble Imaging, the clip-path wipe                     | the answer's value; the marks' sweep                                 |
| `--calc-t-arrive`     | `600ms`                       | Marble Imaging, first arrival and heading lines        | axes, the readout's rule on arrival                                  |
| `--calc-t-draw`       | `2400ms`                      | Marble Imaging, the line draw                          | a single-run series                                                  |
| `--calc-t-draw-runs`  | `1600ms`                      | ours: a pen that lifts should not take longer in total | a series with breaks (linear across x)                               |
| `--calc-stagger-line` | `120ms`                       | Marble Imaging and AI for Devs                         | answer, exact, each step                                             |
| `--calc-stagger-row`  | `40ms`                        | Marble Imaging, list rows                              | keypad rows on arrival                                               |
| `--calc-stagger-pen`  | `200ms`                       | Marble Imaging, between drawn lines                    | between series                                                       |
| `--calc-t-live`       | `1.6s`                        | Marble Imaging, the tracking blink                     | the live dot                                                         |
| `--calc-t-caret`      | `1.1s`                        | AI for Devs, the caret                                 | the tape's write head                                                |
| `--calc-t-dots`       | `1.1s` (150ms apart)          | The Exponential Edition, the three-dot mark            | the working mark                                                     |
| `--calc-t-travel`     | `4s` linear, phases 0 and -2s | The Exponential Edition, the wire pulses               | the plotting pulse                                                   |

**One source for the numbers.** `components/rmhcalculator/motion.ts` exports every duration and stagger in the table in
milliseconds (`T_PRESS` 70 to `T_TRAVEL` 4000, `DRAW_MS`, `DRAW_RUNS_MS`, `PEN_STAGGER_MS` and the rest), the
`keySplines` string built from a new `EASE.outExpo = [0.16, 1, 0.3, 1]` in `lib/motion.ts`, and `calcStill()` (6.2). The
CSS twins in `base.css` are pinned to it by `components/rmhcalculator/__tests__/motion-tokens.test.ts`, which reads
`base.css` and fails when any `--calc-t-*` or `--calc-stagger-*` value differs from `motion.ts`, and checks that
`--ease-out-expo` in `tokens-themes.css` is `cubic-bezier` of `EASE.outExpo`. design.md section 4 keeps the shared
durations in `lib/motion.ts`; these are the calculator's own, so they live beside it (as RMH Cars keeps its own in
`components/rmh-cars/motion/`), and only the shared curve is added to `lib/motion.ts`.

### 6.2 Keyframes (eight, each registered)

`rmhcalc-pulse` is deleted. The register in `lib/__tests__/keyframes-sanctioned.test.ts` gains:

| Name             | What                                                                                          | Reason line for the register                                                                                                        |
| ---------------- | --------------------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------- |
| `rmhcalc-land`   | from `translate: var(--land-x, 0) var(--land-y, 8px)` and `opacity: var(--land-o, 0)` to rest | a new answer line, ledger row, tab panel or (transform only) keypad row lands; one-shot; off under Still                            |
| `rmhcalc-leave`  | to `translate: 0 -8px; opacity: 0`                                                            | the old answer leaves before the new one lands; one-shot; off under Still                                                           |
| `rmhcalc-draw`   | `stroke-dashoffset` from `var(--draw-from, 1)` to 0                                           | the plotter pen draws a returned curve, an axis, a registration mark; one-shot; drawn at once under Still                           |
| `rmhcalc-wipe`   | `clip-path: inset(0 100% 0 0)` to `inset(0)`                                                  | the answer's value is revealed left to right; one-shot; off under Still                                                             |
| `rmhcalc-wash`   | `background-color` from `var(--calc-wash)` to transparent                                     | the newest tape row and a changed notebook result light, then cool; one-shot; off under Still                                       |
| `rmhcalc-blink`  | `opacity` 1 to `var(--blink-floor, 0)` on `steps(2, jump-none)`                               | the live dot (floor 0, 1.6s) and the caret (floor 0.15, 1.1s) while a run streams; stops with the run, offscreen and under Still    |
| `rmhcalc-travel` | `stroke-dashoffset` 3.6px to -96.4px, linear                                                  | a pulse travels along the plot's guides or previous curves while a graph is computed; stops with the run, offscreen and under Still |
| `rmhcalc-dots`   | opacity 0.4 to 1 to 0.4 with a 1px rise                                                       | the three-dot working mark before the first token and for Chat; stops with the run, offscreen and under Still                       |

All eight `@keyframes` are written in `styles/base.css` in chunk 1, because the register fails on an entry whose
keyframes do not exist, and chunks 2 and 3 only use them. A `@keyframes` rule cannot nest inside a style rule, so the
keyframes are top-level; what is gated is every `animation` and every `transition` declaration in the unit. They are
written only inside
`@media (prefers-reduced-motion: no-preference) { html:not([data-jelly-motion='still']) .rmhcalc { ... } }`, so under
the Globe motion setting Still, and under the system's reduce-motion setting (which `lib/motion.ts` M7 and RMH Cars also
honour), no animation or transition exists and nothing needs `!important` to stop it. Script reads the same two through
`calcStill()` in `motion.ts`: `motionStill()` from `lib/appearance/prefs.ts`, or the media query matching
`(prefers-reduced-motion: reduce)`.

### 6.3 Arrival

Once per page load, when the route first paints (not on a tab change). Text is visible from the first frame: arrival
moves lines and keys, never fades text in, so the largest paint is not delayed.

- The sheet's four registration marks draw (`rmhcalc-draw`, `--calc-t-wipe` on `--calc-ease-sweep`, after 150ms).
- The readout's perforated rule draws from the inline start (`scale: 0 1` to `1 1`, `--calc-t-arrive`, after 270ms).
- The keypad rows rise 6px (`rmhcalc-land` with `--land-y: 6px; --land-o: 1`, `--calc-t-wipe`, rows 40ms apart, 0 to
  160ms).
- The tape's sprocket margin feeds one pitch (16px, `--calc-t-arrive`).
- Total under 900ms; Graphing and the Notebook draw their sheet's marks the first time their tab is shown.

### 6.4 Pointer and keyboard

- **Key press.** `:active` or `[data-pressed]`: the fill goes to the tone's own pressed fill (`--calc-key-fn-press`,
  `--calc-key-press`, `--calc-key-op-press`, `--calc-signal-press`; the legend keeps its tone's ink, 3.3 rule 5) and the
  key moves `translate: 0 2px` with the skirt at 0, over `--calc-t-press` linear; release over `--calc-t-answer` on
  `--calc-ease`. Hover (fine pointer): the edge goes to ink over `--calc-t-hover`.
- **Keystroke echo.** Typing on a physical keyboard into the field presses the matching on-screen key for 140ms (a data
  attribute set on input). The keypad answers the reader's own typing.
- **Choice thumb.** Moves between options over `--calc-t-answer` on `--calc-ease`.
- **Reticle.** Follows the pointer directly; its readout fades in over `--calc-t-hover`.
- **Tape strip.** Opens and closes over `--calc-t-answer` (a `grid-template-rows: 0fr` to `1fr` transition).
- Focus rings are the kit's and are never animated.

### 6.5 How one view becomes the next

- **Tab change.** The old panel is hidden at once; the new one lands (`rmhcalc-land`, `--calc-t-land`, from 8px along
  the inline direction toward the tab chosen: `--land-x: 8px` when moving to a later tab, `-8px` to an earlier one,
  negated under `:dir(rtl)`, `--land-y: 0`). No exit is played, so a tab change never waits. `lib/view-transition.ts`
  was considered and not used: a panel stays mounted once opened, the land alone gives the change, and native view
  transitions are off on WebKit, which would make the engines differ.
- **A new answer.** The old value leaves (`rmhcalc-leave`, `--calc-t-exit` on `--calc-ease-exit`), then the new value
  wipes in (`rmhcalc-wipe`, `--calc-t-wipe`, after 120ms), then the meta line (the exact form and "Show steps") lands
  120ms later. Opening the steps lands them 120ms apart (capped at six lines, so the last starts within 600ms); the
  steps are closed when a result lands, so a result never moves the keypad. The ledger's new row lands at 120ms with the
  wash.
- **A new tape row.** It lands with the wash (`rmhcalc-wash`, `--calc-t-wash`); the sprocket margin advances one 16px
  pitch (`background-position` over `--calc-t-answer`). Rows are paragraphs, not tokens, so the tape moves a few times a
  run, not per token.
- **A new graph.** Section 6.6.

### 6.6 Signature: the pen

When a `graph` event arrives:

1. The sheet's marks sweep in (if this is the first plot) and the grid fades in over `--calc-t-answer`.
2. The axes draw (`rmhcalc-draw`, `--calc-t-arrive`, `pathLength="1"`).
3. Each series is drawn by a pen, 200ms after the last. A series is drawn through a `<mask>`. Only the run's solid copy
   inside the mask has `pathLength="1"`, `stroke-dasharray: 1` and `rmhcalc-draw` from 1 to 0; the visible path stays in
   user units with no `pathLength`, so its dash pattern (`8 5`, `2 4`, `10 4 2 4`) keeps its pixel lengths and series 2
   to 4 stay dashed during and after the draw (a `pathLength` on the visible path would scale the dashes to the whole
   path and draw them solid). A single-run series draws over `--calc-t-draw` on `--calc-ease`. A series with breaks
   draws its runs in order across x on a linear clock over `--calc-t-draw-runs`: run _k_ starts at
   `D × (x₀ − xMin) / (xMax − xMin)` and lasts `D × its x-span share`, so the pen lifts at an asymptote and comes down
   again where the model's points resume (the timings are computed in `plot-geometry.ts`, set as `--delay` and `--dur`
   on each run).
4. The pen head, a 3.5px dot in `--calc-signal-line`, rides each run with SMIL `<animateMotion>` (`<mpath>` to the run,
   the same duration, `calcMode="spline"`, `keySplines` from `motion.ts`), `begin="indefinite"` and started by
   `beginElement()` in a layout effect (SMIL time counts from the document's start, so a declared `begin` would be
   wrong). It fades in 140ms at the run's end and is removed.

The draw starts only when the Graphing panel is visible. A graph that lands while the panel is hidden is held, and the
effect that sees the panel shown adds the draw classes and calls `beginElement()` in the same frame, so the CSS stroke
and the SMIL pen head start together. Opening a saved graph draws it the same way.

While a graph is being computed, the pulses of `rmhcalc-travel` run along the parked pen's guides or the previous curves
(6.2); the previous curves themselves stay at full strength (5.4).

On the tape the signature continues: the caret blinks while the model writes, rows light and cool, the sprocket margin
feeds.

### 6.7 The still path (Globe motion: Still, or the system's reduce-motion setting)

Nothing is lost:

| Moving                   | Under Still                                                                                                                      |
| ------------------------ | -------------------------------------------------------------------------------------------------------------------------------- |
| Arrival                  | none; everything in place                                                                                                        |
| Key press, echo          | the pressed fill shows, no travel, no transition; the echo is off                                                                |
| Choice thumb             | jumps                                                                                                                            |
| Key hover edge           | changes at once                                                                                                                  |
| Tab land                 | none                                                                                                                             |
| Answer leave, wipe, land | the answer, exact form and steps appear at once                                                                                  |
| Tape rows, ledger row    | appear without the land or the wash; the sprocket margin does not move                                                           |
| Tape strip open, close   | jumps to its open or closed size                                                                                                 |
| Notebook result printed  | the value changes in place; no land, no wash, no feed                                                                            |
| Caret                    | steady at full opacity (it still marks where the model is writing)                                                               |
| Live dot                 | steady; the word "Live" and the seconds carry the state                                                                          |
| Working dots             | a static ellipsis beside "Working"                                                                                               |
| Elapsed seconds          | update once a second instead of ten times                                                                                        |
| Grid and marks on a plot | drawn at once, with no fade and no sweep                                                                                         |
| Pen draw                 | every curve is drawn complete at once; no pen head; SMIL is never started                                                        |
| Plotting pulses          | the pulse paths are not rendered (a still dash would read as a mark on the plot); the "Working" chip and seconds carry the state |
| Reticle                  | follows the pointer (direct manipulation); its readout appears without the fade                                                  |
| Scroll into view         | `behavior: 'auto'`                                                                                                               |

CSS is gated by the media query and the selector (6.2). Script reads `calcStill()` (6.1) before `beginElement()`, before
rendering the pulse paths, before the keystroke echo, for the elapsed clock's rate and for the scroll behaviour.

### 6.8 Loops and when they stop

| Loop                                       | Runs while                                                           | Stops                                                                                                                                                                                   |
| ------------------------------------------ | -------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Live dot blink                             | a run is in progress                                                 | the run ends (done, error, abort); its host is off screen (`useOnScreen` sets `data-offscreen`, `animation-play-state: paused`); the tab is hidden (no rendering); Still (not declared) |
| Caret blink                                | text is streaming                                                    | same                                                                                                                                                                                    |
| Working dots                               | waiting for the first token, or a Chat run                           | same                                                                                                                                                                                    |
| Plotting pulses                            | a graph is being computed                                            | same                                                                                                                                                                                    |
| Elapsed seconds (`setInterval`, text only) | a run is in progress, the document is visible and its panel is shown | the run ends; `visibilitychange` to hidden; its panel is hidden (`paused`); unmount                                                                                                     |

Nothing loops at rest. There is no `requestAnimationFrame` anywhere in the unit after chunk 2.

### 6.9 Cost and dependencies

- **Dependencies:** none added. CSS animations, SMIL, `IntersectionObserver`, `ResizeObserver` and `pathLength` are
  native. No framer-motion in the unit.
- **Bytes:** Geist Mono Latin 23,128 B, preloaded; STIX Two Math 86,604 B, fetched on the first typeset echo. New JS
  (the kit ChoiceGroup and Keycap, Paper, LiveMark, MathEcho, typeset, PlotReticle, PointsTable, plot-geometry): budget
  +12 KB gzip on the route chunk, measured from `pnpm build` in each chunk's pull request against
  `scripts/check-bundle-budget.ts`.
- **Frame time, measured in each chunk's pull request** with a Chrome performance trace of the 1280 view at 4× CPU
  slowdown: the pen draw (four series of 400 points, a main-thread `stroke-dashoffset` repaint of the plot for at most
  about 3s, once per answer) under 4ms of main-thread work per frame with no long task; a tape row's land and wash under
  2ms; the sprocket advance repaints a 14px strip only; the blink, caret and dots are opacity on small elements
  (composited); the travel pulse repaints two guide lines; the reticle writes one transform per pointer event.
- **Long tasks:** typeset parsing is linear in the expression (at most 500 characters) and runs per keystroke under
  0.2ms; the tape splits paragraphs incrementally (only the tail is re-split per delta).

---

## 7. Words

Every string through `t()` with a literal `defaultValue`; changed wording is a new key; `pnpm i18n:extract` in each
chunk. Budgets from design.md section 6: a button at most three words, a label four, a heading eight, a toast or empty
state two short sentences, an error two sentences. None of these uses an em dash, an exclamation mark, a mid-sentence
colon, hype, "not X but Y" or interface-explaining text. Existing keys are reused where their words still fit
(`reasoning-done` "Reasoning", `history` "History", `expr-placeholder`, `graph-empty`, `press-equals`, `copy`, `copied`,
`back-to-builds`, `model-label`, `model-reasoner`, `model-chat`, `angle-mode`, `rad`, `deg`, `history-empty`, and in
`f-tools` `calc-unsaved` and `calc-hint`).

`pnpm i18n:extract` never deletes a key (`removeUnusedKeys: false` in `i18next.config.ts`), so a chunk that stops
calling a key leaves its catalog line in place, and chunk 3, which adds keys only to `calc-graphs` and `f-tools`, never
changes `c-rmhcalculator.json`. Whichever of chunks 2 and 3 merges second re-runs extract after its rebase.

**`c-rmhcalculator`, chunk 1**

| Key                   | English                                                   |
| --------------------- | --------------------------------------------------------- |
| `model-reasoner-hint` | Most accurate. Shows its working.                         |
| `model-chat-hint`     | Faster. Shows no working.                                 |
| `run-working`         | Working                                                   |
| `run-live`            | Live                                                      |
| `run-done`            | Done                                                      |
| `run-stopped`         | Stopped                                                   |
| `run-elapsed`         | {{seconds}} s                                             |
| `tape-reasoner-idle`  | Reasoner writes out its working as it computes.           |
| `tape-chat`           | Chat shows no reasoning. Its answer arrives in one piece. |
| `tape-show`           | Show reasoning                                            |
| `tape-hide`           | Hide reasoning                                            |

`CALC_MODEL_META` (`lib/rmhcalculator/types.ts`) stops being read, and is deleted with its type: the names and hints are
the keys above.

**`c-rmhcalculator`, chunk 2**

| Key           | English                | Key              | English                     |
| ------------- | ---------------------- | ---------------- | --------------------------- |
| `key-sin`     | Sine                   | `key-clear`      | All clear                   |
| `key-cos`     | Cosine                 | `key-back`       | Delete one character        |
| `key-tan`     | Tangent                | `key-percent`    | Percent                     |
| `key-asin`    | Inverse sine           | `key-divide`     | Divide                      |
| `key-acos`    | Inverse cosine         | `key-multiply`   | Multiply                    |
| `key-atan`    | Inverse tangent        | `key-minus`      | Minus                       |
| `key-ln`      | Natural logarithm      | `key-plus`       | Plus                        |
| `key-log`     | Logarithm base 10      | `key-point`      | Decimal point               |
| `key-sqrt`    | Square root            | `key-equals`     | Calculate                   |
| `key-pow`     | Power                  | `keys-functions` | Functions                   |
| `key-pi`      | Pi                     | `keys-numbers`   | Numbers and operators       |
| `key-e`       | Euler's number         | `answer`         | Answer                      |
| `key-open`    | Open bracket           | `exact`          | Exact                       |
| `key-close`   | Close bracket          | `steps`          | Steps                       |
| `key-fact`    | Factorial              | `not-computed`   | Not computed                |
| `copy-answer` | Copy answer            | `no-answer`      | No answer                   |
| `retry`       | Try again              | `examples`       | Try                         |
| `key-second`  | Second functions       | `example-1`      | integral of x^2 from 0 to 3 |
| `steps-show`  | Show steps             | `example-2`      | solve x^2 - 5x + 6 = 0      |
| `steps-hide`  | Hide steps             | `example-3`      | 15% of 240                  |
| `example-4`   | derivative of x sin(x) |                  |                             |

Ledger rows have no key of their own: their accessible name is their visible text (5.2).

**`calc-graphs`, chunk 3** (graph keys go here so chunks 2 and 3 never edit the same catalog)

| Key             | English                                                                 |
| --------------- | ----------------------------------------------------------------------- |
| `window`        | Window                                                                  |
| `window-value`  | x {{xMin}} to {{xMax}}, y {{yMin}} to {{yMax}}                          |
| `plot-keys`     | Arrow keys step through the points. Page Up and Page Down jump further. |
| `graph-role`    | graph                                                                   |
| `previous-plot` | Previous plot                                                           |
| `points`        | Points                                                                  |
| `points-show`   | Show points                                                             |
| `points-hide`   | Hide points                                                             |
| `point`         | {{fn}} at x {{x}}, y {{y}}                                              |
| `link-waiting`  | This graph was shared with you. Press Plot to draw it.                  |
| `domain`        | Domain                                                                  |
| `domain-auto`   | Auto                                                                    |
| `domain-range`  | {{min}} to {{max}}                                                      |
| `function-n`    | Function {{n}}                                                          |
| `notes`         | Notes                                                                   |
| `examples`      | Try                                                                     |
| `not-computed`  | Not computed                                                            |
| `retry`         | Try again                                                               |

**`f-tools`, chunk 3**

| Key                  | English                        |
| -------------------- | ------------------------------ |
| `calc-local`         | On this device                 |
| `calc-results`       | Results                        |
| `calc-line`          | Line {{n}}                     |
| `calc-not-saved`     | Not saved                      |
| `calc-load-failed-2` | Could not load your notebooks. |
| `calc-retry`         | Try again                      |
| `calc-delete-title`  | Delete this notebook?          |
| `calc-delete-body`   | This cannot be undone.         |

`calc-line` labels the Notebook's status line (5.8), not a row. `calc-load-failed-2` replaces `calc-load-failed`, whose
words lacked the full stop, as a new key.

Server error sentences stay English from the route, as today (the refusal code `CALC_GRAPH_LIMIT` keeps its translated
text through `useRefusalText`).

---

## 8. Link preview

- `head()` keeps the one path: `buildMeta({ title: 'RMHCalculator', description, path: '/rmhcalculator' })` and
  `buildCanonical('/rmhcalculator')`. New description: "A scientific and graphing calculator. A reasoning model computes
  every answer and plots every curve, with its working shown as it goes."
- The section card in `lib/og/static-cards.ts` gains the catalog key art and new copy:
  `{ path: '/rmhcalculator', file: 'rmhcalculator', eyebrow: 'RMHCalculator', title: 'Answers with the working shown.', subtitle: 'A scientific and graphing calculator.', art: '/images/games/rmhcalculator.webp' }`.
  The art is the existing catalog picture, already credited in `docs/game-art-credits.md` ("app art v3, batch A"). The
  card keeps the shared Day frame (design.md section 7: a card type does not improvise its own).
- `lib/og/static-card-index.ts` maps `rmhcalculator` to a new `CALC_CARD_VERSION = 'calc-1'` in `CARD_VERSIONS`, so
  caches fetch the new card.
- For the owner: the route is signed-in only, so a link-preview bot gets the 307 to `/login` before any meta renders,
  and a pasted `/rmhcalculator` link unfurls as the sign-in page. Rendering a public shell (meta and a sign-in prompt)
  for signed-out visitors is an owner decision and is not in these chunks.

---

## 9. Gates and baselines

| Gate                                                                 | Entry today                                                                                                                                          | Change, and the chunk                                                                                                                                                                                                                                                                                                                                                                                                                                                               |
| -------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `lib/__tests__/design-references-baseline.json`                      | `"rmhcalculator"`                                                                                                                                    | Deleted, with `components/rmhcalculator/REFERENCES.md` written (done with this spec; `design-references.test.ts` passes).                                                                                                                                                                                                                                                                                                                                                           |
| `lib/__tests__/type-ratchet.test.ts`                                 | no baseline; counts 1 family (`SFMono-Regular`)                                                                                                      | Counts 2 families (`Geist Mono`, `STIX Two Math`), 0 widths, under the cap. No baseline entry. Chunk 1.                                                                                                                                                                                                                                                                                                                                                                             |
| `PALETTE_BASELINE` (`eslint-local-rules/design-scope.js`)            | none                                                                                                                                                 | Stays none: no colour or radius in any class string. `rmhcalculator` stays off `FULLSCREEN_TIER_DIRS` (site tier).                                                                                                                                                                                                                                                                                                                                                                  |
| `lib/__tests__/words-ratchet-baseline.json`                          | no calculator entries                                                                                                                                | Stays clean: every key in section 7 passes; `words-ratchet.test.ts` in every chunk.                                                                                                                                                                                                                                                                                                                                                                                                 |
| `lib/__tests__/design-consistency.test.ts` `CSS_DEBT`                | `rmhcalculator.css: { hex: 0, radius: 3 }`                                                                                                           | Chunk 1 empties `rmhcalculator.css` into `@import`s and moves the live rules to `styles/*.css` with the three radii on tokens (two of them were dead rules); the entry is deleted. New sheets: no hex, no hardcoded radius, no raw `cubic-bezier`.                                                                                                                                                                                                                                  |
| `lib/__tests__/bare-field-focus-ring.test.ts`                        | `rmhcalculator.css: 3`                                                                                                                               | Chunk 1 drops the three `outline: none` rules (two dead; the expression field takes the kit ring) and deletes the entry.                                                                                                                                                                                                                                                                                                                                                            |
| `lib/__tests__/important-ratchet.test.ts`                            | `rmhcalculator.css: 1` and the comment at line 12                                                                                                    | Chunk 1 moves the `field-sizing: content` rule to `styles/scientific.css` without its `height: auto !important`: the JS fallback returns early wherever `CSS.supports('field-sizing', 'content')` is true, so it never writes an inline height where the `@supports` rule applies, and the flag beats nothing. The entry and the comment's `rmhcalculator` mention are deleted, and the fallback's code comment points at the new sheet. The kit `autosize` is not used (5.2, 5.8). |
| `lib/__tests__/keyframes-sanctioned.test.ts`                         | `'rmhcalc-pulse'`                                                                                                                                    | Chunk 1 deletes it and adds the eight in 6.2 with their reasons, and writes all eight `@keyframes` in `styles/base.css` in the same chunk (the register fails on a name whose keyframes do not exist), though chunks 2 and 3 are their first users.                                                                                                                                                                                                                                 |
| `lib/__tests__/raf-loop-allowlist.test.ts`                           | `components/rmhcalculator/ScientificCalculator.tsx`                                                                                                  | Chunk 2 replaces the one-shot rAF with a layout effect and deletes the entry. Chunk 3 adds none (the reticle has no rAF).                                                                                                                                                                                                                                                                                                                                                           |
| `lib/__tests__/ui-handrolled-baseline.json`                          | Graphing `button: 2`, NotebookTab `textarea: 1`, ReasoningStream `button: 1`, SavedGraphs `button: 1`, ScientificCalculator `button: 5, textarea: 1` | Chunk 1 deletes ReasoningStream (kit IconButton header) and adds no entry for the kit `ChoiceGroup` (it is built from kit `Button`s). Chunk 2 deletes ScientificCalculator (Keycap, kit Textarea, ChoiceGroup, ListRow, IconButton) and adds no entry for its new files. Chunk 3 deletes GraphingCalculator (ghost Button, kit chips), SavedGraphs (ListRow) and NotebookTab (kit Textarea). Lowered with `UI_BASELINE_UPDATE=1`, checked by hand.                                  |
| `lib/i18n/user-text.ts` (lines 317 to 319) and `user-text-direction` | SavedGraphs `inline`, NotebookTab `input`, ScientificCalculator `input`                                                                              | A file that moves member text re-registers: chunk 2 points the `input` entry at `Readout.tsx` if the field moves there, and registers any new file the scan finds; chunk 3 keeps or moves its two the same way. `user-text-direction` runs in chunks 2 and 3.                                                                                                                                                                                                                       |
| `lib/__tests__/game-viewport-consistency.test.ts`                    | `rmhcalculator` in `FULLSCREEN_DIRS`                                                                                                                 | Holds: the plot uses a container-query block size (no `aspect-ratio` beside a clamp), `100dvh` only, `items-center-safe` wherever a scroller centres.                                                                                                                                                                                                                                                                                                                               |
| `components/ui/__tests__/group-conversions.test.tsx`                 | the only markup pin (ModelToggle)                                                                                                                    | Keeps passing: `ModelToggle` renders the kit `ChoiceGroup`, one `radiogroup`, two `radio`, one `aria-checked="true"`. Run in chunk 1.                                                                                                                                                                                                                                                                                                                                               |
| `lib/__tests__/site-tokens.test.ts`, `deleted-tokens.test.ts`        |                                                                                                                                                      | The four `--calc-*` tokens are new names; no site value changes. Run in chunk 1.                                                                                                                                                                                                                                                                                                                                                                                                    |
| `components/rmhcalculator/__tests__/scheme-contrast.test.ts`         | new                                                                                                                                                  | Chunk 1. Resolves the three formula sets (3.1) over Day, Night, every official theme and the three colour-vision modes and asserts every pair in 3.3 (rule 6). Every chunk runs it; a formula or a theme change that breaks a pair fails it.                                                                                                                                                                                                                                        |
| `components/rmhcalculator/__tests__/motion-tokens.test.ts`           | new                                                                                                                                                  | Chunk 1. Pins the CSS duration twins in `styles/base.css` to `motion.ts` (6.1).                                                                                                                                                                                                                                                                                                                                                                                                     |
| `components/ui/__tests__/choice-group.test.tsx`                      | new                                                                                                                                                  | Chunk 1, with the kit `ChoiceGroup` and its line in `docs/design-language.md` section 5: one radiogroup, one checked, arrows move and select, the description is wired by `aria-describedby`.                                                                                                                                                                                                                                                                                       |
| `components/rmhcalculator/__tests__/graph-plot.test.tsx`             | new                                                                                                                                                  | Chunk 3: no visible path has `pathLength`; dash arrays kept (5.4).                                                                                                                                                                                                                                                                                                                                                                                                                  |
| `lib/prepaint/__tests__/steps.test.ts`                               |                                                                                                                                                      | Chunk 1 adds a case: a stored `official:` theme sets `data-user-theme="official"`, a community one `"community"`, none sets nothing. `pnpm gen` regenerates `lib/prepaint/generated.ts` (kept out of git); `generated.test.ts` keeps passing.                                                                                                                                                                                                                                       |
| `pnpm fonts:check`                                                   |                                                                                                                                                      | Chunk 1 regenerates `app/fonts/rmhcalculator.css`.                                                                                                                                                                                                                                                                                                                                                                                                                                  |
| i18n gates (`i18n-default-drift`, catalog integrity)                 |                                                                                                                                                      | Every chunk extracts and runs them.                                                                                                                                                                                                                                                                                                                                                                                                                                                 |
| `lib/__tests__/arrival-coverage.test.ts`                             |                                                                                                                                                      | Saved graphs and the Notebook keep `useArrival` and `ArrivalSuspense`.                                                                                                                                                                                                                                                                                                                                                                                                              |
| Tests pinning old markup                                             | none beyond the ModelToggle case                                                                                                                     | No class name, copy or structure test exists; the product tests (`graph-link`, `graph-compact`) do not touch the UI.                                                                                                                                                                                                                                                                                                                                                                |

---

## 10. Implementation plan

Three chunks, each its own pull request. Chunk 1 lands first; chunks 2 and 3 depend only on chunk 1 and may be built in
parallel. Chunk 1 makes small edits to `ScientificCalculator.tsx` and `GraphingCalculator.tsx` (listed below); chunks 2
and 3 start from those. Chunks 2 and 3 share three files at different lines
(`lib/__tests__/ui-handrolled-baseline.json`, `lib/i18n/user-text.ts`, and `locales/en/c-rmhcalculator.json` while
Graphing still reads keys from it): whichever merges second rebases, regenerates its baseline lines and re-runs
`pnpm i18n:extract` (extraction adds and updates keys and never deletes them, section 7). Builders read design.md
sections 1, 3, 6, 8 and 9 themselves. Nobody starts a second dev server; shots go to the scratchpad only, with
`calc-scripts/calc-shoot.mjs` (it mocks the model streams and fixes the Day appearance seed).

### Chunk 1: foundation (scheme, type, shell, tape, shared parts)

Files owned:

- `app/palettes/rmhcalculator.css` (new: the four fixed colours, 3.1).
- `components/shell/skip-link.css` (new: the skip link's rules, imported by `site-shell.css` and by this route's sheet,
  5.1).
- `components/rmhcalculator/rmhcalculator.css` (becomes the entry: `@import` of `styles/base.css`,
  `styles/scientific.css`, `styles/graphing.css`, `styles/notebook.css`; the pattern of
  `components/dunesday/dunesday.css`).
- `components/rmhcalculator/styles/base.css` (new: the three formula sets and the kit remap (3.1), type steps with
  `--calc-font-label` and the `html.readable-font` rule (4.1), motion tokens, all eight `@keyframes` (6.2), rail, paper,
  tape, chips, the Still and reduced-motion gating, `:lang(ar)` label rules).
- `components/rmhcalculator/styles/scientific.css`, `styles/graphing.css` (new: the old rules moved, minus the dead
  ones, with the three radii on tokens, no `outline: none`, the literal mono stack on `--calc-font-mono`, the
  `rmhcalc-pulse` uses removed, and every colour read through the `--calc-*` scheme so the old layout already sits on
  the new paper). `styles/notebook.css` (new, empty but for a header comment; chunk 3 fills it).
- `scripts/gen-self-hosted-fonts.ts` (the group in 4.2), `scripts/gen-font-metrics.ts` (the `geist-mono` entry and its
  mono `local()` list), `app/fonts/rmhcalculator.css` (generated), `app/fonts/CREDITS.md` (the section in 4.2).
- `app/routes/rmhcalculator.tsx` (font sheet, preload, description).
- `components/rmhcalculator/RmhCalculatorApp.tsx` (skip link, rail, `Tabs` in the rail, one `main`, Scientific mounted
  at load and Graphing and the Notebook on first open, then kept, model context, keyed Graphing for links, arrival
  class, tab land direction).
- `components/rmhcalculator/ScientificCalculator.tsx` and `GraphingCalculator.tsx`, minimal edits only: abort in an
  unmount cleanup; `runState` and `startedAt` passed to the tape; the model read from the context; the model
  `ChoiceGroup` beside the angle choice (Scientific) and directly above Plot (Graphing); `<ReasoningStream>` moved into
  the new grid areas; `useElapsed` paused while the panel is hidden; the `field-sizing` comment pointed at
  `styles/scientific.css`. Chunks 2 and 3 rewrite these files on top of these edits.
- `components/ui/choice-group.tsx` (new kit primitive, 5.6), `components/ui/__tests__/choice-group.test.tsx` (new), and
  its line in `docs/design-language.md` section 5.
- `components/rmhcalculator/ModelToggle.tsx` (renders the kit `ChoiceGroup`), `Paper.tsx` (new), `LiveMark.tsx` (new,
  with `useElapsed` and its `paused` flag), `useOnScreen.ts` (new), `MathEcho.tsx` (new, with `decorative`), `motion.ts`
  (new, with `calcStill()`), `ReasoningStream.tsx` (the tape, both variants, props compatible with today's callers:
  `text`, `active`, plus optional `runState`, `startedAt`, `variant` and the `ledger` slot; the run state is derived
  from `active` and `text` when `runState` is absent), `NotebookFallback.tsx` (moved),
  `components/rmhcalculator/CREDITS.md` (new: the mark, the project's own work).
- `components/rmhcalculator/__tests__/scheme-contrast.test.ts` and `motion-tokens.test.ts` (new).
- `lib/prepaint/theme.ts` and `lib/prepaint/__tests__/steps.test.ts` (`data-user-theme`), `components/Providers.tsx`
  (sets and clears it beside `clearThemeTokens`); `pnpm gen` regenerates `lib/prepaint/generated.ts` locally.
- If the production check in 5.1 finds the skip link unstyled: `app/globals/base-interaction.css` gains the two
  `.site-skip` rules and `components/shell/site-shell.css` loses them.
- `lib/rmhcalculator/typeset.ts` (new), `lib/rmhcalculator/__tests__/typeset.product.test.ts` (new),
  `lib/rmhcalculator/types.ts` (drop `CALC_MODEL_META`), `lib/motion.ts` (`EASE.outExpo`).
- `lib/og/static-cards.ts`, `lib/og/static-card-index.ts`.
- `locales/en/c-rmhcalculator.json` (extracted).
- Gate edits: `design-consistency.test.ts` (entry deleted), `bare-field-focus-ring.test.ts` (entry deleted),
  `important-ratchet.test.ts` (entry and mention deleted), `keyframes-sanctioned.test.ts` (one out, eight in),
  `ui-handrolled-baseline.json` (ReasoningStream deleted).

Screens: the shell on every tab; the tape in Scientific (column at 1280, strip at 390) and in Graphing (strip), its run
chip driven by the state chunk 1 passes; the model choice beside the angle choice and above Plot; the old Scientific and
Graphing layouts restyled only by the new scheme and type; the Notebook unchanged except its fallback file.

Verification: `calc-shoot.mjs` for `sci-empty`, `sci-waiting`, `sci-streaming`, `sci-result`, `sci-error-real`,
`graph-empty`, `graph-streaming`, `graph-result`, `notebook` at `day-390,day-1280,night-390,night-1280`, plus
`sci-streaming` and `graph-result` with `--lang ar` and with `--still`, and `sci-empty`, `sci-streaming` and
`sci-result` at 390 by 664 (the phone budget in 5.2); the shell once with a dark official theme (Fjord) and once with a
community theme applied, to see the Night and plain sets; a hard load of the built app for the skip link (5.1); the
design gates line from the agent environment notes plus `keyframes-sanctioned`, `bare-field-focus-ring`,
`important-ratchet`, `game-viewport-consistency`, `appearance-contrast`, `color-vision-a11y`, `i18n-default-drift`;
`pnpm test components/rmhcalculator` (scheme contrast, motion tokens); `pnpm test components/ui/__tests__`
(`group-conversions`, `choice-group`); `pnpm test lib/prepaint`; `pnpm test:product lib/rmhcalculator`;
`pnpm test lib/og`; `pnpm fonts:check`; oxlint on the changed files; `flock <lock> pnpm typecheck`;
`pnpm check:consistency --working --fast`; the Geist Mono preload and swap seen in a throttled load.

### Chunk 2: Scientific

Files owned: `components/rmhcalculator/ScientificCalculator.tsx` (state, compute, retry, history, abort), `Readout.tsx`
(new: the sheet, field, echo, answer, exact, steps, errors, examples), `Keypad.tsx` (new: the two groups, roving,
pointer and keyboard press, keystroke echo, `inputMode` switch), `keys.ts` (new: the key table and the two matrices),
`HistoryLedger.tsx` (new, passed into the tape's `ledger` slot at 1280 and rendered as its own tape below the strip on a
phone), `components/ui/keycap.tsx` (new kit primitive, its default edge at 60% ink, 5.9) and its line in
`docs/design-language.md` section 5, `styles/scientific.css` (rewritten), `locales/en/c-rmhcalculator.json`, and the
gate lines: `ui-handrolled-baseline.json` (ScientificCalculator deleted), `raf-loop-allowlist.test.ts` (entry deleted),
`lib/i18n/user-text.ts` (the `input` entry follows the field).

Screens: every Scientific state in 5.2, the keypad at both layouts with the phone's `2nd` layer on and off, pressed keys
of every tone (Day and Night), the ledger in the column and on a phone, empty and filled.

Verification: `calc-shoot.mjs` `sci-empty`, `sci-typed`, `sci-waiting`, `sci-streaming`, `sci-result`, `sci-error-real`,
`sci-error-stream` at the four combos, `--lang ar` and `--still` for `sci-result` and `sci-streaming`, and `sci-empty`,
`sci-streaming` and `sci-result` (with steps open) at 390 by 664, where the field, the answer line and the whole keypad
must be on screen; the focus ring on the field and on a key at 1280; keyboard only (skip link, tabs, angle, model,
field, the two key toolbars by arrows, typing while a key has focus, Escape then Ctrl+Z, a ledger row); a screen reader
pass over a run (the answer announced once, the clock silent); `pnpm test components/rmhcalculator`; the design gates;
`ui-handrolled-ratchet`, `raf-loop-allowlist`, `user-text-direction`, i18n gates; oxlint; typecheck;
`check:consistency --working --fast`; a performance trace of a result landing and a tape run, numbers in the pull
request.

### Chunk 3: Graphing and Notebook

Files owned: `components/rmhcalculator/GraphingCalculator.tsx`, `GraphPlot.tsx`, `PlotReticle.tsx` (new),
`GraphActions.tsx`, `SavedGraphs.tsx`, `NotebookTab.tsx`, `NotebookFallback.tsx`, `lib/rmhcalculator/plot-geometry.ts`
(new: runs, minor ticks, tag nudging, run timings, nearest point) with
`lib/rmhcalculator/__tests__/plot-geometry.product.test.ts` (new; it must show that no run ever bridges a `null`),
`components/rmhcalculator/__tests__/graph-plot.test.tsx` (new: no `pathLength` on visible paths, 5.4), `PointsTable.tsx`
(new: the "Show points" disclosure, 5.4), `lib/rmhcalculator/types.ts` (`GRAPH_SERIES_COLORS` becomes
`var(--calc-pen-1)` to `var(--calc-pen-4)` and `GRAPH_SERIES_DASH` is added; every reader of the old constant is
checked), `styles/graphing.css` (rewritten), `styles/notebook.css`, `locales/en/calc-graphs.json`, the `calc-*` keys of
`locales/en/f-tools.json`, and the gate lines: `ui-handrolled-baseline.json` (GraphingCalculator, SavedGraphs,
NotebookTab deleted), `lib/i18n/user-text.ts` (its two entries).

Screens: every Graphing state in 5.4 (empty, link waiting, plotting, result, error, bad domain with the fields marked,
re-plot with "Previous plot", Copy link copied, a saved graph opening with the pen, the saved list's four states, the
save, rename and delete dialogs), the reticle by pointer, by touch and by keyboard (Page Up and Page Down), the points
table, the Notebook at both widths with errors, the status line, "Not saved", the list error and the delete confirm.

Verification: `calc-shoot.mjs` `graph-empty`, `graph-streaming`, `graph-result`, `graph-error-real`,
`graph-saved-loading`, `graph-saved-error`, `graph-save-dialog`, `graph-delete-dialog`, `graph-link`,
`graph-link-invalid`, `notebook` at the four combos, `--lang ar` for `graph-result` and `notebook` (tick labels read
`−6`, the legend runs 1 to 4), `--still` for `graph-result` (curves complete, no pen head); a plot with an asymptote
(`1/x`, `tan(x)`) shows the pen lifting and no bridge; `pnpm test:product lib/rmhcalculator` (graph link, compaction,
geometry); the design gates; `ui-handrolled-ratchet`, `user-text-direction`, i18n gates; oxlint; typecheck; a screen
reader pass over the plot (`application` role, the reticle readout, the points table);
`pnpm test components/rmhcalculator` (graph plot, scheme contrast); `check:consistency --working --fast`; a performance
trace of a four-series draw, numbers in the pull request.

---

## Review notes

An adversarial review of the first draft (2026-12-09) raised 20 issues. Each was checked against this spec, the code and
design.md, and every changed ratio was recomputed with the scheme script (Sources) over Day, Night, the 16 official
themes and the three colour-vision modes. Nineteen are fixed in the sections named in them. One is rejected, and a few
claims were corrected on the way.

**Rejected: chunk overlap through i18n extraction.** The review said that when chunk 3 stops using a `c-rmhcalculator`
key, `pnpm i18n:extract` can prune it from the catalog chunk 2 owns. It cannot. `i18next.config.ts` sets
`removeUnusedKeys: false` (its header records why: pruning once deleted live keys), and the only deletion in
`scripts/i18n-extract.mjs` drops new keys with no text of their own. A stale key is left in place, so chunk 3 needs no
rule to keep calling old keys. The merge rule the review asked for is kept anyway (section 10: whichever chunk merges
second re-runs extract), because both chunks add keys to that file.

**Corrections made while fixing.**

- Kit controls (3.1). The `--site-border` remap covers Button `default`, Input, Select, Textarea and the Tabs rule. The
  kit Checkbox and Radio are drawn in `accent-color` and IconButton's ghost has no border, so neither failed in the way
  the review measured, and the remap does not touch them.
- Bought themes (3.1). Confirmed: a dark bought theme takes `.style-graphite` in the pre-paint. A light one still uses
  the Day set, so "Day serves every light bought theme" stays true. The formulas were retuned until the scheme test's
  pairs hold for every official theme (3.3, "Lowest" column), and community themes get the plain set.
- The skip link (5.1). A hard load of `/rmhcalculator` on the dev server does style `.site-skip`, so the link is not
  visible there today. A production build may split the sheet differently, so chunk 1 checks the built app and only
  moves the rules if they are missing.
- Notebook editor and expression field (5.2, 5.8). The kit `autosize` problem is worse than the review said: its
  `textarea-autosize` class has no stylesheet rule on this branch, so it does nothing on any engine. Neither field uses
  it, so `--textarea-max-block: none` is not needed. The `!important` goes because the fallback never writes a height
  where `field-sizing` applies (section 9).
- Keycap's default edge (5.9). The review proposed 50% ink. Over the official themes 50% falls to 2.73:1 against Latte's
  ground, so the spec uses 60% (lowest 3.45:1).
- Reduced motion (6.2, 6.7). components/CLAUDE.md says "Do not add reduced-motion preference branches". That rule is
  about framer-motion props under the global `MotionConfig`, and the unit uses no framer-motion. Following the review,
  the unit's CSS is gated on `prefers-reduced-motion: no-preference` as well as the Still setting, as `lib/motion.ts`
  (M7) and RMH Cars' `still.ts` already do. Script reads both through `calcStill()`.
- The grid (3.5). The review's four-layer crossing values (Day 4.12, Night 3.15 for ink-2) were reproduced. The fix is
  the first one the review offered: the grid is drawn in opaque tones where the major line replaces the minor, so layers
  never stack. That was chosen over clear bands or a fainter grid, because it keeps the paper visible under the text.
