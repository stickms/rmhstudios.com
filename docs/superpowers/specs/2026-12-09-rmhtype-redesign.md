# RMH Type: the proof (2026-12-09)

> Superseded on 2026-12-16 before it was built: RMH Type wears the wash (`components/shared/app-wash.css`, references in `components/rmhtype/REFERENCES.md`). Kept as a record.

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
- Ratios are WCAG 2.x, computed by the scratch script `rt-revise/palette2.mjs` (revision 2, after review; it replaces
  `rt-design/palette.mjs`, `warn.mjs` and `cvwell.mjs`). A translucent token is composited over the surface named, then
  measured. Computed styles of today's app in all three appearances were read with `rt-revise/probe.mjs`. Glyph widths
  and metrics were measured from the Fontsource files with `rt-design/fm.ts`; the specimen is `rt-design/specimen.png`.
  Frame and layout costs were measured with `rt-revise/ink-cost-throttle.mjs` and `rt-revise/split-cost.mjs`.
- Builders read design.md themselves. This file names the sections; it does not summarise them.

What does not change: the socket events and their payloads (`lib/rmhtype/events.ts`), the server handler, every
client-safe contract (`daily`, `progress`, `texts`, `challenges`, `ghost`, `keystats`, `lessons`), the run rules (paste,
copy and cut blocked; Esc restarts practice but never a challenge; Enter on results retries unless focus is on a typing
target or a control; one daily attempt and its 15-minute clock; lessons' Esc leaves without saving), the ghost and
key-stat rules, member text rendered with `dir="auto"` and `isolate()`, the auth gate and the noindex heads. The
redesign is the skin, the layout, the motion, the words and the fixes the map and the review found (the accent split,
contrast, typing on a phone in daily and lessons, dialogs leaving the theme, and high contrast repainting every button,
tab and switch). Two things outside `components/rmhtype` change with it: the catalog entry's colours and art (section
8), and one kit change, a `container` for the confirm and prompt providers (5.13).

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

- From A: the specimen passage, the inking weight step, the proof as the result, and the specimen line on the landing,
  which the reader can type in place before any run.
- From B: a frame on every screen, numbered keys over values for every figure, the readout band during a run, labels
  typed in once, the split of one view into the next. The frame does not take the instrument's proportions: its tracks,
  gutters, band and section spacing are counted in the passage's own character cell and line (section 5.2), its rules
  advance one character cell at a time like a carriage (sections 6.1 and 6.3), and a label's caret is the passage caret,
  not a block.
