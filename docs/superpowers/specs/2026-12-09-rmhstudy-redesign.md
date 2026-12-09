# RMH Study: the lamp (2026-12-09)

The owner asked for "a full UI and visual redesign overhaul" of RMH Study, using the shelf and the Awwwards MCP, with
the direction "design forward company" and "motion leads". This file is the design and the build plan. It binds the
three chunks in section 10.

Sources:

- [design.md](../../../design.md) sections 1 (what every page owes), 3 (type), 6 (words), 8 (sources) and 9 (a
  full-screen app: RMH Study is on the app tier, `FULLSCREEN_TIER_DIRS` in `eslint-local-rules/design-scope.js`, so its
  colours come from its own app theme on `.rmhstudy-theme`, and the kit controls inside it read `--site-*` that this
  theme re-points), with [design-sources.md](../../design-sources.md) SR1 to SR7 and
  [design-language.md section 0](../../design-language.md#0-definition-of-done-for-a-ui-commit).
- The map of the product before this redesign (every screen, state, contract, gate entry and weakness), the reference
  dossier, and 81 before shots, all outside the repository in the session scratchpad (`design/rmhstudy/map.md`,
  `design/rmhstudy/refs.md`, `shots/before/rmhstudy/`).
- Ratios are WCAG 2.x, computed with the scratch script `design/rmhstudy/spec/palette.mjs` (alpha colours composited
  over their ground first, then measured). Every number in 3.4 is its output.
- Builders read design.md themselves. This file names the sections; it does not summarise them.

What does not change: the auth gate on `/rmhstudy` and its children; every socket event and payload in
`lib/rmhstudy/events.ts` (room create, join with a code, `?bd=<matchId>` body-double join, browse every 10 s, timer
start, pause, resume, skip and reset, tasks, chat and reactions, kick, ban, unban, settings, quiz); host-only power
(timer, settings while idle, public or private, kick, ban, unban, quiz); the server's timer and its 1 s tick; the
history, goal, sessions, study-plan, study-buddy and deck contracts; `useStudyActivityNotification`; the 20-member cap;
the flashcards product at `/study`, which stays out of this unit.

---

## 1. Direction

### 1.1 Three directions

**A. The lamp.** A reading room at night. The timer is a dark disc with a rim of light; the rim is the session, and it
burns down as the minutes pass. The phase is the colour of the light (amber for focus, green for a short break, blue for
a long one), and in Night that light spills a faint pool onto the desk around it. The people in the room sit around the
lamp as small lights, lit while they study, dimmed while they are away. Day is the same room by daylight: ink rim on
warm paper, a soft shadow under the disc. It answers the product's real job (sitting with other people for an hour) with
one image, and that image moves only when time does.

**B. Tide.** The whole room fills like water as the session runs: a horizon line rises through the page and the timer
sits on it. It is striking for ten seconds and wrong for an hour. The ground changes under every line of text as it
rises, so contrast has a different worst point every minute; it repaints the full viewport every tick; and a rising fill
reads as a progress bar, which is what the old page already was. Rejected. Nothing survives except the thought that the
week of history can be vessels filled to a level, which SevenGrid gives better.

**C. Folio.** TYSHA's editorial page: a huge light numeral set at the window edge, mono folios ("02 / 04 · FOCUS"), the
people as a roll call in a ruled list, everything else quiet paper. It is calm and legible but it is a document, not a
room: nothing in it says other people are here, and its single numeral at the edge gives the timer no body. Rejected as
a whole. Three things survive: the edge readout (a small ring and the minutes left, pinned to the window edge when the
lamp is out of view), mono labels for counts and folios, and the minute swap (the minutes step 24 px and fade in 400 ms
when they change).

### 1.2 Choice

A, with C's edge readout, mono labels and minute swap, and SevenGrid's week of vessels for the history.

Why A: the old room hid its point. Every member dot was grey because no status was ever sent, the 72 px mono timer sat
in a card with dead space around it, and an 8 px bar re-eased every second. The lamp makes the timer the room's one
light source, puts the people on its rim so studying together is visible at a glance, and gives the motion a reason: the
light moves because time moves, breathes at a resting rate only while the room is focusing, and stops when the room
stops. Its signature motion (6.6) is driven by the server's tick, so the motion is the content.

How it reads, screen by screen:

- **Landing**: "Study together" in Literata over a lede; the main job is first (start a room: a ring that previews one
  cycle of the chosen rhythm, then one button), then join with a code, then rooms open now as rows with a small lamp
  each.
- **Room**: the lamp centred on the desk with the people around its rim; tasks at the inline start, the roll and chat at
  the inline end; on a phone, three tabs with the lamp first. A lamp view puts the room away and leaves only the light.
- **History**: the week as seven vessels filled to their minutes, today outlined, a dashed line at the goal's daily
  pace; the year as a band that wipes in.
- **Planner**: a ledger of days, each block a bar as long as its minutes, one play button to start it in a room.

Working name in code and comments: "the lamp". Token prefix `--rms-`, class prefix `rms-`, keyframe prefix `rmhstudy-`.

---

## 2. References

Three sites, three different hosts, all https, found through the Awwwards MCP (tag searches `app-style`+`minimal`,
`culture-education`, `sound-audio`+`minimal`, the `websockets` technology, colour `#FBE9A7`+`minimal`, then one batch of
`get_site_details` on eight slugs) and measured on 2026-12-09 with a computed-style census of each live public home page
in Chromium at 1280 by 800 (every element's transitions and animations, `document.getAnimations()` at rest and during
six 500 px wheel steps, keyframe bodies, animation frames per second at rest, a pointer sweep, section heights, text
measures and type sizes). Ideas and measurements only (SR2): nothing from these sites is in the repository, no
screenshot, no palette credited to a site, no markup, script, font or copy. `components/rmhstudy/REFERENCES.md` records
them (written with this spec).

### 2.1 Trío de Eclipses (https://divulgacion.trioeclipses.es/): the disc and the breath

Taken:

- **The timer as a dark disc with a lit rim.** One countdown under a disc with a corona of light behind it; the light
  comes from one place only and everything else stays dark. This is the lamp: the rim is the session, the phase is the
  light's colour, and in Night the disc is darker than the ground.
- **Large numerals, small muted units.** Its countdown sets numerals at 700 and units at 400, units in a mid grey. Ours:
  the minutes large in Literata, the seconds at 0.32 em in muted (and the muted step lifted to 7.55:1 on the disc; its
  unit grey measured about 4:1).
- **The breath.** The corona scales 1 to 1.05 over 6 s ease-in-out, alternating: a 12 s breath, five a minute, which is
  a resting rate. Ours keeps the 6 s half-cycle at a depth of 1.035 (TYSHA's), and runs only while focus is running and
  the lamp is visible (6.8).
- **Small pointer depth.** Two corona layers drift against the pointer by (1.66, 1.33) px and (4.31, 3.45) px with the
  pointer at (200, 200), and by (-0.8, -0.81) and (-2.08, -2.1) px at (1100, 650). Ours: the glow layer at most 1.7 px,
  the pool at most 4.3 px, fine pointers only, never the numeral.
- **The scene change.** A cross-fade with blur over 1100 to 1400 ms on `cubic-bezier(0.65, 0, 0.35, 1)` (the site's
  `--ease-in-out`). Ours: entering and leaving lamp view, 1400 ms.

Not taken: the wheel hijack (`scrollY` stayed 0 while the wheel changed scenes), the 140 s corona spin (a rotating glow
behind a timer reads as a loader), the starfield and space imagery, Rajdhani capitals with 20 to 40 px tracking, its 45
`transition: all` slots, its canvas loop (16.5 frames a second at rest), the ESA branding.

### 2.2 TYSHA, Architecture of Silence (https://tyshahello.win/): the edge, the reveal, the paper

Taken:

- **A quiet measure at the window edge.** A fixed pill at the right edge with tabular figures and a 1 px rim steps 68,
  62, 55 down to 25 dB as the page passes, each value swapping with a 400 ms fade on `ease`. Ours: the edge readout, a
  small ring and the minutes left, shown only when the lamp is out of view (5.7).
- **The step.** Its `m-step` keyframe slides 24 px with the direction in a variable. Ours: `rmhstudy-step`, the minutes
  numeral arriving when the minute changes, 400 ms.
- **Slow reveals, quick answers.** 39 of 681 elements have transitions. Arriving headings fade and unblur over 1100 ms
  and move over 1300 ms on `cubic-bezier(0.16, 0.84, 0.24, 1)`, rows 90 ms apart (0, 90, 180, 270, 360). Ours:
  `--rms-ease-reveal`, `--rms-t-reveal`, `--rms-t-rise`, `--rms-stagger`.
- **The paper.** Warm paper with near-black ink, sand as a second ground one step darker, one hairline rule colour, dark
  bands inverted. Ours: Day's ground is paper (`#f5efe3`), the desk is sand (`#ebe2d0`). Its muted numeral on paper
  measured about 3.4:1; ours is 6.01:1.
- **Mono folios.** Every label in a mono at 12 px, +0.04 em, capitals, with folios like "01 / 10". Ours: labels and
  counts in the reader's mono (`--rms-type-label`), with no capitals under Arabic.

Not taken: the photographs, the wordmark and its 160 px display face, the copy, the custom cursor (a desk tool keeps the
system cursor, and touch has none), the 2560 and 3200 px pinned scroll scenes, Instrument Serif (its figures jitter:
"1111" is 100 px against "0000" at 184 px at 100 px size, with or without `tabular-nums`).

### 2.3 SevenGrid (https://sevengrid.app/): the week, the loop that ends, the UI timing

Taken:

- **The week as vessels.** Seven columns, a partial day drawn as a cell filled to a level, today outlined, counts in
  mono with tabular figures. Ours: the history's week shelf (5.12).
- **A loop that ends.** Today's border breathes between the accent and a 30% mix over 2.4 s ease-in-out, twice, then
  stops. Ours: `rmhstudy-today`, the same two breaths.
- **Arrival by column and row.** Cells pop from scale 0.78 with 62 ms per column and 36 ms per row on a 520 ms base.
  Ours: the shelf fills (`--rms-stagger-col`) and planner rows (`--rms-stagger-row`).
- **The year band wipe.** A clip-path inset over 1100 ms on the standard curve, rows delayed 100, 240 and 380 ms (a 140
  ms step). Ours: `rmhstudy-wipe` on the year band.
- **UI timing.** 586 of about 750 transition slots use `cubic-bezier(0.32, 0.72, 0, 1)` (the site's `--ease-morph`) at
  140 to 340 ms, most often 200 ms; transforms use `cubic-bezier(0.2, 0, 0, 1)` (131 slots; `EASE.globe` in
  `lib/motion.ts`); a spring `cubic-bezier(0.34, 1.56, 0.64, 1)` on seven small pops only. Ours: `--rms-ease-ui`,
  `--rms-ease-press`, `--rms-ease-pop` (presence pips only).
- **Colour discipline.** The accent appears in two places a view at most; category hues live inside cells, never in the
  chrome. Ours: phase colour lives on the ring, the pips, the primary control and the history fills, nowhere else.

Not taken: the copy, the habit icons, the phone mockup, the app-store and QR hero, the teal-on-black palette, Geist,
Inter and JetBrains Mono as a set, the FAQ.

### 2.4 Runners-up

- **Casa Momo** (https://www.casamomo.at/): a warm cream-on-lamplit-brown relation and a 160 px display serif. Set
  aside: 0 CSS transitions and 183 animation frames a second at rest (Framer and Lenis), reveals of 1000 ms on
  `cubic-bezier(0.12, 0.23, 0.5, 1)`. TYSHA has the relation without a constant loop.
- **The Way Meditation** (https://thewayapp.com/): 600 to 800 ms blurred reveals, Nunito 500 at 78 px. Set aside: the
  page is gated behind "click anywhere to listen", and audio first does not suit a shared room.

---

## 3. Scheme tokens

### 3.1 Where they live

- **One app theme, three looks.** Every colour is a hex value on `.rmhstudy-theme` in
  `components/rmhstudy/styles/base.css` (the app tier carries its own palette; no `--site-*` mixing). Night is the
  default and lives on `.rmhstudy-theme`. Day lives on
  `.rmhstudy-theme.app-light, :root[data-app-dark='0'] .rmhstudy-theme:not(.app-high-contrast)`. High contrast lives on
  `.rmhstudy-theme.app-high-contrast`, after both.
- **The stylesheet becomes an entry.** `components/rmhstudy/rmhstudy.css` keeps `@import '../shared/app-theme.css'`
  first, then only `@import './styles/base.css'`, `'./styles/room.css'` and `'./styles/desk.css'` (the pattern of
  `components/dunesday/dunesday.css`). `base.css` holds the scheme, the re-pointed contracts (3.3), type steps, motion
  tokens, the Still gating and the lamp; `room.css` the room; `desk.css` the landing, history and planner. Each stays
  under the 1500-line cap.
- **The reader's choice.** A new device-local key, `rmhstudy-look`, holds `{"dark": boolean, "contrast"?: true}`: Night
  is `{"dark":true}`, Day `{"dark":false}`, High contrast `{"dark":true,"contrast":true}`; absent means Night (the
  default, as today). It is read and written through `lib/core/persist.ts` (`readJson`, `writeJson`) in a new pure
  module `lib/rmhstudy/look.ts` (`LOOK_KEY`, `type Look = 'night' | 'day' | 'contrast'`, `readLook()`, `writeLook()`,
  `toAppearance(look): AppAppearance`, `migrateLegacyLook()`), and held in React by
  `components/rmhstudy/useStudyLook.ts` (`useSyncExternalStore` over the key and the `storage` event, the pattern of
  `components/rmhmusic/useRmhMusicMode.ts`). On a change it calls `paintDocumentGround(ground, dark)` from
  `stores/themeStore.ts`, which also rewrites `html[data-app-dark]`, so the Day selector follows a choice made during
  the session (High contrast paints `#000000`); on leaving the app it hands the ground back as `useRmhMusicModeRoot`
  does.
- **First paint.** `stores/themeStore.ts` `APP_ROUTE_THEME_BG` gains, with a comment naming this spec:

  ```ts
  '/rmhstudy': {
    key: 'rmhstudy-look',
    darkFlag: 'dark',
    dark: '#14110d',
    light: '#f5efe3',
  },
  ```

  `defaultDark` is left out (true), so a first visit paints Night; a stored `false` paints paper and stamps
  `html[data-app-dark='0']` before the first frame, which the Day selector above reads, so Day never flashes Night. No
  change to `lib/prepaint/`. High contrast paints Night's ground first and turns black when the shell mounts (one
  near-black to black step).

- **Migration, once.** `migrateLegacyLook()` runs in `useStudyLook` on first read: if `rmhstudy-look` is absent and the
  old store (`rmhstudy-settings`, `state.settings.theme`) says `'light'`, it writes `{"dark":false}`. The `theme` field
  then leaves `RmhStudyUserSettings`, with `showChat`, `soundEffects`, `ambientSound` and `ambientVolume`, none of which
  any screen reads. Two device settings join it: `chime: boolean` (default false) and `lampOnFocus: boolean` (default
  false). The store's `persist` gains a `merge` that spreads `DEFAULT_SETTINGS` under the stored `settings`, so a stored
  object without the new fields still gets their defaults.
- **The shell.** `RmhStudyShell` passes `theme={toAppearance(look)}` to `AppShell` and `className="rms-shell"`.

### 3.2 Colours

| Token               | Role                                                                     | Night (default)        | Day                    | High contrast          |
| ------------------- | ------------------------------------------------------------------------ | ---------------------- | ---------------------- | ---------------------- |
| `--rms-ground`      | the room's ground; document background                                   | `#14110d`              | `#f5efe3` (paper)      | `#000000`              |
| `--rms-desk`        | the second ground: side columns, sheets on the landing, the tab bar      | `#1c1813`              | `#ebe2d0` (sand)       | `#000000`              |
| `--rms-surface`     | raised things: fields, dialogs, menus, rows on hover                     | `#27211a`              | `#fffbf3`              | `#141414`              |
| `--rms-surface-2`   | pressed and selected rows, avatar initials ground                        | `#312a21`              | `#efe6d5`              | `#262626`              |
| `--rms-disc`        | the lamp's disc                                                          | `#0d0b08`              | `#fffbf3`              | `#000000`              |
| `--rms-ink`         | text, numerals, the focus ring, the selected thumb                       | `#f4ede2`              | `#1f1810`              | `#ffffff`              |
| `--rms-ink-2`       | secondary text, the second line of a pair                                | `#d4c9b7`              | `#473c2e`              | `#ffffff`              |
| `--rms-muted`       | hints, units, placeholders, meta                                         | `#ab9f8b`              | `#665846`              | `#dedede`              |
| `--rms-edge`        | control and field boundaries, the ring's track at full strength          | `#88796a`              | `#8a7a63`              | `#ffffff`              |
| `--rms-rule`        | hairlines between rows (decorative)                                      | ink at 12% (`#2f2b27`) | ink at 14% (`#d7d1c5`) | ink at 40% (`#666666`) |
| `--rms-act`         | the kit's primary fill and the selected choice thumb                     | `#f4ede2`              | `#1f1810`              | `#ffffff`              |
| `--rms-act-ink`     | text on `--rms-act`                                                      | `#14110d`              | `#f5efe3`              | `#000000`              |
| `--rms-accent`      | links, today's outline, the streak flame, heat ink                       | `#f5a442`              | `#874800`              | `#ffb84d`              |
| `--rms-accent-ink`  | text on `--rms-accent`                                                   | `#1a1206`              | `#fffbf3`              | `#000000`              |
| `--rms-work`        | focus line: ring arc, pip ring, shelf edge                               | `#f5a442`              | `#a85b00`              | `#ffb84d`              |
| `--rms-break`       | short break line                                                         | `#8fd4a8`              | `#2a6f45`              | `#6dffa8`              |
| `--rms-long`        | long break line                                                          | `#a9b6ff`              | `#4a58c8`              | `#b9c4ff`              |
| `--rms-work-fill`   | focus fill: the primary pill in focus, shelf vessels, planner bars       | `#f5a442`              | `#f2b25c`              | `#ffb84d`              |
| `--rms-break-fill`  | short break fill                                                         | `#8fd4a8`              | `#9fd3ae`              | `#6dffa8`              |
| `--rms-long-fill`   | long break fill                                                          | `#a9b6ff`              | `#b8c0f2`              | `#b9c4ff`              |
| `--rms-on-fill`     | text and glyphs on any phase fill                                        | `#1a1206`              | `#1f1810`              | `#000000`              |
| `--rms-danger`      | errors, Ban, Delete                                                      | `#ff8f80`              | `#b3261e`              | `#ff8a80`              |
| `--rms-success`     | saved, goal reached, the right quiz answer                               | `#8fd4a8`              | `#26683f`              | `#6dffa8`              |
| `--rms-chat-accent` | ChatPanel's host name, reaction chip and send button (white glyph on it) | `#c98432`              | `#874800`              | `#c07000`              |
| `--rms-pool`        | alpha of the phase pool on the ground behind the lamp, at its centre     | `0.16`                 | `0.10`                 | `0` (no pool)          |
| `--rms-scrim`       | dialog scrim                                                             | `rgb(8 6 4 / 0.64)`    | `rgb(31 24 16 / 0.36)` | `rgb(0 0 0 / 0.8)`     |

Phase indirection: the room root carries `data-phase="idle|working|short_break|long_break"` and sets `--rms-phase`,
`--rms-phase-fill` and `--rms-phase-glow` from the three phase tokens (idle points them at `--rms-edge`,
`--rms-surface-2` and transparent). `--rms-phase-glow` is the line at 55% alpha in Night, transparent in Day and High
contrast. Nothing outside the lamp, the pips, the primary pill and the phase glyph reads `--rms-phase`.

Day fills sit at 1.48 to 1.62:1 on paper, so every Day fill carries a 1px edge in its phase line (4.41 to 5.30:1 on the
ground). The fill is the shape; the line is its boundary.

### 3.3 Re-pointed contracts

On `.rmhstudy-theme` in `base.css`, after the scheme, for each look (the same declarations read the per-look tokens):

- **Kit controls (`--site-*`)**: `--site-bg: var(--rms-ground)`, `--site-surface: var(--rms-surface)`,
  `--site-surface-hover: var(--rms-surface-2)`, `--site-border: var(--rms-edge)`, `--site-text: var(--rms-ink)`,
  `--site-text-muted: var(--rms-muted)`, `--site-accent: var(--rms-act)`, `--site-accent-fg: var(--rms-act-ink)`,
  `--site-danger: var(--rms-danger)`, `--site-success: var(--rms-success)`, `--site-radius: var(--rms-radius-control)`.
  This is what turns the blue `#2997ff` primary and the cool `#1c1c1e` default (history, goal, quiz start) into the
  room's ink. The surface-role and switch adapters in `app-theme.css` follow, because they read `--site-*`.
- **The app contract (`--app-*`)**: `--app-bg` ground, `--app-bg-subtle` desk, `--app-surface` surface,
  `--app-surface-hover` surface-2, `--app-surface-active` surface-2, `--app-border` and `--app-border-bright` edge,
  `--app-text` ink, `--app-text-muted` muted, `--app-text-dim` muted (so every placeholder and dim line holds 4.5:1),
  `--app-accent` accent, `--app-accent-fg` accent-ink, `--app-accent-hover` accent, `--app-success`, `--app-danger`,
  `--app-warning: var(--rms-work)`, `--app-info: var(--rms-ink-2)`, `--app-focus-ring: var(--rms-ink)`,
  `--app-radius: var(--rms-radius-sheet)`, `--app-font-display: var(--rms-font-serif)`.
- **The gel is flattened.** `--app-gel-body` and `--app-gel-depth` are the desk, `--app-jelly-haze-pane` and
  `--app-jelly-haze-fill` are transparent, `--app-gel-fresnel` and `--app-gel-edge-r/g/b` resolve to nothing. Any
  `app-glass`, `bg-app-surface` or `[data-liquid-surface]` box the chunks have not yet replaced reads as a flat sheet.
  Chunks 2 and 3 remove every `app-glass` from the unit.
- **ChatPanel aliases** (`components/shared/ChatPanel.tsx` reads `var(--rmhstudy-*)`, all undefined today, which is why
  its send button vanishes in Day): `--rmhstudy-text: var(--rms-ink)`, `--rmhstudy-text-dim: var(--rms-muted)`,
  `--rmhstudy-text-muted: var(--rms-muted)`, `--rmhstudy-accent: var(--rms-chat-accent)`,
  `--rmhstudy-info: var(--rms-ink-2)`, `--rmhstudy-border: var(--rms-edge)`, `--rmhstudy-surface: var(--rms-surface)`,
  `--rmhstudy-bg: var(--rms-desk)`.
- **Old phase names** stay as aliases for one release: `--rmhstudy-work: var(--rms-work)`,
  `--rmhstudy-break: var(--rms-break)`, `--rmhstudy-long-break: var(--rms-long)`. Chunk 2 removes their last readers;
  the aliases go with them.
- **Heat and chart ink** for the kit `DayHeatmap`: `--heat-ink: var(--rms-accent)`, `--heat-ground: var(--rms-desk)`.

### 3.4 Contrast

Text needs 4.5:1; graphics, control boundaries and the focus ring need 3:1. Pairs with text on the pool are measured at
the pool's centre, where it is strongest. Every value is the output of `palette.mjs` (labels shortened here).

| Pair                                                      | Need | Night | Day   | High contrast |
| --------------------------------------------------------- | ---- | ----- | ----- | ------------- |
| ink on ground                                             | 4.5  | 16.19 | 15.33 | 21.00         |
| ink on desk                                               | 4.5  | 15.18 | 13.64 | 21.00         |
| ink on surface                                            | 4.5  | 13.69 | 17.01 | 18.42         |
| ink on surface-2                                          | 4.5  | 12.17 | 14.17 | 15.13         |
| ink on disc (the numerals)                                | 4.5  | 16.90 | 17.01 | 21.00         |
| ink-2 on ground                                           | 4.5  | 11.51 | 9.39  | 21.00         |
| ink-2 on desk                                             | 4.5  | 10.79 | 8.35  | 21.00         |
| ink-2 on surface                                          | 4.5  | 9.74  | 10.41 | 18.42         |
| ink-2 on surface-2                                        | 4.5  | 8.65  | 8.68  | 15.13         |
| ink-2 on disc                                             | 4.5  | 12.01 | 10.41 | 21.00         |
| muted on ground                                           | 4.5  | 7.23  | 6.01  | 15.61         |
| muted on desk                                             | 4.5  | 6.78  | 5.35  | 15.61         |
| muted on surface (placeholders)                           | 4.5  | 6.11  | 6.67  | 13.69         |
| muted on surface-2                                        | 4.5  | 5.43  | 5.56  | 11.25         |
| muted on disc (the seconds)                               | 4.5  | 7.55  | 6.67  | 15.61         |
| act-ink on act (primary button, selected choice)          | 4.5  | 16.19 | 15.33 | 21.00         |
| accent-ink on accent                                      | 4.5  | 9.07  | 6.88  | 12.22         |
| accent text on ground                                     | 4.5  | 9.21  | 6.20  | 12.22         |
| accent text on desk                                       | 4.5  | 8.64  | 5.52  | 12.22         |
| accent text on surface                                    | 4.5  | 7.79  | 6.88  | 10.72         |
| on-fill on work fill (primary pill in focus, shelf label) | 4.5  | 9.07  | 9.44  | 12.22         |
| on-fill on break fill                                     | 4.5  | 10.72 | 10.37 | 16.52         |
| on-fill on long break fill                                | 4.5  | 9.55  | 9.91  | 12.40         |
| danger text and glyph on ground                           | 4.5  | 8.51  | 5.71  | 9.20          |
| danger text and glyph on desk                             | 4.5  | 7.98  | 5.08  | 9.20          |
| danger text and glyph on surface                          | 4.5  | 7.20  | 6.33  | 8.07          |
| success text and glyph on ground                          | 4.5  | 10.89 | 5.85  | 16.52         |
| success text and glyph on desk                            | 4.5  | 10.22 | 5.21  | 16.52         |
| success text and glyph on surface                         | 4.5  | 9.21  | 6.49  | 14.49         |
| chat accent: host name on desk                            | 4.5  | 5.74  | 5.52  | 5.56          |
| chat accent: host name on ground                          | 4.5  | 6.12  | 6.20  | 5.56          |
| chat accent: host name on surface                         | 4.5  | 5.18  | 6.88  | 4.88          |
| chat accent on its reaction chip (accent 10% over desk)   | 4.5  | 5.01  | 4.80  | 5.16          |
| white send glyph on chat accent                           | 3    | 3.07  | 7.10  | 3.78          |
| chat accent chip border vs desk                           | 3    | 5.74  | 5.52  | 5.56          |
| edge (control boundary) vs ground                         | 3    | 4.47  | 3.64  | 21.00         |
| edge vs desk                                              | 3    | 4.20  | 3.24  | 21.00         |
| edge vs surface                                           | 3    | 3.78  | 4.03  | 18.42         |
| edge vs surface-2                                         | 3    | 3.36  | 3.36  | 15.13         |
| edge vs disc                                              | 3    | 4.67  | 4.03  | 21.00         |
| act fill vs ground (its boundary is its fill)             | 3    | 16.19 | 15.33 | 21.00         |
| act fill vs desk                                          | 3    | 15.18 | 13.64 | 21.00         |
| work line (ring arc, pip, mark) vs disc                   | 3    | 9.61  | 4.89  | 12.22         |
| work line vs ground                                       | 3    | 9.21  | 4.41  | 12.22         |
| work line vs desk                                         | 3    | 8.64  | 3.92  | 12.22         |
| work line vs surface                                      | 3    | 7.79  | 4.89  | 10.72         |
| break line vs disc                                        | 3    | 11.37 | 5.88  | 16.52         |
| break line vs ground                                      | 3    | 10.89 | 5.30  | 16.52         |
| break line vs desk                                        | 3    | 10.22 | 4.72  | 16.52         |
| break line vs surface                                     | 3    | 9.21  | 5.88  | 14.49         |
| long break line vs disc                                   | 3    | 10.13 | 5.78  | 12.40         |
| long break line vs ground                                 | 3    | 9.70  | 5.21  | 12.40         |
| long break line vs desk                                   | 3    | 9.10  | 4.64  | 12.40         |
| long break line vs surface                                | 3    | 8.21  | 5.78  | 10.88         |
| work fill vs ground (Day: carries a 1px work line edge)   | none | 9.21  | 1.62  | 12.22         |
| break fill vs ground (Day: carries a 1px break line edge) | none | 10.89 | 1.48  | 16.52         |
| long fill vs ground (Day: carries a 1px long line edge)   | none | 9.70  | 1.55  | 12.40         |
| focus ring (ink) vs ground                                | 3    | 16.19 | 15.33 | 21.00         |
| focus ring (ink) vs desk                                  | 3    | 15.18 | 13.64 | 21.00         |
| focus ring (ink) vs surface                               | 3    | 13.69 | 17.01 | 18.42         |
| ink on the focus pool at its centre                       | 4.5  | 12.07 | 13.49 | n/a           |
| ink-2 on the focus pool                                   | 4.5  | 8.58  | 8.26  | n/a           |
| muted on the focus pool                                   | 4.5  | 5.39  | 5.29  | n/a           |
| edge vs the focus pool                                    | 3    | 3.34  | 3.20  | n/a           |
| ink on the break pool                                     | 4.5  | 11.72 | 13.39 | n/a           |
| ink-2 on the break pool                                   | 4.5  | 8.33  | 8.20  | n/a           |
| muted on the break pool                                   | 4.5  | 5.23  | 5.25  | n/a           |
| edge vs the break pool                                    | 3    | 3.24  | 3.18  | n/a           |
| ink on the long break pool                                | 4.5  | 12.02 | 13.40 | n/a           |
| ink-2 on the long break pool                              | 4.5  | 8.55  | 8.21  | n/a           |
| muted on the long break pool                              | 4.5  | 5.37  | 5.26  | n/a           |
| edge vs the long break pool                               | 3    | 3.32  | 3.18  | n/a           |
| rule (decorative hairline) vs ground                      | none | 1.34  | 1.33  | 3.66          |

Pool centres: Night `#382915` (focus), `#283026` (break), `#2c2b34` (long); Day `#ede0cc`, `#e1e2d3`, `#e4e0e0`.

Two rules fall out of the table and bind the builders:

- **Phase colour is never text.** Phase words are ink, set beside a phase glyph or pip; the phase line is for graphics
  only (Day's work line is 3.92:1 on the desk, fine for a mark, short of 4.5 for text).
- **Day fills always carry their line edge**, and nothing reads a fill's boundary from the fill alone.

Before this redesign: dim text measured 3.63 (Night) and 3.26 (Day) on the ground, the brightest border 2.03 and 1.73
against the ground, white on Day's amber button 3.19, and the chat send button had no colour at all in Day. All of these
are replaced.

### 3.5 State, never by colour alone

| State                                  | Colour                                   | And                                                                                        |
| -------------------------------------- | ---------------------------------------- | ------------------------------------------------------------------------------------------ |
| Phase: Focus                           | work line on the ring, work fill on pill | `BookOpen` glyph and the word "Focus" under the lamp; the document title says minutes left |
| Phase: Short break                     | break line and fill                      | `Coffee` glyph and "Short break"                                                           |
| Phase: Long break                      | long line and fill                       | `Sunset` glyph and "Long break"                                                            |
| Ready (idle)                           | the ring's track only, no arc            | `Clock` glyph and "Ready"; the numeral shows the focus length with "min"                   |
| Paused                                 | the arc stays, the glow stops            | `Pause` glyph and "Paused" replace the phase word; the pill says "Resume"                  |
| Member studying                        | a filled pip in the work line            | the roll says "Studying" with `BookOpen`                                                   |
| Member on a break                      | a ring in the break line                 | "On a break" with `Coffee`                                                                 |
| Member idle                            | a hollow edge ring                       | "Idle" with `Circle`                                                                       |
| Member away                            | a dashed edge ring                       | "Away" with `Moon`                                                                         |
| Member offline (`isConnected: false`)  | 40% opacity                              | "Offline" with `WifiOff`; the pip is dashed too                                            |
| Host                                   | none                                     | `Crown` glyph and the word "Host" in the roll                                              |
| Quiz option, your pick (before reveal) | act edge                                 | a filled dot glyph and "Your pick"; `aria-pressed` on the option                           |
| Quiz option, the answer (reveal)       | success edge and glyph                   | `Check` glyph and "Answer"                                                                 |
| Quiz option, your wrong pick (reveal)  | danger edge and glyph                    | `X` glyph and "Your pick"                                                                  |
| Task done                              | none                                     | the native checkbox's check, and the text struck through                                   |
| Selected choice (rhythm, appearance)   | act thumb                                | weight 600, a `Check` glyph, `aria-checked`                                                |
| Today (history, planner)               | accent outline                           | the word "Today" under the vessel or on the day row                                        |
| Goal reached                           | success                                  | `CircleCheck` and the sentence "Goal reached for this week."                               |
| Error, refusal                         | danger                                   | `CircleAlert` and a sentence                                                               |
| Connection                             | the shared banner and header dot         | words from `ConnectionBanner` and the dot's label (shared, unchanged)                      |

### 3.6 Radii, depth and materials

| Token                  | Value                                                                                                  | Used by                                     |
| ---------------------- | ------------------------------------------------------------------------------------------------------ | ------------------------------------------- |
| `--rms-radius-sheet`   | `18px`                                                                                                 | sheets, dialogs, the tab bar's top corners  |
| `--rms-radius-control` | `12px`                                                                                                 | fields, buttons, menus, rows, choice tracks |
| `--rms-radius-pill`    | `999px`                                                                                                | the primary pill, chips, the edge readout   |
| `--rms-radius-cell`    | `6px`                                                                                                  | shelf vessels, planner bars                 |
| `--rms-lift`           | Night `none`; Day `0 1px 0 rgb(31 24 16 / 0.06), 0 12px 28px -18px rgb(31 24 16 / 0.22)`; HC `none`    | sheets and dialogs on paper                 |
| `--rms-disc-shadow`    | Night `inset 0 1px 0 rgb(255 240 220 / 0.06)`; Day `0 30px 60px -36px rgb(84 52 10 / 0.35)`; HC `none` | the lamp's disc                             |

Materials: three, each with one job. **Paper or the dark room** (the ground), **the desk** (a second ground one step
from the first: side columns, sheets, the tab bar), **raised surfaces** (fields, dialogs, menus). Night lifts by value
alone, never by shadow; Day lifts with `--rms-lift`; High contrast lifts with a 1px ink edge on every sheet and no
shadow. There is no glass, gel, grain, noise or `url()` filter anywhere in the unit. The only gradients are the lamp's
glow and pool (radial, phase colour at alpha), which High contrast removes.

---

## 4. Type

### 4.1 Families (one counted, plus the reader's own faces)

| Family                 | Package                                                       | Weights / axes                        | Sets                                                                                                                                                 |
| ---------------------- | ------------------------------------------------------------- | ------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------- |
| **Literata**           | `@fontsource-variable/literata` 5.3.0, vendored (`wght.css`)  | `wght` 200 to 900; 340, 400, 500 used | the room's voice and its figures: the lamp's numerals, page titles, room names, section headings, the history's big figures, the planner's countdown |
| the reader's main face | `var(--site-font-body)` (DM Sans by default, or their choice) | as the site                           | everything else you read or press: body, controls, rows, chat, dialogs                                                                               |
| the reader's mono      | `var(--site-font-mono)` (DM Mono by default)                  | as the site                           | labels, counts, the room code, folios ("Session 2 of 4"), minutes in the roll, shelf counts, the edge readout                                        |

Why Literata: the old room was DM Sans and DM Mono everywhere, so nothing in it had a voice. A reading room wants a book
face, and Literata is one (made for long reading in an e-reader, OFL). On a rendered specimen at 150 px it keeps its
figures equal width with `tabular-nums` ("1111" 233 px against "0000" 233 px at 100 px; without the feature, 163 against
232), so a running minute never jitters; its lining figures sit on the baseline beside the small seconds; and its light
weights hold at display size. Instrument Serif and Fraunces were set aside on the same test (their figures change
width). Newsreader is tabular by default but reads colder at display size. The reader's own body and mono faces keep
everything functional in the face they chose.

Weights: the numerals at 340 in Night, 400 in Day and 500 in High contrast (light text on a dark disc reads heavier than
dark on paper, so Night is set lighter to look the same), carried by `--rms-timer-wght`. Titles at 500, headings at 500,
figures at 400. Widths: none. No `font-stretch` and no `wdth` in the unit.

Type ratchet: the unit counts 1 family (`Literata`) and 0 widths, under the cap of 3 and 3. `var(--site-font-body)` and
`var(--site-font-mono)` are not counted (they are not `--font-*` variables); `--rms-font-serif` is counted once where it
is defined.

### 4.2 Loading

- **CSS file.** A new group in `scripts/gen-self-hosted-fonts.ts` writes `app/fonts/rmhstudy.css`, loaded only by
  `app/routes/rmhstudy.tsx`:

  ```ts
  {
    out: 'app/fonts/rmhstudy.css',
    usedBy: 'app/routes/rmhstudy.tsx (Literata for the lamp numerals, titles and figures; the Latin file is preloaded)',
    sources: [{ pkg: '@fontsource-variable/literata', css: ['wght.css'], family: 'Literata', display: 'swap' }],
    fallback: {
      family: 'Literata Fallback',
      local: ['Times New Roman', 'Times', 'Liberation Serif'],
      sizeAdjust: '118.55%',
      ascent: '99.28%',
      descent: '25.98%',
      lineGap: '0.00%',
    },
  }
  ```

  The fallback numbers are the ones `app/fonts/choice-fallbacks.json` already holds for Literata (measured by
  `scripts/gen-font-metrics.ts` against Liberation Serif, the metric clone of Times New Roman), so they are
  reproducible. Fontsource's subsets stay on `unicode-range` (no `latinOnly`): a Vietnamese, Cyrillic or Greek room name
  gets Literata too, each subset fetched only when a glyph in it is used. Italic is not loaded (`wght-italic.css` is
  left out).

- **Stack.** `--rms-font-serif: 'Literata', 'Literata Fallback', ui-serif, Georgia, serif;` on `.rmhstudy-theme`.
- **font-display.** `swap`, as design.md section 3 asks.
- **Preload.** `app/routes/rmhstudy.tsx` adds the sheet and one preload to `head().links` beside `rmhstudy.css`, the
  pattern of `app/routes/rmh-cars.tsx`: `import fontsCss from '@/app/fonts/rmhstudy.css?url'`,
  `import literataLatin from '@/app/fonts/vendor/@fontsource-variable/literata/files/literata-latin-wght-normal.woff2?url'`,
  `links: [{ rel: 'stylesheet', href: rmhstudyCss }, { rel: 'stylesheet', href: fontsCss }, preloadFont(literataLatin)]`.
  52,496 bytes, preloaded because the lamp's numeral and every page title are above the fold. The Latin-extended file
  (42,656 bytes) is not preloaded.
- **CREDITS.** `app/fonts/CREDITS.md` gains a section "RMH Study (the lamp, `/rmhstudy`)" with one row in the existing
  table shape: Literata, `@fontsource-variable/literata`, 5.3.0, OFL-1.1 (The Literata Project Authors, licence text in
  `LICENSE` beside the files), used by `app/fonts/rmhstudy.css`, subsets by `unicode-range` with Latin preloaded, normal
  only, taken 2026-12-09, note: vendored earlier as a reader choice face (`app/fonts/choice/`), licence read again for
  this row.

### 4.3 Scale

Named steps on `.rmhstudy-theme` in `styles/base.css`, read by the unit's stylesheets through `rms-` classes (never
typed into a class string as an arbitrary size). Kit controls keep the kit's own type.

| Step                    | Size / line                                     | Face, weight, tracking                                        | Use                                                                                                    |
| ----------------------- | ----------------------------------------------- | ------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------ |
| `--rms-type-timer`      | `calc(var(--lamp-d) * 0.3)` / 1                 | serif `--rms-timer-wght`, -0.03em, `tabular-nums lining-nums` | the lamp's minutes (72 px at the smallest lamp, 132 px at the largest stage lamp, 228 px in lamp view) |
| `--rms-type-timer-unit` | `0.32em` of the timer / 1                       | serif 400, 0, muted                                           | the seconds (":38") and "min" when idle                                                                |
| `--rms-type-display`    | `clamp(2.25rem, 1.6rem + 2.4vw, 3.5rem)` / 1.05 | serif 500, -0.02em                                            | the landing title, the history's week total                                                            |
| `--rms-type-title`      | `clamp(1.5rem, 1.25rem + 1vw, 2rem)` / 1.15     | serif 500, -0.015em                                           | page titles (history, planner), the room name in lamp view, the planner's countdown                    |
| `--rms-type-heading`    | `1.1875rem` / 1.3                               | serif 500, -0.01em                                            | section headings, room names in rows, dialog titles                                                    |
| `--rms-type-lede`       | `1.0625rem` / 1.55                              | body 400, ink-2                                               | the landing's lede, empty-state sentences                                                              |
| `--rms-type-body`       | `0.9375rem` / 1.5                               | body 400                                                      | rows, tasks, roll names, form text                                                                     |
| `--rms-type-label`      | `0.6875rem` / 1.2                               | mono 500, uppercase, +0.06em                                  | labels and folios: "SESSION 2 OF 4", "TODAY", column heads                                             |
| `--rms-type-data`       | `0.8125rem` / 1.4                               | mono 400, `tabular-nums`                                      | minutes in rows and the roll, shelf counts, task counts, the room code, the edge readout               |
| `--rms-type-meta`       | `0.8125rem` / 1.45                              | body 400, muted                                               | hints, timestamps, secondary lines                                                                     |

Ratchets: `--rms-type-timer` is the only size computed from the lamp; every other step is fixed or clamped by the
viewport. Numerals anywhere in the unit (counts, minutes, shelf, tables) carry `tabular-nums`.

### 4.4 Arabic and other scripts

- `--rms-type-label` drops its uppercase and tracking under `:lang(ar)` and sets in the reader's body face (Arabic has
  no case and tracking breaks joining); counts inside labels stay in the mono.
- Literata has no Arabic, so an Arabic room name or heading falls to the system Arabic face through the stack's
  `ui-serif`/`serif` tail at the same size. No Arabic face is added; the shelf's Arabic candidates (Vazirmatn, Readex
  Pro, IBM Plex Sans Arabic) are a later choice if the owner wants one, and would count against the cap.
- The lamp's numerals and every time readout sit in `<bdi dir="ltr">` so "24:38" never reorders, and the ring runs
  clockwise in both directions (a clock does not mirror). Arrows, chevrons and the edge readout's position mirror.
- Member names, task text, room names in rows and chat messages carry `dir="auto"`.

---

## 5. Layout

Every screen at 390 and 1280. Logical properties only (`margin-inline-start`, `inset-inline-end`, `padding-block`), so
Arabic mirrors without extra rules. Every pointer target is at least 44 by 44 px (kit sizes, or a `::before` hit area on
a smaller visual), every icon-only control is a kit `IconButton` with a label and tooltip, every focus ring is the app's
(`--app-focus-ring` = ink, 2 px, 2 px offset; 13.64:1 or more on every ground). Breakpoints: phone below 768 px, two
columns from 768, three from 1200.

The room is an app viewport (`.app-viewport`: it does not scroll; its columns do). The landing, history and planner are
documents (`.app-page`: the document scrolls, so Safari's bars collapse).

### 5.1 Shell and header (every screen)

- `RmhStudyShell` (chunk 1): `AppShell` with the look (3.1), `className="rms-shell"`. In the room the shell root is a
  flex column of `100dvh` (`.rms-shell:has(> .rms-room)`), so the shared `ConnectionBanner` takes a row and shortens the
  body instead of pushing the tab bar and the chat field off the screen (both were clipped before).
- `RmhStudyHeader` (chunk 1) wraps the shared `AppHeader`: back, title "RMH Study" (the room passes its own), and on the
  inline end a Settings `IconButton` (`Settings` glyph) that opens the settings dialog (5.8) on every screen. The
  realtime status dot shows only where a socket is open (landing and room); history and planner pass no `status`, so the
  grey "Not connected" dot is gone from pages that never connect. The history link icon moves into the landing's desk
  links (5.11). The header sits on the ground with a rule under it; no gel, no rim shadow.

### 5.2 The lamp (chunk 1, `components/rmhstudy/Lamp.tsx`)

One component draws every lamp: the room's, lamp view's, the edge readout's mini ring and the rooms-open rows.

- **Props:** `phase`, `remainingMs`, `totalMs`, `isPaused`, `size: 'stage' | 'view' | 'mini'`, `idleMinutes`,
  `showNumeral`.
- **Geometry:** `--lamp-d` is `clamp(240px, 42vmin, 440px)` on the stage, `clamp(280px, 72vmin, 760px)` in lamp view,
  `28px` for mini. The disc is a circle of `--lamp-d`, `--rms-disc` with `--rms-disc-shadow`.
- **The ring** is one inline SVG (`viewBox="0 0 100 100"`, `aria-hidden`): a track circle (`r=47`, stroke edge at 35%, 1
  unit) and the arc (`r=47`, stroke `--rms-phase`, 1.8 units, round caps, `pathLength="1"`), rotated so it starts at 12
  o'clock. `stroke-dashoffset` is `1 - remaining / total`: the light burns down clockwise as the session runs. Mini
  rings scale the stroke to 3 units so the arc stays at least 1.5 px wide.
- **The glow** (Night only): a layer behind the disc, a radial gradient of `--rms-phase-glow` from the rim to 18% past
  it, its own compositing layer. **The pool** (Night and Day): a radial gradient of the phase line at `--rms-pool` on
  the ground behind the whole stage, fading to nothing at 1.3 times the lamp's radius. High contrast has neither.
- **The numeral** (`role="timer"`, `aria-live="off"`): minutes in `--rms-type-timer`, then the seconds as ":38" in
  `--rms-type-timer-unit`, muted, on the same baseline, inside `<bdi dir="ltr">`. Idle shows the focus length and "min".
  A visually hidden sibling (`aria-live="polite"`) says "Focus. 24 minutes left." once a minute and at every phase
  change, not every second.
- **Presence orbit** (room only, 5.10): up to 20 pips on a circle `--lamp-d / 2 + 22px` from the centre.

### 5.3 Room at 1280 (chunk 2)

```
┌ header: ← Leave │ Maya's room · ABC123 [copy] · ● │ [lamp view] [settings] ┐
├────────────────┬───────────────────────────────────────┬──────────────────────┤
│ YOUR TASKS     │                                       │ IN THE ROOM · 4      │
│ [field][+]     │            ·  ·    ·                  │ ● Maya  Host  Study… │
│ ☐ Ch. 4 notes  │         ·  ╭─────────╮  ·             │ ○ Sam   On a break   │
│ ☑ 20 cards  🗑 │        ·  │   24:38  │   ·            │ ◌ Ana   Away      ⋯  │
│                │         ·  ╰─────────╯  ·             ├──────────────────────┤
│                │   📖 Focus · SESSION 2 OF 4           │ chat                 │
│                │   3 studying                          │                      │
│                │   [↺]   [ ❚❚ Pause ]   [⏭]            │                      │
│ Open flashcards│   Quiz the room                       │ [message      ][➤]   │
└────────────────┴───────────────────────────────────────┴──────────────────────┘
```

- **Header** (`AppHeader`): Leave (back glyph, label "Leave room", emits leave and returns to the landing), the title
  "{{host}}'s room" in `--rms-type-heading` serif, the room code chip with copy (`AppHeader roomCode`/`onCopyCode`; the
  code appears once, here, and the copy writes the invite link), the status dot. Inline end: Lamp view (`LampDesk`
  glyph, label "Lamp view", key `F`), Settings.
- **Body**, three columns from 1200 px: `minmax(16rem, 20rem) minmax(0, 1fr) minmax(18rem, 22rem)`, column gap 24 px,
  padding 24 px. The side columns sit on the desk (`--rms-desk`, radius sheet); the stage is the ground with the pool.
  From 768 to 1199 px: two columns, the stage column scrolls with the tasks under the controls, the right column stays.
- **Stage** (centred on both axes, scrolls if short): the lamp with its orbit; under it, the phase line (`PhaseGlyph`
  plus the phase word in ink, `--rms-type-body` 500, then "SESSION 2 OF 4" in `--rms-type-label` muted); the presence
  line ("3 studying", `--rms-type-meta`); the controls; the quiz button.
- **Host controls:** a three-slot grid `[Reset] [primary] [Skip]` that never wraps. The primary is a pill 56 px tall, at
  least 10rem wide, filled with `--rms-phase-fill`, ink `--rms-on-fill`, glyph and word: "Start" (`Play`), "Pause"
  (`Pause`), "Resume" (`Play`); idle uses `--rms-act`. Reset (`RotateCcw`) and Skip (`SkipForward`) are 44 px kit
  `IconButton`s with labels. "Quiz the room" is a ghost kit `Button` on its own line, shown when no focus is running and
  no quiz is open (as today).
- **Guest view:** no controls; one line in their place, "{{host}} runs the timer." in `--rms-type-meta`.
- **Tasks** (left column): heading "Your tasks", a kit `Input` (label "New task", max 200) with an "Add task"
  `IconButton` (`Plus`); rows of kit `Checkbox` (native, 44 px hit) with the task text (`dir="auto"`) and a Delete
  `IconButton` (`Trash2`, label "Delete {{task}}") that is always visible in muted and turns danger on hover and focus.
  Empty: "No tasks yet. Add what you plan to finish." The "Open flashcards" link row sits at the column's foot (kit
  `ListRow` as a link, external glyph, new tab, as today).
- **People and chat** (right column): the roll (5.10) on top, at most 40% of the column, scrolling; `ChatPanel` under it
  on the desk, filling the rest.

### 5.4 Room at 390 (chunk 2)

```
┌ ← │ ABC123 [copy] ● │ [24 min] [⚙] ┐   header 56 px; the readout chip shows off the Session tab
├──────────────────────────────────────┤
│        ·   ╭───────╮   ·             │   lamp 240 px, orbit pips 20 px
│       ·   │ 24:38  │   ·             │
│        ·   ╰───────╯   ·             │
│   📖 Focus · SESSION 2 OF 4          │
│   3 studying          [Lamp view]    │
│   [↺]   [ ❚❚ Pause ]   [⏭]           │
│   Quiz the room                      │
│   YOUR TASKS …                       │
│   Open flashcards                    │
├──────────────────────────────────────┤
│  Session  │  People  │  Chat (2)     │   kit Tabs, 56 px + safe area
└──────────────────────────────────────┘
```

- **Header:** Leave, the code chip and copy (the title hides below `sm` as `AppHeader` does today), the dot, the edge
  readout as a horizontal chip ("24 min" with a mini ring) when the Session tab is not shown, Settings.
- **Tabs** (kit `Tabs`, at the bottom of the room's flex column, not `position: fixed`; padding block-end
  `var(--safe-bottom)`, inline `var(--safe-left)`/`var(--safe-right)`): Session, People, Chat. Chat carries the kit
  `NotificationBadge` with the unread count and a label "{{count}} unread". The old "Cards" tab (an external link
  dressed as a tab) is gone; the link lives at the foot of the Session tab.
- **Session tab** scrolls inside its panel: the lamp, the phase line, the presence line with the Lamp view `Button`
  (ghost, `LampDesk`) at its inline end, the controls (the same three-slot grid, which fits in 358 px: 44 + 12 + 160 +
  12 + 44 = 272), the quiz button on its own line, tasks, the flashcards link.
- **People tab:** the roll, full height. **Chat tab:** `ChatPanel`, the field above the tab bar.
- The break-time overflow (Quiz wrapping to three lines, Reset clipped) cannot recur: the quiz button never shares the
  controls row.

### 5.5 Room states (chunk 2)

| State                      | What shows                                                                                                                                                                       |
| -------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Joining                    | the header, an unlit lamp (track only, no numeral), "Joining the room…" under it in `role="status"`                                                                              |
| Not found, removed, banned | `RoomGone` replaces the body: an unlit mini lamp, a heading and one sentence (7), a primary "Back to rooms". Driven by the store (5.15), not toasts                              |
| Ready (idle)               | unlit ring (track only), numeral = focus length + "min", "Ready", "Session 1 of 4" (not "0 of 4"); host sees Start                                                               |
| Focus running              | arc in work, glow breathing (Night), pool, "Focus"                                                                                                                               |
| Paused                     | arc held, glow still and at 50%, "Paused" with `Pause`, primary says Resume                                                                                                      |
| Short break, long break    | arc in break or long, "Short break" or "Long break"; the glow does not breathe on breaks (rest is still)                                                                         |
| Phase end                  | the exhale (6.6), and a line for 5 s under the controls in a polite live region: "Focus done. Break for 5 minutes." (from `lastPhaseComplete`, which was stored and never shown) |
| Alone                      | the orbit holds one pip; the presence line says "Just you so far" with a Copy invite `Button` (ghost)                                                                            |
| Guest                      | no controls, "{{host}} runs the timer."                                                                                                                                          |
| Reconnecting, lost         | the shared banner (now a row, 5.1); the lamp keeps its last state, the glow stops                                                                                                |
| Peer wait                  | the shared overlay with the heading "Room paused" (5.14)                                                                                                                         |
| Quiz open                  | 5.9                                                                                                                                                                              |
| Lamp view                  | 5.6                                                                                                                                                                              |

### 5.6 Lamp view (chunk 2)

A way to put the room away and keep only the light, for an hour of reading.

- **Enter:** the Lamp view control, the key `F` anywhere in the room outside a text field, or automatically when focus
  starts if "Lamp view on focus" is on (5.8).
- **What it is:** a layout state on the room (`data-view="lamp"`), not an overlay: the header, side columns and tab bar
  get `inert` and fade out; the stage takes the whole viewport; the lamp grows to the view size; the room name sits
  above it in `--rms-type-title` and the phase line under it; only "Leave lamp view" (ghost `Button`, `X` glyph)
  remains, at the block-end of the stage. Host controls are hidden (the host leaves the view to act); the key Space
  still pauses and resumes for the host, announced by the live region.
- **Leave:** the button, `Escape`, or `F`. Focus returns to the control that entered.
- **Wake lock:** while in lamp view and a phase is running, `requestScreenWakeLock()` from `lib/shared/platform.ts`
  keeps the screen on; it is released on leave, pause or unmount (it re-acquires on visibility as that helper does).
- **No browser fullscreen.** The view lives inside the page; the reader can still use the browser's own fullscreen.

### 5.7 The edge readout (chunk 2, `room/EdgeReadout.tsx`)

When the lamp is out of view the time is still one glance away.

- **Desktop:** when the stage's lamp is not visible (`useOnScreen` false: the quiz has taken the stage, or a short
  window scrolled the stage), a pill fixed to the inline-end edge of the stage column, vertically centred: a 28 px mini
  ring above the minutes ("24" in `--rms-type-data`, "min" under it), 1 px edge rim, desk ground, radius pill, 44 px
  wide. It is a button: pressing it scrolls the lamp into view (or, during a quiz, does nothing but name itself). No
  rotated text.
- **Phone:** the header chip described in 5.4.
- **The document title** reads "24 min left · RMH Study" while a phase runs, updated once a minute, and returns to the
  route's title when idle, paused or on leave.
- Each new value swaps with a 400 ms fade (6.1); under Still it swaps at once.

### 5.8 Settings dialog (chunk 1 builds the dialog, chunk 2 adds the room section)

One kit `Dialog` with `container` from `useDialogHost('.rmhstudy-theme')` (so it renders inside the theme and takes its
palette; the old hand-rolled modal had no dialog role, no focus trap and no Escape). Title "Settings". Width 32rem at
1280; a full-width sheet from the bottom at 390 (the kit's small-screen dialog).

- **This room** (only inside a room, `roomSection` slot, chunk 2):
  - Host and idle: "Rhythm" `ChoiceGroup` (Classic, Deep work, Long haul, Custom; 5.11 has the numbers), and under
    Custom four kit `Slider`s with their values as text beside them: "Focus length" 5 to 120 min step 5, "Short break" 1
    to 30, "Long break" 5 to 60 step 5, "Sessions per long break" 1 to 12. Two kit `Switch`es: "Start breaks
    automatically", "Start focus automatically". A `Switch` "Public room" with the hint "Anyone can find and join it."
  - Not host, or the timer is running: the same controls, disabled, with the reason first in `--rms-type-meta` and a
    `Lock` glyph: "Only {{host}} can change these." or "Change these when the timer is stopped." (the old read-only list
    is gone). "Public room" stays live for the host while the timer runs, as the old public chip was.
  - Host: "Banned" with rows (name, date in `--rms-type-data`, Unban ghost `Button`) and the empty line "Nobody is
    banned." The shared `BanListModal` is no longer used by RMH Study.
- **On this device** (always):
  - "Appearance" `ChoiceGroup`: Night, Day, High contrast. It writes `rmhstudy-look` (3.1) and repaints at once.
  - `Switch` "Chime at phase end" (default off, 6.10).
  - `Switch` "Lamp view on focus" (default off).
- Values are sent as today (`ROOM_SETTINGS` for the room section); device settings are local.

### 5.9 Quiz (chunk 2)

- **Start dialog** (`QuizStartDialog`): kit `Dialog` with the same `container`, so it is no longer a white dialog with a
  blue button in Night. The deck `Select`, a "Questions" `ChoiceGroup` (5, 10, 15; replaces the radio pills), the
  private-deck `Checkbox`, Cancel and "Start quiz". States: loading (skeleton rows), no decks, error with retry.
- **During a quiz** the quiz panel takes the stage (in place of the lamp, not above it, so nothing is pushed below the
  fold); the lamp's time moves to the edge readout (5.7). The panel: "Question 2 of 10" in `--rms-type-label`, a seconds
  ring (a mini lamp in the accent, drawn from the question's 20 s) with "12 seconds left" as visible text in
  `--rms-type-meta` (announced at 10 and 5 s as today), the prompt in `--rms-type-heading` (`dir="auto"`), four option
  buttons (kit `Button`, outline, full width, 56 px, with `aria-pressed`) whose states carry glyph and word (3.5).
- **Reveal:** each option shows "{{count}} chose this" in `--rms-type-data`, the answer gets `Check` and "Answer", a
  wrong pick gets `X` and "Your pick", and one sentence ("You got it right.", "Not this time.", "You did not answer.").
  Standings as an ordered list with scores in mono.
- **Ended:** "Final standings", the list, the host's "Close the quiz". The lamp returns to the stage with the scene
  cross-fade (6.5).
- The 1 s question countdown stays a `setInterval`, text only, cleared when the question closes or the tab hides.

### 5.10 Presence: making studying together visible (chunk 2)

- **The client now sends status.** A new hook `room/useRoomStatus.ts` emits `ROOM_STATUS` (the event exists and was
  never sent, which is why every dot was grey): `studying` while the phase is `working`, not paused and the tab is
  visible; `break` during either break; `idle` when idle or paused; `away` when the tab has been hidden for 60 s. It
  emits on change only, at most once every 2 s (trailing), and once on join. No new event.
- **The server limits it.** `server/socket-server/config.ts` gains
  `'rmhstudy:room:status': { max: 30, windowMs: 60_000 }` beside the chat rule, and the handler in
  `server/socket-server/handlers/rmhstudy.ts` checks it with the same `checkRateLimit` call the other handlers use,
  dropping (not erroring) a status over the limit. It still broadcasts only when the status changes.
- **The orbit** (`room/PresenceOrbit.tsx`, `aria-hidden`): one pip per member on the lamp's orbit, evenly spaced from 12
  o'clock in join order, 24 px at 1280 and 20 px at 390: the avatar (`UserAvatar`, `useFreshUser` data) or initials on
  surface-2, inside a 2 px ring that carries the status (3.5). A pip arriving pops (6.3); a member leaving fades. The
  orbit is decoration: everything it says is in the roll.
- **The roll** (`room/PeopleRoll.tsx`): heading "In the room" with the count in `--rms-type-data`; one row per member:
  avatar 32 px, name (`dir="auto"`, truncates), `Crown` and "Host" for the host, the status word with its glyph in
  `--rms-type-label`, tasks "3 of 5" in `--rms-type-data` right-aligned in a fixed-width column so every row lines up
  (they did not). For the host, each other member's row ends in a 44 px "More for {{name}}" `IconButton` (`Ellipsis`)
  opening the kit `Menu` with "Remove from room" and "Ban" (danger): always visible, reachable by keyboard and touch
  (the old kick and ban were hover-only, 16 px, invisible on a phone).
- **Ban confirm:** kit `Dialog` (same host), title "Ban {{userName}}?", the existing description, an optional reason
  `Input`, Cancel and a danger "Ban" `Button`.
- **The presence line** under the lamp: "3 studying" when anyone studies, otherwise "4 in the room".

### 5.11 Landing (chunk 3)

```
1280                                                      390
┌ header: ← RMH Study                       ● [⚙] ┐      ┌ ← RMH Study  ● [⚙] ┐
│ Study together                    🔥 12-day streak │    │ Study together      │
│ Start a room, share the code…                      │    │ Start a room, …     │
├───────────────────────────────┬────────────────────┤    │ 🔥 Study today …    │
│ START A ROOM                  │ JOIN WITH A CODE   │    │ ┌ START A ROOM ───┐ │
│  ╭───────╮  Rhythm            │ [ABC123   ] [Join] │    │ │   ╭──────╮      │ │
│  │ 2h10  │  [Classic|Deep|…]  │ ROOMS OPEN NOW  ↻  │    │ │   │ 2h10 │      │ │
│  ╰───────╯  25 min focus, …   │ ◔ Maya's room  12m │    │ │   ╰──────╯      │ │
│             [ Open a room ]   │ ◔ Sam's room    4m │    │ │ [Classic|Deep…] │ │
├───────────────────────────────┴────────────────────┤    │ │ [ Open a room ] │ │
│ STUDY WITH A BUDDY …                               │    │ └─────────────────┘ │
├──────────────┬──────────────┬──────────────────────┤    │ JOIN WITH A CODE …  │
│ Flashcards › │ Exam planner›│ Focus history ›      │    │ ROOMS OPEN NOW …    │
└──────────────┴──────────────┴──────────────────────┘    └─────────────────────┘
```

- **Order** (both widths): title and lede; the streak prompt; Start a room; Join with a code; Rooms open now; Study with
  a buddy; the desk links. At 390 the fold now holds the title, the lede and the start of the Start a room sheet (the
  old fold held only the hero and three link rows). "How it works" is removed: the form says it.
- **Title:** "Study together" in `--rms-type-display`, the lede in `--rms-type-lede` (max 36rem). At 1280 the streak
  prompt (`StudyStreakPrompt`, `Flame` in the accent) sits at the inline end of the title row; at 390 under the lede. It
  reserves its block size while the history query loads, so it no longer shifts the page.
- **Start a room** (a desk sheet, radius sheet): the rhythm ring and the choice.
  - **Rhythm ring** (`landing/RhythmRing.tsx`, `aria-hidden`): one cycle drawn as a ring, 200 px at 390 and 240 px at
    1280, each focus round an arc in the work line, each short break a gap arc in the break line, the long break in the
    long line, lengths in proportion to minutes, 2 px gaps between segments; the centre shows the cycle's length ("2 h
    10 min" in serif, "a cycle" in `--rms-type-label`). It re-proportions when the rhythm changes (6.4).
  - **Rhythm** `ChoiceGroup`: Classic (25 min focus, 5 short, 15 long, 4 sessions), Deep work (50, 10, 30, 3), Long haul
    (90, 20, 30, 2), Custom. One line under it says the numbers ("25 min focus, 5 min breaks, 15 min long break after
    4"). Custom opens the four kit `Slider`s in place (the native range inputs with dark tracks in Day are gone), each
    with its value as text. One table of limits and presets, `lib/rmhstudy/rhythm.ts` (pure, chunk 1), serves the
    landing and the room settings: focus 5 to 120 step 5, short 1 to 30, long 5 to 60 step 5, sessions 1 to 12, all
    inside the server's clamps.
  - **Open a room**: kit primary `Button`, full width at 390, disabled until connected with the connection line beside
    it ("Connecting…" with the kit `Spinner`, static under Still) instead of dimming the whole form to 50%. The payload
    is unchanged (`autoStartBreaks: true`, `autoStartWork: false`).
- **Join with a code:** one kit `Input` (label "Room code", 6 characters, mono, uppercased, `autocomplete="off"`,
  `enterkeyhint="go"`) and "Join". Errors under the field with `CircleAlert`.
- **Rooms open now:** heading with a Refresh `IconButton`; rows as kit `ListRow` (one control each): a 28 px mini lamp
  showing the room's phase and time left, "{{host}}'s room" in `--rms-type-heading`, a meta line "Focus · 12 min left ·
  3 people" with the phase word, and a chevron. Empty: an unlit mini lamp and "No open rooms right now. Open one and
  others can find it." The 10 s browse stays, paused while the tab is hidden.
- **Study with a buddy** (`BodyDoublePanel`): a desk sheet, no glass. The eight subject chips become the kit
  `FilterChips` row (the same `aria-pressed` semantics, 44 px, scrolling sideways at 390), the custom subject a kit
  `Input`, the 25 or 50 minute choice a `ChoiceGroup`, "When" a kit `Select`. Waiting rows with Cancel as ghost
  `Button`s; matched rows as `ListRow` links. The POST, DELETE, polling and match toast behave as today; the toast moves
  to the app toaster.
- **Desk links:** three kit `ListRow` links in a three-column grid at 1280, stacked at 390: Flashcards ("Drill solo with
  spaced repetition and an AI tutor."), Exam planner, Focus history, each with its glyph and a chevron that mirrors.

### 5.12 History (chunk 3)

- **Title row:** "Focus history" in `--rms-type-title`, the week `Select` (kit) at the inline end.
- **The week shelf** (`history/WeekShelf.tsx`): seven vessels in a row, one per day of the reader's week (`firstDay`
  from the locale, as today), each a rounded cell (`--rms-radius-cell`, 1 px edge) filled from the bottom to its minutes
  over the week's largest day (or the goal's daily pace, whichever is larger), in `--rms-work-fill` with its line edge
  in Day. Over each vessel its minutes in `--rms-type-data`; under it the weekday (from `Intl.DateTimeFormat`,
  `--rms-type-label`). Today is outlined in the accent, labelled "Today", and breathes twice (6.2). A dashed accent line
  crosses the shelf at the goal's daily pace (weekly goal over 7) when a goal is set, with the legend "Daily goal pace".
  The kit `BarChart` it replaces stays available to the rest of the site. The shelf has an accessible table (visually
  hidden: day, minutes) and the existing `week-summary` sentence as its description. Heights: 220 px at 1280, 168 px
  at 390.
- **Figures** beside the shelf at 1280 (a 2fr / 1fr grid), under it at 390: this week's total in `--rms-type-display`
  ("6 h 20 min"), last week under it in ink-2, the goal (`FocusGoal`: a 6 px bar in the accent on the desk with "4 h of
  8 h" and "Goal reached for this week." or "{{left}} to go this week."), the streak (`Flame`, "12 days", longest under
  it), the break ratio sentence. As a `<dl>` (term in `--rms-type-label`, value in serif).
- **The year band:** the kit `DayHeatmap` (`--heat-ink` accent on the desk) inside the kit `HorizontalScroller` at 390,
  scrolled to its end (today) with the scroller's edge fade, so cells keep a legible size; the `year-summary` sentence
  above it. It wipes in (6.2).
- **Records:** four figures in a row at 1280, two by two at 390, values in serif.
- **Sessions:** at 1280 a table (Date, Start time, Focus, Break, Pomodoros, Room) with numbers in mono, right-aligned;
  at 390 stacked rows (date and start time on the first line, focus minutes in `--rms-type-data` at the inline end, then
  break, pomodoros and room as one meta line), so nothing scrolls sideways (Pomodoros and Room were hidden off-screen).
  "Show more" ghost `Button`.
- **States:** loading uses skeletons shaped like the shelf, the figures and the band (kit `Skeleton`, under real
  headings, with the arrival tools); empty shows only the empty state (an unlit lamp, "No focus time yet", the sentence
  and "Go to rooms"), not the zero dashboard under it; error shows `CircleAlert`, the sentence and "Try again" (kit
  primary, now the room's ink). Goal toasts move from `@/lib/toast` to the app toaster (`AppToaster` via
  `lib/shared/app-toast.ts`), so they take the room's palette.

### 5.13 Planner (chunk 3)

- **Title row:** "Exam planner" in `--rms-type-title`, the plan `Select`, "New plan" (`Button`), Delete plan
  (`IconButton`, `Trash2`, with the shared confirm through a kit `Dialog` in the host).
- **1280:** two columns, 5fr form and 7fr ledger. **390:** kit `Tabs` "Plan" and "Edit" (a switcher is a tab strip),
  opening on Plan when a saved plan exists and on Edit for a new one.
- **Form** (a desk sheet): Plan name, Exam date (kit `Input type="date"`), Topics as rows that wrap at 390 (name on its
  own line; hours `Input` and the confidence kit `Slider` with its value as a word, "Shaky" to "Solid", on the next;
  Remove `IconButton`), "Add topic" ghost; "Hours you can study per weekday" as seven number fields labelled with
  `Intl.DateTimeFormat(locale, { weekday: 'short' })` (seven across at 1280, four and three at 390; the hardcoded
  English `WEEKDAYS` are gone); Save plan. The 491 px overflow at 390 cannot recur: no fixed grid columns.
- **Ledger:** the countdown "12 days to the exam" in `--rms-type-title`; the shortfall as a notice with `CircleAlert`
  ("This plan is 6 hours short. Add study time or cut a topic."); then day rows: the date (weekday and date from `Intl`,
  "Today" chip on today), the day's total "2 h 30 min" in `--rms-type-data`, and its blocks. Each block is a row: a bar
  whose length is its minutes over the plan's longest block (`--rms-work-fill`, radius cell, line edge in Day), the
  topic (`dir="auto"`), the duration in `--rms-type-data` (through `t()` plurals, no hardcoded h and m), and one 44 px
  `IconButton` (`Play`, label "Start {{topic}}, {{minutes}} min") that opens a room as today
  (`sessionsBeforeLongBreak: 1`, `workDurationMs` clamped to 1 to 120 min). Review blocks use the break fill.
- Toasts move to the app toaster, as in history.

### 5.14 Kit additions and shared edits

- **`ChoiceGroup` joins the kit** (`components/ui/choice-group.tsx`, chunk 1). The RMH Calculator spec defines it as a
  feature-local part "until a second product needs it"; RMH Study is the second. API and behaviour exactly as that
  spec's 5.6 (a `role="radiogroup"` of kit `Button`s with `role="radio"` and `aria-checked`, one tab stop, arrows and
  `Home`/`End`, equal widths, the thumb moved by `translateX(calc(var(--choice-index) * 100%))` and negated under
  `:dir(rtl)`, weight 600 and a `Check` glyph on the chosen option, 44 px under a coarse pointer and 32 px with a 44 px
  `::before` hit on a fine one), plus `data-slot="choice-group"` and two custom properties a host may point:
  `--choice-thumb` (default `var(--site-text)`) and `--choice-thumb-ink` (default `var(--site-bg)`); the track is
  `--site-bg` with a `--site-border` edge. If the calculator's chunk 1 has merged first, study chunk 1 moves its file
  with `git mv` to the kit, re-points `ModelToggle`'s import and keeps
  `components/ui/__tests__/group-conversions.test.tsx` passing; if not, the calculator's chunk imports the kit one.
  Either way one file. Its line goes in `docs/design-language.md` section 5.
- **`useOnScreen`** (an `IntersectionObserver` boolean that follows the element in and out, unlike
  `hooks/useNearViewport`, which latches) goes in `hooks/useOnScreen.ts` by the same rule (the calculator spec names it
  too).
- **`ChatPanel`** (shared; also used by RMH Type and Altair): the send button gets `aria-label` from an existing "Send"
  key in ChatPanel's namespace (or a new one there). Nothing else in it changes; the colour fix is the aliases in 3.3.
- **`PeerWaitOverlay`** (shared): an optional `heading` prop through `AppShell`'s `realtime` props, default unchanged
  ("Game paused"); RMH Study passes "Room paused".
- **`BanListModal`** (shared): RMH Study stops using it (5.8); RMH Tube and RMH Type keep it unchanged.

### 5.15 Socket notices (chunk 2)

`lib/rmhstudy/socket.ts` stops raising English toasts (they could never be translated: the i18n extractor reads only
`app/`, `components/` and `features/`). It records them in the store instead:
`notice: { kind: 'phase-done' | 'kicked' | 'error'; code?: RmhStudyErrorCode } | null` and
`roomGone: 'not-found' | 'kicked' | 'banned' | null`. A component, `room/RoomNotices.tsx`, renders them through `t()`:
`ROOM_NOT_FOUND` and `BANNED` set `roomGone` (5.5), `ROOM_KICKED` sets `kicked`, `ROOM_FULL`, `NOT_HOST`,
`TIMER_ACTIVE`, `RATE_LIMITED`, `INVALID_PAYLOAD`, `AUTH_REQUIRED` and `QUIZ_REFUSED` become app toasts with their own
keys (7). Phase-end toasts are replaced by the phase-end line (5.5) and `useStudyActivityNotification` (unchanged).

### 5.16 Keyboard and screen reader, room

| Key                       | Does                                                                     |
| ------------------------- | ------------------------------------------------------------------------ |
| `F`                       | lamp view in and out (outside text fields)                               |
| `Escape`                  | leaves lamp view; closes a dialog or menu (kit)                          |
| `Space` (host, lamp view) | pause or resume                                                          |
| Tab order                 | header, tasks, stage (controls), roll, chat; on a phone the tab bar last |

Landmarks: `main` holds the stage; the tasks and the roll are `section`s with headings; the timer's minute summary and
the phase-end line are polite live regions; nothing announces every second.

---

## 6. Motion

Motion is time made visible: the light burns down because the minutes pass, breathes only while the room is focusing,
and exhales when a phase ends. Everything else answers the hand and settles. At rest, outside a running focus, the room
is still.

### 6.1 Tokens

CSS custom properties on `.rmhstudy-theme` in `styles/base.css`. Curves reuse site tokens where one exists
(`app/globals/tokens-themes.css`, `lib/motion.ts`); two are new and come from the references with their numbers.

| Token               | Value                                   | From                                                          | Used by                                                      |
| ------------------- | --------------------------------------- | ------------------------------------------------------------- | ------------------------------------------------------------ |
| `--rms-ease-ui`     | `var(--ease-morph)` (0.32, 0.72, 0, 1)  | SevenGrid, 586 slots                                          | hover, press release, choice thumb, tab panels, menus        |
| `--rms-ease-press`  | `cubic-bezier(0.2, 0, 0, 1)`            | SevenGrid's emphasised curve (= `EASE.globe`)                 | transforms: shelf fills, ring re-proportion, pip settle      |
| `--rms-ease-reveal` | `cubic-bezier(0.16, 0.84, 0.24, 1)`     | TYSHA's reveal (new)                                          | arrival rise and unblur, the ring's draw                     |
| `--rms-ease-scene`  | `var(--ease-in-out)` (0.65, 0, 0.35, 1) | Trío de Eclipses' scene change                                | lamp view in and out, the phase colour cross-fade            |
| `--rms-ease-breath` | `ease-in-out`                           | Trío de Eclipses' corona                                      | the breath, today's two breaths                              |
| `--rms-ease-pop`    | `cubic-bezier(0.34, 1.56, 0.64, 1)`     | SevenGrid's spring, small pops only (new)                     | a presence pip arriving                                      |
| `--rms-t-press`     | `140ms`                                 | SevenGrid's shortest common slot                              | pressed fill, checkbox, menu item                            |
| `--rms-t-hover`     | `200ms`                                 | SevenGrid's most common slot                                  | hover fills and edges                                        |
| `--rms-t-ui`        | `240ms`                                 | SevenGrid                                                     | choice thumb, tab panel, dialog content                      |
| `--rms-t-shape`     | `320ms`                                 | SevenGrid                                                     | the rhythm ring re-proportioning, slider-driven ring changes |
| `--rms-t-swap`      | `400ms` (`ease`)                        | TYSHA's badge swap                                            | the minute step, the edge readout value                      |
| `--rms-t-reveal`    | `1100ms`                                | TYSHA (opacity and blur), Trío (scene), SevenGrid (year wipe) | arrival fade and unblur, the ring's draw, the year band wipe |
| `--rms-t-rise`      | `1300ms`                                | TYSHA's heading transform                                     | arrival travel                                               |
| `--rms-t-scene`     | `1400ms`                                | Trío de Eclipses                                              | lamp view, the phase colour cross-fade, the exhale           |
| `--rms-t-fill`      | `520ms`                                 | SevenGrid's cell base                                         | shelf vessels, planner bars                                  |
| `--rms-t-breath`    | `6s` (alternate)                        | Trío de Eclipses' corona                                      | the glow while focus runs                                    |
| `--rms-t-today`     | `2.4s` (2 iterations)                   | SevenGrid's today                                             | today's vessel and planner day                               |
| `--rms-stagger`     | `90ms`                                  | TYSHA's rows                                                  | arrival lines, orbit pips                                    |
| `--rms-stagger-col` | `62ms`                                  | SevenGrid's columns                                           | shelf vessels                                                |
| `--rms-stagger-row` | `36ms`                                  | SevenGrid's rows                                              | planner rows, roll rows, open-room rows                      |
| `--rms-depth-near`  | `1.7px`                                 | Trío de Eclipses' near corona layer                           | the glow's pointer drift                                     |
| `--rms-depth-far`   | `4.3px`                                 | Trío de Eclipses' far layer                                   | the pool's pointer drift                                     |

The JS side (`components/rmhstudy/motion.ts`, chunk 1) exports the numbers script needs (`SWAP_MS`, `SCENE_MS`,
`STATUS_DEBOUNCE_MS`, `AWAY_AFTER_MS`) and `isStill()` (re-exporting `motionStill()` from `lib/appearance/prefs.ts`).
`lib/motion.ts` gains `EASE.reveal = [0.16, 0.84, 0.24, 1]` beside `EASE.globe`, so the new curve has one number in CSS
and one in JS.

### 6.2 Keyframes (ten, each registered)

Each is declared inside `html:not([data-jelly-motion='still']) .rmhstudy-theme { ... }` blocks, so under Still none
exists and nothing needs `!important` to stop it. `lib/__tests__/keyframes-sanctioned.test.ts` gains each row in the
chunk that adds it:

| Name              | Chunk | What                                                                                      | Reason line for the register                                                                                         |
| ----------------- | ----- | ----------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------- |
| `rmhstudy-breath` | 1     | `scale` 1 to 1.035, 6 s ease-in-out, alternate, infinite                                  | RMH Study lamp glow breathes while focus runs; stops when paused, on a break, hidden, offscreen and under Still      |
| `rmhstudy-exhale` | 1     | glow `scale` 1 to 1.08 to 1 and opacity 1 to 0.4 to 1, 1400 ms                            | RMH Study lamp flares once when a phase ends; one-shot; off under Still                                              |
| `rmhstudy-draw`   | 1     | `stroke-dashoffset` from `var(--draw-from, 1)` to `var(--draw-to)`, reveal curve          | RMH Study ring and rhythm ring draw from 12 o'clock on arrival and phase change; one-shot; drawn at once under Still |
| `rmhstudy-step`   | 1     | from `translate: 0 var(--step, 24px)` and opacity 0, 400 ms ease                          | RMH Study minute numeral and edge readout value arrive when the minute changes; one-shot; off under Still            |
| `rmhstudy-rise`   | 1     | from `translate: 0 16px`, `filter: blur(6px)` and opacity 0; transform 1300, rest 1100 ms | RMH Study arrival of titles, sheets and rows (TYSHA's reveal); one-shot; off under Still                             |
| `rmhstudy-scene`  | 2     | from `filter: blur(8px)` and opacity 0, 1400 ms scene curve                               | RMH Study lamp view cross-fade in and out; one-shot; off under Still                                                 |
| `rmhstudy-pip`    | 2     | from `scale: 0.78` and opacity 0, 420 ms pop curve                                        | RMH Study presence pip arrives on the lamp's orbit; one-shot; off under Still                                        |
| `rmhstudy-fill`   | 3     | from `scale: 1 0` (origin block-end), 520 ms press curve, delay by column                 | RMH Study week shelf vessels and planner bars fill to their level; one-shot; drawn full under Still                  |
| `rmhstudy-today`  | 3     | `outline-color` accent to a 30% mix and back, 2.4 s ease-in-out, 2 iterations             | RMH Study today's vessel breathes twice then stops (SevenGrid); bounded; off under Still                             |
| `rmhstudy-wipe`   | 3     | `clip-path: inset(0 100% 0 0)` to `inset(0)`, 1100 ms ui curve (mirrored under rtl)       | RMH Study year band wipes in; one-shot; off under Still                                                              |

### 6.3 Arrival

- **Room:** the ring draws from 12 o'clock to the current remaining fraction over 1100 ms on the reveal curve; the pips
  arrive on the orbit 90 ms apart with the pop; the side columns rise (16 px, unblur) 90 ms after the stage. The numeral
  never waits: it renders at once (it is the page's largest content), so arrival never delays LCP.
- **Landing:** title, lede, and each sheet rise 90 ms apart; the rhythm ring draws; open-room rows step 36 ms. Titles
  rise by transform and blur only, never from opacity 0 (so they still count as painted).
- **History:** the shelf fills column by column (62 ms each on a 520 ms base), then today breathes twice; the band wipes
  1100 ms; the figures rise. **Planner:** day rows step 36 ms; bars fill.
- Data that arrives later (rooms open now, history query) arrives with `useArrival`/`useArrivingKeys` as today, and the
  skeletons hold their shape so nothing shifts (`arrival-coverage` keeps passing).

### 6.4 Pointer and press

- Kit controls keep their own press and hover. Unit rows: hover fill on surface over 200 ms on the ui curve; pressed
  fill 140 ms.
- **Pointer depth on the lamp:** under `(pointer: fine)` only, a `pointermove` listener on the stage (passive, no rAF)
  writes `--px` and `--py` (−1 to 1) on the stage; the glow translates by `--rms-depth-near` times those, the pool by
  `--rms-depth-far`, both opposite to the pointer, over 200 ms. The disc, ring and numeral never move. Off under Still
  and while paused.
- **The rhythm ring** re-proportions over 320 ms on the press curve when the choice or a slider changes (each arc's
  `stroke-dasharray` and rotation transition).
- **The choice thumb** slides 240 ms on the ui curve.

### 6.5 How one view becomes the next

- **Phase change:** the ring's colour, the pool and the glow cross-fade to the new phase over 1400 ms on the scene curve
  (custom properties registered with `@property` as `<color>` so they interpolate); the arc refills by drawing from 12
  o'clock (1100 ms reveal), after the exhale.
- **Lamp view in and out:** the side columns and header fade and blur out, the stage's lamp scales to its new size, the
  room name and leave control rise in, all on the scene curve over 1400 ms. Where supported, a same-document
  `document.startViewTransition` carries the lamp between its two sizes (the lamp has `view-transition-name: rms-lamp`);
  without it the keyframes above do the same.
- **Quiz in and out:** the lamp and the quiz panel cross-fade on the stage (`rmhstudy-scene`), and the edge readout
  steps in.
- **Phone tabs:** the kit `Tabs` panel change (no extra motion).
- **Pages** (landing, room, history, planner): the router's transition as today; each page's arrival (6.3) does the
  rest.

### 6.6 Signature: the lamp

The room's light is its clock.

1. **Burn.** While a phase runs, the arc shortens from 12 o'clock clockwise as the server's tick arrives. Each tick sets
   `stroke-dashoffset` with no transition: at 440 px a 25-minute focus moves the arc 0.92 px a second, under the eye's
   notice and one paint of the ring a second. A jump (skip, reset, settings change, join mid-phase) eases over 600 ms on
   the press curve instead.
2. **Breath.** While focus runs and is not paused, the Night glow (and in Day the pool) breathes, scale 1 to 1.035, a 6
   s half-cycle: five breaths a minute, a resting rate you can breathe with. Breaks do not breathe; rest is still.
3. **Minute.** When the minutes change, the new numeral steps in 24 px and fades in over 400 ms; the seconds change in
   place (tabular, no motion).
4. **Exhale.** When a phase ends the glow flares once (1400 ms), the colour cross-fades to the next phase, the arc draws
   itself full from 12 o'clock, and the phase-end line appears. If the chime is on, it sounds once (6.10).
5. **The people.** Pips settle onto the orbit as people arrive; a pip's ring takes its status colour over 200 ms when
   someone starts or stops.

### 6.7 The still path (Globe motion: Still)

Nothing is lost:

| Moving                     | Under Still                                                              |
| -------------------------- | ------------------------------------------------------------------------ |
| Arrival (rise, pips, draw) | none; everything in place, the ring at its current fraction              |
| Burn                       | unchanged (one step a second is not motion; it is the timer); jumps snap |
| Breath                     | none; the glow is drawn at rest                                          |
| Minute step                | the numeral changes in place                                             |
| Exhale and colour fade     | the new phase's colour at once; the phase-end line still shows for 5 s   |
| Pointer depth              | off                                                                      |
| Lamp view                  | the layout switches at once; no blur, no view transition                 |
| Edge readout swap          | at once                                                                  |
| Rhythm ring, choice thumb  | jump                                                                     |
| Shelf fills, bars          | drawn full                                                               |
| Today's two breaths        | none; the outline and the word "Today" carry it                          |
| Year band wipe             | none                                                                     |
| Spinner while connecting   | the kit `Spinner`'s still form; the word "Connecting…" carries it        |

CSS is gated by the selector (6.2). JS reads `isStill()` before `startViewTransition`, before attaching the pointer
listener, and for scroll behaviour (`'auto'`).

### 6.8 Loops and when they stop

| Loop                                       | Runs while                      | Stops                                                                                                                                                                          |
| ------------------------------------------ | ------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| The breath                                 | focus is running and not paused | pause, a break, idle; the lamp off screen (`useOnScreen` sets `data-offscreen`, `animation-play-state: paused`); the tab hidden; Still (not declared); High contrast (no glow) |
| Today's breath                             | two iterations after arrival    | by itself after 4.8 s                                                                                                                                                          |
| Browse rooms (`setInterval` 10 s, network) | the landing is open             | the tab hidden (skips while hidden); unmount                                                                                                                                   |
| Quiz countdown (`setInterval` 1 s, text)   | a question is open              | the question closes; unmount                                                                                                                                                   |
| Status debounce (timer, 2 s)               | a status change is pending      | sent; unmount                                                                                                                                                                  |

There is no `requestAnimationFrame` in the unit, no canvas and no WebGL. The server's 1 s tick re-renders the lamp only:
chunk 2 moves the tick's subscribers so the tick updates the lamp and the edge readout, not the whole room (the room
page re-rendered every second before).

### 6.9 Cost and dependencies

- **Dependencies:** none added. CSS animations, `@property`, `IntersectionObserver`, view transitions (progressive) and
  the Screen Wake Lock (through `lib/shared/platform.ts`) are native. No framer-motion added to the unit.
- **Bytes:** Literata Latin 52,496 B, preloaded; other Literata subsets fetched only for their glyphs. New JS (Lamp,
  ChoiceGroup, PhaseGlyph, PresenceOrbit, RhythmRing, WeekShelf, the room parts): budget +14 KB gzip across the route's
  chunks, measured from `pnpm build` in each chunk's pull request against `scripts/check-bundle-budget.ts`.
- **Frame time, measured in each chunk's pull request** with a Chrome performance trace of the 1280 room at 4x CPU
  slowdown over 30 s of focus: the breath is a transform on one composited layer (no main-thread work per frame); the
  burn repaints the ring's box once a second; the minute step and the exhale are one-shots on small layers; a tick costs
  under 2 ms of scripting (it re-renders the lamp only). Lamp view's blur cross-fade paints for at most 1.4 s per
  toggle. The pointer depth writes two custom properties per `pointermove` and repaints nothing (transforms).
- **Network:** status emits at most one every 2 s and 30 a minute per member (5.10).

### 6.10 Sound

The chime (off by default, "Chime at phase end" in Settings) is one short synthesised tone through `getAudioContext()`
in `lib/shared/platform.ts` (no audio file, no new `AudioContext`): a soft two-partial bell, 600 ms, gain 0.12, a lower
pitch for a break starting than for focus starting. It plays only on a phase end the reader saw happen in this tab, at
most once per phase, never while the tab is hidden (the system notification from `useStudyActivityNotification` covers
that). It is not motion and plays under Still.

---

## 7. Words

Every string through `t()` with a literal `defaultValue`; changed wording is a new key; `pnpm i18n:extract` in each
chunk. Budgets from design.md section 6: a button at most three words, a label four, a heading eight, a toast or empty
state two short sentences, an error two sentences. None uses an em dash, an exclamation mark, a mid-sentence colon,
hype, "not X but Y" or interface-explaining text. Headings and labels in sentence case (the old "Create Study Room",
"Public Study Rooms", "My Tasks", "Room Settings", "MEMBERS (n)" go). Existing keys are reused where their words still
fit (`start`, `pause`, `resume`, `skip`, `reset`, `join`, `cancel`, `hosts-room`, `session-counter`, `phase-ready`,
`ban-confirm-title`, `ban-confirm-desc`, `field-ban-reason`, `field-new-task`, `field-room-code`, `unban`,
`open-flashcards`, `refresh`, `n-minutes`, the whole of `rmhstudy-focus` except where listed, the whole of `room-quiz`
except where listed).

**`c-rmhstudy`, chunk 1** (shell, lamp, settings device section, phase words)

| Key                   | English                                                                               |
| --------------------- | ------------------------------------------------------------------------------------- |
| `settings`            | Settings                                                                              |
| `settings-device`     | On this device                                                                        |
| `look`                | Appearance                                                                            |
| `look-night`          | Night                                                                                 |
| `look-day`            | Day                                                                                   |
| `look-contrast`       | High contrast                                                                         |
| `chime`               | Chime at phase end                                                                    |
| `lamp-on-focus`       | Lamp view on focus                                                                    |
| `phase-focus`         | Focus                                                                                 |
| `phase-short`         | Short break                                                                           |
| `phase-long`          | Long break                                                                            |
| `phase-paused`        | Paused                                                                                |
| `unit-min`            | min                                                                                   |
| `lamp-left_one`       | {{phase}}. {{count}} minute left.                                                     |
| `lamp-left_other`     | {{phase}}. {{count}} minutes left.                                                    |
| `doc-title_one`       | {{count}} min left · RMH Study                                                        |
| `doc-title_other`     | {{count}} min left · RMH Study                                                        |
| `rhythm`              | Rhythm                                                                                |
| `preset-classic`      | Classic                                                                               |
| `preset-deep`         | Deep work                                                                             |
| `preset-long`         | Long haul                                                                             |
| `preset-custom`       | Custom                                                                                |
| `rhythm-line`         | {{focus}} min focus, {{short}} min breaks, {{long}} min long break after {{sessions}} |
| `focus-length`        | Focus length                                                                          |
| `short-length`        | Short break                                                                           |
| `long-length`         | Long break                                                                            |
| `sessions-per-long`   | Sessions per long break                                                               |
| `minutes-value_one`   | {{count}} min                                                                         |
| `minutes-value_other` | {{count}} min                                                                         |

**`c-rmhstudy`, chunk 2** (room)

| Key                    | English                                                          |
| ---------------------- | ---------------------------------------------------------------- |
| `leave-room`           | Leave room                                                       |
| `lamp-view`            | Lamp view                                                        |
| `lamp-view-leave`      | Leave lamp view                                                  |
| `settings-room`        | This room                                                        |
| `settings-host-only`   | Only {{host}} can change these.                                  |
| `settings-stop-first`  | Change these when the timer is stopped.                          |
| `auto-breaks`          | Start breaks automatically                                       |
| `auto-focus`           | Start focus automatically                                        |
| `public-room`          | Public room                                                      |
| `public-room-hint`     | Anyone can find and join it.                                     |
| `banned-heading`       | Banned                                                           |
| `banned-empty`         | Nobody is banned.                                                |
| `guest-line`           | {{host}} runs the timer.                                         |
| `studying_one`         | {{count}} studying                                               |
| `studying_other`       | {{count}} studying                                               |
| `in-room_one`          | {{count}} in the room                                            |
| `in-room_other`        | {{count}} in the room                                            |
| `just-you`             | Just you so far                                                  |
| `copy-invite`          | Copy invite                                                      |
| `invite-copied`        | Invite link copied.                                              |
| `people`               | People                                                           |
| `in-room-heading`      | In the room                                                      |
| `host`                 | Host                                                             |
| `status-studying`      | Studying                                                         |
| `status-break`         | On a break                                                       |
| `status-idle`          | Idle                                                             |
| `status-away`          | Away                                                             |
| `status-offline`       | Offline                                                          |
| `tasks-of`             | {{done}} of {{total}}                                            |
| `member-more`          | More for {{name}}                                                |
| `remove-member`        | Remove from room                                                 |
| `ban-member`           | Ban                                                              |
| `tasks-heading`        | Your tasks                                                       |
| `task-add`             | Add task                                                         |
| `task-delete`          | Delete {{task}}                                                  |
| `tasks-empty`          | No tasks yet. Add what you plan to finish.                       |
| `unread_one`           | {{count}} unread                                                 |
| `unread_other`         | {{count}} unread                                                 |
| `joining`              | Joining the room…                                                |
| `gone-not-found-title` | This room has closed                                             |
| `gone-not-found-body`  | The host left or the code is wrong. Open a room or join another. |
| `gone-kicked-title`    | You were removed from this room                                  |
| `gone-kicked-body`     | You can join another room or open your own.                      |
| `gone-banned-title`    | You can't rejoin this room                                       |
| `gone-banned-body`     | The host banned you from it. Other rooms are open to you.        |
| `back-to-rooms`        | Back to rooms                                                    |
| `done-focus_one`       | Focus done. Break for {{count}} minute.                          |
| `done-focus_other`     | Focus done. Break for {{count}} minutes.                         |
| `done-break`           | Break over. Focus when you're ready.                             |
| `done-long`            | Long break over. A new cycle starts.                             |
| `room-paused`          | Room paused                                                      |
| `error-room-full`      | This room is full. It holds 20 people.                           |
| `error-not-host`       | Only the host can do that.                                       |
| `error-timer-active`   | Stop the timer first.                                            |
| `error-rate-limited`   | That was too fast. Try again in a moment.                        |
| `error-invalid`        | That did not go through. Try again.                              |
| `error-auth`           | Sign in again to keep studying.                                  |
| `error-quiz-refused`   | The quiz could not start. Try another deck.                      |
| `readout-left_one`     | {{count}} min left                                               |
| `readout-left_other`   | {{count}} min left                                               |

**`room-quiz`, chunk 2:** `option-yours` "Your pick", `option-answer` "Answer", `questions-choice` "Questions" (reuses
`questions` if equal; the extractor keeps one).

**`c-rmhstudy`, chunk 3** (landing)

| Key                | English                                                           |
| ------------------ | ----------------------------------------------------------------- |
| `landing-title`    | Study together                                                    |
| `landing-lede`     | Open a room, share the code, and keep time with the people in it. |
| `start-heading`    | Start a room                                                      |
| `open-room`        | Open a room                                                       |
| `cycle`            | a cycle                                                           |
| `join-heading`     | Join with a code                                                  |
| `rooms-open`       | Rooms open now                                                    |
| `rooms-open-empty` | No open rooms right now. Open one and others can find it.         |
| `room-meta_one`    | {{phase}} · {{minutes}} min left · {{count}} person               |
| `room-meta_other`  | {{phase}} · {{minutes}} min left · {{count}} people               |
| `flashcards-line`  | Drill solo with spaced repetition and an AI tutor.                |

Retired by chunk 3 (no longer called; the extractor drops them): `how-it-works`, `how-step-1` to `how-step-5`,
`flashcards-subtitle`, `no-public-rooms`, `create-study-room`, `join-study-room`, `public-study-rooms`, the
`-rmh-study-landing` variants. Retired by chunk 2: `invite-link-copied`, `tab-cards`, `kick`, `members-count`,
`my-tasks`, `room-settings`, `settings-idle-only`, `joining-room`, `phase-short-break`, `phase-long-break`,
`phase-focusing`, `phase-focus-time`.

**`rmhstudy-focus`, chunk 3:** `shelf-today` "Today", `shelf-goal-pace` "Daily goal pace", `week-total` "This week",
`sessions-card-line` "{{focus}} focus · {{break}} break · {{pomodoros}} pomodoros". **`f-calendar`, chunk 3:**
`request-matched-room` "Matched. Your study room link is below." (replaces `request-matched`). **`f-tools`, chunk 3:**
`plan-short_one` "This plan is {{hours}} hour short. Add study time or cut a topic.", `plan-short_other` "This plan is
{{hours}} hours short. Add study time or cut a topic." (replace `plan-shortfall*`), `plan-days-left_one` "{{count}} day
to the exam", `plan-days-left_other` "{{count}} days to the exam", `plan-day-total` "{{duration}} planned",
`plan-start-block` "Start {{topic}}, {{minutes}} min", `plan-duration-hm` "{{hours}} h {{minutes}} min",
`plan-duration-m` "{{minutes}} min", `plan-tab-plan` "Plan", `plan-tab-edit` "Edit", `plan-confidence-shaky` "Shaky",
`plan-confidence-solid` "Solid".

The words baseline entries for `flashcards-subtitle`, `invite-link-copied`, `no-public-rooms`, `request-matched` and
`plan-shortfall`, `_one`, `_other` are deleted in the chunk that retires each key (9).

---

## 8. Link preview

- `/rmhstudy` keeps `appRouteHead('rmhstudy', ...)`: its title, canonical, breadcrumb JSON-LD and the shared app card at
  `/api/og/app/rmhstudy` (eyebrow "App", the catalog title and description, the catalog art, the shared frame; a card
  type does not improvise its own, design.md section 7). The room, history and planner stay `noindexHead`.
- The catalog entry (`lib/catalog/apps/rmhstudy.ts`) is corrected, because the card and the catalog read it:
  `description` "Study together in rooms with a shared Pomodoro timer, tasks, a room quiz and focus history." and a
  `longDescription` without the "study leaderboard" (no such screen exists): "Open a room, share the code and keep time
  together. See who is studying, keep your tasks beside the timer, quiz the room from your flashcards, and track your
  focus week by week." The catalog-contract snapshot updates in the same commit (chunk 1).
- The art stays the existing catalog picture (`/images/games/rmhstudy.webp`), already credited.
- For the owner: the route is signed-in only, so a link-preview bot gets the redirect to `/login` before any meta
  renders, and a pasted `/rmhstudy` link unfurls as the sign-in page. A public shell for signed-out visitors is an owner
  decision and is not in these chunks.

---

## 9. Gates and baselines

| Gate                                                   | Entry today                                                                                                                                                                      | Change, and the chunk                                                                                                                                                               |
| ------------------------------------------------------ | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `lib/__tests__/design-references-baseline.json`        | `"rmhstudy"`                                                                                                                                                                     | Deleted, with `components/rmhstudy/REFERENCES.md` written (done with this spec; `design-references.test.ts` passes).                                                                |
| `lib/__tests__/type-ratchet.test.ts`                   | no entry                                                                                                                                                                         | Counts 1 family (`Literata`), 0 widths. No baseline entry. Chunk 1.                                                                                                                 |
| `lib/__tests__/words-ratchet-baseline.json`            | `c-rmhstudy` em dash `flashcards-subtitle`, exclamation `invite-link-copied` and `no-public-rooms`; `f-calendar` `request-matched`; `f-tools` `plan-shortfall`, `_one`, `_other` | Chunk 2 deletes `invite-link-copied`; chunk 3 deletes the other six, each with the key it retires. No new entry.                                                                    |
| `lib/__tests__/keyframes-sanctioned.test.ts`           | no `rmhstudy-` row                                                                                                                                                               | Five rows in chunk 1, two in chunk 2, three in chunk 3 (6.2).                                                                                                                       |
| `lib/__tests__/css-split-contract.test.ts`             | `rmhstudy.css` 71 lines                                                                                                                                                          | Every new sheet under 1500 lines. `rmhstudy.css` becomes an entry of imports; add it to `ENTRIES` only if its imports follow that test's partial-directory shape.                   |
| `lib/__tests__/important-ratchet.test.ts`              | none                                                                                                                                                                             | Stays none: the High contrast primary pill wins by specificity, not `!important`.                                                                                                   |
| `lib/__tests__/raf-loop-allowlist.test.ts`             | none                                                                                                                                                                             | Stays none (no rAF anywhere).                                                                                                                                                       |
| `lib/__tests__/fouc-contract` and `lib/prepaint` tests | no `/rmhstudy` entry                                                                                                                                                             | Chunk 1 adds the `APP_ROUTE_THEME_BG` entry (3.1); the theme tests that list entries are run and updated if they enumerate them.                                                    |
| `lib/__tests__/persist-ratchet.test.ts`                |                                                                                                                                                                                  | `look.ts` uses `lib/core/persist.ts`; no raw `localStorage` plus `JSON.parse`.                                                                                                      |
| `lib/__tests__/audio-context-ratchet.test.ts`          |                                                                                                                                                                                  | The chime uses `getAudioContext()` (chunk 2).                                                                                                                                       |
| `lib/__tests__/catalog-contract.test.ts` snapshot      | the old description and longDescription                                                                                                                                          | Updated with 8 (chunk 1).                                                                                                                                                           |
| `lib/__tests__/arrival-coverage.test.ts`               | rmhstudy files that draw a `Skeleton`                                                                                                                                            | Every new file that draws a `Skeleton` uses an arrival tool (chunks 2, 3).                                                                                                          |
| `lib/__tests__/game-viewport-consistency.test.ts`      | `rmhstudy` in `FULLSCREEN_DIRS`                                                                                                                                                  | Holds: `100dvh` only, no `aspect-ratio` beside a clamp (the lamp uses `inline-size` and `block-size` from `--lamp-d`), `items-center-safe` on the stage, which centres and scrolls. |
| `lib/__tests__/stacking-consistency.test.ts`           | `rmhstudy` in `NON_SITE_DIRS`                                                                                                                                                    | No new z-index layer: lamp view is a layout state, dialogs and menus are the kit's.                                                                                                 |
| `ios-edge-contract.test.ts`                            |                                                                                                                                                                                  | Nothing new is fixed flush to an edge: the tab bar is in the flex column with safe-area padding; the edge readout is fixed to the stage column's inline end, mid-height.            |
| `lib/__tests__/design-consistency.test.ts`             | tablist, underline and accent-bar rules scan the unit                                                                                                                            | The phone tab bar and the planner's switcher are kit `Tabs`; `ChoiceGroup` is a sanctioned radiogroup of Buttons (`group-conversions.test.tsx`).                                    |
| `components/ui/__tests__/group-conversions.test.tsx`   | ModelToggle case                                                                                                                                                                 | Passes with `ChoiceGroup` in the kit (chunk 1).                                                                                                                                     |
| `server/socket-server/handlers/__tests__/`             | chat-restricted, quiz, streak, window                                                                                                                                            | Chunk 2 adds `rmhstudy-status.test.ts`: a status outside the four is ignored, and a 31st status in a minute is dropped. The existing four pass.                                     |
| `realtime-auth.test.ts`, `scheduler-ratchet.test.ts`   | `lib/rmhstudy/socket.ts`; the handler's row                                                                                                                                      | Unchanged: no new socket, no new server interval.                                                                                                                                   |
| i18n gates (`i18n-default-drift`, catalog integrity)   |                                                                                                                                                                                  | Every chunk extracts and runs them.                                                                                                                                                 |
| `pnpm fonts:check`                                     |                                                                                                                                                                                  | Chunk 1 regenerates `app/fonts/rmhstudy.css`.                                                                                                                                       |
| Tests pinning old markup                               | none in `components/rmhstudy`                                                                                                                                                    | None to update.                                                                                                                                                                     |

---

## 10. Implementation plan

Three chunks, each its own pull request. Chunk 1 lands first; chunks 2 and 3 depend only on chunk 1 and may be built in
parallel. They share three files at different lines (`lib/rmhstudy/store.ts`: chunk 1 the settings, chunk 2 the notices;
`locales/en/c-rmhstudy.json`; `lib/__tests__/keyframes-sanctioned.test.ts`): whichever merges second rebases and
re-extracts. Builders read design.md sections 1, 3, 6, 8 and 9 themselves. Nobody starts a second dev server; shots go
to the scratchpad only, with `shoot.mjs` for the documents and the map's harness (`design/rmhstudy/scripts/room.mjs` for
two-user rooms, `inject.mjs` to draw reconnecting, peer-wait, quiz and not-found states through the store; the shared
socket server needs `--disable-web-security` from `127.0.0.1`, as those scripts do).

### Chunk 1: foundation (scheme, look, type, shell, lamp, kit)

Files owned:

- `components/rmhstudy/rmhstudy.css` (becomes the entry, 3.1), `components/rmhstudy/styles/base.css` (new: the scheme in
  three looks, re-pointed contracts, type steps, motion tokens, the Still gating, the lamp, `:lang(ar)` rules),
  `styles/room.css` and `styles/desk.css` (new, header comments only; chunks 2 and 3 fill them).
- `scripts/gen-self-hosted-fonts.ts` (the group in 4.2), `app/fonts/rmhstudy.css` (generated), `app/fonts/CREDITS.md`.
- `app/routes/rmhstudy.tsx` (font sheet and preload).
- `lib/rmhstudy/look.ts` (new), `components/rmhstudy/useStudyLook.ts` (new), `components/rmhstudy/RmhStudyShell.tsx`,
  `stores/themeStore.ts` (the entry), `lib/rmhstudy/store.ts` (settings: `theme` and the unused fields out, `chime` and
  `lampOnFocus` in, the `merge`), `lib/rmhstudy/rhythm.ts` (new: limits and presets).
- `components/ui/choice-group.tsx` (new or moved, 5.14), its line in `docs/design-language.md` section 5,
  `hooks/useOnScreen.ts` (new or moved).
- `components/rmhstudy/Lamp.tsx`, `PhaseGlyph.tsx`, `SettingsDialog.tsx` (device section and a `roomSection` slot),
  `motion.ts` (all new), `RmhStudyHeader.tsx` (Settings button, status only where a socket is open, history icon
  removed), `lib/motion.ts` (`EASE.reveal`).
- `lib/catalog/apps/rmhstudy.ts` and the catalog-contract snapshot.
- `locales/en/c-rmhstudy.json` (extracted).
- Gate edits: `keyframes-sanctioned.test.ts` (five rows).

Screens: the shell and header on every screen in the three looks; the existing room, landing, history and planner
re-paletted by the scheme alone (flat sheets, ink controls, the chat send button visible in Day); the old room's timer
replaced by `Lamp` at stage size in its current card (chunk 2 builds the stage around it); the settings dialog with the
device section from every header.

Verification: `shoot.mjs` for `/rmhstudy`, `/rmhstudy/history`, `/rmhstudy/planner` at
`--themes day,night --widths 390,1280`, with `--ls rmhstudy-look={"dark":true,"contrast":true}` for High contrast,
`--lang ar`, and `--still`; `room.mjs` for a working room in the three looks (the lamp burns, breathes in Night, the
send button shows in Day); a throttled load showing the Literata preload and swap without a jump (the fallback metrics);
a Day reload showing no Night flash; the design gates line from the agent environment notes plus `keyframes-sanctioned`,
`game-viewport-consistency`, `css-split-contract`, `persist-ratchet`, `catalog-contract`, `i18n-default-drift`, the
theme and prepaint tests; `pnpm test components/ui/__tests__/group-conversions.test.tsx`; `pnpm fonts:check`; oxlint on
the changed files; `flock <lock> pnpm typecheck`; `pnpm check:consistency --working --fast`.

### Chunk 2: the room

Files owned: `components/rmhstudy/RmhStudyRoomPage.tsx` (becomes the composition), `components/rmhstudy/room/` (new:
`RoomLayout.tsx`, `LampStage.tsx`, `HostControls.tsx`, `TaskList.tsx`, `PeopleRoll.tsx`, `PresenceOrbit.tsx`,
`EdgeReadout.tsx`, `useLampView.ts`, `RoomSettingsSection.tsx`, `BanDialog.tsx`, `RoomGone.tsx`, `PhaseEndLine.tsx`,
`RoomNotices.tsx`, `useRoomStatus.ts`, `usePhaseChime.ts`, `useDocumentTitle.ts`), `RoomQuizPanel.tsx`,
`QuizStartDialog.tsx`, `app/routes/rmhstudy/$roomId.tsx` (stale comments), `styles/room.css`, `lib/rmhstudy/socket.ts`
and `lib/rmhstudy/store.ts` (notices, `roomGone`), `server/socket-server/config.ts` (the rule),
`server/socket-server/handlers/rmhstudy.ts` (the check),
`server/socket-server/handlers/__tests__/rmhstudy-status.test.ts` (new), `components/shared/ChatPanel.tsx` (the send
label), `components/shared/ConnectionStatus.tsx` and `components/shared/AppShell.tsx` (the optional heading),
`locales/en/c-rmhstudy.json`, `locales/en/room-quiz.json`, and the gate lines: `keyframes-sanctioned.test.ts` (two
rows), `words-ratchet-baseline.json` (`invite-link-copied`). The `--rmhstudy-work/break/long-break` aliases are removed
once nothing reads them.

Screens: every room state in 5.5 at 390 and 1280 (joining, gone in its three forms, ready, focus, paused, short break,
long break, phase end, alone, guest, reconnecting, peer wait), the three phone tabs, lamp view, the edge readout
(desktop pill and phone chip), the settings dialog with the room section (host idle, host running, guest), ban confirm,
the member menu, the quiz (start dialog, question, reveal, ended).

Verification: `room.mjs` with two users for every state above at the four theme and width combinations, plus High
contrast at 1280, `--lang ar` for focus, people and quiz reveal, and `--still` for focus, phase end and lamp view;
keyboard only (Tab through header, tasks, controls, roll, chat; `F`, `Escape`, the member menu, the dialogs) and a
screen-reader pass of the minute summary and phase-end line; on a phone-sized touch emulation, every control at 44 px;
the guest's pips change as the host starts, pauses and breaks (statuses reach the server); the design gates;
`keyframes-sanctioned`, `game-viewport-consistency`, `stacking-consistency`, `audio-context-ratchet`,
`arrival-coverage`, `words-ratchet`, i18n gates; `pnpm test server/socket-server/handlers/__tests__/rmhstudy`; the
ChatPanel users (RMH Type, Altair) shot once each to see nothing changed; oxlint; typecheck;
`check:consistency --working --fast`; a performance trace of 30 s of focus at 1280 (numbers in the pull request).

### Chunk 3: landing, history, planner

Files owned: `components/rmhstudy/RmhStudyLanding.tsx` (becomes the composition), `components/rmhstudy/landing/` (new:
`StartRoom.tsx`, `RhythmRing.tsx`, `JoinRoom.tsx`, `OpenRooms.tsx`, `DeskLinks.tsx`), `BodyDoublePanel.tsx`,
`StudyStreakPrompt.tsx`, `HistoryLink.tsx`, `PlannerLink.tsx`, `FocusHistory.tsx`, `components/rmhstudy/history/` (new:
`WeekShelf.tsx`, `HistoryFigures.tsx`), `FocusGoal.tsx`, `FocusSessions.tsx`, `StudyPlanner.tsx`,
`components/rmhstudy/planner/` (new: `PlanForm.tsx`, `PlanLedger.tsx`), `styles/desk.css`, `locales/en/c-rmhstudy.json`,
`locales/en/rmhstudy-focus.json`, `locales/en/rmhstudy-streaks.json`, the planner keys of `locales/en/f-tools.json`, the
study keys of `locales/en/f-calendar.json`, and the gate lines: `keyframes-sanctioned.test.ts` (three rows),
`words-ratchet-baseline.json` (six entries).

Screens: the landing (connecting, connected, rooms open empty and filled, Custom rhythm open, streak prompt shown, a
buddy request waiting and matched), history (loading, empty, error, filled; this week and a past week; goal set,
reached, editing), planner (no plans, a new plan in Edit, a saved plan in Plan, shortfall).

Verification: `shoot.mjs` for each screen and state at the four combinations, High contrast at 390, `--lang ar` for the
landing, history filled and the planner (weekday labels and durations translated through `Intl` and `t()`, the shelf and
band mirrored), `--still` for history filled (vessels full, no wipe); at 390 no page is wider than the viewport
(`document.documentElement.scrollWidth` is 390 on every screen, the planner included); the design gates;
`keyframes-sanctioned`, `words-ratchet`, `arrival-coverage`, i18n gates; `pnpm test:product lib/rmhstudy` and the
`calendar-core` study-buddy tests; oxlint; typecheck; `check:consistency --working --fast`.
