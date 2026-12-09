# Daily Puzzles: Seven Inks (2026-12-09)

The owner asked for "a full UI and visual redesign overhaul" of Daily Puzzles, using the shelf and the Awwwards MCP.
This file is the design and the build plan. It binds the five chunks in section 10.

Sources:

- [design.md](../../../design.md) sections 1 (what every page owes, with the product's own colours and controls), 3
  (type: the rules bind, the faces are ours), 6 (words), 7 (link previews: `/daily` and the seven puzzle routes are
  public), 8 (sources) and 9 (a full-screen app: `/daily` is in `THEME_EXCLUDED_ROUTES`, so it is an app-tier route with
  its own variable group), with [design-sources.md](../../design-sources.md) SR1 to SR7,
  [design-language.md section 0](../../design-language.md#0-definition-of-done-for-a-ui-commit) and
  [page consistency](../../page-consistency.md).
- The map of the product before this redesign (every route, state, contract, gate entry and weakness), the reference
  dossier with the raw motion census, and the before shots, all outside the repository in the session scratchpad
  (`design/daily/map.md`, `design/daily/refs.md`, `shots/before/daily/` and its `states/` folder).
- Ratios are WCAG 2.x, computed by the scratch script `design/daily/spec/palette.mjs` (a translucent token is composited
  over its ground first, then measured); the printed-scope ratios in 3.4 by `design/daily/review2/printed.mjs`, and the
  plate-name widths and tabular figures in 4.1 and 5.2 by `design/daily/review2/measure.mjs`, which sets the vendored
  Sofia Latin file in Chromium. Font metrics were read from the vendored Fontsource files with a scratch copy of
  `scripts/gen-font-metrics.ts`.
- Builders read design.md themselves. This file names the sections; it does not summarise them.

What does not change: every contract (`daily-puzzles.contract.ts`, `following.contract.ts`, `stats.contract.ts`,
`reports.contract.ts`, the Lights Out board and Discord contracts), the handlers, the puzzle generators and banks, the
local stores and their keys (`rmh-daily-puzzles`, `rmh-puzzle-history`, `rmh-daily-puzzle`, `rmh-daily-puzzle-hints`,
`rmh-globeset-*`, `rmh-outcast-progress:<date>`), `fetchDailyPuzzle` and its fallback, score submission as a side effect
of a mounted `DailyPuzzleLeaderboard`, the ranking rules (GlobeSet by time, Lights Out by moves, the rest by points),
the GlobeSet socket events and `useLobbyLink`, the keyboard (hub 1 to 7, Chainlink Enter, GlobeSet H, Escape and 1 to
7), the share text (it keeps its emoji: it is content the reader pastes, not chrome) and the Lights Out Discord
activity, which shares only `lib/lights-out` logic and keeps its own look. The redesign is the skin, the layout, the
motion, the words, the link previews and five fixes the map found: Night never reaching `/daily`, every box drawn as
nothing, Still honoured nowhere, brown lit lamps, and arrows and progress that do not mirror in Arabic.

---

## 1. Direction

### 1.1 Three directions

**A. The Course.** The edition is a scorecard for a round of seven holes. Every puzzle is a card in one shared frame (a
mono header row, "No. 3", a hairline under it) with its own small identity inside. Cards are dealt onto the table at
arrival and stamped when finished; the stats page is the scorecard with par and strokes. Feel: a sporting ritual,
tactile and brisk. Signature motion: the deal (340 ms on a slight overshoot) and the stamp (260 ms, scale 1.9 to 1, -9
to -3 deg). Risk: golf is a gimmick the copy would have to keep explaining, and "par" means nothing for Alibi.

**B. Morning Broadsheet.** The hub is a newspaper front page: a serif masthead, a dateline, seven puzzles as columns of
a puzzle page, rules between them, a weather box for the countdown. Feel: calm, literate, a coffee ritual. Signature
motion: the page unfolding (a clip reveal top to bottom) and type set line by line. Rejected: it walks straight toward
the look of an existing newspaper puzzle product, which this site should not resemble, and it is the least able of the
three to carry motion as the primary material.

**C. The Table.** Seven puzzles as cards fanned on a table. Hover lifts a card like card stock, a choice flips it, a
finished puzzle lies face up with its result. Feel: a games night. Signature motion: the fan opening and the flip.
Rejected as the whole direction: a fan of seven overlapping cards does not survive 390 px, keyboard order or a screen
reader without becoming a list anyway, and seven faces with seven designs have no shared identity.

### 1.2 Choice: Seven Inks (a graft)

**The idea.** Each puzzle is an ink plate in a seven-colour print run. Today's edition is a colour bar of seven plates.
A puzzle you have not solved is an unprinted proof: a band of paper with a halftone swatch of its ink and the words "To
do". Solving it prints it: the dots of the swatch gain until they flood the band solid in that puzzle's ink, and a
"Solved" stamp lands on it with the score. Finish all seven and the full colour bar is printed under the masthead and
the edition is stamped "Edition complete". The puzzle pages carry their plate: a page whose puzzle is solved wears its
ink in the head; an unsolved one shows the proof.

**The feel.** A risograph print studio at seven in the morning: warm paper, near-black ink, seven loud inks that only
ever appear as plates, keylines and stamps, heavy condensed numerals beside quiet serif print. Night is the same studio
with the lights off: warm black paper and the inks glowing on it.

**What each graft brings.**

- From A, the shared frame: one plate shape for all seven puzzles with a header row and a hairline, the deal at arrival
  and the stamp at a result.
- From C, the card stock: choice tiles in Alibi, Outcast and Impostor lift and turn a little under the pointer and press
  like paper.
- From Degrees of Consequence (section 2.3), the stats screen: one giant number, the whole history as a skyline you
  scrub one day per step, and state shown by inversion (an ink fill with paper text), never by colour alone.
- From Weiss & Lameraner (section 2.4), the masthead: one family at 900 and 250 in one line, and progress as a bar that
  fills when you solve, not when you scroll.

**The signature motion: the print.** Dot gain, then stamp. When a plate becomes solved, its halftone dots (a registered
`@property --dp-dot` on a radial-gradient screen) grow from 1.1 px to full coverage over 640 ms on the struck curve
while a clip opens from the swatch outward over a second, printed copy of the band (plate ink, on-plate text), so every
glyph is drawn over its own ground in every frame; then the stamp lands in 260 ms (scale 1.9 to 1, -9 to -3 deg) with
its second mark (the score) 140 ms behind it. It plays once per plate per day: on the puzzle page at the result, and
again on the hub the first time you return to it (section 6.6). Under Still the plate is simply printed.

---

## 2. References

Four references, measured on 2026-12-09 with a computed-style census of each live public page in Chromium at 1280 by 800
(`reducedMotion: 'no-preference'`), a hover probe, a scroll and reveal probe and a requestAnimationFrame count at rest;
Awwwards was used through `search_sites` (six tag searches) and one batched `get_site_details`. None of the four is a
puzzle product. Nothing from any of them is copied: ideas and measurements only (SR2). Nothing from Awwwards is
committed. The unit's record is `components/daily-puzzles/REFERENCES.md`.

### 2.1 Andy Reff, A Portfolio You Can Play (https://andrewreff.com/): the course, the stamp and the deal

**Taken.**

- One frame, many identities: cards on a 4 by 286 px grid, gaps 28 and 24 px, padding 13 to 16 px, radius 5 px, each
  with a mono header row in 12 px uppercase at 0.14 em tracking and a hairline 9 px below it. Our plates share one frame
  and a header row ("No. 3", the status, in the condensed `dp-t-label`), with the puzzle's own ink and mark inside.
- The named motions, as numbers: stamp 260 ms on cubic-bezier(.16,1,.3,1), from rotate(-9deg) scale(1.9) opacity 0 to
  rotate(-3deg) scale(1), opacity full at 22%; stamp-in 200 ms after 140 ms, scale 1.5 to 1; deal 340 ms on
  cubic-bezier(.2,.85,.25,1.12); undeal 200 ms on cubic-bezier(.6,0,.9,.3); type-on as `clip-path: inset()` in
  `steps(6)` over 160 ms then `steps(20)` over 320 ms after 260 ms; tick 120 ms, 2 px; leaderboard grow 300 ms from
  scale .22; write (stroke-dashoffset) 200 ms on cubic-bezier(.4,0,.3,1).
- Two speeds and two named curves: 171 transitions at 180 ms and 44 at 420 ms; 226 of 248 on cubic-bezier(.2,.8,.2,1),
  with cubic-bezier(.16,1,.3,1) kept for impacts. Our `--dp-fast` 180 ms, `--dp-slow` 420 ms, `--dp-ease` and
  `--dp-ease-struck`.
- A view transition from a card to its page (old out in 100 ms, new in 280 ms after 400 ms). Ours: the plate becomes the
  puzzle's head (section 6.5).
- A whole calm path (every transition 10 ms, one 450 ms fade): the precedent for our Still path arriving whole.

**Not taken.** The golf metaphor and its copy, the painted course, the ball physics, the canvas scene running about 60
frames a second at rest even in its calm mode, its green, cream and acid palette, Söhne (commercial), the chat caddie.

### 2.2 Table Tales (https://tabletales.crz.studio/): card stock under the pointer, the log, arrival by stagger

**Taken.**

- One curve at three lengths: 25 transitions at 640 ms, 19 at 320 ms and 13 at 180 ms, 46 of them on
  cubic-bezier(.16,1,.3,1). Long ease-out for movement, short for colour.
- A card lifting like card stock: translateY(-3%) rotate(-1.2deg) at 640 ms; colour strips rising under a card 45 ms
  apart; arrows moving 6 px. Our choice tiles lift by the same numbers and our hub plates by 3 px and -0.4 deg (a long
  band turned 1.2 deg moves its far end 8 px, too much).
- The play log as rows (number, date, game, outcome; the date slides 10 px on hover in 180 ms). Our past editions and
  the stats history use the same row grammar.
- Arrival by stagger: heading letters rise 128 px in about 850 ms, 33 to 38 ms apart; rules draw (scaleY) in about 285
  ms, 65 ms apart; clip reveals of about 1050 ms with the content counter-zooming from 1.18 to 1. Our masthead letters
  rise 33 ms apart; the skyline draws in 285 ms.

**Not taken.** The illustrations, the board-game names and copy, its custom display face and script, the navy and gold,
the smooth-scroll library (about 70 frames a second at rest). Our pages keep native scroll.

### 2.3 Degrees of Consequence (https://degreesofconsequence.com): the scrubber, the giant number, the skyline

**Taken.**

- A scrubber with a fixed step: 100 px of scroll per year; the 170 px number changes in one frame per step with no
  tween. Ours: the stats skyline is scrubbed one day per step with a kit `Slider` (arrows one day, Page keys a week);
  the day's figures change in place, untweened.
- One number carries the screen: 170 px, weight 800, tabular figures, -0.01 em, with 10 and 12 px mono labels. Our
  `dp-t-giant` streak number and small uppercase labels (`dp-t-label`, set in the display face, not a mono).
- The whole series as a skyline along the bottom edge, lighter than the ink. Ours: one column per day, stacked in the
  seven plate inks.
- State by inversion: the active card is filled with the ink and its text turns light. Our selected tabs, chosen tiles
  and the active day.
- Corner brackets as the frame of the live region. Our puzzle boards are framed by a keyline; the stats scrub window by
  four corner ticks.

**Not taken.** The ice simulation and WebGL, the climate data and copy, the sound, its blue, Halvar Breitschrift
(commercial), the seven canvases and about 180 frames a second at rest.

### 2.4 Weiss & Lameraner Media Group (https://www.weisslameraner.com/en): the masthead and the progress bar

**Taken.**

- Weight contrast in one line: one family at 800 and 300, uppercase, line height 0.9, -0.03 em. Our masthead sets "Daily
  Puzzles" at 900 and the edition number beside it at 250, from one family.
- Progress as a hairline bar (theirs grows with scroll, scaleX 0.083 per 700 px). Ours fills a patch when a puzzle is
  solved and never moves with scroll.
- Figures in columns with vertical hairlines under a short heading. Our day figures strip and stats figures.
- Hover lengths: 172 transitions on cubic-bezier(0,0,.2,1), mostly 500 ms; underlines growing in 400 ms while colour
  changes in 150 ms. Our `--dp-ease-hover`.
- Arrival from 40 px and blur 12 px over 800 ms, 100 ms apart. Ours keeps the rise and the 800 ms and drops the blur (a
  blur filter on a band is a paint per frame).

**Not taken.** The video hero, the marquee, its copy and brands, Figtree, the smooth-scroll library, the cookie banner.

### 2.5 Runners-up (looked at in the index, not measured)

Ultralight: Fly over Pokhara (map labels on leader lines; a heavy WebGL flight), The Blimp (a dense music magazine
grid), Fried Egg Golf (editorial lists behind a membership), biipmk (keycap art direction with little to measure) and
Shelter Dog Wait Times (a heavier version of what Degrees does simply).

---

## 3. Scheme tokens

### 3.1 What reaches `/daily` today, and the target

Today `/daily` is in `THEME_EXCLUDED_ROUTES` (it is a catalog game's `href`), so the pre-paint theme step adds
`html.app-route` and never a `style-*` class, and it has no `APP_ROUTE_THEME_BG` entry:

| Thing                                    | Today                                                                                 | Target                                                                                                                                                                |
| ---------------------------------------- | ------------------------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `--site-*` values                        | Day `:root` only (`#fafafa`, `#fff`, `#0b0d10`, accent `#2563eb`), whatever Day/Night | re-pointed inside the edition to the `--dp-*` group below, which has a Day and a Night set                                                                            |
| `<html>`/`<body>` ground, `color-scheme` | `APP_THEME_BG` `#0b0b0b`, `dark`, in both Day and Night                               | `--dp-ground` of the resolved edition: `#f2efe7` light, `#0f0f11` dark, painted pre-paint and by `paintDocumentGround`                                                |
| theme-color meta                         | `#0b0b0b`                                                                             | the same ground                                                                                                                                                       |
| Day versus Night                         | pixel-identical                                                                       | follows the site's Day/Night (the same `rmh-style` preference Settings writes), with a switch in the edition                                                          |
| Bought themes (`rmh-user-theme`)         | skipped on app routes                                                                 | still skipped; the reader gets the Day or Night edition of their stored style                                                                                         |
| `data-color-vision`                      | set, but only the GlobeSet dot tokens react                                           | `--dp-ok` and `--dp-miss` retinted per mode (3.2), the GlobeSet dots as today                                                                                         |
| `data-jelly-motion='still'`              | set, read by nothing                                                                  | read by the whole product (6.7)                                                                                                                                       |
| `surface-card`, `surface-panel`          | `background:none; border:0`                                                           | not used; the edition draws paper, plates and wells itself (3.5); an interim rule in `styles/legacy.css` draws the old classes as paper until each chunk removes them |

**The mechanism.** `/daily` stays on the app tier (`html.app-route` stays, the app-tier sheet stays). Chunk 1 adds an
`APP_ROUTE_THEME_BG['/daily']` entry with a new kind, `site`, that follows the site's edition instead of a stored app
flag:

```ts
'/daily': { site: true, dark: '#0f0f11', light: '#f2efe7' },
```

- `lib/prepaint/types.ts`: `AppRouteGround` becomes a union,
  `{ site: true; dark: string; light: string } | { key; darkFlag; darkWhen?; dark; light; defaultDark?; system? }`.
- `lib/prepaint/theme.ts`: in the `RB` loop, `ro.site` sets `rd = s === 'graphite'`, where `s` is the style the step has
  already resolved (stored `rmh-style`, else the device, else Day), and skips the storage read.
- `stores/themeStore.ts`: the entry above, the field documented beside `darkWhen`, and
  `appRouteGround(pathname, siteStyle?: SiteStyle)`: a `site` entry is dark when
  `(siteStyle ?? stored or device style) === 'graphite'`.
- `components/Providers.tsx`: the ground effect passes `activeStyle` (`appRouteGround(pathname, activeStyle)`), so a
  change of style repaints the ground, `data-app-dark`, `color-scheme` and theme-color through `paintDocumentGround`.
- The edition switch (5.1) calls `useThemeStore.getState().setStyle('graphite' | 'default')`, the same preference
  Settings writes (stored, and saved to the account when signed in). There is one Day/Night for the whole site. Because
  the view transition captures its new snapshot as soon as the update returns, the switch applies the change
  synchronously inside the update and paints the ground itself:
  `flushSync(() => setStyle(next)); const g = appRouteGround(pathname, next); paintDocumentGround(g.bg, g.dark);`.
  `Providers`' effect later repaints the same values, which is a no-op.
- `pnpm gen` rebuilds `lib/prepaint/generated.ts` (kept out of git); `lib/prepaint/__tests__/steps.test.ts` gains a
  `/daily` case for Day, Night and the device default; `lib/__tests__/fouc-contract.test.ts` keeps passing: the switch
  is a `paintDocumentGround` caller, and it reads its colours through `appRouteGround`, which the contract accepts.

### 3.2 Where the tokens live

- `components/daily-puzzles/styles/tokens.css`, names `--dp-*`:
  - `.dp-edition, .dp-portal` carry the Day set and everything that does not change with the edition.
  - `:root[data-app-dark='1'] :is(.dp-edition, .dp-portal)` carries the Night set.
  - `html[data-color-vision='deuteranopia'] :is(.dp-edition, .dp-portal)`, `…='protanopia'`, `…='tritanopia'` and their
    `[data-app-dark='1']` forms carry the retints.
- `.dp-edition` is the root element of the layout (`app/routes/daily.tsx`). `.dp-portal` is put on every portalled
  surface opened from the edition (5.12), so a dialog or a sheet does not fall back to the site's Day tokens.
- The same file re-points the kit tokens inside `.dp-edition, .dp-portal`, so kit `Button`, `IconButton`, `CopyButton`,
  `Tabs`, `Input`, `Select`, `Slider`, `SortableList`, `Radio`, `Dialog`, `Sheet`, `EmptyState` and `Skeleton` wear the
  edition with no change to the kit:

  | Kit token                                                    | Points to                                                               |
  | ------------------------------------------------------------ | ----------------------------------------------------------------------- |
  | `--site-bg`                                                  | `--dp-ground`                                                           |
  | `--site-surface`                                             | `--dp-paper`                                                            |
  | `--site-bg-subtle`                                           | `--dp-well`                                                             |
  | `--site-surface-hover`                                       | `--dp-wash`                                                             |
  | `--site-border`                                              | `--dp-edge`                                                             |
  | `--site-text`, `--site-text-muted`                           | `--dp-ink`, `--dp-ink-2`                                                |
  | `--site-accent`, `--site-accent-fg`                          | `--dp-ink`, `--dp-paper`                                                |
  | `--site-accent-hover`                                        | `--dp-ink-hover`                                                        |
  | `--site-success`, `--site-danger`, `--site-warning`          | `--dp-ok`, `--dp-miss`, `--dp-near`                                     |
  | `--site-success-fg`, `--site-danger-fg`, `--site-warning-fg` | `--dp-paper`                                                            |
  | `--site-radius`, `--site-radius-sm`, `--site-control-radius` | `6px`, `2px`, `6px`                                                     |
  | `--site-font-mono`                                           | `var(--site-font-body)` (4.1: the unit's third family is the body face) |
  | `--chart-ink`, `--chart-edge` (new, 5.13)                    | `--dp-plate`, `--dp-keyline`                                            |

- **The tab thumb is re-pointed on the strip itself.** `app/globals/loader-print-access.css` declares `--tab-thumb-bg`,
  `--tab-thumb-ink` and `--tab-thumb-border` on `[data-slot='liquid-tabs']`, so a value set on `.dp-edition` would be
  overridden at the element. `tokens.css` writes, unlayered like the global rule and of higher specificity,
  `:is(.dp-edition, .dp-portal) [data-slot='liquid-tabs'] { --tab-thumb-bg: var(--dp-ink); --tab-thumb-ink: var(--dp-paper); --tab-thumb-border: var(--dp-ink); }`,
  which also replaces the global `light-dark()` declaration. The selected tab, section and filter is then an inversion
  (paper on ink, 17.64 / 15.13) on the well track, not paper on well (1.25 / 1.13).
- **The primary hover is the edition's.** The kit's primary `Button` hovers with `hover:opacity-88` and never reads
  `--site-accent-hover`. `tokens.css` adds, inside `:is(.dp-edition, .dp-portal)`,
  `[data-variant='primary']:not(:disabled):hover { background-color: var(--dp-ink-hover); opacity: 1 }` and the same for
  `:active` with `--dp-ink-press`, so the pairs in 3.4 are the ones that render.
- **The printed scope.** Anything filled with its plate ink carries `data-printed`: the printed layer of a hub plate and
  of a `PlateHead` (5.3, 6.6), the result print's band, a lit Lights Out lamp, a Chainlink end chip and a stamp sitting
  on a plate. Custom properties declared on `.dp-edition` were substituted there and inherit as finished colours, so
  re-pointing `--dp-ink` alone would leave `--site-accent`, `--site-border` and the rest at their edition values. The
  scope therefore re-points the whole family on the element, `[data-printed] { … }` in `tokens.css`:
  - text and lines: `--dp-ink`, `--dp-ink-2`, `--dp-ink-3`, `--dp-keyline`, `--dp-edge`, `--dp-rule`, `--dp-ok`,
    `--dp-miss`, `--dp-near`, `--site-text`, `--site-text-muted`, `--site-accent`, `--site-border`, `--site-success`,
    `--site-danger` and `--site-warning` all to `var(--dp-on-plate)`. On a plate a state is carried by its glyph and its
    word, never by a state colour;
  - grounds: `--dp-ground`, `--dp-paper`, `--site-bg` and `--site-surface` to `var(--dp-plate)`; `--dp-well`,
    `--dp-wash`, `--site-bg-subtle` and `--site-surface-hover` to
    `color-mix(in srgb, var(--dp-on-plate) 14%, var(--dp-plate))` (a hover on a plate);
  - fills' text: `--site-accent-fg`, `--site-success-fg`, `--site-danger-fg` and `--site-warning-fg` to
    `var(--dp-plate)`.

  A printed element is a two-ink print: plate and on-plate, nothing else. `--dp-focus` is declared once, on
  `.dp-edition`, and never in the scope, so `[data-printed]:focus-visible { outline-color: var(--dp-focus) }` keeps the
  ground's ink for an outline that is drawn outside a printed element that is itself focusable (a lit lamp), while a
  control inside a printed element takes the global ring in `--site-text`, which the scope has made on-plate. A hub
  plate's link is not itself printed (its printed layer is a child), so its ring is the edition's ink on the ground.

- Tailwind binding (design.md section 1, "Every theme"): `app/globals/comfort-suite.css` gains a `--color-dp-*` group in
  its `@theme inline` block beside the casino group (`--color-dp-ground: var(--dp-ground)` and so on for ground, paper,
  well, wash, rule, edge, keyline, ink, ink-2, ink-3, on-plate, ok, miss, near, plate), so a class string reads
  `bg-dp-paper text-dp-ink border-dp-edge`. No hex appears in any class string; hex appears only in `tokens.css`.
- `[data-plate='<id>'] { --dp-plate: var(--dp-plate-<id>) }` for the seven ids, so any element inside a plate's scope
  reads its ink as `--dp-plate`. Every value built from `--dp-plate` (`--dp-shadow-lift`, `--dp-shadow-press`, the
  halftone screen) is declared on `[data-plate]` beside it, or written in the `.dp-plate`, `.dp-tile` and `.dp-halftone`
  rules, never on `.dp-edition`: there `--dp-plate` is unset and the value would resolve to nothing. Each hub plate
  carries its own `data-plate`; `PuzzlePage` sets `data-plate` on its root from `usePlateFromPath()`, so the rubric bar,
  the tiles' lift, the Chainlink connector, the lamps and the GlobeSet bar of a puzzle page read their ink without a
  prop.

### 3.3 Colours

Warm paper (hue about 45 deg, low chroma) and warm ink; seven loud plate inks; three state colours that are only ever
text or a glyph's stroke.

| Token            | Day                            | Night                          | Role                                                                           |
| ---------------- | ------------------------------ | ------------------------------ | ------------------------------------------------------------------------------ |
| `--dp-ground`    | `#f2efe7`                      | `#0f0f11`                      | the page and the document ground                                               |
| `--dp-paper`     | `#fbfaf5`                      | `#18181b`                      | an unprinted plate, a sheet (board, result, standings), a dialog               |
| `--dp-well`      | `#e6e1d5`                      | `#232327`                      | the tab track, a field, a skeleton (`--site-bg-subtle`)                        |
| `--dp-wash`      | ink 7% over paper (`#ebeae5`)  | ink 9% over paper (`#2b2b2d`)  | hover on a row; your row in the standings                                      |
| `--dp-rule`      | ink 14% over paper (`#dbdad5`) | ink 16% over paper (`#3b3a3b`) | hairlines between rows and figure columns (decorative)                         |
| `--dp-edge`      | `#857f72`                      | `#7a766d`                      | control boundaries: fields, outline buttons, off lamps, unselected tiles       |
| `--dp-keyline`   | `#15140f`                      | `#7a766d`                      | the 1.5 px line around plates, sheets, tiles and the colour bar                |
| `--dp-ink`       | `#15140f`                      | `#f0ede4`                      | text, the primary fill (paper text on it), the focus ring, selected inversions |
| `--dp-ink-2`     | `#48443b`                      | `#bdb8ac`                      | secondary text                                                                 |
| `--dp-ink-3`     | `#676255`                      | `#99948a`                      | labels, placeholders, the header rows                                          |
| `--dp-ink-hover` | `#38352c`                      | `#ffffff`                      | the primary fill on hover                                                      |
| `--dp-ink-press` | `#000000`                      | `#d6d2c8`                      | the primary fill pressed                                                       |
| `--dp-on-plate`  | `#15140f`                      | `#15140f`                      | text and glyphs on any plate ink, both editions                                |
| `--dp-ok`        | `#15703c`                      | `#5fd08a`                      | "Solved", "Correct", exact (text and glyph only)                               |
| `--dp-miss`      | `#b4231b`                      | `#ff8a7a`                      | "Not solved", "Wrong", off by two or more (text and glyph only)                |
| `--dp-near`      | `#7a5200`                      | `#e8b84e`                      | off by one, a hint (text only, never a fill)                                   |
| `--dp-focus`     | `= --dp-ink`                   | `= --dp-ink`                   | the focus ring of anything whose outline lands on ground, paper or well        |

Colour-vision retints (text and glyph only, like the defaults):

| Mode                     | `--dp-ok` Day / Night | `--dp-miss` Day / Night |
| ------------------------ | --------------------- | ----------------------- |
| deuteranopia, protanopia | `#0a5ea6` / `#6cb8f0` | `#b03c00` / `#ff9a5c`   |
| tritanopia               | `#12682f` / `#5fd08a` | `#b80015` / `#ff8a8a`   |

The plates (`--dp-plate-<id>`), in `DESK_MODES` order. They replace the `accent` values in
`lib/daily-puzzles/desk-modes.ts` as the product's identity colours (the `accent` field is then unused by the UI and is
deleted in chunk 2 with its last reader, the aurora):

| Plate        | Day       | Night     | Hue        |
| ------------ | --------- | --------- | ---------- |
| `lights-out` | `#f4b13a` | `#e5a12c` | amber      |
| `alibi`      | `#ff7b5f` | `#f2694c` | coral      |
| `spectrum`   | `#b7a0ff` | `#a68cff` | lilac      |
| `outcast`    | `#4fd3ae` | `#3fc39f` | mint       |
| `chainlink`  | `#6dbdf3` | `#5aafea` | sky        |
| `impostor`   | `#c9e157` | `#b9d348` | chartreuse |
| `globeset`   | `#f594d4` | `#ea80c8` | rose       |

GlobeSet keeps its own card and dot tokens (`--globeset-card-face`, `--globeset-dot-*` and their colour-vision sets in
`app/globals/tokens-themes.css`); the card face stays light in both editions.

### 3.4 Contrast

Text pairs need 4.5:1 and boundaries 3:1. Every pair below passes; the script reports no failure.

**Text on the four grounds** (Day / Night):

| Text    | on ground     | on paper      | on well       | on wash       |
| ------- | ------------- | ------------- | ------------- | ------------- |
| `ink`   | 16.05 / 16.36 | 17.64 / 15.13 | 14.13 / 13.38 | 15.31 / 12.07 |
| `ink-2` | 8.44 / 9.68   | 9.28 / 8.96   | 7.43 / 7.92   | 8.05 / 7.14   |
| `ink-3` | 5.29 / 6.34   | 5.82 / 5.87   | 4.66 / 5.19   | 5.05 / 4.68   |
| `ok`    | 5.35 / 9.92   | 5.88 / 9.18   | 4.71 / 8.11   | 5.11 / 7.32   |
| `miss`  | 5.72 / 8.36   | 6.29 / 7.73   | 5.03 / 6.84   | 5.45 / 6.17   |
| `near`  | 6.02 / 10.39  | 6.62 / 9.62   | 5.30 / 8.50   | 5.75 / 7.67   |

**Colour-vision retints** (on ground, paper, well; Day then Night):

| Mode and token                 | Day              | Night            |
| ------------------------------ | ---------------- | ---------------- |
| deuteranopia/protanopia `ok`   | 5.78, 6.35, 5.09 | 8.89, 8.23, 7.27 |
| deuteranopia/protanopia `miss` | 5.23, 5.75, 4.61 | 9.14, 8.46, 7.48 |
| tritanopia `ok`                | 6.00, 6.60, 5.28 | 9.92, 9.18, 8.11 |
| tritanopia `miss`              | 5.99, 6.59, 5.28 | 8.44, 7.81, 6.90 |

**On a plate** (the printed scope, 3.2: every text, line, glyph, keyline and focus ring is `--dp-on-plate`; Day /
Night): lights-out 9.83 / 8.31, alibi 7.24 / 6.06, spectrum 8.33 / 6.86, outcast 9.89 / 8.36, chainlink 8.98 / 7.69,
impostor 12.64 / 10.95, globeset 8.84 / 7.39. The same numbers hold for plate text on an on-plate fill (an inversion on
a plate). On the plate's hover wash (on-plate at 14% over the plate) on-plate text is 4.76 (alibi, Night) to 9.53
(impostor, Day). The colour-vision modes do not reach a plate: `ok` and `miss` are on-plate inside the scope, so the
ratios are the same in every mode. For the record, without the scope the edition tokens on a plate measured: Night ink
1.44 to 2.60, ink-2 1.12 to 1.54, ink-3 1.01 to 1.79, `ok`, `miss` and `near` 1.03 to 1.65; Day ink-3 2.39 to 4.17,
ink-2 3.81 to 6.65, `ok`, `miss` and `near` 2.42 to 4.74. Those are the failures the scope exists to remove.

**Paper text on an ink fill** (the primary button, the selected tab, a chosen tile, the active day): at rest 17.64 /
15.13, hover 11.73 / 17.72, pressed 20.09 / 11.74 (the hover and press are the edition's own rule, 3.2). The kit's paper
text on an `ok` or `miss` fill (`--site-success-fg` on `--site-success`) is the same pair as that colour's text on
paper: 5.88 / 9.18 and 6.29 / 7.73.

**Boundaries** (Day / Night):

| Boundary                   | on ground     | on paper      | on well       |
| -------------------------- | ------------- | ------------- | ------------- |
| `edge` (controls)          | 3.46 / 4.23   | 3.81 / 3.91   | 3.05 / 3.46   |
| `keyline` (plates, sheets) | 16.05 / 4.23  | 17.64 / 3.91  | 14.13 / 3.46  |
| ink fill                   | 16.05 / 16.36 | 17.64 / 15.13 | 14.13 / 13.38 |
| focus ring (`--dp-focus`)  | 16.05 / 16.36 | 17.64 / 15.13 | 14.13 / 13.38 |

**For information, not text.** A plate ink against the Day ground is 1.27 (impostor) to 2.22 (alibi), so in Day every
plate, colour-bar patch, lit lamp and chart bar carries the ink keyline, which is the boundary (16.05). At Night a plate
against the ground is 6.29 to 11.37 and stands on its own; the keyline is kept for one shape in both editions.
Decorative only: paper on ground 1.10 / 1.08 (the keyline carries the edge), the rule on paper 1.34 / 1.56.

GlobeSet: the existing dot colours on the card face are 1.75 (yellow) to 4.05 (purple), under 3:1 for four of six, so
chunk 5 gives every dot a 1 px ring in `--globeset-dot-ink` (`#17181c`, about 17:1 on the face). The card face on the
Day ground is 1.07, so every card carries the keyline.

`components/daily-puzzles/__tests__/scheme-contrast.test.ts` (chunk 1) reads `tokens.css`, composites the translucent
tokens and asserts every pair above with `contrastRatio` from `lib/appearance/contrast`, so a later edit of a value
cannot slip under the floor. For the printed scope it resolves, for each of the seven plates in Day and Night and in
each colour-vision mode, every text token (`--dp-ink`, `-2`, `-3`, `--dp-ok`, `--dp-miss`, `--dp-near`, `--site-text`,
`--site-text-muted`, the four `-fg` tokens against their fills) and every boundary token (`--dp-keyline`, `--dp-edge`,
`--site-border`, `--site-accent`, the focus ring) as the scope declares them, and fails on anything under 4.5:1 for text
or 3:1 for a boundary. It is the product's accessibility contract, so it meets the suite's scope.

### 3.5 State, never by colour alone

| State                                      | Shape, glyph and word                                                                                                                                                                                                                                                                                                                                 |
| ------------------------------------------ | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Plate to do                                | paper band, hollow circle glyph, "To do"                                                                                                                                                                                                                                                                                                              |
| Plate solved                               | band printed solid, filled circle glyph, "Solved" stamp and the score                                                                                                                                                                                                                                                                                 |
| Plate not solved (gave up, DNF)            | paper band, halftone left at half coverage, cross glyph, "Not solved" in `miss`                                                                                                                                                                                                                                                                       |
| Colour-bar progress                        | patches in `DESK_MODES` order, so position names the puzzle: printed is a solid keylined patch; empty is a hollow keylined paper patch crossed by one diagonal stroke in `ink-3` (5.82 / 5.87 on paper); at 1280 the numerals 1 to 7 sit under the patches in `dp-t-label`; plus "3 of 7 solved" in text and `role=progressbar` with `aria-valuetext` |
| Selected tab, chosen tile, active day      | inversion (ink fill, paper text) plus a check glyph on tiles, `aria-selected` / `aria-pressed` / `aria-current`                                                                                                                                                                                                                                       |
| Correct / wrong (Alibi, Impostor, Outcast) | check or cross glyph, the word, and `ok` / `miss` ink; wrong items keep full opacity (no fade to 50%)                                                                                                                                                                                                                                                 |
| Spectrum placement                         | "Exact", "Off by 1", "Off by 2 or more" as words, with the glyphs check, tilde and cross                                                                                                                                                                                                                                                              |
| Outcast round tracker                      | five squares: check, cross, or a centred dot for rounds to come, each with sr text "Round 2, correct"                                                                                                                                                                                                                                                 |
| Lights Out lamp                            | lit: plate fill, keyline and a filled centre dot; off: hollow edge outline; `aria-pressed` and the label "Light 3, on"                                                                                                                                                                                                                                |
| Lights Out hint                            | a dashed 2 px ring inset 6 px inside the cell and a `Lightbulb` glyph in its inline-start corner, in `--dp-ink` (on-plate on a lit cell), and "Hint" in the cell's name; the solid ring at 2 px outside is focus only                                                                                                                                 |
| Stats skyline                              | seven fixed slots per day, bottom to top in `DESK_MODES` order, so position names the puzzle: a solved slot is a keylined block in its ink, an unsolved slot is left empty; a 1 px base tick marks every day; at 1280 the numerals 1 to 7 label the slots at the inline start; the scrub readout names the solved puzzles                             |
| Calendar cell                              | seven ticks in `DESK_MODES` order: solved is a full-height keylined tick in its ink, unsolved a 2 px stub in `ink-3`; sr text "9 December, 3 of 7 solved"                                                                                                                                                                                             |
| Your standings row                         | wash fill, a 3 px ink bar at the inline start, "(you)" after the name, and weight 700                                                                                                                                                                                                                                                                 |
| Validation error (Chainlink)               | `miss` text with a cross glyph, a 2 px `miss` ring, `role=alert`                                                                                                                                                                                                                                                                                      |

### 3.6 Radii, depth and materials

| Token                 | Value                                                                                                                                                                                                                                                                                                            |
| --------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `--dp-radius-plate`   | `2px` (plates, sheets, tiles, lamps, colour-bar patches)                                                                                                                                                                                                                                                         |
| `--dp-radius-control` | `6px` (buttons, fields, tabs, through `--site-control-radius`)                                                                                                                                                                                                                                                   |
| `--dp-radius-chip`    | `999px` (the status chips on wide plates)                                                                                                                                                                                                                                                                        |
| `--dp-keyline-w`      | `1.5px`                                                                                                                                                                                                                                                                                                          |
| `--dp-dir`            | `1`; `-1` under `:dir(rtl)` (shadow offsets mirror)                                                                                                                                                                                                                                                              |
| `--dp-shadow-sheet`   | Day `0 1px 0 rgb(21 20 15 / 0.06), 0 18px 40px -24px rgb(21 20 15 / 0.28)`; Night `none` (depth comes from paper over ground and the keyline)                                                                                                                                                                    |
| `--dp-shadow-lift`    | `calc(4px * var(--dp-dir)) 4px 0 0 var(--dp-plate)`: a hard offset in the plate's ink, like a misregistered second pass; declared on `[data-plate]` (3.2)                                                                                                                                                        |
| `--dp-shadow-press`   | `calc(1px * var(--dp-dir)) 1px 0 0 var(--dp-plate)`; declared on `[data-plate]`                                                                                                                                                                                                                                  |
| `--dp-dot`            | registered `@property` (`<length>`, not inherited, initial `1.1px`): the halftone dot radius. Not inherited, so every rule that changes it targets the `.dp-halftone` element itself, for example `.dp-plate:is(:hover, :focus-visible) .dp-halftone { --dp-dot: 1.6px }`, with the transition on `.dp-halftone` |

**Materials.** Flat ink on paper. The halftone is a
`radial-gradient(circle, var(--dp-plate) var(--dp-dot), transparent calc(var(--dp-dot) + 0.5px))` on a 6 px grid; at 4.3
px the dots cover the cell and the swatch reads solid. Halftone appears only in a decorative swatch, never under text.
No glass, no blur, no glow, no gradients other than the halftone. The hub aurora (three `blur-3xl` blobs) is deleted.

---

## 4. Type

### 4.1 Families: three a reader sees

| Face                           | Job                                                                                                                                                                                                                           |
| ------------------------------ | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| **Sofia Sans Extra Condensed** | display and data: the masthead (900 beside 250), numerals, plate names, puzzle titles, figures, stamps, section heads, and the labels, header rows, timers, ranks and counts (`dp-t-label`, `dp-t-data`) with tabular figures |
| **Fraunces**                   | print: the puzzle's printed matter (Alibi's crime report and statements, Impostor's facts, Spectrum's axis and fun fact, Chainlink's words, Outcast's explanations, result descriptions)                                      |
| **The site body face**         | `var(--site-font-body)` (DM Sans by default, or the reader's main face): body copy, controls (the kit) and small text (`t-body`, `dp-t-small`)                                                                                |

Three families on every daily page, counted as design.md section 3 counts them: by what the reader sees, not only by
what the type ratchet parses. The ratchet leaves `var()` families other than `--font-*` to review, so it would count two
here; this section is that review. No mono face appears:

- Sofia's tabular figures hold a column: with `font-variant-numeric: tabular-nums`, "1111" and "0000" both measured
  184.0 px at 100 px (132.4 and 159.2 without), so timers, ranks and the countdown do not jitter.
- The product's own small text uses `dp-t-small` (body face) instead of `t-meta`.
- `--site-font-mono` is re-pointed to `var(--site-font-body)` inside `.dp-edition` and `.dp-portal` (3.2), so the mono
  the kit and the embedded tabs reach (`t-meta`, `font-mono`, which `@theme inline` binds to `--site-font-mono`, the
  `BarChart` axis, `Skeleton`) renders in the body face. The Mutator and Connections panels on the hub are other units'
  components; inside the edition they follow the same re-point.

No widths: neither face uses `font-stretch` or `wdth`. Georgia goes with `desk-newsprint.css` in chunk 1.

**Scripts the faces do not cover.** Sofia covers Latin, Cyrillic and Greek; Fraunces covers Latin and Vietnamese only.

- `:is(:lang(ar), :lang(zh), :lang(ja), :lang(hi))`: every display, data and print class (`dp-t-mast` to `dp-t-data`)
  uses `var(--site-font-body)`, drops `text-transform` and letter spacing, and takes a line height of at least 1.1 (1.2
  for `dp-t-print` and `dp-t-print-lg`, which keep theirs if larger); sizes and weights stay. Tall CJK and Devanagari
  glyphs at the masthead's 0.82 would collide across lines. The design never depends on the condensed silhouette for
  meaning.
- `:lang(ru)`: the display classes stay in Sofia (it has Cyrillic). The print classes keep `Fraunces` first and Russian
  text falls through to `Fraunces Fallback`, a local serif (Times New Roman, Liberation Serif, Tinos) sized by the
  metric overrides in 4.2. That is a decision, not an accident: Russian printed matter stays serif and metric-matched to
  any Latin words beside it, and no Cyrillic serif is vendored (a fourth family for one language).
- Chunk 2 shoots the hub at 390 in zh and ru, beside the Arabic shots.

### 4.2 Loading

- **Packages.** Both are already vendored: `@fontsource-variable/sofia-sans-extra-condensed` 5.3.1 (`wght.css`; Latin
  40,520 B, Latin-ext 18,128 B, Cyrillic 25,256 B, Greek 15,304 B, Cyrillic-ext 3,428 B) and
  `@fontsource-variable/fraunces` 5.3.0 (`opsz.css`, upright only; Latin 67,304 B). Licences read in each package:
  "Copyright 2019 The Sofia Sans Project Authors (https://github.com/lettersoup/Sofia-Sans)" and "Copyright 2020 The
  Fraunces Project Authors (github.com/undercasetype/Fraunces)", both SIL OFL 1.1. Nothing new is vendored.
- **CSS files.** Two new groups in `scripts/gen-self-hosted-fonts.ts` (one fallback per group):

  ```ts
  {
    out: 'app/fonts/daily-display.css',
    usedBy: 'app/routes/daily.tsx (Sofia Sans Extra Condensed: the masthead, numerals, plate names and figures of every Daily Puzzles route; the Latin file is preloaded)',
    sources: [{ pkg: '@fontsource-variable/sofia-sans-extra-condensed', css: ['wght.css'], family: 'Sofia Sans Extra Condensed', display: 'swap' }],
    fallback: {
      family: 'Sofia Sans Extra Condensed Fallback',
      local: ['Arial', 'Helvetica Neue', 'Helvetica', 'Liberation Sans', 'Roboto'],
      sizeAdjust: '61.35%',
      ascent: '146.71%',
      descent: '48.90%',
      lineGap: '0.00%',
    },
  },
  {
    out: 'app/fonts/daily-print.css',
    usedBy: 'app/routes/daily.tsx (Fraunces, optical sizes: the printed matter of each puzzle; not preloaded)',
    sources: [{ pkg: '@fontsource-variable/fraunces', css: ['opsz.css'], family: 'Fraunces', display: 'swap' }],
    fallback: {
      family: 'Fraunces Fallback',
      local: ['Times New Roman', 'Times', 'Liberation Serif', 'Tinos'],
      sizeAdjust: '127.59%',
      ascent: '76.65%',
      descent: '19.99%',
      lineGap: '0.00%',
    },
  },
  ```

  The stylesheets are reached through the product's entry, `components/daily-puzzles/daily.css`, which `@import`s both
  generated files before its own, and is linked from the layout's `head()` (`daily.css?url`), so the `@font-face` rules
  are declared before first paint.

  The Sofia Cyrillic-ext file is 3,428 B, under Vite's default 4 KB inline limit, and `vite.config.ts` turns woff2
  inlining off only in the client environment. Commit a57c35ac records a tiny subset inlined by the SSR build, after
  which the sheet's hash 404ed. RMH Homes ships the same subset through `?url` without trouble, but chunk 1 checks it
  (10): in a production build the `daily.css` href that the SSR HTML links answers 200 and every font URL in it
  resolves. If it does not, the Sofia source gains `omit: ['-cyrillic-ext-']` (the generator's existing option) and
  4.1's Cyrillic note covers the loss, or the ssr environment gets the same woff2 `assetsInlineLimit` and the commit
  says why.

- **font-display.** `swap` for both (design.md section 3).
- **Metric fallbacks.** Measured on 2026-12-09 from the Latin files. Sofia Sans Extra Condensed: upem 1000, ascent 900,
  descent -300, line gap 0, average x-width 270.68 against Liberation Sans (the metric clone of Arial), giving the
  numbers above. Fraunces: upem 2000, ascent 1956, descent -510, average x-width 1020.20 at the default instance against
  Liberation Serif. Fraunces' optical size changes advance widths, so chunk 1 adds `sofia-sans-extra-condensed` and
  `fraunces` entries to `REAL_FONTS` in `scripts/gen-font-metrics.ts` (Fraunces with the serif `local()` list and the
  advance measured at `opsz` 18, the print size), re-runs it, and uses the re-measured Fraunces numbers if they differ.
- **Preload.** The layout preloads the Sofia Sans Extra Condensed Latin file only (40,520 B):
  `import sofiaLatin from '@/app/fonts/vendor/@fontsource-variable/sofia-sans-extra-condensed/files/sofia-sans-extra-condensed-latin-wght-normal.woff2?url'`
  and `fontPreloads: [sofiaLatin]` (`preloadFont` from `lib/fonts/self-hosted.ts`). Fraunces is not preloaded: it is
  below the head on every page and swaps in.
- **CREDITS.** `app/fonts/CREDITS.md` gains a section "Daily Puzzles (Seven Inks, `/daily`)" with two rows in the
  existing table shape: Sofia Sans Extra Condensed (`@fontsource-variable/sofia-sans-extra-condensed`, 5.3.1, OFL-1.1,
  The Sofia Sans Project Authors, `LICENSE` beside the files; display face of every `/daily` route; subsets by
  `unicode-range`, Latin preloaded; taken 2026-12-09; already vendored for RMH Homes) and Fraunces
  (`@fontsource-variable/fraunces`, 5.3.0, OFL-1.1, The Fraunces Project Authors; print face, upright `opsz` only, not
  preloaded; taken 2026-12-09; already vendored for Adaptive Intelligence).

### 4.3 Scale

Classes in `components/daily-puzzles/styles/type.css`. Sizes at 390 and 1280 px are the clamp's results.

| Class             | Face, weight       | Size                                       | 390 / 1280 | Line, tracking, case     | Use                                                        |
| ----------------- | ------------------ | ------------------------------------------ | ---------- | ------------------------ | ---------------------------------------------------------- |
| `dp-t-mast`       | Sofia 900          | `clamp(3.5rem, 1.2rem + 9vw, 8.5rem)`      | 56 / 134   | 0.82, -0.01em, uppercase | "Daily Puzzles"                                            |
| `dp-t-mast-light` | Sofia 250          | same                                       | 56 / 134   | same                     | the edition number beside it                               |
| `dp-t-giant`      | Sofia 900, tabular | `clamp(7rem, 3rem + 16vw, 13rem)`          | 112 / 208  | 0.8, -0.01em             | the streak on the stats page                               |
| `dp-t-numeral`    | Sofia 900, tabular | `clamp(3.5rem, 2.5rem + 4.5vw, 7.5rem)`    | 58 / 98    | 0.8                      | a plate's number, a puzzle head's number                   |
| `dp-t-title`      | Sofia 800          | `clamp(2.5rem, 1.8rem + 3vw, 4.5rem)`      | 41 / 67    | 0.9, -0.01em, uppercase  | a puzzle page's h1, a result's outcome                     |
| `dp-t-plate`      | Sofia 800          | `clamp(1.75rem, 1.35rem + 1.6vw, 2.75rem)` | 28 / 42    | 0.92, 0.01em, uppercase  | a plate's name on the hub                                  |
| `dp-t-figure`     | Sofia 700, tabular | `clamp(2rem, 1.6rem + 1.5vw, 3rem)`        | 32 / 45    | 1                        | figures (moves, points, time, streak in strips)            |
| `dp-t-head`       | Sofia 700          | `1.5rem`                                   | 24 / 24    | 1.05, 0.01em, uppercase  | section heads (Standings, Past editions, By puzzle)        |
| `dp-t-stamp`      | Sofia 800          | `1.125rem`                                 | 18 / 18    | 1, 0.06em, uppercase     | the stamps                                                 |
| `dp-t-print-lg`   | Fraunces 500       | `clamp(1.375rem, 1.1rem + 1vw, 1.875rem)`  | 22 / 30    | 1.25                     | a statement, a fact, a chain word, the crime report's lede |
| `dp-t-print`      | Fraunces 400       | `clamp(1.0625rem, 1rem + 0.3vw, 1.25rem)`  | 17 / 20    | 1.5, measure 60ch        | explanations, result descriptions, the fun fact            |
| `dp-t-label`      | Sofia 600          | `0.8125rem`                                | 13 / 13    | 1.3, 0.08em, uppercase   | header rows, figure labels, "No. 253"                      |
| `dp-t-data`       | Sofia 600, tabular | `1rem`                                     | 16 / 16    | 1.3, 0.01em              | timers, ranks, values in rows, the countdown               |
| `dp-t-small`      | body 400           | `0.8125rem`                                | 13 / 13    | 1.4                      | descriptions, footnotes, notes beside a control            |
| `t-body`          | body (site)        | 14                                         |            |                          | body copy, controls                                        |

Fraunces sets `font-optical-sizing: auto`, so its optical size follows the size. Numbers inside mixed-direction text sit
in `<bdi>`. `dp-t-label` and `dp-t-data` are a step up from the mono sizes they replace (12 and 14) because the
condensed face is narrower: the meta row's longest label, "NEXT EDITION IN 07:12:44", measures 121 px at 13 px.

---

## 5. Layout

All screens sit in `.app-page.dp-edition` (the layout) and scroll the document. Widths: `PuzzlePage` keeps `md`
(`max-w-2xl`, 672 px) and `lg` (`max-w-5xl`, 1024 px) and gains `xl` (`max-w-6xl`, 1152 px) for the hub and the stats
page. Gutters: `px-4` (16 px) under 768 px, `px-6` (24 px) above. Every edge-pinned control adds `var(--safe-*)`.
Nothing new is fixed or sticky. Layout uses logical properties throughout (`ps-*`, `pe-*`, `ms-*`, `me-*`, `start-*`,
`end-*`, `text-start`, `border-s`); the physical classes the map lists (`text-left`, `mr-2`, `ml-2`, `pl-3`, `pr-12`,
`right-1`, `left-1.5`, `left-1/2`, `text-right`) all go. Every arrow carries `rtl:-scale-x-100`; every progress fill
grows from the inline start (`origin-left rtl:origin-right`). Kit controls keep the kit's sizes: 44 px under
`(pointer: coarse)` and 36 px (`icon-sm`, `default`) on a fine pointer, which clears WCAG 2.5.8's 24 px; that includes
the GlobeSet ledger's Clear. The product's own targets (plates, tiles, lamps, the Lights Out cells at 48 px and up) are
at least 44 by 44 px on every pointer.

### 5.1 The edition bar and switch (every screen)

- **Hub.** A 44 px row at the top: Quit (`IconButton`, `X`, label "Quit", `useQuitGame`) at the inline start; Statistics
  (`IconButton`, `BarChart3`, link to `/daily/stats`) and the edition switch at the inline end.
- **Puzzle pages and stats.** `EditionBar`: a ghost `Button` link "Today's edition" with `ArrowLeft` (mirrored) at the
  inline start, "No. 253" in `dp-t-label` in the middle at 768 px and up, and the edition switch at the inline end.
- **The edition switch.** `IconButton` with `Moon` in Day (label "Night edition") and `Sun` in Night (label "Day
  edition"). It calls `setStyle` inside `flushSync` and paints the ground from `appRouteGround` in the same synchronous
  update (3.1). With motion on, that update runs inside `runViewTransition` with a circle wipe from the button (6.5).

### 5.2 Hub, `/daily` (`DailyPuzzlesHub`, `app/routes/daily/index.tsx`)

Order, top to bottom: edition bar; masthead; meta row; section tabs; then, on the Puzzles tab, the colour bar row, the
plates header, the plates, the day figures and the footer.

- **Masthead.** One h1: "Daily Puzzles" in `dp-t-mast` (900), then the edition number "No. 253" in `dp-t-mast-light`
  (250) in the same line when it fits and wrapping under it when it does not (flex-wrap, gap 0.25em). At 390 the title
  takes the first line (about 265 px) and the number the second; at 1280 both sit on one line (about 660 + 280 px).
  Letters are split into spans for the arrival (6.3), with the whole title in an sr-only copy and the spans
  `aria-hidden`.
- **Meta row.** `dp-t-label`, `ink-3`: the date (`Intl.DateTimeFormat` with `weekday`, `day`, `month`, `year`), a middle
  dot, and "Next edition in 07:12:44" (seconds updated each second while visible; `HH:MM` updated each minute under
  Still). One line at 1280, two at 390. The existing `formatToParts` call is kept or removed, never doubled
  (`locale-format-ratchet`).
- **Section tabs.** The shared `Tabs` (Puzzles, Mutator, Connections, mirrored to `?tab=`) under the meta row, full
  width at 390, `w-max` at 1280. The masthead is the page's h1 on every tab; the Mutator and Connections sections'
  headings become h2 and start-aligned like the rest.
- **Colour bar row (Puzzles tab).** `ColourBar`: seven patches in `DESK_MODES` order, `1fr` each, 12 px tall at 390 and
  16 px at 1280, gap 4 px, radius 2 px, keylined. A printed patch is solid plate ink; an empty patch is hollow paper
  crossed by one diagonal stroke in `ink-3` (3.5), so printed and empty differ in shape, not only in fill. At 1280 the
  numerals 1 to 7 sit under the patches in `dp-t-label`, `ink-3`. After it, "3 of 7 solved" in `dp-t-data`, and "Share
  today" (`Button` variant default, `Share2` icon). At 390 the bar takes the full width with the count and the button on
  the line below; at 1280 the bar takes `1fr` and the two sit after it in one row. `role=progressbar`,
  `aria-valuemin=0`, `aria-valuemax=7`, `aria-valuenow`, `aria-valuetext` "3 of 7 solved".
- **Plates header.** "Today's seven" in `dp-t-label` at the inline start, the filter `Tabs` size sm (All 7, To do N,
  Done N) at the inline end; stacked at 390.
- **Plates.** Each plate is a link (`PlateLink`) to its puzzle; keys 1 to 7 still open them. Its accessible name is
  "{{name}}, {{status}}". Its accessible description is wired with `aria-describedby` to three id'd elements inside it,
  in every layout and pointer mode: an sr-only copy of the full description (the visible one is `aria-hidden`, since it
  may be truncated or hidden), the score when there is one, and the friends line when it is rendered.
  `FollowingSummaryLine` is rendered only when at least one friend has finished. A plate is drawn as two layers in one
  grid cell: the paper layer, which holds the content and the semantics, and, for a solved plate, the printed layer over
  it (`aria-hidden`, `pointer-events: none`, `data-printed`): the same content in on-plate ink on the plate ink, opened
  by the print (6.6) or shown whole when it has already printed.
  - **Under 768 px: bands.** One column, gap 8 px. A band is a grid of three columns, `[numeral 3.5rem] [1fr] [5.5rem]`,
    at least 112 px tall, padding 12 px. Column 1: the numeral (`dp-t-numeral`). Column 2: the header row in
    `dp-t-label` ("No. 3" and the status glyph and word), a hairline 9 px below it, the name (`dp-t-plate`), the
    description (`dp-t-small`, one line, truncated; the full text is the sr-only copy), and, when present, the friends
    line. Column 3: the swatch (to do: halftone at proof coverage; not solved: half coverage), or for a solved plate the
    stamp "Solved" and the score figure. A solved band is printed: its printed layer covers the band in plate ink with
    `on-plate` text. `PlateMark` (24 px) sits after the name.
  - **768 to 1099 px: two columns of bands**, the seventh band spanning both.
  - **1100 px and up: seven vertical plates** in one row, `flex: 1 1 0`, gap 8 px, padding 12 px, at least 440 px tall
    (all seven stretch to the tallest). The row is 1104 px at 1280 (1052 px at 1100), so a plate is about 151 px (143
    px) at rest and about 129 px (122 px) while a neighbour is widened. Top to bottom: the header row, `PlateMark` (40
    px), the name (two lines for "Lights Out"), the description, then the swatch taking the height left (at least 96
    px), and the action word ("Play" or "View") with an arrow at the foot.
    - **The name fits the narrowest plate.** The plates row is a size container (`container-type: inline-size`), and in
      this layout `dp-t-plate` is `font-size: min(<its clamp>, calc((100cqi - 48px) / 30.34 - 7.3px))`: the name box of
      a plate squeezed by a widened neighbour, `(row - 6 x 8) / 8.2 - 2 x 12 - 2 x 1.5`, divided by 3.7 em, the widest
      English name (CHAINLINK, measured 3.53 em at 800 with 0.01 em tracking) plus 5%. That is 27.5 px at 1280 and 25.8
      px at 1100, against which SPECTRUM measures 95.7 px and CHAINLINK 97.0 px in a 101.8 px box. The size depends on
      the row, not the plate, so no name resizes while a neighbour widens. Multi-word names wrap between words. Chunk 2
      measures every plate name, in English and in each shipped locale, at 1100 and 1280 with each plate widened in
      turn, and fails on any name whose `scrollWidth` exceeds its box; a locale that fails gets a `:lang()` size step in
      `type.css` from that measurement.
    - **The description.** With motion on and a fine pointer, it is hidden at rest and shown when the plate widens:
      hovering or focusing a plate widens it to `flex-grow: 2.2` (about 283 px) and fades the description in (6.4).
      Under `(pointer: coarse)` and under Still the plates keep equal widths and never widen, and every plate shows its
      description in place and in full (`dp-t-small`); the swatch gives up the height it needs. Nothing is lost on the
      still path.
  - **Filtering** removes plates with the undeal and closes the gap (framer `layout`, 6.4). Empty filters show an
    `EmptyState` with the new words (7.2).
  - **Pending** (`DailyHubPending`): seven keylined paper bands or plates with `Skeleton` lines and no swatch.
- **Day figures.** `FigureStrip` under the plates: Solved today, Points today, Day streak, All-time solves. Each figure
  is a `dp-t-figure` value over a `dp-t-label` label; vertical hairlines (`--dp-rule`) between columns; 2 by 2 at 390
  (with a horizontal rule between rows), one row of four at 1280. Values tick (6.4) and do not count up.
- **Edition complete.** When all seven are solved, the colour bar is full, a stamp "Edition complete" lands across the
  inline end of the masthead (rotated -3 deg, `dp-t-stamp` at twice the size, keylined paper with ink text), and the
  line under the bar becomes the completion line (7.2). The old banner and emoji go.
- **Footer.** One `dp-t-small` line in `ink-3`, centred, max 40ch.

At 1280 the hub fits the masthead, the colour bar row and the whole row of plates in about 1,080 px; at 390 the page is
about 1,650 px (seven 112 px bands), down from about 2,200 px.

### 5.3 The puzzle frame (`PuzzleShell`, every puzzle page)

- **`PuzzlePage`** sets `data-plate` on its root from `usePlateFromPath()` (`/daily/<id>`), so everything on a puzzle
  page reads its ink as `--dp-plate` (3.2). On the hub and the stats page there is no plate and nothing reads one.
- **`EditionBar`** (5.1).
- **`PlateHead`**, which `PuzzleHeader` renders. It finds its plate from the route (`usePlateFromPath()`), so no game
  has to pass it. A keylined block, radius 2 px, padding 16 px at 390 and 24 px at 1280, carrying
  `view-transition-name: dp-plate` while a transition runs. Inside, a grid `[numeral] [1fr] [mark]`: the numeral, then
  the h1 (`dp-t-title`) with the meta line (`dp-t-label`) under it (date, "No. 253", and for a past date "Past puzzle"),
  then `PlateMark` (48 px). Like a hub plate it is two layers in one grid cell: the paper layer (the h1 and everything a
  reader or a screen reader reads) and the printed layer over it (`aria-hidden`, `data-printed`, the same content in
  on-plate ink on the plate ink). Unsolved: the paper layer alone, with a halftone strip 24 px wide along the inline
  end. Solved: the printed layer covers the block, opened by the print (6.6) or whole when it has already printed. Not
  solved: paper, half coverage strip, the cross glyph and "Not solved" in the meta line.
- **`Rubric`** (`PuzzleNotice` restyled): the goal or status line under the head. A 4 px bar in the plate ink at the
  inline start (with the keyline in Day), the label "Goal" in `dp-t-label`, the text in `t-body`. Tones map to the glyph
  and word, not to a tinted box.
- **The sheet.** Each board sits on paper (`Paper`), keylined, radius 2 px, Day sheet shadow.
- **The result print** (`PuzzleResultCard` restyled): paper sheet with a printed band at the top (plate ink, 56 px,
  `data-printed`) carrying the stamp "Solved" or, on a miss, a paper band with the stamp "Not solved" in `miss` ink with
  the cross glyph; the outcome title in `dp-t-title` (for example "Case closed"); the description in `dp-t-print`; the
  figures as a `FigureStrip`; then the share row: `CopyButton` "Share result", the link "Today's edition",
  `ModeStreakNote` and `PuzzleReportEntry`. `PuzzlePlayedElsewhere` keeps its words ("Played on another device") in the
  same print.
- **Footnote.** `dp-t-small`, `ink-3`, max 40ch, centred.
- **Columns.** Under 1100 px, one `md` column in reading order: head, rubric, sheet, result, standings, past editions.
  At 1100 px and up the page frame is `lg` with a grid `[640px] [1fr]` (gap 32 px): the head spans both columns; the
  rubric, sheet and result sit in the first; the standings and past editions in the second (about 352 px). Nothing in
  the second column is sticky.
- **Loading** (`PuzzleLoading`): the edition bar, an unprinted `PlateHead` with the puzzle's name, and a keylined paper
  `Skeleton` 400 px tall. It stays in `arrival-coverage.test.ts`.

### 5.4 Lights Out (`LightsOutGame`, `LightsGrid`, `FewestMovesToday`)

- `LightsGrid` gains `variant?: 'site' | 'lamp'`. The default `'site'` keeps BoardMaker and BoardPlay exactly as they
  are. `'lamp'` (Daily only) draws cells with the product's classes (`dp-lamp`, `dp-lamp--lit`) from `edition.css`, not
  Tailwind utilities, so nothing reaches the site sheet: lit is the plate ink (`data-printed`, 3.2), keylined, with a
  filled centre dot (6 px); off is paper with a 1.5 px edge outline and no dot. Cells are at least 48 px at 390 (5 by 5:
  5 x 56 + 4 x 6 = 304 px) and 64 px at 1280, gap 6 px, radius 2 px. A cell's focus ring is the global one, 2 px solid
  at 2 px outside, in `--dp-focus` on a lit cell (`[data-printed]:focus-visible`), so it lands on the sheet in the
  ground's ink. The hint is drawn as something else: a dashed 2 px ring inset 6 px inside the cell (an `::after` inset 6
  px with a 2 px dashed border, so it never competes with the cell's own focus outline) and a 12 px `Lightbulb` glyph in
  the cell's inline-start corner, both in `--dp-ink`, which is on-plate on a lit cell (17.64 / 15.13 on an off cell,
  9.83 / 8.31 on a lit one), and "Hint" in the cell's name. The Sparkles glyph goes. A focused cell and a hinted cell,
  or one cell both focused and hinted, are always told apart.
- The board sits on a keylined sheet, padding 20 px, centred; when the run has ended the cells are disabled and the
  sheet carries the result stamp at its inline-end corner.
- Controls in one row under the board: Hint (`Lightbulb`), Undo (`Undo2`) and Restart (`RotateCcw`) as `Button` variant
  default with icon and word; "Give up" appears after three hints as a ghost `Button`. On the daily board Undo and
  Restart are absent and the rubric says why (7.4). The links to Make a board and Members' boards become ghost `Button`
  links in the footer row.
- Moves, Best and Hints x/3 sit in a `FigureStrip` above the board.
- Its own past-puzzles list is deleted; it uses `PastPuzzlesSection` like the others. That section reads
  `getCompletedDates('lights-out')` from the generic store, while Lights Out records its solves in its own `loadSave`
  store and writes the generic one only when it syncs today's server result. So the game writes the generic store too:
  `saveResult('lights-out', dateKey, …)` (the existing function in `lib/daily-puzzles/persistence.ts`, unchanged) on
  every local solve and give-up, today's and past dates', with `score` the moves and `resultJson` carrying moves, `dnf`,
  `hintUsed`, `optimalMoves` and the shape label; and once on mount it backfills the last 14 days from `loadSave` into
  the generic store where a solved save has no generic entry. It passes `renderScore` to show the moves, the shape and
  the performance tier. No store key or shape changes. A test in chunk 4 solves a past date locally (signed out) and
  finds it in `PastPuzzlesSection`.

### 5.5 Alibi (`AlibiGame`)

- **Rules phase.** The three rules as a numbered list (`dp-t-data` numerals, `t-body` text), the points table as rows on
  rules, then "Start" (`Button` primary, full width at 390, `w-max` at 1280) with the note "The timer starts when you
  press Start" in `dp-t-small`.
- **Reading phase.** The timer and "Guesses 2" in a `FigureStrip` row. The crime report is printed matter: a paper sheet
  with a coral (plate) bar at the inline start, the label "Crime report" in `dp-t-label`, the text in `dp-t-print-lg`.
  The four suspects are `Tile`s in one column at 390 and two at 1280: a 40 px mark (the suspect's initial in a keylined
  circle, replacing the emoji avatar), the name in `dp-t-head`, the statement in `dp-t-print` inside `<q>`. All four
  look equal before any guess. A cleared suspect: a check glyph and "Cleared" in `ok`. The guilty one: inversion and a
  "Guilty" stamp.
- **Result.** "Case closed" or "Cold case"; "The contradiction" as a section with the explanation in `dp-t-print` and
  the two quotes as `<blockquote>` with a 3 px `near` and `miss` bar at the inline start and the words "Claim" and
  "Contradiction".

### 5.6 Spectrum (`SpectrumGame`)

- The axis label is the rubric. The list is the kit `SortableList` (drag, plus up and down `IconButton`s at the kit's
  sizes), beside a graduated rail at the inline start: a 4 px plate-ink bar with tick marks per item and the scale's two
  end words in `dp-t-label`. The end words come from the puzzle's own `label`, never fixed: every one of the 41 sets in
  `lib/daily-puzzles/spectrum.ts` reads `<axis>: <low> → <high>` ("lowest → highest" in 10, "fewest → most" in 7,
  "smallest → largest" in 6, then "slowest → fastest", "newest → oldest", "cheapest → most expensive" and others). A
  helper, `components/daily-puzzles/spectrum-scale.ts` (`spectrumScale(label)`), splits on the last colon and the arrow
  into `{ axis, low, high }` and falls back to the whole label with no end words when either is missing; a unit test
  runs it over every set. The words are puzzle content, in the bank's language, like the items. On the vertical rail the
  low word sits at the block start (the first rank) and the high word at the block end. Items are `Tile`-styled rows:
  the rank in `dp-t-data`, the item in `dp-t-print-lg`. "Lock in" is the primary button.
- **Reveal.** Rows slide onto a measured value axis (a horizontal scale at 1280, vertical at 390; log when the values
  span more than 100x), 500 ms struck, 90 ms apart. On the horizontal axis the low word is at the inline start and the
  high word at the inline end, so the axis mirrors in Arabic. Each row shows "Exact", "Off by 1" or "Off by 2 or more"
  with its glyph and colour, and "Actual #2, ~118M".
- **Result.** Accuracy as "4 of 10" in `dp-t-figure`, the points, the share squares (the share text keeps its emoji, the
  UI draws plain squares with glyphs), then the fun fact in `dp-t-print`.

### 5.7 Outcast (`OutcastGame`)

- The round header: "Round 1 of 5" in `dp-t-head`, the difficulty as a `dp-t-label` chip, and the round tracker (five 16
  px squares: check, cross or a centred dot; sr text per round) at the inline end.
- Items are `Tile`s in a two-column grid at 390 and four columns at 1280 (min 96 px tall), each with the item's emoji as
  content (it is the puzzle, not chrome) and the label. After the reveal: your pick gets the cross or check glyph and
  "Your pick"; the outcast gets inversion and the label "Outcast" with an arrow icon (mirrored); the others stay at full
  opacity with the `ink-2` label.
- The explanation in `dp-t-print`: the verdict line, the shared trait and the red herring as two labelled rows. "Next
  round" (with `ArrowRight`, mirrored) or "See results".
- Rounds undeal and deal (6.4).

### 5.8 Chainlink (`ChainlinkGame`)

- The chain is a vertical ladder of rungs: the start word as a printed chip (plate ink, `dp-t-print-lg`), then a kit
  `Input` per middle link, then the end word as a printed chip. Rungs are joined by an SVG connector at the inline start
  (a 2 px plate-ink line with a node per rung) that is written in when a link is added (6.4).
- The meta line ("4 words, par 5, worth 120 pts") in `dp-t-data` under the ladder.
- Buttons in one row at 390: "Add link" (default), "Submit chain" (primary), "Give up" (ghost). Enter keeps its three
  roles.
- The validation error stays inline under its field (`role=alert`), now with the cross glyph.
- The meta line under the head says "Past puzzle" on a past date (the old subtitle always said "Daily puzzle").

### 5.9 Impostor (`ImpostorGame`)

- The topic is the rubric ("Soccer. Five facts, two are lies."); the topic emoji goes (it is chrome).
- The five facts are `Tile`s: a `dp-t-data` number, the fact in `dp-t-print-lg`. A chosen fact is an inversion with a
  check glyph and `aria-pressed`. "Lock in guess" is the primary button, disabled until two are chosen, with "Choose 2"
  in `dp-t-small` beside it.
- Feedback ("One impostor left.") is a rubric line, its words in keys (7.4).
- **Result.** Each fact gets a stamp, "False" (miss ink on paper with a cross) or "True" (ok, check), landing 90 ms
  apart.
- **Played elsewhere.** Impostor gains the `PuzzlePlayedElsewhere` state the other five have.

### 5.10 GlobeSet (`components/daily-puzzles/globeset/`)

- **Toolbar.** The `Tabs` Daily and Race at the inline start; then `IconButton` toggles with `aria-pressed`: Flat board
  (`LayoutGrid`), Walk around it (`Move3d`), View in your room (`ScanEye`), Distinct shapes (`Shapes`), How to play
  (`CircleHelp`). One row at 1280; at 390 the tabs take the first row and the five toggles the second: 5 x 44 + 4 x 8 =
  252 px on a coarse pointer, 5 x 36 + 4 x 8 = 212 px on a fine one, inside the 358 px column either way.
- **HUD.** Time, Cards left and Sets as a `FigureStrip`; Hint and "Show solution" (new key, 7.5: "Solve it for me" is
  four words, over the three-word button budget) as buttons; the progress as a `ColourBar`-style single bar in the rose
  plate filling from the inline start.
- **Globe.** In a container that is direction-independent (`dir="ltr"` on the stage box only, the labels outside it
  following the page), so no card is clipped in Arabic. Far-side cards dim to the `ink-3` keyline and 60% face, not to
  invisibility. Cards keep their face and dots; every dot gains the 1 px ring, every card the keyline.
- **Ledger.** "Odd colours" heading in `dp-t-label`; each odd colour as a row with its dot (ringed) and its name;
  "Clear" as a ghost `Button` at the kit's size (44 px on a coarse pointer).
- **Flat board.** Two columns at 390, four at 1280, cards inset from the viewport edge by the gutter.
- **Results.** "Cleared" or "Solved out" print (5.3) with the share grid drawn as plain squares labelled with their card
  count, the colour legend (3 to 7+ cards), and the two `FigureStrip`s.
- **Race.** Room rows as `ListRow`; the lobby keeps the copy-invite control from `useLobbyLink`; connecting is the word
  "Connecting" with the kit spinner (the word alone under Still); offline and errors use `EmptyState`.
- **Rules dialog.** The kit `Dialog` with `container` set to the edition root; sections with `dp-t-head` heads and
  `dp-t-print` text.

### 5.11 Stats, `/daily/stats` (`DailyStats`, `StatsCalendar`)

The almanac. `PuzzlePage width="xl"`.

- **Head.** h1 "Statistics" in `dp-t-title`. Then the current streak as `dp-t-giant` with "Current streak" in
  `dp-t-label`, and Longest streak and Days played as `dp-t-figure` columns beside it at 1280 (under it at 390).
- **Skyline.** One column per day since the first day played (`days` in `DailyStats`). Each column has seven fixed 6 px
  slots, bottom to top in `DESK_MODES` order, 1 px apart: a slot whose puzzle was solved that day is a keylined block in
  that plate's ink; an unsolved slot is left empty, so a block's height in the column, not its hue, says which puzzle it
  is. Every day has a 1 px base tick, so a day with nothing still has a mark. At 1280 the numerals 1 to 7 label the
  slots at the skyline's inline start in `dp-t-label`. The latest 120 days at 1280 (about 8 px a column), 45 at 390.
  Columns run from the oldest at the inline start to the latest at the inline end, so the skyline mirrors in Arabic.
  Under it the kit `Slider` scrubs one day per step: arrows a day, Page Up and Page Down a week (`pageStep={7}`), Home
  and End the ends, mirrored in RTL (`dir` from the page). Its `aria-valuetext` names the day, the count and the solved
  puzzles, "3 of 7 solved, Wed 9 Dec. Alibi, Outcast and GlobeSet." (`getAriaValueText`, the names joined by
  `Intl.ListFormat` for the page's language). The visible readout shows the same: the day and the count in `dp-t-data`,
  then the solved puzzles' names, each after its `PlateMark`. The scrubbed day is marked by inversion of its column's
  base tick and four corner ticks around it; the figures for that day (solved, points) change in place with no tween.
  The Slider extension is the kit's (5.13).
- **Calendar.** The month table stays a `<table>`: each cell (44 px) shows the day number and seven ticks in
  `DESK_MODES` order: a solved puzzle's tick is full height, keylined, in its ink; an unsolved one is a 2 px stub in
  `ink-3`. Shape and position carry the state, with sr text "9 December, 3 of 7 solved"; today is an inversion; the mode
  `Select` filters the ticks to one plate. Previous and next month are `IconButton`s with mirrored chevrons.
- **By puzzle.** One section per mode, headed by its `PlateMark` and name in `dp-t-head` on a 4 px plate bar: a
  `FigureStrip` (played, solved, best, average) and the `BarChart` with `--chart-ink` its plate and `--chart-edge` the
  keyline. Score buckets become 25 points wide (7.3, 10). Two columns of sections at 1280, one at 390.
- **States.** Loading (skeletons in the same shapes), error (`EmptyState` with "Try again"), guest (`EmptyState` with
  Sign in), empty (`EmptyState` with a link to today's edition).

### 5.12 Standings, past editions, following, reports

- **Standings** (`DailyPuzzleLeaderboard`, still mounted where it is so the score submission runs): a keylined paper
  sheet; head "Standings" in `dp-t-head` with the ranking rule in `dp-t-small` ("Highest score first", "Fewest moves
  first", "Fastest time first"); `BoardTabs` (Everyone, Friends); rows on rules, each
  `[rank dp-t-data] [name] [value dp-t-data]`, the first place at weight 800; your row as in 3.5; DNF as the word; a
  hinted run with the `Lightbulb` glyph and its label. Signed out: a rubric line with Sign in. On arrival the rows grow
  in (6.4).
- **Past editions** (`PastPuzzlesSection`): the toggle becomes a `dp-t-head` heading with a ghost `Button` "Show" or
  "Hide" (`aria-expanded`); the list is a log of `ListRow`s: the date in `dp-t-data`, the plate's status glyph and word,
  the score or "Play". Rows deal in 33 ms apart.
- **Following** (`FollowingBoard`, `FollowingSummaryLine`): rows in the same grammar; every pinned string and attribute
  stays (`following-board.test.tsx`).
- **Report** (`PuzzleReportEntry`, `ReportPuzzleDialog`): the ghost entry "Report a problem"; the dialog uses the kit
  `Radio` rows (replacing the hand-rolled inputs) and `Textarea`; at 640 px and up it is the kit `Dialog` with
  `container` the edition root; under 640 px it is the kit `Sheet` with the `dp-portal` class.
- **Portals.** Every portalled surface opened from the edition wears it: `Dialog` through its existing `container` prop
  (the root from `useEditionRoot()`); `Sheet`, `ConfirmDialog` (through `useConfirm`) and the `Select` list through the
  `dp-portal` class on their content. Chunk 1 adds a `contentClassName` (or `container`) pass-through to whichever of
  those three cannot take one today, and names the kit extension in its commit. Toasts stay the site toaster's.

### 5.13 Parts and kit additions

Product parts, in `components/daily-puzzles/edition/` (chunk 1): `EditionRoot` (the layout's root: `.dp-edition`, the
root-element context `useEditionRoot()`, the nested `MotionConfig`), `useStill`, `EditionBar`, `EditionSwitch`, `Paper`,
`Plate`, `PlateLink`, `PlateMark` (seven 24-unit SVG marks drawn for this product: a plus of five squares, two quotation
marks crossed by a stroke, five rising bars, three circles and one square, two linked rings, five lines with two struck,
a circle with a meridian and a dot), `PlateHead`, `Halftone`, `Stamp`, `StatusMark`, `ColourBar`, `FigureStrip`,
`Rubric`, `SplitLetters`, `TypeOn`, `usePlateFromPath`, `plates.ts` (ids, order and token names) and `printed.ts` (6.6).

Kit additions:

- `components/ui/tile.tsx`, `Tile`: a choice tile. A `<button>` with `data-slot="tile"`, `pressed` mapping to
  `aria-pressed`, at least 44 px tall, `text-start`, keyline and radius from tokens (`--site-border`, `--site-radius-sm`
  by default), pressed as an inversion, and a `lift` prop that enables the card-stock hover. Used by Alibi, Outcast and
  Impostor; any feature may use it. (A tile is one control in a set of choices; `ListRow` is a row in a list and
  `Button` an action, so neither fits.)
- `components/ui/bar-chart.tsx`: bars read `--chart-edge` (default `transparent`) as a 1 px inset keyline (chunk 3).
- `components/ui/slider.tsx` (chunk 3), three opt-in props, so every existing caller is unchanged:
  `getAriaValueText?: (value: number) => string` (sets `aria-valuetext` on each thumb; today the thumb sets only
  `aria-valuemin`, `aria-valuemax` and `aria-valuenow`), `pageStep?: number` (Page Up and Page Down, default `step * 10`
  as now; the scrubber passes 7) and `dir?: 'ltr' | 'rtl'` (default `'ltr'`; under `'rtl'` the range and thumb are
  placed with `inset-inline-start` instead of physical `left`, and ArrowLeft and ArrowRight swap, as `choiceKeyTarget`
  does in `choice-group.tsx`). Unit tests in `components/ui/__tests__/slider.test.tsx` cover the three. Making `rtl` the
  default for every slider in Arabic is a follow-up for the kit, not this redesign.
- The portal pass-through in 5.12 (chunk 1).

Each kit extension is named in its chunk's commit message.

---

## 6. Motion

Motion leads (design.md section 1). Every token below comes from a measured reference (section 2); none is typed inline
in a component.

### 6.1 Tokens

Two homes with the same names and values: `components/daily-puzzles/styles/motion.css` (custom properties on
`.dp-edition`, for CSS) and `components/daily-puzzles/motion.ts` (`DP_MS`, `DP_EASE`, `DP_STAGGER` and the framer
transitions in `DP_MOTION`, for components). A comment in each names the other.

| Token                 | Value                                                             | From                                           | Used for                                              |
| --------------------- | ----------------------------------------------------------------- | ---------------------------------------------- | ----------------------------------------------------- |
| `--dp-ease`           | `cubic-bezier(.2,.8,.2,1)`                                        | Andy Reff `--ease` (226 of 248 transitions)    | colour, small moves, sheets                           |
| `--dp-ease-struck`    | `cubic-bezier(.16,1,.3,1)`                                        | Andy Reff `--struck`, Table Tales, Weiss       | impacts and long settles: stamp, print, lift, arrival |
| `--dp-ease-dealt`     | `cubic-bezier(.2,.85,.25,1.12)`                                   | Andy Reff `--dealt`                            | things put down: deal                                 |
| `--dp-ease-undeal`    | `cubic-bezier(.6,0,.9,.3)`                                        | Andy Reff undeal                               | things taken away                                     |
| `--dp-ease-hover`     | `cubic-bezier(0,0,.2,1)`                                          | Weiss (172 transitions)                        | hover colour and underline                            |
| `--dp-ease-write`     | `cubic-bezier(.4,0,.3,1)`                                         | Andy Reff write                                | strokes drawn                                         |
| `--dp-tick`           | `120ms`                                                           | Andy Reff tick                                 | a changed figure, a press                             |
| `--dp-fast`           | `180ms`                                                           | Andy Reff `--fast`, Table Tales                | colour, description fade, row hover                   |
| `--dp-stamp`          | `260ms`                                                           | Andy Reff stamp                                | the stamp                                             |
| `--dp-stamp-2`        | `200ms` after `140ms`                                             | Andy Reff stamp-in                             | the stamp's second mark (score)                       |
| `--dp-grow`           | `300ms`                                                           | Andy Reff leaderboard grow                     | standings rows                                        |
| `--dp-deal`           | `340ms`                                                           | Andy Reff deal                                 | plates and rounds dealt                               |
| `--dp-slow`           | `420ms`                                                           | Andy Reff `--slow`                             | the plate-to-page view transition, sheets             |
| `--dp-turn`           | `500ms` on `--dp-ease-struck`                                     | Weiss (500 ms the commonest hover length)      | Spectrum's rows onto the axis                         |
| `--dp-wipe`           | `520ms`                                                           | between Andy Reff's 420 and Weiss's 500 to 700 | the edition switch                                    |
| `--dp-lift`           | `640ms`                                                           | Table Tales (25 transitions)                   | hover lift, plate widening, the print's dot gain      |
| `--dp-arrive`         | `800ms`                                                           | Weiss arrival, Table Tales letters (850)       | masthead letters, bands arriving                      |
| `--dp-stagger-letter` | `33ms`                                                            | Table Tales letters (33 to 38)                 | masthead letters                                      |
| `--dp-stagger-strip`  | `45ms`                                                            | Table Tales colour strips                      | plates dealt, colour-bar patches, past rows           |
| `--dp-stagger-block`  | `100ms`                                                           | Weiss blocks                                   | sections arriving                                     |
| `--dp-cascade-cap`    | `600ms`                                                           | ours                                           | no stagger chain runs longer than this                |
| type-on               | `steps(6)` over 160 ms, then `steps(20)` over 320 ms after 260 ms | Andy Reff type-on                              | the meta row                                          |

Nothing the reader drags is tweened: the Spectrum drag and the GlobeSet globe keep their springs (`lib/motion.ts`
`SPRING`, `APPLE_SPRING`), and the stats scrubber moves with no tween at all (Degrees).

### 6.2 Keyframes (fourteen, each with its reason)

Declared in `styles/motion.css` by chunk 1, inside `html:not([data-jelly-motion='still'])` where they are applied. They
are not added to `SANCTIONED` in `lib/__tests__/keyframes-sanctioned.test.ts`: that gate scans `siteAppCssFiles()`, and
`owned()` in `lib/__tests__/css-tiers.ts` skips every directory in `FULLSCREEN_TIER_DIRS` that is not in
`APP_TIER_DIRS`. `daily-puzzles` is full-screen and not app tier (it stays so, section 9), so its keyframes are never
scanned, and an entry for them would fail the gate's "the list stays honest" case. Instead `motion.css` opens with a
comment listing the fourteen names and the reason for each, the table below, which review holds:

| Name          | What it does                                                                |
| ------------- | --------------------------------------------------------------------------- |
| `dp-rise`     | a masthead letter rises 0.6em and fades in (arrival)                        |
| `dp-type-on`  | the meta row opens by `clip-path: inset()` in steps                         |
| `dp-deal`     | a plate or round is put down: from 24 px and rotate(3deg) to rest           |
| `dp-undeal`   | a plate or round is taken away: to 5% and rotate(-2.5deg), fading           |
| `dp-stamp`    | the stamp lands: scale 1.9 to 1, rotate -9 to -3 deg, opacity full at 22%   |
| `dp-stamp-2`  | the stamp's second mark: scale 1.5 to 1                                     |
| `dp-dot-gain` | the halftone's `--dp-dot` grows to full coverage (the print)                |
| `dp-flood`    | the printed band's clip opens from the swatch across the band (the print)   |
| `dp-ripple`   | a Lights Out press: the cell and its neighbours flash scale .94 to 1        |
| `dp-beat`     | the dashed hint ring beats twice (scale 1 to 0.9), then holds               |
| `dp-draw`     | a skyline column or a rule grows from its base (`scaleY` / `scaleX` 0 to 1) |
| `dp-write`    | the Chainlink connector is written (`stroke-dashoffset` 1 to 0)             |
| `dp-grow`     | a standings row grows in from scale .22                                     |
| `dp-wipe`     | the edition switch's new view opens as a circle from the switch             |

Hover lifts, widening, presses and colour are transitions, not keyframes.

### 6.3 Arrival

- **Hub, the pull** (the first paint of a day's edition, once per session; `sessionStorage` flag): the masthead letters
  rise 33 ms apart over 800 ms struck (13 letters: the last starts at 396 ms); the edition number rises as one word 100
  ms after the last letter; the meta row types on; the colour bar's patches draw in 45 ms apart (285 ms each); the
  plates are dealt 45 ms apart (340 ms dealt), starting 200 ms after the first letter; the figures strip and footer fade
  in at 100 ms. Total under 1.2 s, and the plates are interactive from the first paint (the animations never gate
  input). Letters are split only for text in Latin, Cyrillic or Greek script (`SplitLetters` tests the string with a
  Unicode script class); any other script (Arabic, Chinese, Hindi, Japanese) rises as whole words, so joining and
  shaping are never broken. Later visits in the same session arrive with the plates dealt only.
- **Puzzle page**: the head arrives through the view transition (6.5) or, on a direct load, rises 24 px over 800 ms
  struck; the rubric and sheet follow at 100 ms steps. Choice tiles are dealt 45 ms apart (cap 600 ms).
- **Stats**: the giant number rises; the skyline columns draw from their base 4 ms apart, capped so the whole skyline
  takes 600 ms; the sections arrive 100 ms apart.
- **Standings**: rows grow in from scale .22 over 300 ms, 33 ms apart. Past editions rows deal 33 ms apart.

### 6.4 Pointer and keyboard

- **Plates (hub).** Hover or focus-visible: the band lifts 3 px and turns -0.4 deg over 640 ms struck and takes the lift
  shadow in its ink; the swatch dots grow from 1.1 to 1.6 px in 180 ms
  (`.dp-plate:is(:hover, :focus-visible) .dp-halftone { --dp-dot: 1.6px }`, the transition on `.dp-halftone`, since
  `--dp-dot` does not inherit); the arrow moves 6 px toward the inline end. At 1100 px and up on a fine pointer, with
  motion on, the plate also widens (`flex-grow` 1 to 2.2, 640 ms struck) and its description fades in after 180 ms; the
  names do not resize (5.2). Press: scale .985 for 120 ms and the press shadow.
- **Tiles.** Hover: translateY(-3%) rotate(-1.2deg) (mirrored in RTL) over 640 ms struck, with the lift shadow. Press:
  scale .985, 120 ms. Chosen: the inversion swaps in 180 ms.
- **Buttons and rows.** Colour on `--dp-ease-hover` 180 ms; a log row's date slides 10 px toward the inline end in 180
  ms.
- **Figures.** A changed value ticks: 2 px down to rest in 120 ms. No count-up animation (`AnimatedCount` goes from the
  hub).
- **Lights Out.** A press flashes the pressed cell at 0 ms and its neighbours at 40 ms (`dp-ripple`, 180 ms struck); the
  lit state itself changes with no tween, so the board is always readable. The dashed hint ring (5.4) beats twice (2 x
  420 ms) and then holds until the next move; the 2.5 s timer that cleared it goes.
- **Spectrum.** Dragging is the kit's spring; the arrow buttons move a row with the same layout animation; the reveal
  slides rows onto the axis 90 ms apart.
- **Outcast.** A round leaves with the undeal (200 ms) and the next is dealt (340 ms); the outcast's inversion lands
  with a stamp.
- **Chainlink.** Adding a link writes the connector to the new rung (200 ms write) and the new input is dealt.
- **Impostor.** At the result the stamps land 90 ms apart.
- **Filters on the hub.** Removed plates undeal; the rest close up with framer `layout` on `DP_MOTION.deal`.
- **Keyboard.** Every hover treatment is also a `:focus-visible` treatment. Keys 1 to 7 on the hub open a plate through
  the same view transition as a click.

### 6.5 How one view becomes the next

- **Plate to page.** `PlateLink` (a TanStack `Link`) on click, when `!motionStill()` and `document.startViewTransition`
  exists: sets `view-transition-name: dp-plate` on the clicked plate and `html.dp-vt` for the transition's lifetime,
  then calls
  `runViewTransition(() => router.navigate({ to }), { preload: () => router.preloadRoute({ to }), onSettled })` (the
  update returns the navigation promise), and clears the name and the class when settled. The puzzle's `PlateHead`
  carries the same name, so the plate grows into the head. `::view-transition-group(dp-plate)` runs 420 ms struck. The
  site turns the root cross-fade off globally
  (`::view-transition-old(root), ::view-transition-new(root) { animation: none }` in `components-reveal.css`), so
  `motion.css` adds `html.dp-vt::view-transition-old(root)` (fade out in 100 ms) and
  `html.dp-vt::view-transition-new(root)` (fade in over 280 ms after 140 ms), with `mix-blend-mode: normal` on both. The
  `preload` races the route's lazy chunk and loader against `runViewTransition`'s 160 ms budget, so a cold puzzle route
  navigates plain instead of freezing, and the 180 ms skip budget stays a safety net. `runViewTransition` refuses
  WebKit, so Safari gets the plain navigation; it also reads only `prefersReducedMotion()`, so the Still check stays at
  the call site. The "Today's edition" link runs the reverse (head to plate) the same way. Under Still, on Safari, or
  with no view transitions, it is a plain navigation.
- **Edition switch.** With motion on: `runViewTransition(update)` where `update` applies the change synchronously
  (`flushSync(() => setStyle(next))`, then `paintDocumentGround` from `appRouteGround(pathname, next)`, 3.1), so the new
  snapshot is the new edition; with a void update the snapshot is taken at once, before the `useEffect` in `Providers`
  writes `data-app-dark`, and the circle would wipe the old edition into itself. `html.dp-wipe` is set for the
  transition's lifetime with `--dp-wipe-x` and `--dp-wipe-y` at the switch's centre;
  `html.dp-wipe::view-transition-new(root)` runs `dp-wipe` (a `clip-path: circle()` from 0 to the far corner) over 520
  ms struck and the old view holds. Both root images get `mix-blend-mode: normal`
  (`html.dp-wipe::view-transition-old(root), html.dp-wipe::view-transition-new(root)`): with the global
  `animation: none` they would otherwise keep the default `plus-lighter` blend, and inside the circle two full-opacity
  images would add up and wash out. Under Still, or on Safari, the style changes in place.
- **Tabs and results.** The hub's section tabs cross-fade their panels in 180 ms; a puzzle's play view gives way to its
  result with the result print rising 24 px over 420 ms, then the print (6.6).
- **Past editions.** Opening a past date navigates with the plate-to-page transition; no page turn (Andy Reff's flip was
  considered and dropped: it hides content for half its length).

### 6.6 Signature: the print

The print is the product's one memorable move. It plays once per plate per day, in two places:

1. **On the puzzle page, at the result.** The `PlateHead`'s halftone strip gains (`dp-dot-gain`, 640 ms struck) while
   `dp-flood` opens the clip of the head's printed layer (5.3) from the strip across the block in the same 640 ms
   (`clip-path: inset()` from the inline end, mirrored in RTL). The printed layer is a second copy of the head's
   content, `aria-hidden`, in on-plate ink on the plate ink, stacked over the paper layer in the same grid cell. Every
   glyph is therefore drawn over its own ground in every frame: on-plate over the flooded part, ink over the paper not
   yet reached. There is no colour switch. Then the result print's stamp lands (`dp-stamp`, 260 ms) and its second mark
   (the score) 140 ms later.
2. **On the hub, the first time you return.** `printed.ts` keeps `{ date, ids }` in `localStorage` key
   `rmh-daily-printed` (through `readJson` and `writeJson` from `lib/core/persist`). On mount, any plate that is solved
   but not in `ids` prints (the same two-layer flood on the plate, 140 ms apart if several), then its id is written. The
   matching colour-bar patch prints with it. When the seventh prints, the "Edition complete" stamp lands 200 ms later
   and, only when `!useStill()`, `useCelebration` fires once with the seven plate inks (read from the computed
   `--dp-plate-*` values). The gate is at the call site because `useCelebration` checks only `prefersReducedMotion()`,
   which always returns false.

A plate printed on another device prints once here too, which is right: the reader is seeing it printed for the first
time on this screen.

### 6.7 The still path (Globe motion: Still)

- `useStill()` (in `edition/`) reads `useThemeStore((s) => s.jellyMotion === 'still')`; imperative code reads
  `motionStill()` from `lib/appearance/prefs.ts`. No code reads `prefers-reduced-motion` (components/CLAUDE.md).
- `EditionRoot` wraps the product in `<MotionConfig reducedMotion={still ? 'always' : 'never'}>`, and every framer
  transition in the product comes from `useDpMotion()`, which returns `{ duration: 0 }` for each token under Still, so
  opacity and colour do not fade either.
- Every keyframe is applied only under `html:not([data-jelly-motion='still'])`; hover lifts, widening and presses are
  declared there too. Under Still the hover answer is the colour change alone (180 ms is a colour change, not motion,
  and is kept).
- What the reader sees under Still: the hub arrives whole; plates are printed or unprinted with no gain; the stamp is
  simply there; the view transitions are plain navigations; the edition switch changes in place; the countdown shows
  `HH:MM` and updates once a minute; the hint ring is steady; the skyline is drawn; Spectrum's rows sit on the axis; at
  1100 px and up the plates keep equal widths and show their descriptions in full (5.2); no confetti (the call is gated
  by `useStill()`, 6.6); the GlobeSet globe does not coast (a drag moves it and it stops when released); the race
  "Connecting" shows the word with no spinner. `printed.ts` still records each plate, so turning Still off later does
  not replay old prints.
- The dead `reduced` branches in the hub and in GlobeSet (`useReducedMotion()` always returns false) are replaced by
  `useStill()`.

### 6.8 Loops and when they stop

Nothing moves at rest. The countdown is a 1 s timer that only rewrites text, stopped while the tab is hidden
(`visibilitychange`) and replaced by a minute timer under Still. The GlobeSet globe keeps its wake-on-demand
requestAnimationFrame loop (drag, coast and gyro only; asleep at rest; stopped when hidden) and its entry in
`raf-loop-allowlist.test.ts`; under Still it never coasts. The XR loop runs only inside an XR session. The kit spinner
runs only while connecting. No new requestAnimationFrame loop is added: the print and every arrival are CSS.

### 6.9 Cost and dependencies

- No new dependency. framer-motion and canvas-confetti (through `useCelebration`) are already in use.
- Bytes: the Sofia Latin file, 40,520 B, preloaded; Fraunces Latin, 67,304 B, on demand with `swap`; `daily.css` and its
  imports, estimated under 14 KB raw. The aurora and `AnimatedCount` leave the hub. Chunk 1 and chunk 2 measure the
  route's JS and CSS with `scripts/check-bundle-budget.ts` and write the numbers in their pull requests.
- Frame time: the masthead letters, deals, stamps, lifts and ripples are transform and opacity only (composited). The
  print animates a registered custom property and a `clip-path` over the printed layer, so it repaints one band, both of
  its layers, for 640 ms (about 44,000 px at 390, about 66,000 px for a vertical plate at 1280). The printed layer
  doubles the DOM of a solved plate (a few dozen nodes for seven plates). The plate widening re-lays out seven flex
  items for 640 ms (the names keep their size, 5.2, so no text reflows); chunk 2 records it in the Performance panel at
  4x CPU slowdown and, if a frame's layout passes 4 ms, replaces the widening with a transform on the description panel.
  The edition wipe holds two view-transition snapshots of the page for 520 ms; the plate-to-page transition holds them
  for 420 ms.
- Long tasks: none added; the stats skyline renders at most 120 columns of seven segments as plain elements.

---

## 7. Words

design.md section 6 binds every string. Budgets: a button three words at most, a heading eight, a label four, a toast or
empty state two short sentences, an error two sentences. No em dashes, no exclamation marks, no mid-sentence colons, no
emoji in the chrome (the share text keeps its emoji: it is the reader's content). "Midnight Eastern" replaces "midnight
EST" (the edition turns over at midnight in New York, which is EDT half the year).

**Namespaces.** Existing keys whose wording does not change stay where they are, so their translations keep working (the
strings pinned by `following-board.test.tsx`, `mode-labels.test.ts` and `color-labels.test.ts` among them). New keys go
into new namespaces so parallel chunks never edit the same catalog: `daily-edition` (chunk 1), `daily-hub` (chunk 2),
`daily-board` (chunk 3), `daily-play` (chunk 4) and `daily-globeset` (chunk 5). Chunk 1 registers all five in
`NAMESPACES` in `lib/i18n/config.ts` (sorted) and creates the four it does not fill as `{}`. Chunk 3 also adds keys to
`daily-stats` and `puzzle-reports`, which it already owns. A component reading two namespaces aliases the second `t`
with a name in `T_FUNCTIONS`, as `i18next.config.ts` explains.

**The extractor is additive.** Each chunk deletes the keys it replaces from `locales/en/*.json` by hand (and checks with
`pnpm i18n:coverage`), runs `pnpm i18n:extract`, then
`WORDS_RATCHET_WRITE=1 pnpm test lib/__tests__/words-ratchet.test.ts`, so the baseline only shrinks. A key in
`c-lights-out` is deleted only when `rg` finds no caller outside the daily files (the Discord activity reads some of
that namespace: `welcome-user`, `spectating` and `race-mode-subtitle` are its own and stay).

### 7.1 Chunk 1, `daily-edition`

| Key                                             | English                    | Replaces                                                       |
| ----------------------------------------------- | -------------------------- | -------------------------------------------------------------- |
| `todays-edition`                                | Today's edition            | `back-to-daily-puzzles` "Back to Daily Puzzles", "All Puzzles" |
| `edition-number`                                | No. {{number}}             | "Puzzle #{{puzzleNumber}}" in subtitles                        |
| `switch-to-night`, `switch-to-day`              | Night edition, Day edition |                                                                |
| `status-todo`, `status-solved`, `status-missed` | To do, Solved, Not solved  |                                                                |
| `plate-name`                                    | {{name}}, {{status}}       |                                                                |
| `past-puzzle`                                   | Past puzzle                |                                                                |
| `goal`                                          | Goal                       |                                                                |
| `share-result`                                  | Share result               | "Share Result"                                                 |
| `edition-complete`                              | Edition complete           |                                                                |
| `loading-puzzle`                                | Loading {{name}}           |                                                                |

### 7.2 Chunk 2, `daily-hub`

| Key                                        | English                                                        | Replaces                                                             |
| ------------------------------------------ | -------------------------------------------------------------- | -------------------------------------------------------------------- |
| `masthead`                                 | Daily Puzzles                                                  | "Today's Puzzles" h1 and the Sparkles eyebrow                        |
| `next-edition`                             | Next edition in {{time}}                                       | "Next drop in {{time}}"                                              |
| `progress`                                 | {{solved}} of {{total}} solved                                 |                                                                      |
| `progress-label`                           | Today's progress                                               |                                                                      |
| `share-today`                              | Share today                                                    | (kept in its old key if the wording matches)                         |
| `todays-seven`                             | Today's seven                                                  |                                                                      |
| `filter-all`, `filter-todo`, `filter-done` | All, To do, Done                                               |                                                                      |
| `play`, `view`                             | Play, View                                                     | (kept in their old keys if the wording matches)                      |
| `empty-done`                               | Nothing solved yet. Pick a puzzle to start.                    | `none-done-yet` (em dash)                                            |
| `empty-todo`                               | Every puzzle is solved. Come back at midnight Eastern.         | `all-done-filter` (exclamation)                                      |
| `complete-line`                            | All seven solved. The next edition prints at midnight Eastern. | `all-cleared` (emoji, em dash, exclamation)                          |
| `footer`                                   | New puzzles at midnight Eastern, the same set for everyone.    | `hub-footer` (em dash)                                               |
| `day-figures`                              | Today in figures                                               | (sr-only heading of the figures strip)                               |
| `copied-today`                             | Copied today's results.                                        | the hub's `copied` toast (exclamation)                               |
| `quit`                                     | Quit                                                           | (label of the hub's Quit `IconButton`, if `useQuitGame` brings none) |
| `statistics`                               | Statistics                                                     | (label of the Statistics `IconButton`)                               |

### 7.3 Chunk 3, `daily-board`, `daily-stats`, `puzzle-reports`

| Key                                     | Namespace        | English                                                     | Replaces                                     |
| --------------------------------------- | ---------------- | ----------------------------------------------------------- | -------------------------------------------- |
| `standings`                             | `daily-board`    | Standings                                                   | "Today's Leaderboard"                        |
| `rank-score`, `rank-moves`, `rank-time` | `daily-board`    | Highest score first, Fewest moves first, Fastest time first | "(highest score)" and the others             |
| `you-suffix`                            | `daily-board`    | (you)                                                       | (the pinned `You` stays in its key)          |
| `first-solve`                           | `daily-board`    | Nobody else has solved it yet.                              | `youre-the-first` (exclamation)              |
| `past-editions`                         | `daily-board`    | Past editions                                               | "Past Puzzles"                               |
| `show`, `hide`                          | `daily-board`    | Show, Hide                                                  |                                              |
| `back-to-today`                         | `daily-board`    | Today's puzzle                                              | "Back to today's puzzle"                     |
| `current-streak`                        | `daily-stats`    | Current streak                                              | (kept in its old key if the wording matches) |
| `skyline`                               | `daily-stats`    | Solved each day                                             |                                              |
| `scrub`                                 | `daily-stats`    | Day                                                         |                                              |
| `scrub-value`                           | `daily-stats`    | {{solved}} of {{total}} solved, {{date}}                    |                                              |
| `scrub-value-names`                     | `daily-stats`    | {{solved}} of {{total}} solved, {{date}}. {{names}}.        | (the solved puzzles, `Intl.ListFormat`)      |
| `calendar-cell`                         | `daily-stats`    | {{date}}, {{solved}} of {{total}} solved                    | count-only cells                             |
| `by-puzzle`                             | `daily-stats`    | By puzzle                                                   |                                              |
| `report-entry`                          | `puzzle-reports` | Report a problem                                            | "Something wrong with this puzzle?"          |

### 7.4 Chunk 4, `daily-play`

| Key                                                            | English                                                                                       | Replaces                                                                                           |
| -------------------------------------------------------------- | --------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------- |
| `case-closed`                                                  | Case closed                                                                                   | `case-closed` (exclamation)                                                                        |
| `cold-case`                                                    | Cold case                                                                                     | "Cold Case"                                                                                        |
| `chain-complete`                                               | Chain complete                                                                                | `chain-complete` (exclamation)                                                                     |
| `chain-broken`                                                 | Chain broken                                                                                  | "Chain Broken"                                                                                     |
| `correct`                                                      | Correct                                                                                       | `correct` (emoji, exclamation)                                                                     |
| `wrong-outcast-was`                                            | Wrong. The outcast was {{name}}.                                                              | `wrong-outcast-was` (emoji, em dash)                                                               |
| `guess-again`                                                  | Guess again.                                                                                  | `guess-again` (em dash)                                                                            |
| `wrong-guess-hint`                                             | Wrong. That suspect is cleared, and you have one guess left.                                  | `wrong-guess-hint` (em dash)                                                                       |
| `tap-to-accuse`                                                | Tap a suspect to accuse them. A wrong guess clears them, and faster solves earn bonus points. | `tap-to-accuse-desc` (em dash)                                                                     |
| `result-perfect`                                               | Perfect. Both found on the first guess.                                                       | `result-perfect` (em dash, exclamation)                                                            |
| `perfect-streak-bonus`                                         | Perfect. Streak bonus +25                                                                     | `perfect-streak-bonus` (exclamation)                                                               |
| `outcast-rounds`                                               | Five rounds. Find the odd one out.                                                            | `outcast-subtitle` (em dash)                                                                       |
| `outcast-label`                                                | Outcast                                                                                       | the literal "← Outcast"                                                                            |
| `round-of`                                                     | Round {{round}} of {{total}}                                                                  |                                                                                                    |
| `round-state-correct`, `round-state-wrong`, `round-state-next` | Round {{round}}, correct; Round {{round}}, wrong; Round {{round}}, to come                    | colour-only dots                                                                                   |
| `actual-rank`                                                  | Actual #{{rank}}, {{value}}                                                                   | `actual-rank` (em dash)                                                                            |
| `place-exact`, `place-off-1`, `place-off-more`                 | Exact, Off by 1, Off by 2 or more                                                             | hardcoded `scoreLabel` English                                                                     |
| `accuracy-of`                                                  | {{correct}} of {{total}}                                                                      | "4/10"                                                                                             |
| `impostor-one-left`                                            | One impostor left.                                                                            | the hardcoded feedback template (each of its literals gets a key like this one)                    |
| `choose-two`                                                   | Choose 2                                                                                      |                                                                                                    |
| `fact-false`, `fact-true`                                      | False, True                                                                                   | "FAKE", "TRUE" badges (kept in their keys if the wording matches)                                  |
| `chain-meta_one`, `chain-meta_other`                           | {{length}} words, par {{par}}, worth {{score}} pt / pts                                       | `chain-length-info_one`, `_other` (mid colons)                                                     |
| `start`, `start-note`                                          | Start; The timer starts when you press Start.                                                 | "Start Puzzle", "Timer starts when you tap this button"                                            |
| `crime-report`, `claim`, `contradiction`, `cleared`, `guilty`  | Crime report, Claim, Contradiction, Cleared, Guilty                                           | (kept in their old keys if the wording matches)                                                    |
| `new-tomorrow`                                                 | A new one prints at midnight Eastern. Everyone gets the same puzzle.                          | `new-case-tomorrow`, `new-chain-tomorrow` (em dash), `c-lights-out:new-puzzle-tomorrow` (em dash)  |
| `lo-no-undos`                                                  | The daily board has no undo or restart. Every move counts.                                    | `c-lights-out:daily-no-undos` (em dash, exclamation)                                               |
| `lo-completed_one`, `lo-completed_other`                       | Completed in {{moves}} move / moves                                                           | `c-lights-out:daily-completed-summary_*` (em dash, emoji)                                          |
| `lo-past-note`                                                 | Past puzzle. Your score stays on this device and is not ranked.                               | `c-lights-out:past-puzzle-note` (em dash)                                                          |
| `lo-all-out`                                                   | All lights out                                                                                | `c-lights-out:all-lights-out` (exclamation)                                                        |
| `lo-personal-best`                                             | Personal best                                                                                 | `c-lights-out:personal-best` (exclamation)                                                         |
| `tier-perfect` … `tier-solved`                                 | Perfect, Excellent, Great, Good, Solved                                                       | `c-lights-out:tier-*` (exclamation), deleted there only if the Discord activity does not read them |
| `light-label`                                                  | Light {{n}}, {{state}}                                                                        | (the cell names gain the state word)                                                               |
| `light-on`, `light-off`, `hint`                                | on, off, Hint                                                                                 |                                                                                                    |

The Lights Out `daily-puzzle-subtitle` (em dash) is replaced by the `PlateHead` meta line and deleted.

### 7.5 Chunk 5, `daily-globeset`

| Key                    | English                                                                                                                                                                                                                                                                                                                                                                             |
| ---------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `show-solution`        | Show solution (replaces `globeset-give-up` "Solve it for me", four words over the button budget)                                                                                                                                                                                                                                                                                    |
| `ledger-odd`           | {{color}}, still unpaired                                                                                                                                                                                                                                                                                                                                                           |
| `cleared-body`         | Deck cleared. {{n}} sets, {{points}} points.                                                                                                                                                                                                                                                                                                                                        |
| `solved-out-body`      | The solver finished the deck. The run stays off the board, and your streak is safe.                                                                                                                                                                                                                                                                                                 |
| `globe-label`          | The globe. Drag to turn it, tap a card to pick it.                                                                                                                                                                                                                                                                                                                                  |
| `race-lede`            | Everyone gets the same deck. First to clear it wins, or race to a set count in a sprint.                                                                                                                                                                                                                                                                                            |
| `race-no-rooms`        | Nobody is waiting. Create a room and share the link.                                                                                                                                                                                                                                                                                                                                |
| `race-waiting-others`  | Finished. Waiting for the rest of the room.                                                                                                                                                                                                                                                                                                                                         |
| `gyro-denied`          | Motion access was declined. Drag to turn the globe.                                                                                                                                                                                                                                                                                                                                 |
| `ar-failed`            | Could not open the room view. The globe is still on the page.                                                                                                                                                                                                                                                                                                                       |
| `room-hint-tilt`       | Turn to look around the globe, and tap a card to pick it. The phone knows which way you point but not where you stand.                                                                                                                                                                                                                                                              |
| `room-unavailable`     | This device would not open its camera. The globe is still on the page.                                                                                                                                                                                                                                                                                                              |
| `rules-what-body`      | A GlobeSet is any group of cards where every colour appears an even number of times (twice, four times or not at all). The board claims a group the moment that is true, so there is nothing to submit and no wrong answer.                                                                                                                                                         |
| `rules-globe-body`     | The seven cards sit on a glass sphere. Drag to spin it and let go to let it coast. Tap a card facing you; cards on the far side are dimmed until you bring them round. The Globe button switches to a flat board and back, with the same deck and run.                                                                                                                              |
| `rules-guarantee-body` | Seven cards combine 127 ways, and there are only 64 colour totals, so two combinations always match. The difference between them is a GlobeSet. A full board is never stuck, and the deck always clears.                                                                                                                                                                            |
| `rules-scoring-body`   | The board ranks time. Your results also show hints and dead ends, which are picks you backed out of that could no longer become a GlobeSet. Dead ends are counted quietly, because showing them live would tell you which cards to try.                                                                                                                                             |
| `rules-gyro-body`      | On a phone or tablet, Walk around it hands the globe to the gyroscope. The globe stops following the screen and sits still in the room. Step around it and its far side comes round. Drag still works, and switching it off leaves the globe where it was.                                                                                                                          |
| `rules-ar-body`        | Where the device allows it, View in your room opens the camera and sets the globe on a real surface. It tracks where you stand, so walking round the back shows you the back. Tap a card to pick it, as on the page.                                                                                                                                                                |
| `rules-ar-devices`     | The version you get depends on the device. Android phones and tablets in Chrome with Google Play Services for AR, and headset browsers, anchor the globe to the room. iPhone and iPad have no WebXR in any browser, so they get the camera version, which turns with you but cannot stay put as you walk. Desktops have no room view. The globe and the flat board work everywhere. |

They replace the `c-daily-puzzles` keys of the same names with the `globeset-` prefix (17 em-dash and 2 mid-colon
entries in the words baseline). The `globeset-color-<id>` keys stay where they are (`color-labels.test.ts`).

---

## 8. Link preview

- `/daily` keeps its title "Daily Puzzles | RMH Studios" and description, its canonical `/daily` and its section card
  (`STATIC_CARDS` `/daily`: "Daily puzzles", "A new set every day.", "One run at each, a shared board, and a streak
  worth keeping."). The videoGame and breadcrumb JSON-LD move from the layout to `app/routes/daily/index.tsx` (built
  with the same `videoGameSchema` and `breadcrumbSchema` calls `gameRouteHead` uses).
- **The duplicate canonical is fixed, and the puzzles become self-canonical.** The layout (`app/routes/daily.tsx`) stops
  calling `gameRouteHead`; its `head()` returns only `links` (the `daily.css` stylesheet and the font preload). Each
  child's head is then the only source of its meta and canonical. Today six puzzle routes emit their own
  `buildCanonical` beside the layout's `/daily`, two canonicals that a crawler honours neither of; after the fix each of
  the seven is canonical to itself. This reverses the decision recorded in the `/daily/globeset` route's comment and in
  `lib/sitemap.ts` (every puzzle classified `duplicate`, an alias of the hub, because its content rotates nightly). The
  reason to reverse it: each puzzle has a stable purpose at a stable address (today's Alibi is always at
  `/daily/alibi`), its own title, description and, with this section, its own card, which is what a self-canonical page
  is. So, in chunk 2: `/daily/globeset` gains `buildCanonical('/daily/globeset')` and its comment is rewritten to say
  the above; the seven `'duplicate'` entries leave `EXCLUDED_ROUTES` in `lib/sitemap.ts`, and the seven paths join
  `STATIC_ROUTES` with `changefreq: 'daily'` beside the hub; `sitemap-coverage.test.ts` and `og-page-coverage.test.ts`
  then hold them as public pages, which the seven cards below satisfy. `/daily/stats` keeps `noindexHead` and no longer
  inherits the game card or the JSON-LD.
- **Seven cards.** `lib/og/static-cards.ts` gains an entry per puzzle, `path: '/daily/<id>'`, `file: 'daily-<id>'`,
  `eyebrow: 'Daily puzzle'`, and no `art`, like the `/daily` card beside them. The game's key art
  (`/images/games/daily_puzzles.webp`) has no provenance record: `public/images/games` is in
  `lib/__tests__/asset-provenance-baseline.json` (183 files without a record), so the cards do not spread it further.
  Recording its source is a follow-up, with the catalog image change below. The words (design.md section 6; titles under
  48 characters, subtitles under 100):

  | Path                | Title      | Subtitle                                                                |
  | ------------------- | ---------- | ----------------------------------------------------------------------- |
  | `/daily/lights-out` | Lights Out | Turn every light off in as few moves as you can. A new board every day. |
  | `/daily/alibi`      | Alibi      | Four suspects, one contradiction. Find who is lying.                    |
  | `/daily/spectrum`   | Spectrum   | Put the day's items in order on one scale.                              |
  | `/daily/outcast`    | Outcast    | Five rounds. Find the one that does not belong.                         |
  | `/daily/chainlink`  | Chainlink  | Link the start word to the end word through words of your own.          |
  | `/daily/impostor`   | Impostor   | Five facts about one topic. Two are lies.                               |
  | `/daily/globeset`   | GlobeSet   | Seven cards on a globe. Clear the deck against the clock.               |

  `lib/og/static-card-index.ts` gains the seven `[path, file]` pairs in the same order (`og-cards.test.ts` checks it).
  The cards are drawn on request by `/api/og/section/$file` in the shared frame, so no image is committed. `buildMeta`
  then resolves each puzzle path to its own card by longest prefix, with no change to the route heads beyond the
  canonical fix.

- The catalog entry (`lib/catalog/games/daily-puzzles.ts`) is not changed, so the catalog-contract snapshot stays. Its
  violet-to-pink gradient no longer matches the edition; changing the gradient and the catalog images to the seven inks
  is a follow-up that needs new images with CREDITS rows and `-u` on the snapshot.

---

## 9. Gates and baselines

| Gate                                                                                                     | Effect of this redesign                                                                                                                                                                                                                                                                                                                                         | Chunk              |
| -------------------------------------------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------ |
| `design-references.test.ts`, `design-references-baseline.json`                                           | `components/daily-puzzles/REFERENCES.md` added (four references, four sites); `"daily"` deleted from the baseline                                                                                                                                                                                                                                               | this spec's commit |
| `type-ratchet.test.ts`                                                                                   | no entry. The ratchet parses two families (Sofia Sans Extra Condensed, Fraunces) and no widths; it leaves `var(--site-font-body)` to review. A reader sees three: Sofia, Fraunces and the site body face, with no mono (4.1: labels and data in Sofia, `--site-font-mono` re-pointed to the body face in the edition). Georgia leaves with `desk-newsprint.css` | 1                  |
| `keyframes-sanctioned.test.ts`                                                                           | unchanged: `daily-puzzles` is full-screen and not in `APP_TIER_DIRS`, so `siteAppCssFiles()` never scans its CSS and an entry would fail "the list stays honest". The fourteen `dp-*` keyframes are listed with their reasons in a comment at the head of `styles/motion.css` (6.2)                                                                             | 1                  |
| `words-ratchet-baseline.json`                                                                            | `c-daily-puzzles` loses its 29 em-dash, 9 exclamation and 5 mid-colon entries and `c-lights-out` its daily ones, as each chunk deletes the replaced keys and re-writes the baseline                                                                                                                                                                             | 1 to 5             |
| `style-tiers.test.ts` (the site-tier `@source not` list)                                                 | `desk-newsprint.css`, `desk-layout.ts` and `desk-store.ts` lines deleted with the files; a line added for each new file or directory                                                                                                                                                                                                                            | 1 to 5             |
| `lib/prepaint/__tests__/steps.test.ts`, `fouc-contract.test.ts`                                          | the `site` ground kind and the `/daily` entry (3.1)                                                                                                                                                                                                                                                                                                             | 1                  |
| `components/daily-puzzles/__tests__/scheme-contrast.test.ts` (new)                                       | every pair in 3.4, and every text and boundary token of the printed scope on all seven plates, Day and Night, in each colour-vision mode                                                                                                                                                                                                                        | 1                  |
| `components/daily-puzzles/__tests__/edition-kit.test.ts` (new)                                           | reads `tokens.css`: the tab-thumb re-point is declared on `[data-slot='liquid-tabs']` under `:is(.dp-edition, .dp-portal)` with ink, paper and ink, and the primary hover and press rules are present (3.2). The chunk 1 shots show the selected tab, section and filter as ink with paper text in Day and Night at 390 and 1280                                | 1                  |
| `components/ui/__tests__/slider.test.tsx`                                                                | `getAriaValueText`, `pageStep` and `dir` (5.13)                                                                                                                                                                                                                                                                                                                 | 3                  |
| `components/daily-puzzles/__tests__/spectrum-scale.test.ts` (new)                                        | `spectrumScale(label)` splits all 41 sets into axis, low and high (5.6)                                                                                                                                                                                                                                                                                         | 4                  |
| `components/daily-puzzles/__tests__/past-puzzles.test.tsx` (new)                                         | a past-date Lights Out solve stored locally appears in `PastPuzzlesSection` (5.4)                                                                                                                                                                                                                                                                               | 4                  |
| `raf-loop-allowlist.test.ts`                                                                             | unchanged (`GlobeSetGlobe.tsx` keeps its row; no new loop)                                                                                                                                                                                                                                                                                                      |                    |
| `arrival-coverage.test.ts`                                                                               | `PuzzleLoading` kept                                                                                                                                                                                                                                                                                                                                            | 1                  |
| `game-viewport-consistency.test.ts`                                                                      | `.app-page` kept as the document; no `aspect-ratio` beside a `max-*` clamp                                                                                                                                                                                                                                                                                      | all                |
| `locale-format-ratchet.test.ts`                                                                          | the hub's `formatToParts` count stays at 1 or goes to 0                                                                                                                                                                                                                                                                                                         | 2                  |
| `played-elsewhere.test.tsx`                                                                              | the absence list follows the new wording ("Case closed", "Cold case", "Chain broken", "Chain complete"); Impostor gains a case                                                                                                                                                                                                                                  | 4                  |
| `following-board.test.tsx`, `mode-labels.test.ts`, `color-labels.test.ts`                                | pinned text, keys and attributes kept                                                                                                                                                                                                                                                                                                                           | 3, 5               |
| `lib/daily-puzzles/__tests__/stats.product.test.ts`                                                      | score buckets `[0, 25, 50, 75, 100, 125, 150, 175]` (eight, open-ended at 175); a case asserts the 25-point width (`pnpm test:product`)                                                                                                                                                                                                                         | 3                  |
| `og-cards.test.ts`, `og-page-coverage.test.ts`, `sitemap-coverage.test.ts`                               | seven new cards in step with the index; the seven puzzle paths leave `EXCLUDED_ROUTES` (`duplicate`) and join `STATIC_ROUTES`, self-canonical (8); no route falls back to the default card                                                                                                                                                                      | 2                  |
| `local/no-raw-palette-color`, `local/no-arbitrary-type-size`, PALETTE_BASELINE                           | no hex in class strings, type by class, PALETTE_BASELINE stays without daily entries                                                                                                                                                                                                                                                                            | all                |
| important-ratchet                                                                                        | not scanned for the same reason as the keyframes gate (full-screen tier); review holds the product to no new `!important` (Still works by selector, the kit re-points by specificity)                                                                                                                                                                           | all                |
| `ui-handrolled` (site tier)                                                                              | no change (the product is app tier); the hand-rolled controls in the map are replaced anyway (`Tile`, `Radio`, `ListRow`, `Button`)                                                                                                                                                                                                                             | 3 to 5             |
| `realtime-auth`, `bare-socket-io-ratchet`, `scheduler-ratchet`, `api-cache-policy`, `zod-off-hot-routes` | unchanged (no wiring or contract change)                                                                                                                                                                                                                                                                                                                        |                    |
| `catalog-contract` snapshot                                                                              | unchanged                                                                                                                                                                                                                                                                                                                                                       |                    |
| `eslint-local-rules/design-scope.js`                                                                     | no change (`daily-puzzles` and `lights-out` stay full-screen tier); if a rule changes, `pnpm lint:config`                                                                                                                                                                                                                                                       |                    |

Visual baselines: after shots under `shots/after/daily/` for every before shot (Day and Night, 390 and 1280, the driven
states, Arabic), plus each screen once with Still on (the hub at 1280 among them) and once with each colour-vision mode
on the hub (some solved, so printed and empty patches sit side by side), the stats page and one result; zh and ru on the
hub at 390; a Night frame mid-print on a `PlateHead` and on a hub plate; the Lights Out board with a hinted cell and a
focused cell. Outside the repository.

---

## 10. Implementation plan

Five chunks. Chunk 1 is the foundation; chunks 2 to 5 depend only on chunk 1 and own disjoint files, so they can be
built in parallel after it merges. Every chunk ends with `pnpm typecheck` (one at a time, under the shared lock),
`pnpm lint`, the tests named below, `pnpm check:consistency`, and shots at 390 and 1280 in Day and Night, once with
Still on, and once in Arabic.

### Chunk 1: foundation (scheme, edition ground, type, motion, frame, parts)

Files owned:

- `components/daily-puzzles/daily.css` (entry: `@import` of `../../app/fonts/daily-display.css`,
  `../../app/fonts/daily-print.css` and the files below), `styles/tokens.css`, `styles/type.css`, `styles/motion.css`,
  `styles/edition.css` (paper, plates, halftone, stamp, colour bar, rubric, figures, lamps, tiles' lift) and
  `styles/legacy.css` (the interim `surface-card` and `surface-panel` drawing; the chunk that removes the last user,
  checked with
  `rg -n 'surface-(card|panel)' components/daily-puzzles components/lights-out/LightsOutGame.tsx components/lights-out/FewestMovesToday.tsx`,
  deletes the file and its `@import`)
- `components/daily-puzzles/motion.ts`, `components/daily-puzzles/edition/*` (5.13),
  `components/daily-puzzles/__tests__/scheme-contrast.test.ts` and
  `components/daily-puzzles/__tests__/edition-kit.test.ts`
- `components/daily-puzzles/PuzzleShell.tsx` (same exports; `PuzzlePage` gains `width="xl"`; `PuzzleHeader` renders
  `EditionBar` and `PlateHead`; `PuzzleNotice` renders `Rubric`; `PuzzleResultCard` and `PuzzlePlayedElsewhere` render
  the print), `PuzzleLoading.tsx`
- `components/ui/tile.tsx`, and the portal pass-through in `components/ui/sheet.tsx`, `components/ui/confirm-dialog.tsx`
  and `components/ui/select.tsx` where needed (5.12)
- `app/routes/daily.tsx` (the layout renders `EditionRoot`; its `head()` keeps
  `gameRouteHead('daily-puzzles', { links: [daily.css], fontPreloads: [sofiaLatin] })` until chunk 2 replaces it)
- `lib/prepaint/types.ts`, `lib/prepaint/theme.ts`, `lib/prepaint/__tests__/steps.test.ts`, `stores/themeStore.ts`,
  `components/Providers.tsx`
- `app/globals/comfort-suite.css` (the `--color-dp-*` binding)
- `scripts/gen-self-hosted-fonts.ts`, `scripts/gen-font-metrics.ts`, `app/fonts/daily-display.css` and
  `app/fonts/daily-print.css` (generated), `app/fonts/CREDITS.md`
- `components/daily-puzzles/CREDITS.md` (new: one row recording the seven `PlateMark` drawings as the project's own
  work, drawn in code on 2026-12-09)
- deletions: `components/daily-puzzles/desk-newsprint.css`, `lib/daily-puzzles/desk-layout.ts`,
  `lib/daily-puzzles/desk-store.ts`, and their lines in `app/site-tier.css` (plus new lines for `edition`, `styles`,
  `daily.css` and `motion.ts`)
- `lib/i18n/config.ts`, `locales/en/daily-edition.json`, and `{}` for `daily-hub.json`, `daily-board.json`,
  `daily-play.json`, `daily-globeset.json`; the replaced keys in `locales/en/c-daily-puzzles.json` named in 7.1 (only
  keys whose `t()` calls live in files this chunk owns: a key still called from a game would be re-added by the
  extractor, so each chunk deletes the keys of its own files)

Screens covered: the edition ground and switch on every route (Day, Night, device default, the switch with and without
Still), every existing screen wearing the tokens, faces and frame before its own chunk lands (kit controls in ink, the
old boxes drawn as paper by `legacy.css`), the puzzle heads with their plates, the result print, loading.

Verify:
`TZ=UTC pnpm test components/daily-puzzles lib/prepaint lib/__tests__/fouc-contract.test.ts lib/__tests__/keyframes-sanctioned.test.ts lib/__tests__/type-ratchet.test.ts lib/__tests__/style-tiers.test.ts lib/__tests__/design-references.test.ts lib/__tests__/words-ratchet.test.ts lib/__tests__/arrival-coverage.test.ts`
(the keyframes gate is run to show it is untouched, 6.2); `pnpm fonts:generate` leaves no diff; a hard load of `/daily`
in Night paints `#0f0f11` before any script runs (no flash from `#0b0b0b` or the Day ground) and the browser bar
matches; flipping the switch repaints html, body and theme-color; a screen recording of the switch with motion on shows
the Night edition inside the growing circle and the Day edition outside it, with no wash where they overlap; the network
panel shows one preloaded woff2; in a production build (`pnpm build`, then the built server) the `daily.css` href that
the SSR HTML links answers 200 and every `url()` in it resolves, the Cyrillic-ext subset included (4.2); with
`data-color-vision` set, the retints apply; the selected tab is ink with paper text in both editions; a printed
`PlateHead` mid-flood in Night (a frame shot at about 320 ms) has every glyph legible over its own ground; Still stops
every keyframe.

### Chunk 2: hub, heads and link previews

Files owned: `components/daily-puzzles/DailyPuzzlesHub.tsx` (and any parts it splits into
`components/daily-puzzles/hub/`, with a `@source not` line for the directory), `app/routes/daily/index.tsx`, the
`head()` of `app/routes/daily.tsx` and the `head()` and canonical comment of `app/routes/daily/globeset.tsx`,
`lib/daily-puzzles/desk-modes.ts` (the unused `accent` removed), `lib/og/static-cards.ts`,
`lib/og/static-card-index.ts`, `lib/sitemap.ts` (the seven puzzle paths, 8), `locales/en/daily-hub.json`, and the hub
keys deleted from `c-daily-puzzles.json` (7.2).

Screens: hub on every tab (Puzzles, Mutator, Connections), pending, none solved, some solved, all solved (edition
complete), each filter with its empty state, the pull on a first visit and the plain arrival on later ones, the print on
return from a solved puzzle (and a Night frame mid-flood), keys 1 to 7, Arabic, zh and ru at 390, Still at 1280 (equal
plates with their descriptions in full), and some solved in a colour-vision mode (the colour bar's printed and empty
patches told apart by shape).

Verify:
`TZ=UTC pnpm test lib/__tests__/og-cards.test.ts lib/__tests__/og-page-coverage.test.ts lib/__tests__/sitemap-coverage.test.ts lib/__tests__/locale-format-ratchet.test.ts lib/__tests__/words-ratchet.test.ts lib/__tests__/zod-off-hot-routes.test.ts`;
curl the SSR head of `/daily` and each puzzle route: exactly one canonical each, pointing at itself, and its own
`og:image`; the plate-to-page transition both ways with Still off and on, cold (no preload yet) and warm; the plate-name
check of 5.2 (every name at 1100 and 1280, each plate widened in turn, English and each shipped locale, no `scrollWidth`
past its box); every plate's `aria-describedby` resolves to its description, score and friends line; no confetti with
Still on; the widening's layout cost recorded (6.9).

### Chunk 3: stats, standings, past editions, following, reports

Files owned: `components/daily-puzzles/DailyStats.tsx`, `StatsCalendar.tsx`, `StatsLink.tsx`,
`DailyPuzzleLeaderboard.tsx`, `FollowingBoard.tsx`, `PastPuzzlesSection.tsx`, `ReportPuzzleDialog.tsx`,
`PuzzleReportEntry.tsx`, `ModeStreakNote.tsx`, `RankRowsPending.tsx` (and any new files, each with its `@source not`
line), `components/ui/bar-chart.tsx` (`--chart-edge`), `components/ui/slider.tsx` and
`components/ui/__tests__/slider.test.tsx` (the Slider extension, 5.13), `lib/daily-puzzles/stats.ts` (score buckets) and
`lib/daily-puzzles/__tests__/stats.product.test.ts`, `components/daily-puzzles/__tests__/following-board.test.tsx` (only
if a pinned attribute moves; the pinned text stays), `locales/en/daily-board.json`, `daily-stats.json`,
`daily-following.json`, `puzzle-reports.json`, and their replaced keys in `c-daily-puzzles.json` (7.3).

Screens: stats loading, error, guest, empty, filled (fake data from the map's `probe/stats.json`), the scrubber by
keyboard and pointer (and in Arabic, mirrored), the skyline and calendar in a colour-vision mode, the calendar filtered
by a mode; standings signed in and out, Everyone and Friends, with your row, DNF and hint marks; past editions open and
closed; the report dialog at 1280 and the report sheet at 390.

Verify:
`TZ=UTC pnpm test components/daily-puzzles/__tests__ components/ui/__tests__/slider.test.tsx lib/daily-puzzles/__tests__/following.test.ts lib/daily-puzzles/__tests__/puzzle-reports.test.ts lib/__tests__/words-ratchet.test.ts`
and `pnpm test:product lib/daily-puzzles/__tests__/stats.product.test.ts`; a score still reaches
`/api/daily-puzzles/score` after a solve (network panel); the scrubber's `aria-valuetext` read by a screen reader.

### Chunk 4: the six card and board puzzles

Files owned: `components/lights-out/LightsOutGame.tsx`, `components/lights-out/LightsGrid.tsx` (the `lamp` variant;
`site` unchanged), `components/lights-out/FewestMovesToday.tsx`, `components/daily-puzzles/AlibiGame.tsx`,
`SpectrumGame.tsx`, `OutcastGame.tsx`, `ChainlinkGame.tsx`, `ImpostorGame.tsx`, `spectrum-scale.ts` (new),
`components/daily-puzzles/__tests__/played-elsewhere.test.tsx`, `spectrum-scale.test.ts` and `past-puzzles.test.tsx`
(new), `locales/en/daily-play.json`, and the replaced keys in `c-daily-puzzles.json` and `c-lights-out.json` (7.4).
`lib/daily-puzzles/persistence.ts` is used, not changed (5.4).

Screens: each puzzle's play, mid-play (guesses, hints, validation, rounds), result solved and not solved, played
elsewhere (now Impostor too), past date, loading; Lights Out daily and past (no undo on the daily board), with the
hinted cell focused and with a different cell focused, in Day and Night; Spectrum with three different scale labels;
BoardMaker and BoardPlay unchanged in Day and Night.

Verify:
`TZ=UTC pnpm test components/daily-puzzles/__tests__/played-elsewhere.test.tsx components/daily-puzzles/__tests__/spectrum-scale.test.ts components/daily-puzzles/__tests__/past-puzzles.test.tsx lib/daily-puzzles lib/lights-out lib/__tests__/words-ratchet.test.ts`
and `pnpm test:product lib/daily-puzzles/__tests__/result-shapes.product.test.ts`; play each puzzle to a result at 390
with touch emulation and at 1280 by keyboard only; Spectrum reordered with the arrow buttons only; the print on each
result with Still off and on.

### Chunk 5: GlobeSet

Files owned: `components/daily-puzzles/globeset/*` (all files), `locales/en/daily-globeset.json`, and the `globeset-*`
keys with marks deleted from `c-daily-puzzles.json` (7.5), with `globeset-give-up` ("Solve it for me") replaced by
`show-solution`.

Screens: daily globe and flat board, shapes mode, hint, give up with its confirm (inside the edition), the solver,
cleared and solved-out results, rules dialog, gyro denied, room view unavailable, race connecting, room picker, lobby
with the invite link, race board and results, Arabic with the globe unclipped, and the toolbar at 390 with a coarse
pointer (44 px toggles) and a fine one (36 px).

Verify:
`TZ=UTC pnpm test components/daily-puzzles/globeset lib/globeset lib/__tests__/raf-loop-allowlist.test.ts lib/__tests__/words-ratchet.test.ts lib/__tests__/scheduler-ratchet.test.ts`;
two browser sessions through a race (in an environment where the socket server answers); the globe's loop asleep at rest
and when the tab is hidden (Performance panel); dots legible at 3:1 with their rings in all three colour-vision modes.

**Shared files across chunks 2 to 5:** `locales/en/c-daily-puzzles.json` and `locales/en/c-lights-out.json` (each chunk
deletes only its own keys), `lib/__tests__/words-ratchet-baseline.json` (regenerated), `app/site-tier.css` (each chunk
adds only its own `@source not` lines) and `components/daily-puzzles/styles/legacy.css` (whoever removes its last user
deletes it). Whichever merges second rebases, re-runs `pnpm i18n:extract` and
`WORDS_RATCHET_WRITE=1 pnpm test lib/__tests__/words-ratchet.test.ts`, and commits the result. Across products,
`scripts/gen-self-hosted-fonts.ts`, `scripts/gen-font-metrics.ts`, `app/fonts/CREDITS.md` and `lib/i18n/config.ts` are
also edited by the RMH Type, RMH Study and RMH Calculator redesigns, and `components/ui/slider.tsx` may be; the same
rebase rule applies, and `pnpm fonts:generate` is re-run after a rebase of the generator. This redesign does not edit
`lib/__tests__/keyframes-sanctioned.test.ts` (6.2).

---

## Review notes

An adversarial review of this spec (2026-12-09) raised 24 issues. Each was checked against the code. All 24 held, and
the spec now carries the fixes. These notes record where a fix differs from the one the review proposed, and why.

- **Printed plates (3.2).** The printed scope re-points more than the review listed: the grounds (`--dp-paper`,
  `--dp-well`, `--dp-wash`, `--site-surface`, `--site-bg`, `--site-bg-subtle`) as well as the inks. Without that, a kit
  `Button` on a result band would keep Night paper (`#18181b`) under on-plate text, at 1.04. The scope is an attribute,
  `[data-printed]`, so lit lamps and Chainlink end chips use it too.
- **Plate names at 1100 px and up (5.2).** The names are sized against the plates row (`cqi` of the row), not each
  plate. That fits the 102 px case the review named, and no name resizes while a neighbour widens. A spine (vertical
  writing) was not chosen: it would make seven navigation labels harder to scan, and the vertical modes of Arabic and
  CJK add their own problems.
- **Type (4.1).** As recommended, labels and data are set in Sofia with tabular figures. In addition, `--site-font-mono`
  is re-pointed to the body face inside the edition, because the kit (`BarChart`, `Skeleton`) and the embedded Mutator
  and Connections panels reach the mono without going through the product's classes.
- **Slider (5.13).** The kit gains the three props. `dir` is opt-in (default `'ltr'`), so no other slider in the site
  changes behaviour in Arabic as a side effect of this redesign.
- **Keyframes (6.2).** The product keeps the full-screen tier (option b). Joining `APP_TIER_DIRS` would hold the daily
  CSS to the app-tier gates as well, which is a larger gate change than this redesign needs.
- **GlobeSet button (5.10).** "Show solution", not "Solve it": the button hands the deck to the solver, and "Solve it"
  reads as an instruction to the player.
- **Card art (8).** The seven cards carry no art, like `/daily`'s card, instead of reusing key art that has no record.