- Past the references: the result is a proofreader's proof, with each wrong letter marked in the line and its correction
  written in the margin track beside that line (section 5.5).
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
  100 WPM (one character every 120 ms).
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
  large under short keys. Here: `.rt-t-label` at 11 px (13 px in Arabic, 4.3), +0.08 em (a little larger for 4.5:1
  legibility at the app's ink-3), every figure a key over a value.
- The typed label: a block caret **6 by 12 px on 11 px text (0.55 by 1.1 em)**, removed once the label completes. Here:
  `RtLabel` and the wordmark, typed in once with CSS `steps()`, but behind the passage's own 2 px signal caret, so the
  label is typed by the same hand as the run.
- Frame and grid: **1135 px frame, 72 px outer margins (5.6% of 1280)**, four columns of about 284 px, 1 px rules at
  about 1.3:1 (decorative), a **54 px** readout band. Taken as an idea only (a hairline frame with a band across it).
  The proportions here come from the passage instead: a key track, the 44-character measure and a margin track, in
  passage cells, and a band one passage line tall (section 5.2).
- Timings: 86% of transitions at 150 to 260 ms on `ease` or `ease-out`; hovers **180 ms** and **150 ms**; accordions
  **700 ms `(0.16, 1, 0.3, 1)`**; rule draws **520, 700 and 900 ms `(0.3, 0, 0.2, 1)`**, staggered. Here: the same hover
  times and `--rt-ease-panel`. Its smooth rule draws are not taken: rules here advance in steps of one character cell
  (sections 6.1 and 6.3).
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

- `components/rmhtype/styles/tokens.css` holds the `--rt-*` values in three blocks: `.rmhtype-theme` (Night, the
  default), `.rmhtype-theme.app-light` (Day) and `.rmhtype-theme.app-high-contrast` (High contrast). Names start
  `--rt-`. Nothing outside the unit sets an `--rt-*` name, so these blocks have no competitor.
- **The app contract is mapped once, on `.app-theme.rmhtype-theme` (specificity 0,2,0).** `app-theme.css` sets `--app-*`
  names at 0,2,0 in its Day and High contrast blocks (`.app-theme.app-light`, `.app-theme.app-high-contrast`, and the
  `@supports` copies), which would beat a plain `.rmhtype-theme` (0,1,0); that is why today's app shows the stock
  high-contrast ramp. The mapping block is 0,2,0 and comes later in the cascade (`rmhtype.css` imports `app-theme.css`
  first), so it wins in all three appearances, and because it maps to `--rt-*` names it needs no per-appearance copy.
  `app-theme.css` chrome (toaster, banner, peer overlay, scrim, `surface-card`, `app-glass`, Tabs, fields, Switch,
  Dialog) then wears the scheme:

  | App token                                                      | Maps to                                              | Why it matters                                                                                                                                                                               |
  | -------------------------------------------------------------- | ---------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
  | `--app-bg`                                                     | `--rt-ground`                                        |                                                                                                                                                                                              |
  | `--app-bg-subtle`, `--app-surface`                             | `--rt-sheet`                                         |                                                                                                                                                                                              |
  | `--app-surface-hover`, `--app-surface-active`                  | `--rt-well`                                          |                                                                                                                                                                                              |
  | `--app-border`, `--app-border-bright`                          | `--rt-edge` (control boundary, 3:1 or more)          | The site-roles adapter sets `--site-border: var(--app-border)` on every Switch and every `.surface-overlay` (each Dialog), and fields and panels draw `--app-border`. It must be a boundary. |
  | `--app-text`, `--app-text-muted`, `--app-text-dim`             | `--rt-ink`, `--rt-ink-2`, `--rt-ink-3`               |                                                                                                                                                                                              |
  | `--app-accent`, `--app-accent-hover`, `--app-accent-fg`        | `--rt-signal`, `--rt-signal-hover`, `--rt-on-signal` |                                                                                                                                                                                              |
  | `--app-danger`, `--app-success`, `--app-warning`, `--app-info` | `--rt-danger`, `--rt-ok`, `--rt-warn`, `--rt-ink-2`  |                                                                                                                                                                                              |
  | `--app-focus-ring`                                             | `--rt-ink`                                           | High contrast set it to the accent at 0,2,0. `--app-focus-width` stays 3px there.                                                                                                            |
  | `--app-glass-bg`, `--app-gel-body`, `--app-gel-depth`          | `--rt-sheet`                                         | Old `surface-card` and `app-glass` panels were white glass by Day (`rgb(255 255 255 / .85)`). With these, and `--app-jelly-haze: transparent`, they are flat sheets.                         |
  | `--app-radius`, `--app-radius-sm`, `--app-radius-lg`           | `8px`, `6px`, `2px`                                  |                                                                                                                                                                                              |
  | `--app-font-body`                                              | `--rt-font-text`                                     | Old pages read it for body text.                                                                                                                                                             |
  | `--app-font-display`                                           | `--rt-font-mono`                                     | `ChallengesPage`, `TextsPage`, `ProgressPage` and `LessonsIndex` set `fontFamily: 'var(--app-font-display)'` on headings.                                                                    |
  | `--app-font-mono`                                              | `--rt-font-mono`                                     |                                                                                                                                                                                              |

  `--rt-rule` (the decorative hairline) is not an app token. Only RMH Type's own CSS draws it: frame rules, row rules
  and the ruled passage lines.

- **The accent split is fixed in the same block.** The app tier's `:where(.app-theme[data-tier='app'])` block in
  `components/shared/app-theme.css` sets `--site-accent` to `#2997ff` at Night and `#000` by Day, so the kit `Button`
  and `CopyButton` paint blue beside the app's green. `.app-theme.rmhtype-theme` re-points the kit tokens:
  `--site-accent: var(--rt-signal)`, `--site-accent-fg: var(--rt-on-signal)`,
  `--site-accent-hover: var(--rt-signal-hover)`, `--site-surface: var(--rt-sheet)`, `--site-bg: var(--rt-ground)`,
  `--site-border: var(--rt-edge)`, `--site-text: var(--rt-ink)`, `--site-text-muted: var(--rt-ink-2)`,
  `--site-danger: var(--rt-danger)`, `--site-success: var(--rt-ok)`, `--site-warning: var(--rt-warn)`,
  `--site-radius: 8px`, `--site-radius-sm: 4px`, `--site-control-radius: 8px` (the name the kit reads; the tier sets it
  to 24px), and `--site-font-mono: var(--rt-font-mono)` (so `font-mono` utilities on old pages take Martian Mono). It
  does not touch `--site-font-body`, which is the reader's own face. Inside a Dialog, `app-theme.css` sets
  `--site-radius` and `--site-control-radius` from `--app-radius` and `--app-radius-sm` on the content element (0,2,0),
  which the mapping above makes 8 px and 6 px.
- **What the cascade does to kit controls, and the overrides in `styles/kit.css`.** Each rule below was found by reading
  computed styles of today's `/rmhtype/solo` in all three appearances (`rt-revise/probe.mjs`). Every override comes
  after the `app-theme.css` import:

  | Control                                          | What `app-theme.css` does                                                                                                                                                                                                                                                                                                                                                        | Override                                                                                                                                                                                                                                                                                                                                                      |
  | ------------------------------------------------ | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
  | Tabs thumb, Night and Day                        | `.app-theme [data-slot='liquid-tabs']` (0,2,0): thumb `--app-surface-hover`, border `--app-border`. With the scheme that would be well on a track of ink at 7% over the sheet: 1.04:1 (Night), 1.09:1 (Day), so the choice showed by label colour alone.                                                                                                                         | `.rmhtype-theme [data-slot='liquid-tabs'] { --tab-thumb-bg: var(--rt-ink); --tab-thumb-ink: var(--rt-sheet); --tab-thumb-border: var(--rt-ink); }` (0,2,0, later). The chosen option is a capsule of ink with sheet-coloured words. No `.app-light` copy is needed: no Day rule competes, and the tokens change per appearance.                               |
  | Tabs, High contrast                              | `.app-theme.app-high-contrast [data-slot='liquid-tabs']` (0,3,0) fills the thumb with the accent, and `.app-theme.app-high-contrast :is(button, [role='button']):not([data-liquid-material='off'])` (0,4,0) paints every tab label `--app-text`, beating the label rule (0,3,0). Measured today: white words on an emerald thumb; with the scheme, white on `#ff7cc4` is 2.35:1. | `.rmhtype-theme.app-high-contrast [data-slot='liquid-tabs']` (0,3,0, later) sets the same three ink values, and `.rmhtype-theme.app-high-contrast [data-slot='liquid-tabs'] [data-tab-active='true']:has([data-tab-capsule])`, with its link-mode `> :where(a, button)` form (0,5,0), sets `color: var(--tab-thumb-ink)`. One model in all three appearances. |
  | Primary Button, High contrast                    | `.app-high-contrast :is([class~='bg-app-surface'], [data-liquid-surface], button)` (0,2,0) sets every button's background to `--app-surface`; the 0,4,0 rule above sets its ink to `--app-text` and an inset `--app-border-bright` ring. Measured today: Start is `rgb(26,26,26)` with white words.                                                                              | RMH Type's primaries keep their fill. `.rmhtype-theme.app-high-contrast :is(button, a)[data-slot='button'][data-variant='primary']` (0,4,1) sets `background-color: var(--rt-signal); color: var(--rt-on-signal); box-shadow: none`. Default and ghost buttons take the high-contrast repaint as designed (sheet fill, ink words, edge ring).                 |
  | Primary Button hover and press, every appearance | The kit primary's hover is `hover:opacity-88`, which the old spec did not measure (5.66, 5.26 and 6.95:1).                                                                                                                                                                                                                                                                       | `.rmhtype-theme [data-slot='button'][data-variant='primary']:hover:not(:disabled)` sets `opacity: 1; background-color: var(--rt-signal-hover)`, and `:active` sets `--rt-signal-press`, each with a `.app-high-contrast` form above 0,4,1. The hover and press rows in 3.3 are then what renders.                                                             |
  | Switch, every appearance                         | The adapter sets `--site-border: var(--app-border)` on `[data-slot='switch']` itself, so a root re-point of `--site-border` cannot reach it. Its off track is `bg-site-border`, its thumb `--site-bg`.                                                                                                                                                                           | None needed at Night and by Day once `--app-border` is `--rt-edge`: off track edge, thumb ground, on track signal.                                                                                                                                                                                                                                            |
  | Switch, High contrast                            | The 0,2,0 rule above repaints the track `--app-surface` whether on or off (measured today: `rgb(26,26,26)` with `aria-checked="true"`), with a black thumb on it: the state shows only by the thumb's place, at about 1.2:1.                                                                                                                                                     | `.rmhtype-theme.app-high-contrast [data-slot='switch']` (0,3,0) sets `background-color: var(--rt-edge)`, and its `[aria-checked='true']` form (0,4,0) sets `var(--rt-signal)`. The high-contrast inset edge ring stays; the thumb is the ground (black).                                                                                                      |
  | Fields and buttons inside a Dialog               | `.surface-overlay` gets `--site-border: var(--app-border)` and `background: var(--app-glass-bg)`.                                                                                                                                                                                                                                                                                | None needed: with the mapping, borders are edge on the sheet.                                                                                                                                                                                                                                                                                                 |

- **Dialogs that render from the site root.** `useConfirm` and `usePrompt` render from `ConfirmProvider` and
  `PromptProvider` in `components/Providers.tsx`, and their `DialogContent` takes no `container`
  (`components/ui/confirm-dialog-view.tsx`, `prompt-dialog-view.tsx`), so they portal outside `.rmhtype-theme` and
  appear site-themed over the app: the same bug as ChallengeDialog. Chunk 1 makes one kit change: `ConfirmProvider` and
  `PromptProvider` take an optional `container?: HTMLElement | null`, passed to their view's `DialogContent`.
  RmhTypeShell mounts a second pair inside the AppShell root with `container={host}` from
  `useDialogHost('.rmhtype-theme')` (its `sentinel` rendered beside them); the nearest provider wins, so every call in
  the unit lands in the theme: `ChallengesPage` (race a challenge), `GhostControls` `GhostClear` (clear ghosts),
  `TypingStats` (clear key stats), `TextsPage` (change a text, delete a text), `CustomTestPanel` (save a custom text,
  `usePrompt`), and the new ban confirm and ban reason in the room (5.7). A kit unit test renders a provider with a
  container and checks the dialog is inside it.
- **ChatPanel.** `ChatPanel themePrefix="rmhtype"` reads eight variables that are not defined today. tokens.css defines
  them: `--rmhtype-accent: var(--rt-signal-press)`, `--rmhtype-bg: var(--rt-ground)`,
  `--rmhtype-border: var(--rt-edge)`, `--rmhtype-info: var(--rt-ink-2)`, `--rmhtype-surface: var(--rt-sheet)`,
  `--rmhtype-text: var(--rt-ink)`, `--rmhtype-text-dim: var(--rt-ink-3)`, `--rmhtype-text-muted: var(--rt-ink-2)`. The
  accent is the deeper signal because ChatPanel draws it three ways: host names on the ground, a reacted chip's words on
  the accent at 10%, and a hard-coded white Send icon on an accent fill. With `--rt-signal` the chip was 4.36:1 by Day
  and the icon 2.80:1 at Night; with `--rt-signal-press` every one passes (3.3).
- **Colour-vision retints.** The site's `html[data-color-vision=…] :where(.app-theme[data-tier='app']:not(.app-light))`
  sets `--site-success/danger/warning` at 0,1,1, which the 0,2,0 mapping block beats, so the kit keeps reading `--rt-*`.
  tokens.css adds `html[data-color-vision='deuteranopia'] .rmhtype-theme`, `…='protanopia'` and `…='tritanopia'` blocks
  (0,1,1, above the Night block), plus their `.app-light` and `.app-high-contrast` forms (0,2,1, above those blocks),
  that set `--rt-ok` and `--rt-danger` to the values in 3.2.
- The old `--rmhtype-cursor/correct/incorrect/untyped/ghost` tokens and the `.rmhtype-*` passage classes
  (`.rmhtype-passage`, `-char-*`, `-cursor`, `-progress-*`, `-typing-view`, the short-viewport rules) move in chunk 1 to
  `styles/legacy.css`, re-pointed to `--rt-*` so the contrast fixes reach the old pages at once. Their users are
  `RmhTypeSoloPage`, `daily/DailyTyper` (chunk 2), `RmhTypeRoomPage` (chunk 3) and `lessons/LessonRunner` (chunk 4). The
  chunk that removes the last user deletes `legacy.css` and its `@import` (check with
  `rg -n 'rmhtype-(passage|char|cursor|progress-|typing-view|wpm-display|round-info)' components/rmhtype`).
- **Exposing High contrast.** The store type `rmhtype-settings.theme` widens from `'dark' | 'light'` to
  `'dark' | 'light' | 'high-contrast'` (AppShell already maps `'high-contrast'` to `app-high-contrast`). A stored
  `'dark'` or `'light'` still parses, so no migration. The masthead gains the appearance control (section 5.1). The app
  had no theme control before, so high contrast was reachable only through storage; every high-contrast row in 3.3 is
  what the overrides above render.

### 3.2 Colours

Warm paper and warm black, one magenta signal. Hues: signal about 327 deg, danger about 19 deg, ok about 140 deg, warn
about 42 deg.

| Token               | Night (default)                                | Day (`.app-light`)                             | High contrast                               | Role                                                   |
| ------------------- | ---------------------------------------------- | ---------------------------------------------- | ------------------------------------------- | ------------------------------------------------------ |
| `--rt-ground`       | `#0e0e0c`                                      | `#f1ede4`                                      | `#000000`                                   | page                                                   |
| `--rt-sheet`        | `#171714`                                      | `#fbf9f4`                                      | `#0b0b0b`                                   | the proof sheet, panels, dialogs                       |
| `--rt-well`         | `#23231f`                                      | `#e5e0d4`                                      | `#1d1d1d`                                   | insets, hover, the readout band at rest                |
| `--rt-ink`          | `#f3f1ea`                                      | `#16140f`                                      | `#ffffff`                                   | text, typed letters, focus ring, the chosen Tabs thumb |
| `--rt-ink-2`        | `#b6b2a7`                                      | `#47433b`                                      | `#b5b5b5`                                   | untyped passage, secondary text                        |
| `--rt-ink-3`        | `#949086`                                      | `#686359`                                      | `#9e9e9e`                                   | labels, keys, ghost caret                              |
| `--rt-edge`         | `#7a766c`                                      | `#7d776b`                                      | `#cfcfcf`                                   | control boundary (3:1), `--app-border`                 |
| `--rt-rule`         | `color-mix(in srgb, #f3f1ea 13%, transparent)` | `color-mix(in srgb, #16140f 14%, transparent)` | `color-mix(in srgb, #fff 22%, transparent)` | hairlines, ruled lines (decorative, RMH Type CSS only) |
| `--rt-signal`       | `#ff5fae`                                      | `#bd0f78`                                      | `#ff7cc4`                                   | caret, live value, primary fill, the band              |
| `--rt-on-signal`    | `#14060d`                                      | `#ffffff`                                      | `#000000`                                   | everything inside the band, text on a primary          |
| `--rt-signal-hover` | `#ff85c1`                                      | `#a00b65`                                      | `#ffa0d4`                                   | primary hover                                          |
| `--rt-signal-press` | `#e8459a`                                      | `#850853`                                      | `#ff5fb5`                                   | primary press; ChatPanel's accent                      |
| `--rt-danger`       | `#ff8b55`                                      | `#a63500`                                      | `#ffa274`                                   | errors                                                 |
| `--rt-ok`           | `#62d68c`                                      | `#17703a`                                      | `#7dffa2`                                   | met targets, ready                                     |
| `--rt-warn`         | `#e9b949`                                      | `#7f5200`                                      | `#ffd36b`                                   | slow keys (heatmap), clock under a minute              |
| `--rt-caret`        | `var(--rt-signal)`                             | same                                           | same                                        | the passage caret and the label caret                  |
| `--rt-selection`    | signal at 30%                                  | signal at 22%                                  | signal at 40%                               | `::selection`                                          |
| `--rt-wash`         | signal at 14%                                  | signal at 9%                                   | signal at 22%                               | your row, the current nav item                         |

High contrast's `--rt-ink-2` and `--rt-ink-3` were `#ededed` and `#d2d2d2` in the first draft. Typed and untyped letters
then differed by 1.17:1, so in the mode chosen for stronger difference they were told apart by weight alone. At
`#b5b5b5` the step is 2.05:1 (Night and Day 1.87:1), and `--rt-ink-3` moves below it to keep the order of the three
inks; both still clear 4.5:1 on every surface (3.3).

Translucent tokens are written `color-mix(in srgb, var(--rt-signal) 30%, transparent)` and so on. Composited, Night /
Day / High contrast:

| Token                          | over ground                       | over sheet                        | over well                         |
| ------------------------------ | --------------------------------- | --------------------------------- | --------------------------------- |
| rule                           |                                   | `#343330` / `#dbd9d4` / `#414141` |                                   |
| wash                           | `#301923` / `#ecd9da` / `#381b2b` | `#37212a` / `#f5e4e9` / `#412434` | `#422b33` / `#e1cdcc` / `#4f3242` |
| selection                      |                                   | `#5d2d42` / `#edc6d9` / `#6d3855` |                                   |
| Tabs track (ink 7% over sheet) |                                   | `#262623` / `#ebe9e4` / `#1c1c1c` |                                   |

**Text on the wash is `--rt-ink` or `--rt-ink-2`, never `--rt-ink-3` or `--rt-signal`.** Over the ground by Day, ink-3
and signal on the wash are 4.41:1 and 4.43:1; over the well they fall to about 3.9:1. Where the wash is used, the
surface under it is named: the current nav item is on the ground (the masthead); your row on the landing board, the
daily board, the compact race standings and round and final results is on the ground; the wash is never used on the
well. A row's rank, name and figures on the wash are ink, its meta line ink-2, and the current nav item's number turns
from ink-3 to ink-2.

**Inside the band, everything is `--rt-on-signal`.** `.rt-band__body` re-points `--rt-ink`, `--rt-ink-2`, `--rt-ink-3`,
`--rt-signal` and `--rt-caret` to `var(--rt-on-signal)` and sets `--app-focus-ring: var(--rt-on-signal)`, so `RtLabel`,
keys, figures, the label caret, "New best", "Practice, not on the board." and lesson stars all read on-signal there
(7.06 / 5.99 / 8.93:1). These re-points reach only RMH Type's own parts, which read `--rt-*` directly; kit controls read
values resolved at the root. So no control sits in the band: actions, `CopyButton`s and the `<dl>` of figures sit under
it. The focus ring re-point is a guard for any link added later.

Colour-vision retints (`--rt-ok`, `--rt-danger`):

| Mode                     | Night                          | Day                            | High contrast                  |
| ------------------------ | ------------------------------ | ------------------------------ | ------------------------------ |
| deuteranopia, protanopia | ok `#56b4e9`, danger `#ff9a6b` | ok `#005f9e`, danger `#b03000` | ok `#7cc8f2`, danger `#ffad85` |
| tritanopia               | ok `#4ade80`, danger `#ff8080` | ok `#12682f`, danger `#b80015` | ok `#7dffa2`, danger `#ff9a9a` |

The signal is used for six things only: the caret (the passage caret and a label's caret), the live readout value, a new
best, the primary button fill, the band at the end of a run, and the wash on your own row. Never for passage text.
ChatPanel's accent is the deeper `--rt-signal-press` (3.1).

### 3.3 Contrast

Text pairs need 4.5:1 (all text here is under 18.66 px bold or used at body sizes, so the small-text rule applies
throughout). Boundaries and graphics need 3:1. Every row is Night / Day / High contrast, and every high-contrast row is
what renders after the overrides in 3.1, not the token pair alone. Computed by `rt-revise/palette2.mjs`: zero pairs
fail.

**Text on the three surfaces**

| Text          | on ground             | on sheet              | on well               |
| ------------- | --------------------- | --------------------- | --------------------- |
| `--rt-ink`    | 17.10 / 15.75 / 21.00 | 15.89 / 17.49 / 19.68 | 13.95 / 13.97 / 16.86 |
| `--rt-ink-2`  | 9.12 / 8.42 / 10.24   | 8.48 / 9.35 / 9.60    | 7.45 / 7.47 / 8.22    |
| `--rt-ink-3`  | 6.07 / 5.11 / 7.84    | 5.64 / 5.67 / 7.35    | 4.95 / 4.53 / 6.29    |
| `--rt-signal` | 6.90 / 5.13 / 8.93    | 6.42 / 5.70 / 8.37    | 5.63 / 4.55 / 7.17    |
| `--rt-danger` | 8.35 / 5.74 / 10.67   | 7.76 / 6.38 / 10.00   | 6.82 / 5.09 / 8.57    |
| `--rt-ok`     | 10.60 / 5.26 / 16.70  | 9.85 / 5.84 / 15.65   | 8.65 / 4.67 / 13.40   |
| `--rt-warn`   | 10.58 / 5.78 / 14.78  | 9.84 / 6.42 / 13.85   | 8.64 / 5.13 / 11.87   |

**Text on the wash** (only ink and ink-2 are used on it; the other two rows are why)

| Text                     | wash over ground      | wash over sheet       | wash over well (not used) |
| ------------------------ | --------------------- | --------------------- | ------------------------- |
| `--rt-ink`               | 14.40 / 13.60 / 15.41 | 13.12 / 15.04 / 13.79 | 11.40 / 12.12 / 11.27     |
| `--rt-ink-2`             | 7.68 / 7.27 / 7.51    | 7.00 / 8.04 / 6.73    | 6.08 / 6.48 / 5.50        |
| `--rt-ink-3` (not used)  | 5.11 / 4.41 / 5.75    | 4.65 / 4.88 / 5.15    | 4.05 / 3.93 / 4.21        |
| `--rt-signal` (not used) | 5.81 / 4.43 / 6.55    | 5.30 / 4.90 / 5.87    | 4.60 / 3.95 / 4.80        |

**Fills, the band and selection**

| Pair                                                                      | Night / Day / HC    |
| ------------------------------------------------------------------------- | ------------------- |
| `--rt-on-signal` on `--rt-signal` (primary words, everything in the band) | 7.06 / 5.99 / 8.93  |
| `--rt-on-signal` on `--rt-signal-hover` (primary hover, wired in 3.1)     | 8.83 / 7.69 / 11.23 |
| `--rt-on-signal` on `--rt-signal-press` (primary press)                   | 5.42 / 9.74 / 7.56  |
| focus ring (`--rt-on-signal`, band scope) on the band                     | 7.06 / 5.99 / 8.93  |
| `--rt-ink-3` on the band (why the band re-points it)                      | 1.14 / 1.00 / 1.14  |
| `--rt-ink` on the band (why the band re-points it)                        | 2.48 / 3.07 / 2.35  |
| `--rt-ink` on selection over sheet                                        | 9.73 / 11.96 / 8.95 |

**Tabs** (the strip's track is ink at 7% over the sheet; 3.1)

| Pair                                                                                   | Night / Day / HC      |
| -------------------------------------------------------------------------------------- | --------------------- |
| chosen thumb (`--rt-ink`) against the track                                            | 13.38 / 15.16 / 17.03 |
| chosen thumb border (`--rt-ink`) against the track                                     | 13.38 / 15.16 / 17.03 |
| chosen label (`--rt-sheet`) on the thumb                                               | 15.89 / 17.49 / 19.68 |
| unchosen label on its ground (ink-2 on the track; HC: ink on the repainted sheet fill) | 7.14 / 8.11 / 19.68   |

**Switch, fields and buttons** (inside a page or inside a `.surface-overlay`, whose fill is the sheet)

| Pair                                                                     | Night / Day / HC                            |
| ------------------------------------------------------------------------ | ------------------------------------------- |
| off track (`--rt-edge`) against its thumb (`--rt-ground`)                | 4.27 / 3.81 / 13.48                         |
| off track against the sheet around it                                    | 3.96 / 4.23 / 12.63                         |
| on track (`--rt-signal`) against its thumb                               | 6.90 / 5.13 / 8.93                          |
| on track against the sheet around it                                     | 6.42 / 5.70 / 8.37                          |
| field border (`--rt-edge`) against the field fill (ink at 3% over sheet) | 3.71 / 3.98 / 11.99                         |
| field border against the field fill (ink at 3% over ground)              | 4.04 / 3.59 / 12.88                         |
| default Button border (`--rt-edge`) on sheet (Dialog) and ground         | 3.96 / 4.23 / 12.63 and 4.27 / 3.81 / 13.48 |
| `--rt-edge` on well                                                      | 3.48 / 3.38 / 10.82                         |
| primary fill on ground                                                   | 6.90 / 5.13 / 8.93                          |
| primary fill on sheet                                                    | 6.42 / 5.70 / 8.37                          |
| primary hover fill on ground                                             | 8.63 / 6.58 / 11.23                         |
| primary press fill on ground                                             | 5.29 / 8.33 / 7.56                          |

**Rings, carets and the passage**

| Pair                                                                                          | Night / Day / HC                                                    |
| --------------------------------------------------------------------------------------------- | ------------------------------------------------------------------- |
| focus ring (`--rt-ink`) on ground / sheet / well                                              | 17.10 / 15.75 / 21.00; 15.89 / 17.49 / 19.68; 13.95 / 13.97 / 16.86 |
| focus ring on the wash over ground                                                            | 14.40 / 13.60 / 15.41                                               |
| caret (`--rt-caret`) on sheet                                                                 | 6.42 / 5.70 / 8.37                                                  |
| ghost caret (`--rt-ink-3`) on sheet                                                           | 5.64 / 5.67 / 7.35                                                  |
| rival caret (`--rt-ink-2`) on sheet                                                           | 8.48 / 9.35 / 9.60                                                  |
| dimmed passage after lost focus (`--rt-ink-3`) on sheet                                       | 5.64 / 5.67 / 7.35                                                  |
| typed (`--rt-ink`) against untyped (`--rt-ink-2`): the luminance step, beside the weight step | 1.87 / 1.87 / 2.05                                                  |

The passage on ruled lines is a bound. Text never sits on the rule: with line-height 1.9 the rule is about 0.35 em below
the lowest descender. The bound is measured as if it did:

| Pair                                         | Night / Day / HC      |
| -------------------------------------------- | --------------------- |
| untyped (`--rt-ink-2`) on sheet + rule       | 5.95 / 6.97 / 5.00    |
| typed (`--rt-ink`) on sheet + rule           | 11.15 / 13.04 / 10.26 |
| error letter (`--rt-danger`) on sheet + rule | 5.45 / 4.75 / 5.21    |

**KeyHeatmap** (kept, with one change in chunk 4: the key's small figure moves from `text-site-text-muted`, which is
ink-2, to `text-site-text`, ink). The tint is `color-mix(in oklab, <token> 26 / 34 / 46%, transparent)` over the sheet
or the ground. Ink on each tint:

| Key                                                | over sheet           | over ground           |
| -------------------------------------------------- | -------------------- | --------------------- |
| fast (ok at 26%)                                   | 8.88 / 11.90 / 9.86  | 9.82 / 10.89 / 11.15  |
| slow (warn at 34%)                                 | 7.15 / 10.32 / 7.99  | 7.83 / 9.50 / 8.94    |
| weak (danger at 46%)                               | 6.12 / 7.95 / 6.84   | 6.58 / 7.40 / 7.48    |
| deuteranopia, protanopia: fast                     | 9.68 / 11.61 / 11.46 | 10.68 / 10.60 / 12.92 |
| deuteranopia, protanopia: weak                     | 5.71 / 7.94 / 6.48   | 6.14 / 7.38 / 7.09    |
| tritanopia: fast                                   | 8.77 / 11.67 / 9.86  | 9.70 / 10.66 / 11.15  |
| tritanopia: weak                                   | 6.32 / 6.90 / 6.98   | 6.79 / 6.40 / 7.64    |
| the old ink-2 figure on a weak key, for the record | 3.27 / 4.25 / 3.34   |                       |

**ChatPanel** (accent `--rt-signal-press`, 3.1; in high contrast its buttons take the repaint)

| Pair                                                           | Night / Day / HC        |
| -------------------------------------------------------------- | ----------------------- |
| host name (accent) on ground                                   | 5.29 / 8.33 / 7.56      |
| reacted chip: accent words on accent at 10% over ground        | 4.85 / 6.94 / 6.92      |
| the same with `--rt-signal` as accent, for the record          | 6.17 / 4.36 / 8.07      |
| Send icon (hard-coded white) on the accent fill (graphic, 3:1) | 3.65 / 9.74 / repainted |
| the same on `--rt-signal`, for the record                      | 2.80 / 5.99 / repainted |
| chip border (`--rt-edge`) on ground                            | 4.27 / 3.81 / 13.48     |

**Colour-vision retints** (text, 4.5:1)

| Pair             | on ground            | on sheet             | on well             |
| ---------------- | -------------------- | -------------------- | ------------------- |
| deut/prot ok     | 8.37 / 5.74 / 11.40  | 7.78 / 6.38 / 10.69  | 6.83 / 5.09 / 9.15  |
| deut/prot danger | 9.28 / 5.50 / 11.57  | 8.63 / 6.11 / 10.84  | 7.57 / 4.88 / 9.29  |
| trit ok          | 11.09 / 5.90 / 16.70 | 10.31 / 6.55 / 15.65 | 9.05 / 5.23 / 13.40 |
| trit danger      | 7.96 / 5.90 / 10.34  | 7.40 / 6.55 / 9.69   | 6.50 / 5.23 / 8.30  |

**Decorative, exempt:** sheet against ground 1.08 / 1.11 / 1.07; rule against sheet 1.42 / 1.34 / 1.92; the Tabs track
against the sheet 1.19 / 1.15 / 1.16; the wash against the ground 1.19 / 1.16 / 1.36. None is a control boundary or the
only mark of a state: every control carries `--rt-edge`, a signal fill or an ink thumb, and the wash always comes with a
bar and a word (3.4). No text crosses a rule: column rules are drawn only in the gutters between tracks (5.2), and the
passage's ruled lines sit under the descenders.

### 3.4 State, never by colour alone

| State                            | Colour                                | Shape, glyph or word                                                                                                                                                                                                                                                                        |
| -------------------------------- | ------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Untyped letter                   | `--rt-ink-2`                          | weight 400                                                                                                                                                                                                                                                                                  |
| Typed, correct                   | `--rt-ink`                            | weight 640 (inked), plus the luminance step (1.87 / 1.87 / 2.05:1 against untyped). In a passage outside Martian Mono's coverage (5.4), a static 1 px solid underline in place of the weight step                                                                                           |
| Typed, wrong                     | `--rt-danger`                         | weight 400, 2 px wavy underline (`text-decoration: underline wavy 2px`, offset 0.18 em), and the run's error count in the readout. A wrong space shows a danger middle dot (`·`, U+00B7, in Martian Mono's Latin file) centred in its cell, drawn by `::after` so the advance never changes |
| Current letter                   | caret in `--rt-caret`                 | a 2 px bar (or a 0.55 em block, the existing setting) before it                                                                                                                                                                                                                             |
| Ghost (your best)                | `--rt-ink-3`                          | dotted 2 px bar, and the readout line "Against best +1.2"                                                                                                                                                                                                                                   |
| Rival in a race                  | `--rt-ink-2`                          | thin bar tagged with the rival's initials                                                                                                                                                                                                                                                   |
| New best                         | `--rt-signal` band                    | the words "New best" in the band, in `--rt-on-signal`                                                                                                                                                                                                                                       |
| Your row on a board              | `--rt-wash`                           | a 3 px inline-start bar, "(you)" and `aria-current="true"`; its words in ink and ink-2 only (3.2)                                                                                                                                                                                           |
| Rank 1                           | `--rt-ink`                            | a 3 px inline-start bar, weight 640, and the rank figure "1" (no medal emoji)                                                                                                                                                                                                               |
| Rank moved (rooms, from round 2) | `--rt-ok` or `--rt-danger`            | `▲ 2` or `▼ 1`, with sr-only "Up 2 places" (plural keys, 7.1)                                                                                                                                                                                                                               |
| Ready in a room                  | `--rt-ok`                             | check icon and the word "Ready"                                                                                                                                                                                                                                                             |
| Connection                       | dot                                   | a word: "Live", "Connecting" or "Offline"                                                                                                                                                                                                                                                   |
| Chosen option (Tabs)             | ink capsule                           | a filled capsule of ink with sheet-coloured words (13.38:1 or more against the track, the same in every appearance, 3.1) and `aria-selected`                                                                                                                                                |
| Current nav item                 | `--rt-wash`                           | 2 px underline and `aria-current="page"`; its number turns ink-2                                                                                                                                                                                                                            |
| Clock under a minute (daily)     | `--rt-warn`                           | the key changes from "Time left" to "Under a minute"                                                                                                                                                                                                                                        |
| Lesson star                      | `--rt-signal` (on-signal in the band) | filled vs outline star; `role="img"` label "2 of 3 stars" (kept)                                                                                                                                                                                                                            |
| Heatmap key                      | success, warning, danger              | the figure on the key (now in ink, 3.3) and the existing legend and sr-only readings (kept)                                                                                                                                                                                                 |
| Switch                           | edge or signal track                  | the thumb's place (start or end) and `aria-checked`; in high contrast the track keeps its colours (3.1)                                                                                                                                                                                     |
| Appearance                       | ink capsule                           | the kit Tabs capsule and `aria-selected`, as every switcher                                                                                                                                                                                                                                 |

### 3.5 Radii, depth and materials

| Token                 | Value                                                                                                     | Used by                                                                                          |
| --------------------- | --------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------ |
| `--rt-radius-frame`   | `0`                                                                                                       | the frame, the proof sheet, the readout band                                                     |
| `--rt-radius-tag`     | `4px`                                                                                                     | keycaps, initials chips, rival tags, the room-code chip                                          |
| `--rt-radius-control` | `8px`                                                                                                     | buttons, inputs, Tabs, dialogs (via `--site-radius`, `--site-control-radius` and `--app-radius`) |
| `--rt-hairline`       | `1px solid var(--rt-rule)`                                                                                | frame rules in the gutters, row rules (decorative; never a control boundary)                     |
| `--rt-depth-night`    | none                                                                                                      | Night separates by value steps (ground, sheet, well) plus hairlines                              |
| `--rt-depth-day`      | `0 1px 0 var(--rt-rule), 0 24px 48px -32px rgb(20 18 14 / 0.28)`                                          | the proof sheet by Day                                                                           |
| `--rt-depth-hc`       | none; `--rt-edge` 1 px outline on the sheet                                                               | High contrast                                                                                    |
| `--rt-ruled`          | `repeating-linear-gradient(to bottom, transparent 0 calc(1lh - 1px), var(--rt-rule) calc(1lh - 1px) 1lh)` | ruled passage lines; `background-position-y` aligns the rule 0.35 em under the baseline          |

Materials: paper (sheet), ink (text and inked letters), rule (hairline), signal (the one colour). No blur, no glass, no
grain, no gradients except the ruled lines.

---

## 4. Type

### 4.1 Families (three rendered, two counted by the ratchet)

- **Martian Mono** (variable, `wdth` 75 to 112.5, `wght` 100 to 800), for the passage, figures, labels, headings,
  buttons and the wordmark. Measured advance: **0.60 em at `wdth` 75, 0.65 at 87.5, 0.70 at 100, 0.75 at 112.5,
  identical at every weight from 100 to 800**, so the inking weight step never moves a Martian Mono letter. That holds
  only for glyphs in Martian Mono: a character that falls back to another face (Arabic to Vazirmatn, which is
  proportional; a symbol outside its subsets) widens with weight, so the weight step is used only on passages Martian
  Mono covers in full (5.4). Slashed zero; `1`, `l` and `I` distinct. Geist Mono and JetBrains Mono were checked: both
  have one width only (0.60 em), so they cannot carry three widths in one family.
- **Vazirmatn** (variable, `wght` 100 to 900), Arabic subset only, as the second face in both stacks, so Arabic labels
  and sentences get a face drawn with the same open forms instead of whatever the OS supplies.
- **The reader's own face** (`var(--site-font-body)`, chosen in site settings; DM Sans unless they chose another) for
  sentences: notes, empty states, intros, chat, member text, the toaster and the connection banner. It renders, so the
  unit shows three families: Martian Mono, Vazirmatn and the reader's face. That is within design.md section 3's cap of
  three. The ratchet counts two, because a `var()` that is not `--font-*` is left to review; this paragraph is that
  review.

Stacks, in `styles/tokens.css`:

```css
--rt-font-mono: 'Martian Mono', 'Vazirmatn', 'Martian Mono Fallback', ui-monospace, monospace;
--rt-font-text: 'Vazirmatn', var(--site-font-body);
```

Vazirmatn carries only the Arabic `unicode-range`, so Latin in `--rt-font-text` falls through to the reader's face.

Widths, always literal (the type ratchet counts a `var()` inside `font-stretch` as one "dynamic" width): `75%` for
labels and keycaps, `87.5%` for the passage, headings, data and buttons, `112.5%` for display figures. Three widths and
three rendered families: inside design.md section 3's cap of three and three, with no ratchet entry. DM Mono leaves the
unit (`--app-font-mono` and `--site-font-mono` map to `--rt-font-mono`, 3.1). DM Sans stays only as the reader's default
face for sentences.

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
      against: 'Liberation Mono',
    },
  }
  ```

  `against` makes the generated header say the numbers were measured against Liberation Mono, not Arial, as the
  calculator's Geist Mono group already does.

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
  700), so the numbers are reproducible. The calculator's work has already added the mono candidate list
  (`MONO_LOCAL_SOURCES`, Liberation Mono as the metric source) and a `geist-mono` entry; the `martian-mono` entry reuses
  that list.
- **Preload.** The route preloads the Martian Mono Latin `wdth` file only (38,492 B), in `head().links`, with the
  pattern of `app/routes/rmh-capital.tsx`:
  `import martianLatin from '@/app/fonts/vendor/@fontsource-variable/martian-mono/files/martian-mono-latin-wdth-normal.woff2?url'`
  and `preloadFont(martianLatin)` from `lib/fonts/self-hosted.ts`. Vazirmatn is not preloaded.
- **CREDITS.** `app/fonts/CREDITS.md` gains a section "RMH Type (the proof, `/rmhtype`)" with two rows in the existing
  table shape: Martian Mono (`@fontsource-variable/martian-mono`, 5.3.1, OFL-1.1, The Martian Mono Project Authors,
  licence in `LICENSE` beside the files; used by `app/fonts/rmhtype.css`; subsets by `unicode-range`, Latin preloaded;
  taken 2026-12-09) and Vazirmatn (`@fontsource-variable/vazirmatn`, 5.3.1, OFL-1.1, The Vazirmatn Project Authors;
  Arabic subset only; not preloaded; taken 2026-12-09).
- **The shelf (SR7).** Vazirmatn has a row in docs/design-sources.md section 4 (Fonts); Martian Mono has none, and
  Fontsource is `per item`. Chunk 1 adds a Fonts row in the same commit: Martian Mono
  (https://github.com/evilmartians/mono), "A variable monospace with width and weight axes", OFL-1.1, `credit`, with the
  note "RMH Type's face (app/fonts/rmhtype.css); four widths, one advance per width at every weight". The licence is
  read again at the source on the day it is taken (SR5).

### 4.3 Scale

Named classes in `components/rmhtype/styles/type.css`, used by name (never `text-[…]`, which
`local/no-arbitrary-type-size` refuses). Kit controls (Button, Input, Select, Tabs, Dialog) keep the kit's own size and
take the family from `--rt-font-mono` through `.rmhtype-theme [data-slot]` (sentences in a Dialog body use
`--rt-font-text`).

| Class                  | Family, width, weight     | Size / line-height                                | Tracking           | Used for                                                      |
| ---------------------- | ------------------------- | ------------------------------------------------- | ------------------ | ------------------------------------------------------------- |
| `.rt-t-display`        | mono 112.5% 760           | `clamp(4rem, 2rem + 8vw, 9rem)` / 0.9             | -0.04em            | the result WPM                                                |
| `.rt-t-count`          | mono 112.5% 800           | `clamp(8rem, 30vh, 18rem)` / 0.85                 | -0.04em            | countdown numerals                                            |
| `.rt-t-figure`         | mono 112.5% 700           | `clamp(2rem, 1.5rem + 2vw, 3rem)` / 1             | -0.02em            | readout values, result figures, stats                         |
| `.rt-t-title`          | mono 87.5% 640            | `clamp(1.75rem, 1.2rem + 2vw, 2.75rem)` / 1.05    | -0.02em            | screen titles (h1)                                            |
| `.rt-t-head`           | mono 87.5% 600            | 1.125rem / 1.3                                    | 0                  | section heads (h2)                                            |
| `.rt-t-passage`        | mono 87.5% 400, typed 640 | `clamp(1.25rem, 0.95rem + 1.1vw, 1.875rem)` / 1.9 | 0                  | the passage; measure `var(--rt-measure)`, 44 cells (5.2)      |
| `.rt-t-passage-lesson` | mono 87.5% 400, typed 640 | `clamp(1.5rem, 1rem + 2vw, 2.5rem)` / 1.6         | 0                  | the one-line lesson passage                                   |
| `.rt-t-data`           | mono 87.5% 450            | 0.875rem / 1.4                                    | 0                  | table cells, meta lines; `font-variant-numeric: tabular-nums` |
| `.rt-t-button`         | mono 87.5% 600            | 0.9375rem / 1                                     | 0                  | applied to kit Button through `[data-slot='button']`          |
| `.rt-t-label`          | mono 75% 600              | 0.6875rem / 1.5                                   | +0.08em, uppercase | keys over values, column heads, the nav                       |
| `.rt-t-key`            | mono 75% 600              | 0.8125rem / 1                                     | 0                  | keycaps (LessonKeyboard, KeyHeatmap)                          |
| `.rt-t-mark`           | mono 87.5% 700            | 1rem / 1                                          | -0.01em            | the wordmark                                                  |
| `.rt-t-body`           | `--rt-font-text` 400      | 0.9375rem / 1.55                                  | 0                  | sentences                                                     |
| `.rt-t-small`          | `--rt-font-text` 400      | 0.8125rem / 1.45                                  | 0                  | notes, footnotes                                              |

`:lang(ar)` drops `text-transform` and tracking on `.rt-t-label` (Arabic has no case, and tracking breaks joining) and
raises it to `0.8125rem` (13 px), because 11 px Vazirmatn is hard to read; `.rt-t-label` boxes have no fixed inline
size, so nothing clips. At 390 the passage is 20 px (0.65 em is 13 px a character; 26 characters a line in a 350 px
column); at 1280 it is 29.3 px (44 characters fill 837 px). The result figure "250.0" at 390 is 5 by 0.75 by 64 px = 240
px, which ends the clipping the map found ("123.07").

---

## 5. Layout

Every screen below is specified at 390 and 1280, the frame also at 1119 and 1120 (its breakpoint, 5.2) and the masthead
at 768, 1279 and 1280 (its breakpoint, 5.1). Rules that hold everywhere:

- Logical properties only (`margin-inline`, `padding-block`, `inset-inline-start`, `text-align: start`). The physical
  `text-left`, `ml-auto`, `text-right` and `paddingLeft` the map found are replaced.
- Targets: 44 px on coarse pointers (`pointer-coarse:h-11` on the kit Button already; rows, nav links, keys and chips
  that act are at least 44 px tall). Fine pointers may use the kit's 36 px.
- Keyboard and touch parity: every control reachable in order; the focus ring is the app's `:focus-visible` outline in
  `--rt-ink` (`--app-focus-ring`); Esc and Enter keep their run meanings, and every action that has a key also has a
  visible control (the back control, Restart, Leave lesson, Keep typing), because a phone's soft keyboard has no Esc.
- Screen reader: one h1 per screen; figures are `<dl>` with the key as `<dt>`; the live WPM is not announced on every
  keystroke (an `aria-live="polite"` summary is spoken at the end of the run); the visual passage is `aria-hidden` and
  read from a plain copy (5.4); boards are tables (5.3).
- Controls are the kit's: `Button`, `IconButton`, `CopyButton`, `Input`, `Textarea`, `Select`, `Switch`, `Tabs` (every
  switcher, including Difficulty, Length and the appearance control, per components/CLAUDE.md), `Slider`, `Dialog` (with
  `container` from `useDialogHost('.rmhtype-theme')`), `useConfirm`, `usePrompt` (through the themed providers, 3.1),
  `Skeleton`. One kit change and no new shared component: `ConfirmProvider` and `PromptProvider` take a `container`.
- Short viewports (`@media (max-height: 32rem)`): the readout band shows only WPM, the ruler and round line hide, and
  the passage fuses with the capture layer, as today. The typing view keeps
  `height: calc(100dvh - var(--kb-inset, 0px))`.
- Full-screen rules (components/CLAUDE.md, design-language section 12): landing, lobby, results, progress, texts,
  challenges and the lesson index are `.app-page` (the document scrolls); the typing views are `.app-viewport`. Nothing
  new is `position: fixed`; the end of a run is held inside the page (6.5).

### 5.1 Shell: `RtMasthead` (every screen)

`components/rmhtype/kit/RtMasthead.tsx`, rendered by `RmhTypeHeader`, which keeps its current props (`backLabel`,
`backHref`, `onBack`, `roomCode`) so pages need no change in chunk 1. `AppHeader` (shared with RMH Study and RMH Tube)
is not modified.

- **At 80rem (1280 px) and wider:** a bar one passage line tall (`max(3.5rem, var(--rt-line))`, 56 px at 1280) inside
  the frame, on the ground, with a hairline under it that draws in on first paint.
  - Inline-start: the back control, then the wordmark. The back control is a ghost Button with a rtl-flipped arrow and
    `backLabel`, wired to `backHref` (a Link) or `onBack`. When the target is the landing (`backHref="/rmhtype"`), the
    wordmark is that link and no second control is drawn, so the literal "RMH Type" back labels on six pages disappear.
    In a room the back control is "Leave room" with the current leave behaviour. The wordmark "RMH Type" (`.rt-t-mark`)
    links to `/rmhtype` and is typed in once on the first visit of the session (`RtLabel`).
  - Centre: the numbered nav, `<nav aria-label="RMH Type sections">`: `01 Solo`, `02 Race`, `03 Daily`, `04 Lessons`,
    `05 Texts`, `06 Challenges`, `07 Progress` (`.rt-t-label`, numbers in `--rt-ink-3`). The current item has the wash
    (over the ground), a 2 px underline and `aria-current="page"`, and its number turns ink-2 (3.2). This is the first
    inbound link to Texts and Challenges.
  - Inline-end: the connection state (dot plus a word: "Live", "Connecting", "Offline"), shown only on screens that use
    the socket (landing, solo, race, room), so daily and progress no longer show a grey "offline" dot; the appearance
    control, kit `Tabs` with `iconOnly` (Moon, Sun, Contrast icons; the words "Night", "Day" and "High contrast" are
    their sr-only labels and tooltips; `aria-label="Appearance"`), so it is a switcher like every other; and an "Apps"
    link back to the site.
  - In a room: the nav is replaced by the room code in a `CopyButton` chip (`--rt-radius-tag`).
- **Under 80rem (1279, 768 and 390):** the same bar with the back control, the wordmark, the connection dot with its
  word in a `sr-only` span (shown visibly when not "Live"), and a "Menu" Button. Menu opens the kit `Dialog`
  (`mobileFullscreen`, `container` from `useDialogHost`): the seven nav items as 52 px rows with their numbers, the
  appearance Tabs with words beside the icons, and "Apps". Closing returns focus to Menu. The breakpoint is measured,
  not picked: at 11 px, 75% width and +0.08 em a label character is 7.5 px, so the seven items with their numbers and 8
  px padding take about 590 px; the wordmark (83), the longest back label ("Back to lessons", about 140), the appearance
  Tabs (128), the longest connection word (102), Apps (56) and the gaps (80) bring the bar to about 1,180 px. The
  frame's inner width is 1,223 px at 1280 and 1,145 px at 1200, so the nav shows from 80rem. Shots at 768 and 1279
  (Menu) and 1280 (nav).
- **Focus mode:** while a run is typing, the nav fades to 0 and is `inert`; only the nav is `inert`, so the back control
  and the wordmark stay usable, as do the Restart and Leave lesson controls in the margin track. It returns at the end
  of the run. The masthead reads `runActive` from the store, which `RtCapture` sets on the first keystroke and clears
  when the run ends or the view unmounts.
- `RmhTypeShell` also shows store notices as toasts (5.12) and mounts the themed `ConfirmProvider` and `PromptProvider`
  (3.1).

### 5.2 Frame: `RtFrame`

`components/rmhtype/kit/RtFrame.tsx`. The frame is counted in the passage's own units, so every screen is laid out on
the grid the passage is set on. The tokens live on the theme root:

- `--rt-passage-size: clamp(1.25rem, 0.95rem + 1.1vw, 1.875rem)` (20 px at 390, 29.3 px at 1280);
- `--rt-cell: calc(0.65 * var(--rt-passage-size))`, one passage character (13 px at 390, 19.0 px at 1280);
- `--rt-line: calc(1.9 * var(--rt-passage-size))`, one passage line (38 px at 390, 55.6 px at 1280);
- `--rt-measure: calc(44 * var(--rt-cell))`, the passage measure (837 px at 1280).

**At 70rem and wider:** three tracks.
`grid-template-columns: [key] calc(4 * var(--rt-cell)) [measure] var(--rt-measure) [margin] minmax(calc(9 * var(--rt-cell)), 1fr)`,
`column-gap: var(--rt-cell)`, `padding-inline: calc(1.5 * var(--rt-cell))`,
`max-inline-size: calc(72 * var(--rt-cell))`, `margin-inline: auto`. At 1280: a 76 px key track (section and line
numbers, as a proof numbers its lines), the 837 px measure, and a margin track of 272 px (figures, notes, the
proofreader's marks). The tracks need 59 cells plus 3 of padding; that fits from 1,100 px, so the breakpoint is 70rem.
**Under 70rem:** one track, `padding-inline: max(1.25rem, calc(1.5 * var(--rt-cell)))`; keys sit over values and the
margin's content follows the measure's. At 390 the column is 350 px, 26 passage characters.

- Rules: a 1 px `--rt-rule` line in the middle of each gutter, drawn by `::before` on the measure and margin tracks at
  `inset-inline-start: calc(var(--rt-cell) / -2)`. Rules sit only in gutters, so no text crosses one (3.3). Row rules
  run under rows, between them.
- Vertical rhythm: section spacing is two passage lines (`calc(2 * var(--rt-line))`: 111 px at 1280, 76 px at 390), and
  the readout band is one line tall (`max(3.5rem, var(--rt-line))`).
- Sections are numbered: the number (`01`, an `RtLabel`) sits in the key track beside a `.rt-t-title` in the measure
  track; under 70rem it sits over the title.

### 5.3 Landing (`RmhTypeLanding`)

- **Hero, the line you can type (1280):** on a sheet across the measure track, the specimen line
  (`t('rmhtype-race:hero-line')`, "Type the passage. Beat your best.") set in `.rt-t-passage` on ruled lines, with the
  `RtLabel` "Type this line" in the key track (over the line under 70rem). It is a real `Passage` with an `RtCapture`
  (stream mode, 5.4): no network, no score, no key stats. The capture is not focused on arrival, so a screen reader
  keeps its place and nobody's first key press is taken; a click or tap on the line, or Tab, focuses it and the caret
  appears. Each letter inks as it is typed. On the last letter the line's WPM is placed in the margin track (key "WPM",
  `.rt-t-figure`, `rt-place`), and the line stays inked. Esc clears it. Enter while focus is in the hero (the capture or
  its buttons) goes to `/rmhtype/solo`; Enter elsewhere on the page does nothing special, so an NVDA browse-mode Enter
  cannot start a run. Under the line: the primary "Start a run" (signal fill, to `/rmhtype/solo`) with a `kbd` "Enter"
  beside it, and a ghost "Race a friend" (to `/rmhtype/multiplayer`). On arrival the line arrives word by word
  (`rt-word-in`); under Still it is simply there and inks at once. At 390 the line wraps to two ruled lines and a tap
  opens the soft keyboard.
- **Index:** a numbered list of the modes as 72 px rows on rules (01 Solo, 02 Race, 03 Daily, 04 Lessons, 05 Texts, 06
  Challenges, 07 Progress), each a link with a one-line description in `.rt-t-small` and its status. At 1280 the number
  sits in the key track, the name and description in the measure track, the status in the margin track. At 390 each row
  stacks. Daily shows `DailyEntry`'s "Done today, 56 WPM" (a new key, `rmhtype-race:daily-done-wpm`, 7.3) or "Not done
  today"; Lessons shows the next lesson's name as words (no `LessonStars`, which stay chunk 4's). This replaces the five
  cards and the orphan.
- **Board:** one `RtStandings` with kit `Tabs` "Easy", "Medium", "Hard" (translated names), in place of three tables, on
  the ground. `RtStandings` is a `<table>` with an sr-only `<caption>` ("Best runs, Easy"), `<th scope="col">` heads in
  `.rt-t-label`, and rows at a 52 px pitch. Columns at 1280: rank, player (initials chip plus name in the reader's face,
  `dir="auto"` + `isolate()`), score, best WPM, accuracy, runs. At 390: rank, player, best WPM, score; accuracy and runs
  move to a meta line under the name. Your row has the wash (ink and ink-2 words only), a 3 px bar, "(you)" and
  `aria-current="true"`. Rank 1 by bar, weight and figure; no emoji. Connecting: six skeleton rows at the 52 px pitch.
  Empty: "No scores yet." and a "Start a run" link, underlined because it sits in running text (design.md section 3).
- **Redirect** to a held room: unchanged.

### 5.4 The passage (`Passage`, every run)

`components/rmhtype/kit/Passage.tsx` renders the text for solo, room, daily and lesson runs and the landing's line.

- **Tokens:** the text is split into words (a run of non-space characters plus its trailing space) and forced breaks.
  Each word is `<span class="rt-word">` (`display: inline-block; white-space: pre; max-inline-size: 100%`), each letter
  `<span class="rt-ch" data-s="u|c|x">` (untyped, correct, wrong), inline-block inside its word so the lift can
  translate it. Line breaks fall between words.
- **Words longer than a line:** an inline-block word cannot break, and at 390 a line holds 26 characters, while the
  shipped code snippet `rs-count` holds `s.split_whitespace().count()` (28) and member texts can hold URLs. Passage
  reads the block's column count once per passage and on resize (`ResizeObserver`; `floor(inline size / cell width)`,
  the cell width read from one measuring span), and splits any token longer than that into chunks of at most that many
  characters, each its own `rt-word`. The chunks keep the lift and the weight step. A token re-splits only when the
  column count changes. A unit test splits a 40-character token at 26 columns into 26 and 14; chunk 2 adds a 390 shot of
  the `rs-count` snippet.
- **Two inking modes, chosen once per passage.** `weight` when every character is in Martian Mono's coverage and no
  character is in a joining script: the weight step and the lift (6.6). `mark` otherwise (an Arabic member text falls to
  Vazirmatn, which is proportional, so a weight step widens it: one measured phrase went from 912.5 to 931.0 px between
  400 and 640 and reflowed as it was typed, and the الله ligature broke at a weight boundary): letters stay
  `display: inline` (shaping survives), typed letters change colour and gain a static 1 px solid underline
  (`text-underline-offset: 0.25em`), so every advance stays fixed and a typed letter is still more than a colour. Errors
  keep the 2 px wavy danger underline in both modes, so wrong (wavy) and right (solid) differ in shape. Coverage is the
  `unicode-range` of the three Martian Mono files the route loads (Latin, Latin-ext, Cyrillic), kept in
  `components/rmhtype/kit/martian-coverage.ts`, with a unit test that reads `app/fonts/rmhtype.css` so the two never
  drift.
- **Newlines:** a newline renders a return mark and a `<br>`. The mark is not a glyph (`↵`, U+21B5, and `→` are outside
  Martian Mono's Latin subset and would fall back to a face with no weight axis): it is an empty inline-block one cell
  wide whose `::before` draws a hook with a 0.12 em `border-inline-end` and `border-block-end` in `--rt-ink-3`. Leading
  indentation in code is its own space-only word.
- **Direction:** `dir="auto"` on solo and member texts (as today), `lang="en" dir="ltr"` on daily and lessons.
- **Ruled lines:** the passage block has `background-image: var(--rt-ruled)`; the line-height is 1.9.
- **Caret:** one absolutely positioned bar (`PassageCaret`, 2 px by 1.2 em, `--rt-caret`, or a 0.55 em block if the
  setting asks), not a border on a span. On each keystroke it reads the current letter's `offsetLeft`, `offsetTop` (and
  `offsetWidth` in RTL) once, and sets `transform: translate(x, y)`. It glides on the same line (`--rt-dur-glide`, 90 ms
  ease-out) and jumps with no glide when the line changes.
- **Ghost and rivals:** the ghost is a dotted 2 px bar in `--rt-ink-3`; room rivals are thin bars in `--rt-ink-2` with
  initials drawn by `::after { content: attr(data-rival) }` in a 4 px-radius tag above the line (`.rt-t-key`, ink-2 on
  the well). Both are positioned like the caret, from `PlayerProgress.charsTyped`, and move on `--rt-dur-glide`.
- **Capture:** `RtCapture` (`components/rmhtype/kit/RtCapture.tsx`) is the input that takes the typing: a real `<input>`
  (or `<textarea>` for code) laid over the passage block (`position: absolute; inset: 0; opacity: 0; font-size: 16px` so
  iOS does not zoom; `caret-color: transparent`;
  `autocomplete="off" autocorrect="off" autocapitalize="off" spellCheck={false} inputMode="text"`;
  `enterKeyHint="enter"` on code passages and `"done"` otherwise). Its accessible name is the existing
  `c-rmhtype:field-typing` ("Type the passage"), and it is `aria-describedby` the passage's plain copy. It is not
  readOnly, so a tap on the passage opens the soft keyboard; this fixes daily and lessons on phones. One model, in two
  modes:
  - **The value is kept, never reset during a run.** The input holds what has been committed. On each `input` event
    RtCapture diffs the new value against the last committed string (the common prefix, then deletions, then insertions)
    and reports the difference. It never writes the value while a composition is open (from `compositionstart` to
    `compositionend`, or while `e.isComposing`), so Android Gboard, which sends Latin letters as `insertCompositionText`
    with the whole word so far (`h`, `he`, `hel`), keeps its composition. Letters composed so far are shown as typed as
    they arrive (the diff runs on every `input` event); the composed text is committed on `compositionend`, and if the
    keyboard replaced the word there, the diff reports the deletions and insertions like any edit.
    `insertReplacementText` (iOS autocorrect, a suggestion tapped) is the same diff.
  - **Smart punctuation:** an inserted `’ ‘` maps to `'`, `“ ”` to `"`, and `– —` to `-`, when the passage's character
    at that index is the ASCII one, so iOS Smart Punctuation cannot fail a straight-quote passage.
  - **`mode: 'value' | 'stream'`, an explicit prop.** `value` (solo and rooms): RtCapture calls `onValue(next)`; the
    page applies `backspaceIndent` and `autoIndent` for code and returns the accepted value, which RtCapture writes back
    only if it differs and no composition is open. `stream` (daily, lessons, the landing line): RtCapture calls
    `onType(char, at)` for each inserted character and `onBackspace(at)` for each deleted one, and mirrors the run's
    `typed()` back into the value under the same rule.
  - **`keydown`** stays for Esc, Enter and a held key: a printable key with `e.repeat` is `preventDefault`ed (a held key
    is not typing, as today in daily and lessons), and arrow, Home and End keys are `preventDefault`ed so the insertion
    point stays at the end; `select` events move it back to the end when no composition is open. `keydown` with
    `isComposing` or `key === 'Unidentified'` is ignored. Paste, copy, cut and drop are blocked as today.
  - Unit tests in `components/rmhtype/kit/__tests__/RtCapture.test.tsx` replay recorded event sequences: Gboard
    composition (`compositionstart`, `insertCompositionText` h, he, hel, hello, `compositionend`, `insertText` space),
    Gboard replacing a word at `compositionend`, iOS `insertReplacementText`, iOS smart quotes against a straight-quote
    passage, a held key, Backspace by `deleteContentBackward`, and code auto-indent in value mode. Device checks in
    chunks 2 and 4: Android Chrome with Gboard and iOS Safari where a device is available, and in every case Chromium
    driven through CDP `Input.imeSetComposition` and `Input.insertText` at 390.
  - Solo's visible echo input is gone: the passage is the only thing you read.
- **Focus ring:** `.rt-passage-frame:has(.rt-capture:focus-visible)` draws the ring (2 px `--rt-ink`, offset 4 px)
  around the passage block, as components/CLAUDE.md asks for a bare field inside the box that is the field.
- **Lost focus mid-run:** the block dims to `--rt-ink-3` and a kit Button "Keep typing" sits centred over it; activating
  it refocuses the capture. Daily's existing refocus button becomes this.
- **Scroll:** the existing logic keeps the caret near 40% of a short container; `behavior: 'auto'` under Still.
- **Speech:** the visual passage (words, letters, caret, marks) is `aria-hidden="true"`, because inline-block letters
  are exposed as separate nodes and VoiceOver would step through them one at a time. Beside it, an sr-only `<p>` holds
  the passage as plain text, and the capture is `aria-describedby` it, so the passage is read in one go. Daily's
  `aria-live` current word stays; solo and rooms gain the same polite region, updated per word, not per letter.
- **Render cost:** `Passage` is `React.memo` over the token list, the typed length and the letter states, so the live
  WPM's 1 s tick re-renders `RtReadout` only.

### 5.5 Solo (`RmhTypeSoloPage`)

- **Settings, the job ticket (1280):** a sheet across the measure track, numbered rows on rules: the number in the key
  track, the key over the control in the measure track: `01 Difficulty` (kit `Tabs`: Easy, Medium, Hard), `02 Length`
  (`Tabs`: Short, Medium, Long), `03 Source` (`SoloSourcePicker`, unchanged Tabs), `04 Topic` (kit `Input`, placeholder
  "Deep sea creatures", with the practice hint under it), `05 Ghost` (`GhostSwitch`), `06 Key stats`
  (`RecordKeyStatsSwitch`). Each key is tied to its control: the Topic key is a `<label htmlFor>`, and the Tabs and
  Switch rows carry `aria-labelledby` the key's id. The margin track holds a large "Start" Button (signal fill, full
  track width, 64 px tall) with `kbd` "Enter" and, below it, the last run's figures if any. **390:** one column, the
  same rows, Start full width at the end of the sheet (in the flow, not fixed).
- **Challenge refused / challenge ready / text loading / text not found:** the same sheet with a single numbered row and
  its action (the existing components and refusal text, restyled). The text run names the saved text it is typing
  ("Text: {title}", `dir="auto"`), which the map found missing.
- **Before the passage arrives** (today's "Connecting...", "Writing your passage..." and "Loading passage...", existing
  keys): the typing view with the band at rest and an empty passage block. The state is an `RtLabel` in the band
  (`role="status"`, `aria-busy` on the block). While a passage is written (`SOLO_GENERATING`, an AI wait of seconds),
  the block's ruled lines draw in one after another, top to bottom, one every 400 ms (`rt-draw` stepped by cell, 6.3),
  up to the block's eight lines, then stay drawn: it shows the page being prepared and stops on its own within 3.2 s.
  Connecting and loading show the lines drawn. Under Still all lines are drawn at once. If the AI is unavailable, the
  notice (5.12) says so and the standard passage arrives.
- **Countdown:** the frame stays; the number fills the passage block in `.rt-t-count`, `aria-live="assertive"` once per
  second. The passage is not known yet (it arrives with `SOLO_STARTED`), so the block shows ruled lines only.
- **Typing (1280):** `.app-viewport`. The masthead (focus mode), then the readout band (one passage line tall,
  `--rt-well`, rules above and below) across the frame: `RtReadout` with `01 WPM` (live, `--rt-signal`), `02 Accuracy`,
  `03 Time`, `04 Characters` (`correct / total`), and `05 Against best` when racing the ghost (`+1.2` or `-0.8`, with
  the sign and a word for screen readers). Then the passage block in the measure track, on ruled lines. Then `RtRuler`:
  a 2 px line in `--rt-rule` with the typed share drawn in `--rt-ink` and the ghost's share as a tick. In the margin
  track (under the ruler under 70rem): `RunReasonLine`, and in a practice run the Esc hint ("Esc restarts") with a
  visible ghost Button "Restart" beside it, which does what Esc does. Neither shows in a challenge, where restarting
  would forfeit. **390:** the band shows WPM and Accuracy only (others in a `<details>` under the ruler); the passage
  fills the width; Restart sits under the ruler.
- **Live WPM:** net (correct characters / 5 / minutes), one decimal, capped at `MAX_WPM`, from the new `netWpm()` in
  `lib/rmhtype/typing-run.ts`. It updates on each keystroke and on a 1 s interval while typing and the tab is visible,
  so it no longer freezes when you stop. Text runs cap at `MAX_WPM`, not 300.
- **Results, the proof (1280):** `.app-page`. The band, now the result band, across the frame in `--rt-signal`, with
  everything in it in `--rt-on-signal` (3.2): `RtLabel` "Run complete" as the screen's h1 (`tabIndex={-1}`; focus moves
  to it after the swap, 6.5), the WPM in `.rt-t-display` (one decimal), and "New best" when it is one. No control sits
  in the band. Under it, a row of figures as a `<dl>` across the measure and margin tracks: Accuracy, Time, Characters,
  Errors, Against best. Then the proof in the measure track: the passage re-set at `.rt-t-data` size with each error
  marked in the line (wavy danger underline) and, in the margin track, a proofreader's mark beside each line that has
  errors: the expected letters, separated by `/` as a proofreader separates marginal corrections, in `.rt-t-data` ink-2,
  aligned to that line's top (line tops read once after the proof mounts). The visual proof and its marks are
  `aria-hidden`; an sr-only list after the figures names each error ("Typed teh for the"), the first 20 and then "and
  {n} more". Then the notes (practice, reasons, challenge result, ghost line) and the actions in a row: "Try again"
  (primary, `kbd` Enter), "Change settings", "Challenge someone" (opens `ChallengeDialog` inside the theme),
  `CopyButton` "Copy result". **390:** band, figures, actions, then the proof (it is long), so actions are reachable
  without scrolling past the text; the margin marks are not drawn at 390 (there is no margin track), the underline and
  "Errors 3" carry the errors there, and the sr-only list is the same.
- **Results pending:** if `soloResult` has not arrived, the band and the `<dl>` show skeletons at their final sizes
  (`aria-busy`, "Scoring your run"), and the figures are placed when it arrives.

### 5.6 Race lobby (`RmhTypeMultiplayerPage`)

- **At 70rem and wider:** three numbered sections on the frame. `01 Create` in the measure track: Difficulty and Length
  `Tabs`, Rounds as the kit `Slider` (1 to 10, value shown as a figure), "Create room" primary. `02 Join` in the margin
  track: kit `Input` labelled "Room code" (`autoCapitalize="characters"`, `maxLength={6}`, no literal placeholder),
  "Join" (disabled until six characters), and "How it works" as a numbered `<ol>`. `03 Public rooms` below both, as rows
  on rules across the frame: the row number in the key track, the room's host, difficulty (translated) and players in
  the measure track, a "Join" Button in the margin track. Refresh is an `IconButton` "Refresh rooms"; empty: "No public
  rooms. Create one." **Under 70rem (390):** the three sections stack in the order Join, Create, Public (joining by code
  is the common phone path).

### 5.7 Race room (`RmhTypeRoomPage`)

- **WAITING (70rem and wider):** the measure track holds `01 Players (n/8)` as `RtStandings` rows without figures:
  initials chip, name, host crown icon with the word "Host", "(you)", and "Ready" with a check. Host-only kick and ban
  are `IconButton`s with aria-labels "Remove {name}" and "Ban {name}" (they carried `title` only). The action ("Ready",
  "Start race" for the host) is a primary Button at the end of the players list, and `03 Chat` (`ChatPanel`, themed by
  its re-pointed variables, 3.1) follows it. The margin track holds `02 Settings` (host: Tabs, Slider, public or private
  `Switch`, the invite link `CopyButton` built on `hooks/useLobbyLink` with `path`, the ban list button; guest: the same
  rows read-only as a `<dl>`). **Under 70rem (390):** players, action, settings, chat.
- **Ban confirm:** the hand-rolled `app-scrim` modal becomes `useConfirm` (with a reason through `usePrompt`), which
  renders inside the theme through the providers `RmhTypeShell` mounts (3.1). `BanListModal` renders in place with
  `--app-*` tokens, so it already follows the scheme.
- **COUNTDOWN:** as solo's countdown, plus "Round 1 of 3" (the "Round 0 of 2" bug is fixed by showing round index + 1
  only once the server sends the round).
- **TYPING:** as solo's typing view; rivals are carets in the passage (5.4). The readout band adds `Place 2 of 5`. The
  per-player bars become a compact `RtStandings` under the ruler: rank, name, progress as a figure (`64%`), WPM (one
  decimal, translated unit), in tabular columns, so names never run into figures at 390.
- **One WPM in a room:** every live WPM in a room (your readout, the compact standings, the rival tags) is the server's
  `PlayerProgress.wpm` for that player, the figure the round is scored on, so you and your rivals never see two numbers
  for one run. The client's `netWpm()` is used in solo, daily and lessons only. The room figure changes when a progress
  message arrives.
- **ROUND_RESULTS:** `RtStandings` with rank, name, WPM, accuracy, points (translated "{n} pts"), and from round 2 the
  movement column (`▲ 2`, `▼ 1`, `=` none, with sr-only words), computed on the client from the previous round's order.
  Rows slide to their new places (6.4). DNF shows its reason in the row's meta line. "Next round in 5" counts down as a
  figure.
- **FINAL_RESULTS:** the result band (6.5) with the winner's name and total, everything in it in `--rt-on-signal` (3.2);
  then the final standings. The host gets "Play again" (primary). A guest gets "Leave room" (primary, the room's leave
  behaviour) and the note "The host can start another race." in `.rt-t-small`, so a guest is never left with nothing to
  do. Both sit under the standings, outside the band.

### 5.8 Daily (`DailyPage`, `DailyTyper`, `DailyBoard`)

- **Loading:** the ready layout with skeletons at their final sizes (title, date, the passage-length line, Start) and
  `aria-busy`; no board skeleton, because the board loads on its own below.
- **Error:** a single numbered row, "Could not load today's challenge." with "Try again" (primary). Nothing else draws
  under it: the board and its skeleton do not render in the error state (today a board skeleton pulses under the error).
- **Ready (70rem and wider):** the measure track holds the title "Daily", the date in words (`Intl.DateTimeFormat`, not
  the raw ISO), "Today's passage is 224 characters long.", the rule text, and a large "Start" primary (signal, the
  accent split gone). The margin track holds the streak as a figure ("Streak" key over "4 days", plural keys, 7.2).
  **390:** one column.
- **Running:** the solo typing layout with `Passage`, `RtCapture` (stream mode, typeable on phones), and the band
  showing Accuracy, `48 / 224`, and Time left (warn under a minute), which now ticks every second (6.8). The board hides
  while you type (it stayed visible under the passage before) and returns at the end. No Esc hint and no Restart: a
  scored daily run has one attempt, and Esc does nothing in it.
- **Sending / failed / rejected / missed:** a numbered row with the state in words and its action ("Try again").
- **Done:** the result band holds the label and the WPM only, in `--rt-on-signal` (3.2). Under it the `<dl>` of
  accuracy, time and rank today, then `CopyButton` and "Practise this passage" (ghost). Then `DailyBoard` as
  `RtStandings` with its two `Tabs` (Today, Yesterday; Everyone, Friends), rows with `aria-current` for you.
- **Practice typing / done:** as running and done, with "Practice, not on the board." under the band (in `.rt-t-small`
  ink-2) and the practice Esc hint and Restart, as in solo.

### 5.9 Lessons (`LessonsIndex`, `LessonRunner`, `LessonResult`)

- **Index (70rem and wider):** `LayoutPicker` (kit `Select`) at the top of the margin track, with `NotInCourseNote`
  under it in `.rt-t-small` ink-2 when the chosen layout is outside the course. The six units as numbered sections (the
  unit number in the key track), each lesson a 52 px row link in the measure track: "Lesson 3", new keys as `RtKeycap`s,
  "Recommended" as a kit `Badge`, `LessonStars`, and best WPM or "Not tried" at the inline end. Once a unit is complete,
  its practice-drill row follows its last lesson: a row like the others whose key is "Practice", its name the existing
  `practice-link` text and its meta line the `practice-note`, held at its height while progress loads (as today), so the
  units do not move. **390:** rows stack name over keys and stars; the picker and note sit above the units.
- **Run:** the one-line passage (`.rt-t-passage-lesson`) in the measure track, the guidance line ("Next key: left ring
  finger", a label and its value), the band with Accuracy and `9 / 37`, and `LessonKeyboard` built from `RtKeycap` (44
  px keys, `--rt-radius-tag`, `--rt-edge` boundary; the next key filled in `--rt-ink` with `--rt-sheet` text, which is a
  shape change, plus the guidance line in words). The keyboard is `dir="ltr"` with logical indents
  (`padding-inline-start` per row in `em`, not `pl-[2%]`), so Arabic no longer mirrors it. It stays `aria-hidden`; the
  guidance line is the accessible name of what to press. At 390 the keyboard scales to the column width (keys at least
  28 px wide, rows scrollable never; the board is a reading aid, not a target). A visible ghost Button "Leave lesson"
  sits with the hint "Esc leaves" in the margin track (under the keyboard under 70rem); it does what Esc does (leaves
  without saving), so a phone can leave.
- **Result:** the result band with stars placed (`rt-place`, 90 ms apart), drawn in `--rt-on-signal` (3.4), the `<dl>`
  of figures under it, targets met or missed in words with a check or a cross, missed keys as keycaps, save state, and
  Next (primary), "Try again", "All lessons" as kit Buttons (the hand-rolled PRIMARY and SECONDARY strings go).

### 5.10 Progress, Texts, Challenges, loading and errors

- **Progress (`ProgressPage`):** numbered sections in the frame: `01 Summary` (`ProgressSummary` as a readout band of
  five figures across the measure and margin tracks, two rows at 390), `02 Speed`, `03 Accuracy` (the two `LineChart`s
  side by side across the measure and margin tracks at 70rem and wider, stacked under it; `--chart-ink`,
  `--chart-ink-2`, `--chart-rule` map to `--rt-ink`, `--rt-signal`, `--rt-rule`), `04 Bests`, `05 Keys` (`TypingStats`,
  `KeyHeatmap` `dir="ltr"` with its key figures in `--rt-ink`, 3.3, `CustomTestPanel`), `06 Runs`, `07 Challenges`,
  `08 Ghosts` (`GhostClear`, moved to its own file in chunk 1 and restyled here, 10). The range and mode `Tabs` sit in
  one row at the top (not sticky); at 390 "All time" no longer clips because the range Tabs scroll horizontally inside
  the kit. Each section keeps its skeleton, error and empty state. The accuracy axis ends at 100%.
- **Texts (`TextsPage`):** at 70rem and wider the page spans the measure and margin tracks (`grid-column: measure / -1`)
  and splits that span in two (`grid-template-columns: 1fr 1fr`, a one-cell gap, the rule in the gap): the list (rows on
  rules: title button `dir="auto"`, meta line in `.rt-t-data`, then Practise, Edit and Delete as `IconButton`s with
  names) and the selected text (title, body in `.rt-t-data` `dir="auto"`, the `TextRuns` chart). Practise stays a link:
  `IconButton asChild` around the router `Link` to `/rmhtype/solo?text={id}`, so the pinned `href` holds. "Add a text"
  opens `TextForm` in place. Under 70rem the selected text replaces the list with a "Back to texts" ghost Button. The
  test-pinned strings and attributes stay (section 9).
- **Challenges (`ChallengesPage`, `ChallengeDialog`):** the "Accept challenges" `Switch` and "Challenge someone"
  (signal) at the top; Received, Sent and Settled as `RtStandings`-style rows on rules. `ChallengeDialog` gets
  `container` from `useDialogHost('.rmhtype-theme')` and kit `Select`s in place of the two native selects, so it stays
  inside the theme; racing a challenge asks through the themed `useConfirm` (3.1).
- **Route loading and errors:** `GameLoadingFallback` and `GameErrorBoundary` render inside `.rmhtype-theme` and read
  the `--app-*` contract, which the mapping in 3.1 points at the scheme, so they wear it with no change to the shared
  files. Chunk 1 shoots both on `/rmhtype` in the three appearances.

### 5.11 Right to left

Checked with `dir="rtl"` and `lang="ar"` at 390 and 1280: the frame's tracks, its gutter rules, the masthead and grids
mirror by logical properties (the key track sits at the inline start, so on the right in Arabic); the passage keeps its
own direction (`dir="auto"` or `ltr`), so an English passage stays left to right inside an Arabic page; an Arabic member
text inks in `mark` mode (5.4); keyboards are `dir="ltr"`; figures with units render in an element with `dir="auto"` so
"85 ms" stays in order in English and follows the translation in Arabic; `.rt-t-label` drops case and tracking and rises
to 0.8125rem (4.3); the caret reads `offsetWidth` to sit on the inline-end side of a letter in RTL; the back arrow
flips.

### 5.12 Notices out of `socket.ts`

`lib/rmhtype/socket.ts` raises two English toasts. They become store notices (`pushNotice('ai-fallback')`,
`pushNotice('kicked')` on the store), and `RmhTypeShell` shows them through `t()`, so the lib file holds no words.

### 5.13 RMH Type parts, and one kit change

In `components/rmhtype/kit/`, each composed from kit primitives: `RtFrame`, `RtMasthead`, `RtLabel` (typed-in label),
`Passage` with `PassageCaret`, `RtCapture`, `RtReadout`, `RtBand` (the readout band that becomes the result band, 6.5),
`RtRuler`, `RtStandings`, `RtKeycap`, `RtProofSplit`, the coverage table `martian-coverage.ts`, and the hook
`useHeldView`. No component is added to `components/ui` or `components/shared`. One shared file changes:
`ConfirmProvider` and `PromptProvider` (`components/ui/confirm-dialog.tsx`, `prompt-dialog.tsx`, and their views) take
an optional `container`, so a full-screen app can mount a pair inside its theme (3.1). The default is unchanged, so no
other caller moves; a kit unit test covers both.

---

## 6. Motion

### 6.1 Tokens

In `components/rmhtype/styles/motion.css` on `.rmhtype-theme`, mirrored for script in `components/rmhtype/motion.ts`
(`RT_MS` numbers and `RT_MOTION` framer-motion transition objects, so no JSX holds literal numbers; the
`local/no-inline-motion` rule does not reach RMH Type, so this is self-imposed and checked by the grep in section 9).
RMH Type is in `FULLSCREEN_TIER_DIRS`, so it may define its own curves (the raw `cubic-bezier` gate covers the site
tier). Every transition and animation in RMH Type reads its duration and stagger from these tokens, so the one Still
rule in 6.7 stops all of them.

| Token                   | Value                                                    | Source                                  | Used by                                        |
| ----------------------- | -------------------------------------------------------- | --------------------------------------- | ---------------------------------------------- |
| `--rt-ease-inout`       | `cubic-bezier(0.76, 0, 0.24, 1)`                         | PP Neue Montreal                        | word arrival, the split                        |
| `--rt-ease-arrive`      | `cubic-bezier(0.65, 0, 0.15, 1)`                         | PP Neue Montreal                        | content arrival, the band flood                |
| `--rt-ease-place`       | `cubic-bezier(0.3, 0.7, 0.2, 1)`                         | Soo                                     | figures, stars, margin marks                   |
| `--rt-ease-hop`         | `cubic-bezier(0.3, 1.6, 0.5, 1)`                         | Soo                                     | the inked letter, key press                    |
| `--rt-ease-panel`       | `var(--ease-out-expo)` (`cubic-bezier(0.16, 1, 0.3, 1)`) | M-MODE                                  | panels, `<details>`, menu, the band growing    |
| `--rt-ease-row`         | `cubic-bezier(0.4, 0, 0.2, 1)`                           | FieldRank                               | row hover, rank slide                          |
| `--rt-ease-glide`       | `ease-out`                                               | M-MODE                                  | the caret, rival and ghost carets              |
| `--rt-dur-glide`        | `90ms`                                                   | under one keystroke at 130 WPM          | caret, rival and ghost carets                  |
| `--rt-dur-ink`          | `180ms`                                                  | Soo hop, shortened                      | inked letter, lesson key press                 |
| `--rt-dur-hover`        | `150ms`                                                  | M-MODE, FieldRank                       | colour on links and rows, readout fade         |
| `--rt-dur-hover-edge`   | `180ms`                                                  | M-MODE                                  | border colour on controls                      |
| `--rt-dur-slide`        | `260ms`                                                  | top of M-MODE's band                    | rank slide, nav fade, sheet rows leaving       |
| `--rt-dur-arrive-frame` | `400ms`                                                  | PP Neue Montreal                        | when content starts arriving                   |
| `--rt-dur-arrive`       | `750ms`                                                  | PP Neue Montreal                        | content on arrival (from 400 ms)               |
| `--rt-dur-split`        | `520ms`                                                  | M-MODE's view split                     | the split, the band flood, the hold            |
| `--rt-dur-grow`         | `400ms`                                                  |                                         | the band growing into the result band          |
| `--rt-dur-panel`        | `700ms`                                                  | M-MODE                                  | panels, `<details>`                            |
| `--rt-dur-place`        | `900ms`                                                  | Soo                                     | placed figures                                 |
| `--rt-draw-cell`        | `12ms` per cell                                          | a carriage at 5,000 characters a minute | horizontal rules, one passage cell a step      |
| `--rt-draw-line`        | `40ms` per line                                          |                                         | gutter rules, one passage line a step          |
| `--rt-draw-wait`        | `400ms`                                                  |                                         | between ruled lines while a passage is written |
| `--rt-stagger-letter`   | `30ms`                                                   | PP Neue Montreal                        | words                                          |
| `--rt-stagger-figure`   | `90ms`                                                   | Soo                                     | figures, stars, margin marks                   |
| `--rt-stagger-row`      | `40ms`                                                   |                                         | board rows on arrival                          |
| `--rt-cascade-cap`      | `600ms`                                                  |                                         | longest a cascade may run                      |
| `--rt-type-step`        | `32ms` per character, at most 480 ms                     | M-MODE (labels done inside a second)    | `RtLabel`                                      |
| `--rt-dur-idle`         | `840ms`                                                  | Soo needle at a quarter tempo           | idle caret                                     |
| `--rt-idle-after`       | `1000ms`                                                 |                                         | idle starts after this                         |

Rules draw like a carriage, not on a curve: a rule's animation runs in `steps(var(--rt-draw-steps), jump-end)` and lasts
`calc(var(--rt-draw-steps) * var(--rt-draw-cell))`, so every step is one passage cell. `--rt-draw-steps` is set once per
rule class: 44 for a rule across the measure (528 ms), 59 across the three tracks at 70rem and wider (708 ms), 26 across
the one track under 70rem (312 ms), 4 in the key track. Gutter rules draw downward one passage line a step
(`--rt-draw-line`), at most 15 steps (600 ms). A rule's length sets its duration, so the rules finish in order of length
with no stagger to tune.

### 6.2 Keyframes (twelve, each registered)

Declared in `styles/motion.css`, each applied only under `html:not([data-jelly-motion='still'])`. Each gets an entry in
`lib/__tests__/keyframes-sanctioned.test.ts`; `rmhtype-blink` is deleted from the CSS and the register.

| Keyframe        | What it does                                                                                                               | Register text                      |
| --------------- | -------------------------------------------------------------------------------------------------------------------------- | ---------------------------------- |
| `rt-ink`        | `font-weight` 400 to 640 and `translateY(0.08em)` to 0 (overshoots on the hop)                                             | RMH Type typed letter inks         |
| `rt-lift`       | `translateY(0.08em)` to 0 on the hop, no weight (the low-end path, 6.6)                                                    | RMH Type typed letter lifts        |
| `rt-caret-idle` | opacity 1 to 0.35 and back                                                                                                 | RMH Type idle caret beat           |
| `rt-word-in`    | opacity 0 and `translateY(0.3em)` to rest                                                                                  | RMH Type passage arrival           |
| `rt-arrive`     | opacity 0 and `translateY(0.75rem)` to rest                                                                                | RMH Type screen arrival            |
| `rt-draw`       | `scale(var(--rt-draw-x, 0), var(--rt-draw-y, 1))` to `scale(1)` from the inline start (gutter rules: from the block start) | RMH Type frame rules draw, stepped |
| `rt-type-in`    | `clip-path: inset(0 100% 0 0)` to `inset(0)` in `steps(var(--rt-chars))` (mirrored in RTL)                                 | RMH Type label typed in            |
| `rt-type-caret` | the 2 px bar caret (`--rt-caret`, the passage's caret) moves across the label in the same steps, then opacity 0            | RMH Type label caret               |
| `rt-split`      | `translateX(calc(var(--rt-dir) * 110%))` and opacity to 0 in the last 40%                                                  | RMH Type passage splits at the end |
| `rt-band-flood` | the band's signal layer `scaleX(0)` to 1 from the inline start                                                             | RMH Type readout band floods       |
| `rt-band-grow`  | the band's signal layer `scaleY(var(--rt-band-from))` to 1 from the block start                                            | RMH Type result band grows         |
| `rt-place`      | from `scale(1.6) rotate(var(--rt-tilt))` and opacity 0 to rest                                                             | RMH Type figures placed            |

`rt-lift` is `rt-ink` without the weight, for the low-end path. The rank slide uses framer-motion `layout` with
`RT_MOTION.rowSlide` (`--rt-dur-slide`, `--rt-ease-row`), not a keyframe.

### 6.3 Arrival

Two beats on every screen. First the frame: the masthead hairline and the section rules draw from the inline start one
cell a step, and the gutter rules draw downward one line a step (6.1), so the page is ruled the way the passage is
typed. From 400 ms the content arrives (`rt-arrive`, 750 ms `--rt-ease-arrive`, rows 40 ms apart, capped at 600 ms of
stagger). Section labels type in once (`RtLabel`), behind the 2 px caret. The passage arrives word by word
(`rt-word-in`, 400 ms `--rt-ease-inout`, 30 ms a word, the step shrunk so the cascade ends within 600 ms) and the
capture takes focus when the cascade starts, so typing is never held. While a solo passage is being written, the passage
block shows up to eight ruled-line elements that draw in turn, `--rt-draw-wait` apart, each across the measure in 44
steps, and then stay drawn (5.5). The site's `arrive` class and `useArrival` are removed from RMH Type components in
favour of these.

### 6.4 Pointer and keyboard

- Links and rows: colour and background at `--rt-dur-hover` `ease` (rows on `--rt-ease-row`); control borders at
  `--rt-dur-hover-edge`. Kit controls keep their own feedback.
- Keystroke: the letter inks (6.6); the caret glides on the same line (`--rt-dur-glide`, `--rt-ease-glide`); a wrong
  letter gets its underline with no motion. The on-screen lesson key presses (`translateY(1px)` on the hop,
  `--rt-dur-ink`).
- Rival and ghost carets move on `--rt-dur-glide` as progress arrives.
- Rank change: rows slide to their new places (`--rt-dur-slide`) and the movement figure appears with them.
- Panels, `<details>` and the Menu dialog: `--rt-dur-panel` on `--rt-ease-panel`. The nav fades in focus mode on
  `--rt-dur-slide`.

### 6.5 How one view becomes the next

- Settings to countdown: the sheet's rows leave (`rt-arrive` reversed, `--rt-dur-slide`) and the count is placed
  (`rt-place`).
- Countdown to typing: the count's last numeral leaves; the passage arrives word by word.
- **Typing to results**, the geometry of the signature (6.6):
  - **One band throughout.** `RtBand` is mounted once, from the countdown to the results, as a sibling above the stage,
    not inside either view, so it never unmounts. During the run it is the readout band (one line tall, `--rt-well`). It
    holds a signal layer (`::before`, `inset: 0`, `--rt-signal`, `transform: scaleX(0)` at rest).
  - **The stage** under the band holds one view at a time. `useHeldView(view, ms)` keeps the outgoing view mounted for
    `ms`, `inert` and `aria-hidden`, then swaps it for the incoming one; the two never stack. The stage has
    `overflow-x: clip`, so the split copies cannot widen the page.
  - **0 ms, the last letter.** The run is finished in the store; the capture blurs. The readout's figures fade out
    (`--rt-dur-hover`), so no ink-on-signal text is ever drawn mid-flood. The band's signal layer runs `rt-band-flood`
    (`--rt-dur-split`, `--rt-ease-arrive`). `RtProofSplit` makes two `cloneNode(true)` copies of the passage block
    (cloned DOM, not a second React render of 720 spans, 6.9), sets them `aria-hidden` and `inert`, places them
    `position: absolute` over the block's own rect inside the passage frame (which is `position: relative`), clips one
    to its upper half and one to its lower half (`clip-path: inset(0 0 50% 0)`, `inset(50% 0 0 0)`), hides the original
    (`visibility: hidden`) and runs `rt-split` on both (`--rt-dur-split`, `--rt-ease-inout`), the upper copy toward the
    inline start, the lower toward the inline end. Nothing is `position: fixed`, so nothing crosses the iOS edge
    contract. The page is still `.app-viewport`.
  - **520 ms, the swap.** The typing view unmounts with its copies; the results view mounts. In the same layout effect
    the route container changes from `.app-viewport` to `.app-page` and the shell calls
    `window.scrollTo({ top: 0, behavior: 'auto' })`, so the results start at the top with the band in view. The band
    takes its result size in one layout; `--rt-band-from` is set inline to the ratio of the readout height to the result
    height (both measured), and the signal layer runs `rt-band-grow` (`--rt-dur-grow`, `--rt-ease-panel`), so the fill
    grows from the old band's height to the new one with no jump. The band's own background is transparent in the result
    state; the layer is the fill.
  - **From 520 ms.** Focus moves to the band's h1 "Run complete" (`tabIndex={-1}`, `focus({ preventScroll: true })`) and
    the polite summary is spoken; the label types in; the WPM and the figures are placed (`rt-place`, 6.6); the proof,
    its margin marks and the actions arrive (`rt-arrive`). The band is full at 920 ms; the last figure settles at about
    1.7 s.
  - **"Try again"** reverses it: the result content leaves (`--rt-dur-slide`), the signal layer runs `rt-band-grow`
    reversed to the readout height and then `rt-band-flood` reversed, the readout's figures return, the page returns to
    `.app-viewport` with the scroll at the top, and the countdown begins. The band shrinks back to the readout band, not
    into the ruler.
  - Daily, lesson and room final results use the same sequence. Between room rounds the stage swaps to the round
    standings at once, under the readout band.
  - **Still:** the hold is 0 ms; no split, flood or growth; the band is drawn in signal at its result size, focus still
    moves to the h1. **Low-end** (`isLowEndCapability()`): no split (the passage is swapped out), and the flood and the
    growth run (two transforms on one layer).
- Route to route: the masthead stays; the content area arrives (6.3).
- `useHeldView(view, ms)` keeps the outgoing view mounted for the length of its exit, then swaps; under Still `ms` is 0.

### 6.6 Signature: inking, and the proof

1. **Inking.** In `weight` mode (5.4) each committed letter steps 400 to 640 on Martian Mono's weight axis and lifts by
   about 2 px on the hop curve (`rt-ink`, `--rt-dur-ink`). Martian Mono keeps its advance at every weight for its own
   glyphs, and `weight` mode is chosen only when the passage is all Martian Mono glyphs, so nothing reflows. In `mark`
   mode the letter takes the ink colour and the static underline at once. Under `isLowEndCapability()` the weight is set
   at once with no tween and only the transform lift runs (`rt-lift`), because a tweened weight lays out every frame
   (6.9). The caret, a separate bar, glides to the next letter. The run reads as ink going onto a proof.
2. **Idle.** After a second with no input the caret beats softly at 840 ms; the first keystroke stops it.
3. **The end** (geometry in 6.5): the passage block splits in two toward the inline ends; at the same moment the readout
   band floods with signal from the inline start and then grows into the result band; the WPM and the figures are placed
   (`rt-place`, 900 ms `--rt-ease-place`, tilts of -6, +4, -3 and +5 deg, 90 ms apart); the label "Run complete" types
   in. A new best adds the words "New best" in the band, typed in. The proofreader's marks in the margin track are
   placed one line at a time, 90 ms apart, capped at 600 ms.
4. If the result is late, skeletons hold the exact boxes and the figures are placed when it arrives.

### 6.7 The still path (Globe motion: Still)

Keyed on the site's Still setting (`html[data-jelly-motion='still']`, read in script with `motionStill()` from
`lib/appearance/prefs.ts`), with no separate reduced-motion branch, as components/CLAUDE.md asks.

- **One rule stops every transition.** `html[data-jelly-motion='still'] .rmhtype-theme` sets every `--rt-dur-*`,
  `--rt-draw-*`, `--rt-stagger-*` and `--rt-type-step` token to `0ms`. Every transition in RMH Type reads a token (6.1),
  so panels and `<details>`, the nav fade, the lesson key press, the readout fade, the band's shrink on "Try again", the
  sheet rows leaving and the rival and ghost carets all move at once. `RT_MS` reads the same setting through
  `motionStill()` and returns 0 for framer-motion.
- Every keyframe in 6.2 is declared only under `html:not([data-jelly-motion='still'])`, so under Still each element is
  drawn in its final state: letters inked at once, labels whole, rules drawn, figures and marks in place, the band full.
- The caret is solid, does not glide and has no idle beat.
- `useHeldView` swaps views at once; the split, the flood and the growth do not run (6.5).
- Rank rows take their places with no slide (`layout={false}`).
- Passage scrolling uses `behavior: 'auto'`; `scroll-behavior: smooth` is removed from the passage.
- The landing's hero line is there on arrival and inks at once as it is typed.
- Hover colour changes happen at once (their duration token is 0) and stay, since a colour change is not motion.

### 6.8 Loops and when they stop

| Loop                                     | Runs while                                | Stops                                                                                                                              |
| ---------------------------------------- | ----------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------- |
| Idle caret (`rt-caret-idle`, 840 ms)     | a run is open and no key for 1 s          | on the next keystroke, after 12 beats (about 10 s, then solid), at the end of the run, under Still; a hidden tab renders no frames |
| Live WPM clock (1 s `setInterval`)       | solo, daily, lessons: typing, tab visible | at the end of the run, on `visibilitychange` to hidden                                                                             |
| Daily time left (1 s `setInterval`, new) | a daily run is open, tab visible          | at the end of the run, on `visibilitychange` to hidden (the server's `timeLeftMs` is read again on return)                         |
| Ghost tick (250 ms, existing)            | racing your best                          | at the end of the run, when hidden (kept)                                                                                          |
| Public rooms poll (10 s, existing)       | the lobby is open                         | on leaving the lobby (kept)                                                                                                        |
| Next-round count (1 s, existing)         | round results                             | at the next round (kept)                                                                                                           |
| Ruled lines while a passage is written   | `SOLO_GENERATING`                         | after eight lines (3.2 s), when the passage arrives, under Still (drawn at once)                                                   |

No `requestAnimationFrame` and no canvas, so no `raf-loop-allowlist` entry.

### 6.9 Cost and dependencies

Measured in headless Chromium at 1280 with a 600-character Martian Mono passage typed for 12 s at 130 WPM
(`rt-revise/ink-cost-throttle.mjs`), against no inking and a transform-only lift:

| Inking                            | Layouts, 1x CPU | Layout time, 1x | Layouts, 4x throttle | Layout time, 4x |
| --------------------------------- | --------------- | --------------- | -------------------- | --------------- |
| weight tween plus lift (`rt-ink`) | 869             | 252 ms          | 911                  | 1,107 ms        |
| transform lift only (`rt-lift`)   | 264             | 78 ms           | 264                  | 485 ms          |
| none                              | 133             | 46 ms           | 133                  | 282 ms          |

- Per keystroke: one class change on one letter; in `weight` mode a 180 ms tween of `font-weight`, which lays out every
  frame of the tween (869 layouts in 12 s, about 0.3 ms of layout a frame at 1x; at 4x the 95th-percentile frame was
  16.8 ms, at the edge of a 60 Hz frame). One forced layout read for the caret, one compositor transform. A weak device
  therefore takes the low-end path (6.6): the weight is set at once and only the transform lift runs.
- Render: `Passage` is memoised, so the 1 s WPM tick re-renders `RtReadout` only (5.4).
- Arrival: one animation per word, at most 600 ms in total, once per passage; rules are one stepped transform each.
- End of run: the split (`rt-revise/split-cost.mjs`). Rendering the two copies as React spans cost 9.7 ms at 1x and 41.5
  ms at 4x, with a 66 ms long task; two `cloneNode(true)` copies cost 8.3 ms at 1x and 35.4 ms at 4x, with no long task.
  So the split clones the DOM (6.5), and low-end devices skip it. The flood and the growth are one transform each on one
  layer.
- Nothing paints every frame at rest.
- Fonts: 38,492 B preloaded (Martian Mono Latin), Latin-ext and Cyrillic on demand, Arabic 46,308 B on demand. DM Mono
  is no longer used by the route; DM Sans renders only as the reader's default face for sentences (4.1).
- Dependencies: none new. framer-motion (already used by the kit Tabs) for the rank slide.

---

## 7. Words

design.md section 6 binds every string. Budgets: a button three words at most, a heading eight, a label four, a toast or
empty state two short sentences, an error two sentences. No em dashes, no exclamation marks, no mid-sentence colons, no
emoji in the chrome.

**Plurals, units and links.** A string with a count uses i18next plural keys (`_one`, `_other`), as the catalogs already
do, so English never reads "1 days" or "Up 1 places". The unit is "WPM" in capitals everywhere (`readout-wpm`,
`unit-wpm`, the daily row, the challenge line), which matches the string `texts-page.test.tsx` pins ("Best 72.5 WPM");
existing keys that say "wpm" in lower case change only when their own chunk replaces them. A link inside running text
(the empty board's "Start a run", the challenge dialog's "Your challenges") is underlined, as design.md section 3 asks;
nav items and row links are not running text and carry their own affordance (a row rule and a hover wash). The capture's
accessible name reuses the existing `c-rmhtype:field-typing` ("Type the passage"); no duplicate key is made.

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
| `keep-typing`                                                                                        | Keep typing                                             |
| `esc-restarts`                                                                                       | Esc restarts                                            |
| `restart`                                                                                            | Restart                                                 |
| `readout-wpm`, `readout-accuracy`, `readout-time`, `readout-chars`, `readout-ghost`, `readout-place` | WPM, Accuracy, Time, Characters, Against best, Place    |
| `unit-wpm`                                                                                           | {{value}} WPM                                           |
| `unit-seconds`                                                                                       | {{value}} s                                             |
| `unit-ms`                                                                                            | {{value}} ms                                            |
| `unit-points`                                                                                        | {{value}} pts                                           |
| `place-of`                                                                                           | {{place}} of {{count}}                                  |
| `rank-up_one`, `rank-up_other`                                                                       | Up {{count}} place, Up {{count}} places                 |
| `rank-down_one`, `rank-down_other`                                                                   | Down {{count}} place, Down {{count}} places             |
| `rank-same`                                                                                          | Same place                                              |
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
| `challenge-ready`                                                                                        | Beat {{wpm}} WPM on '{{title}}'. You get one attempt. Leaving or reloading counts as did not finish. | `type-challenges:challenge-ready-body` (mid colon) |
| `text-run`                                                                                               | Text: {{title}}                                                                                      | (new; the run names the saved text)                |
| `run-complete`                                                                                           | Run complete                                                                                         | Trophy + "Results"                                 |
| `new-best`                                                                                               | New best                                                                                             |                                                    |
| `scoring`                                                                                                | Scoring your run                                                                                     |                                                    |
| `errors`                                                                                                 | Errors {{count}}                                                                                     |                                                    |
| `proof-label`                                                                                            | Your run, marked                                                                                     |                                                    |
| `proof-errors-heading`                                                                                   | Errors in your run                                                                                   | (sr-only heading of the error list)                |
| `proof-error`                                                                                            | Typed {{typed}} for {{expected}}                                                                     | (sr-only, one per error)                           |
| `proof-more_one`, `proof-more_other`                                                                     | And {{count}} more, And {{count}} more                                                               | (sr-only, after the first 20)                      |
| `date-heading` (`rmhtype-daily`)                                                                         | {{date}}                                                                                             | raw ISO date                                       |
| `streak-days_one`, `streak-days_other` (`rmhtype-daily`)                                                 | {{count}} day, {{count}} days                                                                        | "Streak: 0 days"                                   |
| `practice-line` (`rmhtype-daily`)                                                                        | Practice, not on the board.                                                                          | (under the band, 5.8)                              |
| `under-minute` (`rmhtype-daily`)                                                                         | Under a minute                                                                                       | colour-only warning                                |

Kept as they are: the three pre-passage states ("Connecting...", "Writing your passage..." and "Loading passage...")
keep their existing keys. Dead key: `c-rmhtype:practice-ready` has no caller; chunk 2 deletes it (em dash).

### 7.3 Chunk 3, `rmhtype-race`

| Key                           | English                           | Replaces                                     |
| ----------------------------- | --------------------------------- | -------------------------------------------- |
| `hero-line`                   | Type the passage. Beat your best. | Keyboard icon + literal "RMH Type" h2        |
| `hero-type`                   | Type this line                    | (the hero line's label)                      |
| `daily-done-wpm`              | Done today, {{wpm}} WPM           | `rmhtype-daily:entry-done` (mid colon)       |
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
| `final-guest-note`            | The host can start another race.  | (guests had nothing to do)                   |
| `play-again`                  | Play again                        | `c-rmhtype:play-again` (title case)          |

### 7.4 Chunk 4 (existing namespaces)

| Key                             | Namespace         | English                                                                                                  | Replaces                              |
| ------------------------------- | ----------------- | -------------------------------------------------------------------------------------------------------- | ------------------------------------- |
| `custom-note-2`                 | `weak-keys`       | You choose the text, so custom and practice runs stay off the boards. Your key stats still count.        | `c-rmhtype:custom-note` (em dash)     |
| `keys-empty-body-2`             | `weak-keys`       | Finish a test on this layout to see each key's speed and error rate. The words you typed are never kept. | `c-rmhtype:keys-empty-body` (em dash) |
| `next-key`                      | `rmhtype-lessons` | Next key                                                                                                 | label for the guidance line           |
| `leave-lesson`                  | `rmhtype-lessons` | Leave lesson                                                                                             | Esc only                              |
| `esc-leaves`                    | `rmhtype-lessons` | Esc leaves                                                                                               |                                       |
| `targets-met`, `targets-missed` | `rmhtype-lessons` | Target met, Target missed                                                                                | colour-only marks                     |
| `back-to-texts`                 | `type-texts`      | Back to texts                                                                                            |                                       |

The strings pinned by `typing-stats.test.tsx` and `texts-page.test.tsx` keep their keys and wording.

---

## 8. Link preview and the catalog

- `/rmhtype` keeps `appRouteHead('rmhtype', { links: [rmhtype.css, app/fonts/rmhtype.css] })` from `lib/seo-catalog.ts`:
  title "RMH Type | RMH Studios", the catalog description "Test your typing speed solo or race friends in real time.",
  canonical, breadcrumb JSON-LD and the card `ogCardPath('app', 'rmhtype')`, rendered from the catalog entry by
  `lib/og/api/og.app.$appId.server.ts`. Every sub-route keeps its `noindexHead`.
- **The catalog follows the app, in chunk 3.** The emerald entry would otherwise introduce the app on the home page and
  in every shared link in a colour it no longer has. Chunk 3 changes, in one commit:
  - `lib/catalog/apps/rmhtype.ts`: `gradient` to `from-pink-600 via-fuchsia-700 to-stone-900` and `color` to
    `from-pink-600/20 to-stone-900/20 hover:border-pink-600/50`, the nearest Tailwind stops to the proof's signal and
    warm black (the homepage card draws these; they are catalog data, not RMH Type CSS). The words are unchanged.
  - The card (`public/images/games/rmhtype.webp`) and the banner (`public/images/games/banners/rmhtype.webp`): their
    emerald accents (the caret, the WPM and accuracy chips, the Start button, the trace line) are recoloured to the
    signal. The emerald pixels (hue 150 to 175 deg, saturation above 0.35) are shifted to hue 327 deg with their
    lightness kept, by a one-off script kept outside the repository like the original art pipeline; the paper, the
    graphite keys and the owner's face are untouched. The logo (`logos/rmhtype.webp`) has no emerald and stays.
  - `docs/game-art-credits.md`: row 9 (the Underwood typewriter) and the rmhtype face line gain "accents recoloured from
    emerald to the RMH Type signal (2026-12)" in their changes; no new source is added.
  - `pnpm test lib/__tests__/catalog-contract.test.ts -u`, with the snapshot diff limited to the two changed fields.
- **The card's frame stays shared.** design.md section 7 gives every card one frame (`lib/og/chrome.server.tsx`, Day
  tokens, DM Sans); a card type does not improvise its own. The RMH Type card is that frame drawing the recoloured
  catalog art, so the card changes with the art and no renderer changes.
- `/rmhtype` is auth-gated, so a crawler is redirected to the login page and sees the login page's preview. Making
  `/rmhtype` public for previews is an owner decision and is not part of this work.

---

## 9. Gates and baselines

| Gate                                                                                   | Effect of this redesign                                                                                                                                                                                                                                                                                                                                                          | Chunk              |
| -------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------ |
| `design-references.test.ts` + `design-references-baseline.json`                        | `components/rmhtype/REFERENCES.md` added; `"rmhtype"` deleted from the baseline                                                                                                                                                                                                                                                                                                  | this spec's commit |
| `design-sources.test.ts`                                                               | the Martian Mono row added to the shelf's Fonts table (4.2) passes the shelf's format and licence checks                                                                                                                                                                                                                                                                         | 1                  |
| `keyframes-sanctioned.test.ts`                                                         | `rmhtype-blink` removed; twelve `rt-*` entries added (6.2)                                                                                                                                                                                                                                                                                                                       | 1                  |
| `type-ratchet.test.ts`                                                                 | no entry; the ratchet counts two families (Martian Mono, Vazirmatn) and three widths (75, 87.5, 112.5); the reader's face renders as a third family through `var(--site-font-body)`, within design.md section 3's cap (4.1)                                                                                                                                                      | 1                  |
| `words-ratchet-baseline.json`                                                          | `c-rmhtype` loses its 6 em-dash and 7 exclamation keys, `type-challenges` its mid-colon key and `rmhtype-daily` its mid-colon `entry-done`, as each chunk deletes the replaced keys and re-writes the baseline                                                                                                                                                                   | 2, 3, 4            |
| `css-split-contract.test.ts`                                                           | `rmhtype.css` becomes an entry of `@import`s; each file under `styles/` stays under 1500 lines                                                                                                                                                                                                                                                                                   | 1                  |
| important-ratchet                                                                      | no new `!important` (the still path works by selector and tokens, not by override)                                                                                                                                                                                                                                                                                               | all                |
| Self-imposed: type by class, colour by token, radius by token, motion from `motion.ts` | `local/no-arbitrary-type-size`, `local/no-raw-palette-color`, `local/no-inline-motion` and `local/no-hardcoded-radius` do not reach RMH Type (`FULLSCREEN_IGNORES` in `scripts/gen-oxlintrc.mjs` lists it), and the CSS hex and radius gate (`SITE_CSS` in `design-consistency.test.ts`) skips it too. Nothing enforces these here, so each chunk runs the check below the table | all                |
| `game-viewport-consistency.test.ts`                                                    | `.app-page` and `.app-viewport` used as in 5; no `aspect-ratio` beside a `max-*` clamp                                                                                                                                                                                                                                                                                           | all                |
| `bare-field-focus-ring.test.ts`                                                        | the capture never sets `outline: 0`; the frame draws the ring                                                                                                                                                                                                                                                                                                                    | 1                  |
| `components/ui/__tests__/confirm-dialog.test.tsx`, `prompt-dialog.test.tsx`            | gain a case each: a provider given `container` portals its dialog into it; without one, nothing changes                                                                                                                                                                                                                                                                          | 1                  |
| `realtime-auth`, `bare-socket-io-ratchet`, `scheduler-ratchet`                         | unchanged (socket wiring untouched)                                                                                                                                                                                                                                                                                                                                              |                    |
| `texts-page.test.tsx`, `typing-stats.test.tsx`                                         | pinned text, `dir="auto"`, `useConfirm` and the Practise `href` kept (Practise stays a link, 5.10)                                                                                                                                                                                                                                                                               | 4                  |
| `rmhtype-result-text.test.ts`                                                          | `formatSoloResult` unchanged                                                                                                                                                                                                                                                                                                                                                     |                    |
| `catalog-contract.test.ts` snapshot                                                    | updated with `-u` for the new `gradient` and `color` (8)                                                                                                                                                                                                                                                                                                                         | 3                  |
| `lib/rmhtype/__tests__/typing-run.product.test.ts`                                     | gains cases for `netWpm` (`pnpm test:product`)                                                                                                                                                                                                                                                                                                                                   | 1                  |
| `eslint-local-rules/design-scope.js`                                                   | no change (RMH Type stays app tier); if a rule changes, `pnpm lint:config`                                                                                                                                                                                                                                                                                                       |                    |

The self-imposed check, run in each chunk over the files it owns, reads every hit and keeps one only if it is not a
colour, size, radius or inline transition (an `href="#..."`, say):

```sh
rg -n 'text-\[|#[0-9a-fA-F]{3,8}\b|rounded-(lg|xl|2xl)|transition=\{\{' components/rmhtype --glob '*.tsx'
```

Visual baselines: after shots under `shots/after/rmhtype/` for each before shot (Night, Day, High contrast; 390 and
1280; `-390-h360`; Arabic), outside the repository.

---

## 10. Implementation plan

Four chunks. Chunk 1 is the foundation; chunks 2, 3 and 4 depend only on chunk 1 and own disjoint files, so they can be
built in parallel after it merges. Every chunk ends with `pnpm typecheck` (one at a time, under the shared lock),
`pnpm lint`, the tests named below, the self-imposed check of section 9 over its files, `pnpm check:consistency`, and
shots at 390 and 1280 in Night, Day and High contrast, with Still on once, and Arabic.

### Chunk 1: foundation (scheme, type, motion, shell, parts)

Files owned:

- `components/rmhtype/rmhtype.css` (becomes the entry: `@import` of `../shared/app-theme.css` and the six files below;
  the old passage classes and `rmhtype-blink` deleted, the short-viewport rules moved)
- `components/rmhtype/styles/tokens.css`, `type.css`, `motion.css`, `frame.css`, `passage.css`, `kit.css`, and
  `legacy.css` (the old passage classes, re-pointed; deleted later, see 3.1)
- `components/rmhtype/motion.ts`
- `components/rmhtype/kit/RtFrame.tsx`, `RtMasthead.tsx`, `RtLabel.tsx`, `Passage.tsx`, `PassageCaret.tsx`,
  `RtCapture.tsx`, `RtReadout.tsx`, `RtBand.tsx`, `RtRuler.tsx`, `RtStandings.tsx`, `RtKeycap.tsx`, `RtProofSplit.tsx`,
  `martian-coverage.ts`, `useHeldView.ts`, with unit tests in `components/rmhtype/kit/__tests__/`: Passage tokenising
  words and newlines, splitting a 40-character token at 26 columns into 26 and 14, and choosing `weight` or `mark` mode;
  RtCapture replaying the recorded sequences of 5.4 (Gboard composition, a word replaced at `compositionend`, iOS
  `insertReplacementText`, smart quotes, a held key, `deleteContentBackward`, code auto-indent in value mode);
  `martian-coverage.ts` against the `unicode-range`s in `app/fonts/rmhtype.css`; RtStandings movement figures
- `components/rmhtype/RmhTypeShell.tsx` (mounts the themed `ConfirmProvider` and `PromptProvider`, 3.1),
  `components/rmhtype/RmhTypeHeader.tsx` (renders `RtMasthead`, same props)
- `components/ui/confirm-dialog.tsx`, `confirm-dialog-view.tsx`, `prompt-dialog.tsx`, `prompt-dialog-view.tsx` (the
  optional `container`, 5.13) and their tests `components/ui/__tests__/confirm-dialog.test.tsx` and
  `prompt-dialog.test.tsx`
- `components/rmhtype/progress/GhostClear.tsx`: `GhostClear` moved out of `GhostControls.tsx` unchanged, and the one
  import line in `ProgressPage.tsx` pointed at it, so chunk 2 owns `GhostControls.tsx` and chunk 4 owns `GhostClear`
- `docs/design-sources.md` (the Martian Mono row on the shelf, 4.2)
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
old pages now wear the new tokens and fonts through `--app-*` and `--site-*` before their own chunk lands: sheet panels
in place of white glass, Martian Mono headings where `--app-font-display` was DM Sans, 8 px control radii), the themed
confirm and prompt dialogs, the chat theme, and `GameLoadingFallback` and `GameErrorBoundary` on `/rmhtype`.

Verify:
`pnpm test components/rmhtype/kit lib/rmhtype lib/__tests__/keyframes-sanctioned.test.ts lib/__tests__/type-ratchet.test.ts lib/__tests__/css-split-contract.test.ts lib/__tests__/design-references.test.ts`
`pnpm test components/ui/__tests__/confirm-dialog.test.tsx components/ui/__tests__/prompt-dialog.test.tsx lib/__tests__/design-sources.test.ts`,
and `pnpm test:product lib/rmhtype/__tests__/typing-run.product.test.ts`; `pnpm fonts:generate` leaves no diff and the
generated header names Liberation Mono; the network panel shows one preloaded Martian Mono woff2 and no DM Mono on
`/rmhtype` (DM Sans may load as the reader's face). A computed-style script in the browser (like `rt-revise/probe.mjs`),
run in Night, Day and High contrast on solo settings, inside `ChallengeDialog`, the 390 Menu dialog and a `useConfirm`
dialog, reads: the Tabs thumb, thumb border, track and chosen label; each Switch's track off and on and its thumb;
Input, Select and default Button borders; a primary's fill, text, hover and press; and the High contrast Switch and
primary. Each pair matches 3.3 to within 0.05. The confirm dialog's content sits inside `.rmhtype-theme`. The masthead
at 390, 768 and 1279 (Menu) and 1280 (nav), and the frame at 1119 and 1120; kit Button and CopyButton are magenta, not
blue.

### Chunk 2: solo and daily

Files owned: `components/rmhtype/RmhTypeSoloPage.tsx`, `SoloSourcePicker.tsx`, `GhostControls.tsx`, `RunReasonLine.tsx`,
`RecordKeyStatsSwitch.tsx`, `DailyPage.tsx`, `daily/DailyTyper.tsx`, `daily/DailyBoard.tsx`,
`locales/en/rmhtype-solo.json`, `locales/en/rmhtype-daily.json`, and the deletion of its replaced keys from
`locales/en/c-rmhtype.json` and of `challenge-ready-body` from `locales/en/type-challenges.json`.

Screens: solo settings, challenge refused and ready, text loading and not found, countdown, typing (ghost, code, short
viewport, lost focus), results (pending, done, new best, practice, challenge); daily loading, error, ready, running,
sending, failed, rejected, missed, done, practice.

Verify: `pnpm test lib/rmhtype lib/__tests__/rmhtype-result-text.test.ts lib/__tests__/words-ratchet.test.ts`;
`pnpm test:product lib/rmhtype/__tests__/daily.product.test.ts lib/rmhtype/__tests__/ghost.product.test.ts`. In the
browser at 390: a solo run and a daily run typed through CDP `Input.imeSetComposition` and `Input.insertText` (a
Gboard-style composition per word), and on Android Chrome with Gboard and iOS Safari where a device is available, with
iOS smart quotes against a straight-quote passage; the `rs-count` code snippet wraps inside the column (5.4); an Arabic
member text inks in `mark` mode and its line boxes do not move while it is typed. Esc in a challenge and in a scored
daily run does nothing; Restart shows in practice only; "Keep typing" refocuses; Enter retries. The end of run with
Still off and on: the band floods and grows with no jump, focus lands on the h1, the scroll is at the top, no horizontal
scroll appears during the split at 390, and "Try again" returns the readout band. With `isLowEndCapability()` stubbed
true, letters take the weight at once and there is no split. The daily clock ticks while idle and stops on a hidden tab.
The solo pre-passage states, and the lines drawing while a passage is written.

### Chunk 3: landing and race

Files owned: `components/rmhtype/RmhTypeLanding.tsx`, the three landing entries `daily/DailyEntry.tsx`,
`lessons/LessonsEntry.tsx` and `progress/ProgressEntry.tsx` (they become index rows), `RmhTypeMultiplayerPage.tsx`,
`RmhTypeRoomPage.tsx`, `locales/en/rmhtype-race.json`, the deletion of its replaced keys from
`locales/en/c-rmhtype.json` and of `entry-done` from `locales/en/rmhtype-daily.json`, and the catalog change of section
8: `lib/catalog/apps/rmhtype.ts`, `public/images/games/rmhtype.webp`, `public/images/games/banners/rmhtype.webp`,
`docs/game-art-credits.md` and `lib/__tests__/__snapshots__/catalog-contract.test.ts.snap`.

Screens: landing (the hero line at rest, typed and finished; connecting, connected, empty, redirect), lobby (create,
join, public rooms, empty), room (waiting as host and guest, ban confirm, ban list, chat, countdown, typing with rivals,
round results with movement, final results as host and as guest), and the home page card and OG card with the recoloured
art.

Verify:
`pnpm test server/socket-server/handlers/__tests__/rmhtype-scoring.test.ts lib/__tests__/words-ratchet.test.ts lib/__tests__/catalog-contract.test.ts`;
the hero line typed by keyboard at 1280 and through CDP composition at 390, Enter inside the hero opens solo and Enter
elsewhere does nothing, the landing not focusing the capture on arrival; two browser sessions in one room through a full
two-round race at 390 and 1280, each showing the same WPM for each player (the server's), the guest's final "Leave
room", the ban confirm inside the theme at Night; the invite link from `useLobbyLink`; the rank slide with Still off and
on.

### Chunk 4: lessons, progress, texts, challenges

Files owned: `components/rmhtype/lessons/*` except `LessonsEntry.tsx`, `components/rmhtype/ProgressPage.tsx` and
`progress/*` except `ProgressEntry.tsx`, `components/rmhtype/useLayoutPref.ts`, `KeysSection.tsx`, `TypingStats.tsx`,
`KeyHeatmap.tsx`, `CustomTestPanel.tsx`, `LayoutPicker.tsx`, `ChallengesPage.tsx`, `ChallengeDialog.tsx`,
`TextsPage.tsx`, `components/rmhtype/__tests__/texts-page.test.tsx` and `typing-stats.test.tsx` (only if a pinned
attribute moves; the pinned text and the Practise `href` stay), `locales/en/rmhtype-lessons.json`,
`rmhtype-progress.json`, `type-texts.json`, `type-challenges.json`, `weak-keys.json`, and the two em-dash keys deleted
from `c-rmhtype.json`.

Screens: lessons index (with the practice-drill row and `NotInCourseNote`), run (with the on-screen keyboard, Leave
lesson, Arabic), result; progress (every section with skeleton, error and empty; the heatmap with its figures in ink;
`GhostClear`); texts (empty, list, form, selected, runs); challenges (empty, lists), the challenge dialog and the race
confirm inside the theme.

Verify:
`pnpm test components/rmhtype/__tests__ lib/rmhtype/__tests__/lesson-progress.test.ts lib/__tests__/rmhtype-keystats.test.ts lib/__tests__/words-ratchet.test.ts`;
`pnpm test:product lib/rmhtype/__tests__/lessons.product.test.ts lib/rmhtype/__tests__/texts.product.test.ts`; a lesson
typed at 390 through CDP composition and left with the visible Leave lesson; the keyboards in Arabic are not mirrored;
the heatmap figure reads `--rt-ink` in the computed-style script on every tint; the dialogs at Night are dark.

**Shared files across chunks 2 to 4:** `locales/en/c-rmhtype.json` (each deletes only its own keys),
`locales/en/type-challenges.json` (chunk 2 deletes one key, chunk 4 adds keys), `locales/en/rmhtype-daily.json` (chunk 2
adds keys, chunk 3 deletes `entry-done`), `components/rmhtype/styles/legacy.css` (whoever removes its last user deletes
it) and `lib/__tests__/words-ratchet-baseline.json` (regenerated). Whichever merges second rebases, re-runs
`pnpm i18n:extract` and `WORDS_RATCHET_WRITE=1 pnpm test lib/__tests__/words-ratchet.test.ts`, and commits the result.

---

## Review notes

An adversarial review (2026-12-09) raised 25 issues. Each was checked against the code, the map and design.md. All 25
hold at least in part and are fixed in the sections above. Where this spec took a different fix from the one proposed,
or declined part of an issue, the reason is here.

- **The chosen tab in high contrast (issue 2).** The review offered a transparent thumb with a 2 px ink border. The spec
  keeps one model in all three appearances instead: the chosen option is an ink capsule with sheet-coloured words (3.1),
  and in high contrast a label rule at 0,5,0 beats the 0,4,0 button repaint. The label measures 19.68:1 on the thumb and
  the thumb 17.03:1 against the track (3.3), and a filled capsule beside unfilled options is a stronger change of shape
  than a border alone, with no second Tabs look for one appearance.
- **The Day wash (issue 3).** The review offered lowering it to 6% or limiting the text on it. The spec limits the text
  (ink or ink-2 only, signal never) and keeps 9%, because at 6% the wash is close to invisible on the Day ground and the
  current nav item and your row would lean on their other marks alone. Every surface under a wash is named and measured
  (3.2, 3.3).
- **A `.app-light` copy of the Tabs override (issue 1).** Not added: no Day rule in app-theme.css competes with
  `.rmhtype-theme [data-slot='liquid-tabs']`, and the `--rt-*` values already change per appearance (3.1).
- **The nav breakpoint (issue 21).** The review suggested 1024 px. Measured, the nav needs about 1,180 px, so it shows
  from 80rem and Menu serves everything narrower; shots at 768, 1279 and 1280 (5.1).
- **`LessonStars` crossing into chunk 3 (issue 23).** Declined: the landing's Lessons row shows the next lesson's name
  in words and does not render `LessonStars`, so no chunk-4 file is touched by chunk 3 (5.3). The other three parts of
  the issue are fixed (`GhostClear` moved in chunk 1, Practise stays a link, rooms use the server's WPM).
- **The OG card (issue 24).** The catalog, the card and banner art and the snapshot move to the proof in chunk 3 (8), as
  asked. The card's frame does not get an RMH Type look: design.md section 7 gives every card one shared frame, so the
  card changes through its art.
- **Proof errors for screen readers (issue 20).** Of the two options, the spec takes the sr-only list ("Typed teh for
  the", the first 20 and a count) rather than hiding the proof and relying on "Errors 3", because the list says which
  words to practise, which the count does not (5.5).
- **Found while fixing issue 1:** high contrast repaints every Switch track to the surface colour whether it is on or
  off, so on and off differed only by the thumb's place. Fixed in 3.1 (edge when off, signal when on, the inset ring
  kept) and measured in 3.3.
