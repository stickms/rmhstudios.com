# RMH Study: the lamp (2026-12-09)

> Superseded on 2026-12-16 before it was built: RMH Study wears the wash (`components/shared/app-wash.css`, references in `components/rmhstudy/REFERENCES.md`). Kept as a record.

The owner asked for "a full UI and visual redesign overhaul" of RMH Study, using the shelf and the Awwwards MCP, with
the direction "design forward company" and "motion leads". This file is the design and the build plan. It binds the four
chunks in section 10. It was revised on 2026-12-09 after an adversarial review; the review's issues and what was done
with each are in "Review notes" at the end.

Sources:

- [design.md](../../../design.md) sections 1 (what every page owes), 3 (type), 6 (words), 8 (sources) and 9 (a
  full-screen app: RMH Study is on the app tier, `FULLSCREEN_TIER_DIRS` in `eslint-local-rules/design-scope.js`, so its
  colours come from its own app theme on `.rmhstudy-theme`, and the kit controls inside it read `--site-*` that this
  theme re-points), with [design-sources.md](../../design-sources.md) SR1 to SR7 and
  [design-language.md section 0](../../design-language.md#0-definition-of-done-for-a-ui-commit).
- The map of the product before this redesign (every screen, state, contract, gate entry and weakness), the reference
  dossier, and 81 before shots, all outside the repository in the session scratchpad (`design/rmhstudy/map.md`,
  `design/rmhstudy/refs.md`, `shots/before/rmhstudy/`).
- Ratios are WCAG 2.x, computed with the scratch scripts `design/rmhstudy/spec/palette.mjs` (the scheme), `revision.mjs`
  (controls, retints and marks added by the review) and `flashcards.mjs` (the site-tier pairs of chunk 4), alpha colours
  composited over their ground first, then measured. Every number in 3.4 and 5.17 is their output.
- Builders read design.md themselves. This file names the sections; it does not summarise them.

What does not change: the auth gate on `/rmhstudy` and its children; every socket event in `lib/rmhstudy/events.ts`
(room create, join with a code, `?bd=<matchId>` body-double join, browse every 10 s, timer start, pause, resume, skip
and reset, tasks, chat and reactions, kick, ban, unban, status, settings, quiz) and every payload but one; host-only
power (timer, settings while idle, public or private, kick, ban, unban, quiz); the server's timer and its 1 s tick; the
history, goal, sessions, study-plan, study-buddy and deck contracts; `useStudyActivityNotification`; the 20-member cap;
the flashcards scheduler, its API and its review keys' behaviour.

What changes outside the screens: the browse result (`PublicStudyRoomInfo`) gains `remainingMs`, `totalMs` and
`isPaused`, so a row in "Rooms open now" can draw its lamp (5.11, chunk 1, with a handler test); the status handler
returns early on an unchanged status and is rate limited (5.10, chunk 2).

Scope: RMH Study is the app at `/rmhstudy` and the flashcards at `/study`. The site names them as one product ("RMHStudy
for studying together on synced Pomodoro timers, which later gained spaced-repetition flashcards and an AI tutor" in the
site history; the `/study` card's eyebrow is "RMHStudy"; the psychology page's "Open RMHStudy" opens `/study`), so the
overhaul covers both. `/study` is a site page in the shell, so its part (5.17, chunk 4) takes the lamp's form and motion
on the site's tokens, not the app palette. Inside `/study`, the browse page, the deck editors (DeckEditor, CardForm,
OcclusionEditor, ImportPanel), the folder list and the stats page keep their look (design.md section 1: a page that has
not been redesigned keeps its look); chunk 4's pull request names that boundary for the owner.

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
- **Flashcards**: one review stage for every review, a card on a sheet with the session's ring burning down a step per
  graded card, the answer arriving under the question, and the keys shown on the buttons they press.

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
  the session. The ground comes from the map, never a literal: `const entry = APP_ROUTE_THEME_BG['/rmhstudy']`, then
  `entry.light` for Day and `entry.dark` for Night and High contrast (the fouc-contract test "every page that paints the
  document ground reads its colours from APP_ROUTE_THEME_BG" fails a hex literal here). High contrast keeps Night's
  document ground (`#14110d`, seen only in overscroll and behind the phone's bars); its black is painted by the app
  root, whose `background-color` is `--app-bg` (3.3), which is `--rms-ground`, `#000000` in that look. So there is no
  second colour source and no flash: the pre-paint ground and the runtime ground are the same entry. On leaving the app
  it hands the ground back as `useRmhMusicModeRoot` does.
- **First paint.** `stores/themeStore.ts` `APP_ROUTE_THEME_BG` gains, with a comment naming this spec:

  ```ts
  '/rmhstudy': {
    key: 'rmhstudy-look',
    darkFlag: 'dark',
    // A first visit is Night, as `rmhstudy-settings` defaulted to `'dark'` (lib/rmhstudy/look.ts).
    defaultDark: true,
    dark: '#14110d',
    light: '#f5efe3',
  },
  ```

  `defaultDark: true` is written out: the fouc-contract test "every APP_ROUTE_THEME_BG entry declares how its page
  opens" fails an entry with neither `defaultDark` nor `system: true`. A first visit paints Night; a stored `false`
  paints paper and stamps `html[data-app-dark='0']` before the first frame, which the Day selector above reads, so Day
  never flashes Night. No change to `lib/prepaint/`. High contrast pre-paints Night's ground, which stays the document
  ground (above). The key test ("names a storage key the page actually persists") passes because `lib/rmhstudy/look.ts`
  writes `rmhstudy-look`.

- **Migration, once.** `migrateLegacyLook()` runs in `useStudyLook` on first read: if `rmhstudy-look` is absent and the
  old store (`rmhstudy-settings`, `state.settings.theme`) says `'light'`, it writes `{"dark":false}`. The `theme` field
  then leaves `RmhStudyUserSettings`, with `showChat`, `soundEffects`, `ambientSound` and `ambientVolume`, none of which
  any screen reads. Two device settings join it: `chime: boolean` (default false) and `lampOnFocus: boolean` (default
  false). The store's `persist` keeps its `merge` (`lib/rmhstudy/store.ts`, which already spreads `DEFAULT_SETTINGS`
  under the stored `settings`), so a stored object without the new fields still gets their defaults.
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
| `--rms-notify`      | the unread dot (re-points `--site-notify`, 5.4)                          | `#ff5c7a`              | `#c2185b`              | `#ff5c7a`              |
| `--rms-pool`        | alpha of the phase pool on the ground behind the lamp, at its centre     | `0.16`                 | `0.10`                 | `0` (no pool)          |
| `--rms-scrim`       | dialog scrim                                                             | `rgb(8 6 4 / 0.64)`    | `rgb(31 24 16 / 0.36)` | `rgb(0 0 0 / 0.8)`     |

Phase indirection: the room root carries `data-phase="idle|working|short_break|long_break"` and sets `--rms-phase`,
`--rms-phase-fill` and `--rms-phase-glow` from the three phase tokens (idle points them at `--rms-edge`,
`--rms-surface-2` and transparent). `--rms-phase-glow` is the line at 55% alpha in Night, transparent in Day and High
contrast. Nothing outside the lamp, the pips, the primary pill and the phase glyph reads `--rms-phase`. The room root
only sets these (no transition there: a transition on an inherited property restyles the whole room every frame for 1.4
s). Each part that shows the phase reads it through its own registered copy, `--rms-phase-now` (and
`--rms-phase-glow-now`), declared with `@property { syntax: '<color>'; inherits: false; }` and set on the part as
`--rms-phase-now: var(--rms-phase)`; the cross-fade (6.5) is a transition of that copy on the part alone: the ring arc,
the glow, the pool, the primary pill and the pips' rings.

Day fills sit at 1.48 to 1.62:1 on paper, so every Day fill carries a 1px edge in its phase line (4.41 to 5.30:1 on the
ground). The fill is the shape; the line is its boundary.

### 3.3 Re-pointed contracts

**Where the block sits, and why its selector is a list.** `components/shared/app-theme.css` declares literal `--app-*`
ramps at specificity 0,2,0 (`.app-theme.app-light`, its `@supports` twin
`.app-theme.app-light:where([data-tier='app'])`, and `.app-theme.app-high-contrast`). A contract written on
`.rmhstudy-theme` alone (0,1,0) would lose to them: in Day `--app-border` would be `#d4d4da` (1.29:1 on paper) and
`--app-text-dim` `#9a9ba4` (2.41:1); in High contrast `--app-border` would be `#555555` (2.82:1 on black) and
`--app-focus-ring` the accent. So the contract is one block in `base.css`, after the scheme (and so after the
`app-theme.css` import), with the selector list

```css
.rmhstudy-theme,
.rmhstudy-theme.app-light,
:root[data-app-dark='0'] .rmhstudy-theme:not(.app-high-contrast),
.rmhstudy-theme.app-high-contrast { … }
```

Each selector matches at its own specificity: 0,1,0 for Night (later than, and equal to, the tier's `@supports`
`.app-theme:where([data-tier='app'])` ramp), 0,2,0 for `.app-light` and `.app-high-contrast` (equal to app-theme.css's
literal ramps, and later), 0,4,0 for Day before hydration. The declarations are the same in every look; they read the
per-look tokens.

- **Kit controls (`--site-*`)**: `--site-bg: var(--rms-ground)`, `--site-bg-subtle: var(--rms-desk)` (the kit `Kbd`'s
  ground, 5.14), `--site-surface: var(--rms-surface)`, `--site-surface-hover: var(--rms-surface-2)`,
  `--site-border: var(--rms-edge)`, `--site-text: var(--rms-ink)`, `--site-text-muted: var(--rms-muted)`,
  `--site-accent: var(--rms-act)`, `--site-accent-fg: var(--rms-act-ink)`, `--site-danger: var(--rms-danger)`,
  `--site-success: var(--rms-success)`, `--site-notify: var(--rms-notify)`, `--site-radius: var(--rms-radius-control)`.
  This is what turns the blue `#2997ff` primary and the cool `#1c1c1e` default (history, goal, quiz start) into the
  room's ink.
- **Inside the surface roles, the accent again.** The app-tier adapter re-declares `--site-accent: var(--app-accent)`
  and `--site-accent-fg: var(--app-accent-fg)` on `.surface-card`, `.surface-panel`, `.surface-chrome`,
  `.surface-overlay`, `.surface-field`, `[data-slot='switch']` and `[data-slot='resizable-handle']` (in
  `@layer components`). Without a repeat, every primary inside a dialog (Start quiz, Save, Open a room in a sheet) and
  every Switch "on" would be the amber accent, not the ink act. So `base.css` repeats the two, unlayered, under
  `.rmhstudy-theme :is(.surface-card, .surface-panel, .surface-chrome, .surface-overlay, .surface-field, [data-slot='switch'], [data-slot='resizable-handle'])`
  (0,2,0 unlayered beats the adapter's layered 0,2,0): `--site-accent: var(--rms-act)`,
  `--site-accent-fg: var(--rms-act-ink)`. The adapter's other re-declarations already resolve to the same rms tokens
  through `--app-*`.
- **The app contract (`--app-*`)**: `--app-bg` ground, `--app-bg-subtle` desk, `--app-surface` surface,
  `--app-surface-hover` surface-2, `--app-surface-active` surface-2, `--app-border` and `--app-border-bright` edge,
  `--app-text` ink, `--app-text-muted` muted, `--app-text-dim` muted (so every placeholder and dim line holds 4.5:1),
  `--app-accent` accent, `--app-accent-fg` accent-ink, `--app-accent-hover` accent, `--app-success`, `--app-danger`,
  `--app-warning: var(--rms-work)`, `--app-info: var(--rms-ink-2)`, `--app-focus-ring: var(--rms-ink)`,
  `--app-radius: var(--rms-radius-control)` (fields and controls), `--app-radius-sm: var(--rms-radius-control)`,
  `--app-radius-lg: var(--rms-radius-sheet)` (the surface roles: sheets and dialogs),
  `--app-font-display: var(--rms-font-serif)`. The kit dialog's own radius follows the sheet:
  `.rmhstudy-theme [data-slot='dialog-content'] { --site-radius: var(--rms-radius-sheet); }` after the import (it ties
  app-theme.css's rule and comes later).
- **Material, opaque in every look.** `--app-glass-bg: var(--rms-surface)` (the surface roles paint it: today it is
  `color-mix(in srgb, var(--app-surface) 85%, transparent)` in Night and white at 85% in Day, so every dialog, card and
  panel was 15% see-through), `--app-scrim: var(--rms-scrim)`, `--app-toast-bg: var(--rms-surface)`.
- **The gel and the jelly are off.** `--app-gel-body` and `--app-gel-depth` are the desk; `--app-gel-fresnel`,
  `--app-gel-edge-r/g/b`, `--app-jelly-haze` and `--app-jelly-plasma-a/b` are `transparent`; `--app-jelly-haze-pane`,
  `--app-jelly-haze-fill` and `--app-jelly-plasma` are `0` (numbers: they sit inside `calc()`, where `transparent` would
  make the whole background invalid rather than flat). That removes the amber inset plasma glow the jelly adapter paints
  on `AppHeader` (it carries `data-liquid-surface`) and on `bg-app-surface` cards. For the rest of the adapter (the lit
  top line, the gel coat), one unlayered rule after the import,
  `.rmhstudy-theme :is([class~='bg-app-surface'], [data-liquid-surface]) { background-image: none; box-shadow: none; }`
  (0,2,0, later than the adapter's equal selector), leaves every such box a flat sheet. Chunks 2 and 3 remove every
  `app-glass` from the unit.
- **High contrast, the kit's state fills put back.** `app-theme.css` repaints every button in High contrast onto
  `--app-surface` with `--app-text` ink and an inset `--app-border-bright` edge (unlayered:
  `.app-high-contrast :is([class~='bg-app-surface'], [data-liquid-surface], button)` at 0,2,0 for the fill and
  `.app-theme.app-high-contrast :is(button, [role='button']):not([data-liquid-material='off'])` at 0,4,0 for the ink and
  edge). Unlayered rules beat the kit's Tailwind utilities, which sit in a layer, so without a fix the kit Switch's
  track (the `<button>` itself) turns `#141414` under a black thumb (1.14:1; on and off look the same), every kit
  primary loses its act fill, and the ChoiceGroup's chosen label ties at 0,4,0 with its own rule and can render white on
  the white thumb, depending on stylesheet order. `base.css` adds, unlayered, scoped to
  `.rmhstudy-theme.app-high-contrast` and at 0,4,1 or more:
  - Switch, off: `button[data-slot='switch'][role='switch']` gets `background-color: var(--rms-surface-2)` and
    `box-shadow: inset 0 0 0 1px var(--rms-ink)`; its thumb (`> span`) `background-color: var(--rms-ink)`. On
    (`[aria-checked='true']`): track `var(--rms-act)`, thumb `var(--rms-act-ink)`, no inset edge.
  - ChoiceGroup: `[data-slot='choice-group'] > button[role='radio']` gets `background-color: transparent`,
    `box-shadow: none`, `color: var(--rms-ink)`; with `[aria-checked='true']`, `color: var(--choice-thumb-ink)`.
  - Kit primary: `button[data-slot='button'][data-variant='primary']` gets `background-color: var(--rms-act)`,
    `color: var(--rms-act-ink)`, `box-shadow: none`. The room's phase pill (`button.rms-pill[data-variant='primary']`,
    same specificity, declared after it) keeps its phase fill and `--rms-on-fill` ink.
  - Kit danger: `button[data-slot='button'][data-variant='danger']` gets `color: var(--rms-danger)` and
    `box-shadow: inset 0 0 0 1px var(--rms-danger)`, so Ban and Delete keep their danger ink.

  These are local on purpose: the shared repaint is what keeps RMH Tube's High contrast Create and Join legible, and the
  RMH Type spec gives its own unit the same kind of scoped rules; changing the shared rule would change both. Every pair
  is measured in 3.4 (controls table). Chunk 1's shots include High contrast with the settings dialog open and the
  landing's rhythm choice; chunk 3 shoots the landing in High contrast again with the real StartRoom.

- **Colour-vision modes.** The site retints `--site-success` and `--site-danger` with
  `html[data-color-vision=…] :where(.app-theme[data-tier='app']:not(.app-light))` (0,1,1, on the Night and High contrast
  roots) and `html[data-color-vision=…]` on the document (inherited, so Day's own `--site-success: var(--rms-success)`
  overrides it). Neither reaches `--app-success` or `--app-danger`, which point at the rms tokens, and before hydration
  a Day page with a mode set gets the dark retint on paper (`#56b4e9`, 2.02:1). So `base.css` retints the rms tokens
  themselves, which `--site-*` and `--app-*` both follow:

  ```css
  /* Night, 0,2,1: beats the site's 0,1,1 on the root, so --site-* are re-pointed here too. */
  html[data-color-vision='deuteranopia'] .rmhstudy-theme,
  html[data-color-vision='protanopia'] .rmhstudy-theme {
    --rms-success: #56b4e9;
    --rms-danger: #ff9a6b;
    --site-success: var(--rms-success);
    --site-danger: var(--rms-danger);
  }
  /* Day, after hydration (0,3,1) and before it (0,4,1). */
  html[data-color-vision='deuteranopia'] .rmhstudy-theme.app-light,
  html[data-color-vision='protanopia'] .rmhstudy-theme.app-light,
  html[data-color-vision='deuteranopia'][data-app-dark='0'] .rmhstudy-theme:not(.app-high-contrast),
  html[data-color-vision='protanopia'][data-app-dark='0'] .rmhstudy-theme:not(.app-high-contrast) {
    --rms-success: #005f9e;
    --rms-danger: #b03000;
  }
  /* High contrast, 0,3,1. */
  html[data-color-vision='deuteranopia'] .rmhstudy-theme.app-high-contrast,
  html[data-color-vision='protanopia'] .rmhstudy-theme.app-high-contrast {
    --rms-success: #7ccbff;
    --rms-danger: #ff9a6b;
  }
  /* Tritanopia sees red and green: the scheme's own pair stands; only the site's tritan retint is undone on the root. */
  html[data-color-vision='tritanopia'] .rmhstudy-theme {
    --site-success: var(--rms-success);
    --site-danger: var(--rms-danger);
  }
  ```

  The values are the site's Okabe-Ito retints (`app/globals/tokens-themes.css`), with High contrast's blue lifted for
  black; every pair is in 3.4 (retints table). Chunk 1 owns the blocks.

- **Proof in the harness.** Chunk 1 adds a computed-style probe to the shot run
  (`design/rmhstudy/scripts/probe-contract.mjs` in the scratchpad): on the shell root and inside an open kit dialog's
  `[data-slot='dialog-content']`, in Night, Day (after hydration and before it) and High contrast, `--app-border`,
  `--app-text-dim`, `--app-focus-ring`, `--app-glass-bg`, `--site-accent` and `--site-notify` must resolve to the rms
  values of that look, and the dialog's `background-color` must be opaque. A mismatch fails the chunk.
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

Controls, retints and marks (`revision.mjs`). The dialog sits on the opaque surface (3.3); a field inside it is
`.surface-field`, ink at 3% over the surface. Switch and ChoiceGroup values are as built after 3.3 (High contrast with
its scoped rules).

| Pair                                                                       | Need | Night | Day   | High contrast |
| -------------------------------------------------------------------------- | ---- | ----- | ----- | ------------- |
| ink on a field in a dialog                                                 | 4.5  | 12.69 | 16.00 | 17.22         |
| muted placeholder on a field in a dialog                                   | 4.5  | 5.67  | 6.28  | 12.80         |
| field edge vs the field's fill                                             | 3    | 3.51  | 3.79  | 17.22         |
| field edge vs the dialog surface                                           | 3    | 3.78  | 4.03  | 18.42         |
| Switch off: track (Night, Day edge; HC its 1px ink edge) vs dialog surface | 3    | 3.78  | 4.03  | 18.42         |
| Switch off: thumb vs track (ground on edge; HC ink on surface-2)           | 3    | 4.47  | 3.64  | 15.13         |
| Switch on: act track vs dialog surface                                     | 3    | 13.69 | 17.01 | 18.42         |
| Switch on: thumb vs act track (ground; HC act-ink)                         | 3    | 16.19 | 15.33 | 21.00         |
| ChoiceGroup edge vs its track (ground)                                     | 3    | 4.47  | 3.64  | 21.00         |
| ChoiceGroup edge vs a desk sheet                                           | 3    | 4.20  | 3.24  | 21.00         |
| ChoiceGroup edge vs a dialog surface                                       | 3    | 3.78  | 4.03  | 18.42         |
| ChoiceGroup option (ink) on the track                                      | 4.5  | 16.19 | 15.33 | 21.00         |
| ChoiceGroup chosen option (act-ink) on the thumb (act)                     | 4.5  | 16.19 | 15.33 | 21.00         |
| kit primary (act fill) vs dialog surface                                   | 3    | 13.69 | 17.01 | 18.42         |
| deuteranopia, protanopia: success on ground                                | 4.5  | 8.16  | 5.86  | 11.84         |
| deuteranopia, protanopia: success on desk                                  | 4.5  | 7.65  | 5.21  | 11.84         |
| deuteranopia, protanopia: success on surface                               | 4.5  | 6.90  | 6.50  | 10.39         |
| deuteranopia, protanopia: danger on ground                                 | 4.5  | 9.04  | 5.61  | 10.09         |
| deuteranopia, protanopia: danger on desk                                   | 4.5  | 8.48  | 4.99  | 10.09         |
| deuteranopia, protanopia: danger on surface                                | 4.5  | 7.65  | 6.22  | 8.85          |
| tritanopia: the scheme's success and danger (as the main table)            | 4.5  | 7.20+ | 5.08+ | 8.07+         |
| unread dot (`--rms-notify`) vs desk (the tab bar)                          | 3    | 5.94  | 4.56  | 7.06          |
| unread dot vs ground                                                       | 3    | 6.33  | 5.13  | 7.06          |
| presence pip, studying (solid 2px work ring) vs its 2px ground halo        | 3    | 9.21  | 4.41  | 12.22         |
| presence pip, studying ring vs the initials' surface-2 inside              | 3    | 6.92  | 4.07  | 8.80          |
| presence pip, break (double break ring) vs its halo                        | 3    | 10.89 | 5.30  | 16.52         |
| presence pip, break ring vs surface-2 inside                               | 3    | 8.19  | 4.90  | 11.90         |
| presence pip, idle, away, offline (edge ring) vs its halo                  | 3    | 4.47  | 3.64  | 21.00         |
| presence pip, edge ring vs surface-2 inside                                | 3    | 3.36  | 3.36  | 15.13         |
| the ring's track (full edge) vs the disc                                   | 3    | 4.67  | 4.03  | 21.00         |
| the roll's offline row: name (ink) on desk                                 | 4.5  | 15.18 | 13.64 | 21.00         |
| the roll's offline row: "Offline" (muted) on desk                          | 4.5  | 6.78  | 5.35  | 15.61         |
| a kit `Kbd` key cap in the room: muted on the desk (5.14)                  | 4.5  | 6.78  | 5.35  | 15.61         |
| today's outline at the dip of its two breaths (accent 30% into the desk)   | none | 1.91  | 1.55  | 1.87          |

For the record, what these replace: the Day unread dot was `#ff5c7a` at 2.31:1 on the desk; the ring's track was the
edge at 35% (1.54 / 1.51 / 3.00 against the disc); a pip inside the Night glow measured 2.59:1 at the glow's strongest;
an offline roll row dimmed to 40% measured 3.44 / 2.42 / 3.66. Under the red-green modes success and danger sit within
1.04 to 1.17:1 of each other in luminance, so they part by hue (blue against vermillion) and, as everywhere in the unit,
by glyph and word. Today's outline dips under 3:1 for a moment twice on arrival (SevenGrid's breath), then rests at the
accent (8.64 / 5.52 / 12.22 on the desk); the word "Today" carries the state throughout.

Two rules fall out of the table and bind the builders:

- **Phase colour is never text.** Phase words are ink, set beside a phase glyph or pip; the phase line is for graphics
  only (Day's work line is 3.92:1 on the desk, fine for a mark, short of 4.5 for text).
- **Day fills always carry their line edge**, and nothing reads a fill's boundary from the fill alone.

Before this redesign: dim text measured 3.63 (Night) and 3.26 (Day) on the ground, the brightest border 2.03 and 1.73
against the ground, white on Day's amber button 3.19, and the chat send button had no colour at all in Day. All of these
are replaced.

### 3.5 State, never by colour alone

| State                                  | Colour                                   | And                                                                                                                                                     |
| -------------------------------------- | ---------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Phase: Focus                           | work line on the ring, work fill on pill | `BookOpen` glyph and the word "Focus" under the lamp; the document title says minutes left                                                              |
| Phase: Short break                     | break line and fill                      | `Coffee` glyph and "Short break"                                                                                                                        |
| Phase: Long break                      | long line and fill                       | `Sunset` glyph and "Long break"                                                                                                                         |
| Ready (idle)                           | the ring's track only, no arc            | `Clock` glyph and "Ready"; the numeral shows the focus length with "min"                                                                                |
| Paused                                 | the arc stays, the glow stops            | `Pause` glyph and "Paused" replace the phase word; the pill says "Resume"                                                                               |
| Member studying                        | the pip's ring in the work line          | a solid 2px ring and a `BookOpen` badge on the pip; the roll says "Studying" with `BookOpen`                                                            |
| Member on a break                      | the pip's ring in the break line         | a double ring (two 1px rings, 1px apart) and a `Coffee` badge; "On a break" with `Coffee`                                                               |
| Member idle                            | an edge ring                             | a solid 1px ring, no badge; "Idle" with `Circle`                                                                                                        |
| Member away                            | an edge ring                             | a dashed 1px ring; "Away" with `Moon`                                                                                                                   |
| Member offline (`isConnected: false`)  | an edge ring                             | a dotted 1px ring, the orbit pip alone at 40% opacity (decorative); the roll row keeps full ink for the name and says "Offline" with `WifiOff` in muted |
| Host                                   | none                                     | `Crown` glyph and the word "Host" in the roll                                                                                                           |
| Quiz option, your pick (before reveal) | act edge                                 | a filled dot glyph and "Your pick"; `aria-pressed` on the option                                                                                        |
| Quiz option, the answer (reveal)       | success edge and glyph                   | `Check` glyph and "Answer"                                                                                                                              |
| Quiz option, your wrong pick (reveal)  | danger edge and glyph                    | `X` glyph and "Your pick"                                                                                                                               |
| Task done                              | none                                     | the native checkbox's check, and the text struck through                                                                                                |
| Selected choice (rhythm, appearance)   | act thumb                                | weight 600, a `Check` glyph, `aria-checked`                                                                                                             |
| Today (history, planner)               | accent outline                           | the word "Today" under the vessel or on the day row                                                                                                     |
| Goal reached                           | success                                  | `CircleCheck` and the sentence "Goal reached for this week."                                                                                            |
| Error, refusal                         | danger                                   | `CircleAlert` and a sentence                                                                                                                            |
| Connection                             | the shared banner and header dot         | words from `ConnectionBanner` and the dot's label (shared, unchanged)                                                                                   |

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
Arabic mirrors without extra rules. Every touch target is at least 44 by 44 px under a coarse pointer: the kit's own
sizes do it (a kit `Button` or `IconButton` is 36 px on a fine pointer and 44 px on touch), and a smaller visual takes a
`::before` hit area. The unit's own controls are 44 px or more on every pointer (the phase pill 56, Reset and Skip
`size-11`, the edge readout 44 wide, a task row 44 tall). Every icon-only control is a kit `IconButton` with a label and
tooltip; every focus ring is the app's (`--app-focus-ring` = ink, 2 px, 2 px offset; 13.64:1 or more on every ground).
The shared parts the room keeps (AppHeader, ChatPanel) are brought to the same rule in 5.14. Breakpoints: phone below
768 px, two columns from 768, three from 1200.

The room is an app viewport (`.app-viewport`: it does not scroll; its columns do). The landing, history and planner are
documents (`.app-page`: the document scrolls, so Safari's bars collapse).

### 5.1 Shell and header (every screen)

- `RmhStudyShell` (chunk 1): `AppShell` with the look (3.1), `className="rms-shell"`, and `data-low-end` when
  `isLowEndCapability()` (`lib/low-end.ts`) is true (6.2 reads it). In the room the shell root is a flex column
  (`.rms-shell:has(> .rms-room)`) sized like `.app-viewport`, so the software keyboard still ends the shell where it
  begins (`useKeyboardInset`, which AppShell mounts, publishes `--kb-inset`):

  ```css
  .rms-shell:has(> .rms-room) {
    display: flex;
    flex-direction: column;
    height: 100vh; /* the vh line first: game-viewport Rule 3 */
    height: calc(100dvh - var(--kb-inset, 0px));
    min-height: 0;
    overflow: hidden;
  }
  .rms-room {
    flex: 1 1 auto;
    min-block-size: 0;
    block-size: auto;
  }
  ```

  The shared `ConnectionBanner` takes a row and shortens the room instead of pushing the tab bar and the chat field off
  the screen (both were clipped before). Chunk 2 checks chat typing in the 390 touch emulation with the keyboard inset
  set.

- `RmhStudyHeader` (chunk 1) wraps the shared `AppHeader`: back, title "RMH Study" (the room passes its own), and on the
  inline end a Settings `IconButton` (`Settings` glyph) that opens the settings dialog (5.8) on every screen. It passes
  through `leftActions` and `rightActions` slots (rendered before Settings), so chunk 2 adds Lamp view and the phone's
  readout chip without editing it, and it takes an optional `inviteCode` that it renders as the copy chip (5.14) instead
  of handing `roomCode` to AppHeader. The realtime status dot shows only where a socket is open (landing and room);
  history and planner pass no `status`, so the grey "Not connected" dot is gone from pages that never connect. The
  history link icon moves into the landing's desk links (5.11). The header sits on the ground with a rule under it; no
  gel, no rim shadow, no plasma glow (3.3).

### 5.2 The lamp (chunk 1, `components/rmhstudy/Lamp.tsx`)

One component draws every lamp: the room's, lamp view's, the edge readout's mini ring and the rooms-open rows.

- **Props:** `phase`, `remainingMs`, `totalMs`, `isPaused`, `size: 'stage' | 'view' | 'mini'`, `idleMinutes`,
  `showNumeral`.
- **Geometry:** `--lamp-d` is `clamp(240px, min(42vmin, 100cqi - 80px), 440px)` on the stage (the stage is an
  `inline-size` container; the orbit and its halo add 36 px a side, so the lamp and its orbit never overflow a narrow
  stage column), `clamp(200px, min(72vmin, 100dvh - 140px), 760px)` in lamp view (the room name above and the phase line
  and Leave control below need about 140 px, so a landscape phone at 844 by 390 gets a 250 px lamp rather than one
  taller than the window; the view centres with `items-center-safe`), and `28px` for mini. The disc is a circle of
  `--lamp-d`, `--rms-disc` with `--rms-disc-shadow`.
- **The ring** is one inline SVG (`viewBox="0 0 100 100"`, `aria-hidden`): a track circle (`r=47`, stroke `--rms-edge`
  at full strength, 1 unit: 4.67 / 4.03 / 21.00 against the disc, so the unlit lamp of Joining and Ready is a real
  boundary, not a decoration) and the arc (`r=47`, stroke `--rms-phase-now`, 1.8 units, round caps, `pathLength="1"`,
  `stroke-dasharray: 1 1`), rotated so the path starts at 12 o'clock. `stroke-dashoffset` is
  `calc(-1 * (1 - remaining / total))`: the negative offset keeps the lit arc's end fixed at 12 o'clock and moves its
  start clockwise, so the light is eaten clockwise from 12 o'clock as the session runs, like a hand sweeping a dial (a
  positive offset would hold the 12 o'clock end and pull the far end back counter-clockwise). Mini rings draw at `r=44`
  with the track at 6 units and the arc at 7 (1.68 and 1.96 px at 28 px), so neither falls under 1.5 px.
- **`view-transition-name: rms-lamp`** is set on the stage lamp only (`size` `'stage'` or `'view'`), never on a mini
  lamp (the edge readout, the rooms-open rows), because two elements with one name abort a view transition (6.5).
- **The glow** (Night only): a layer behind the disc, a radial gradient of `--rms-phase-glow` from the rim to 18% past
  it, its own compositing layer. **The pool** (Night and Day): a radial gradient of the phase line at `--rms-pool` on
  the ground behind the whole stage, fading to nothing at 1.3 times the lamp's radius. High contrast has neither.
- **The numeral** (`role="timer"`, `aria-live="off"`): minutes in `--rms-type-timer`, then the seconds as ":38" in
  `--rms-type-timer-unit`, muted, on the same baseline, inside `<bdi dir="ltr">`. Idle shows the focus length and "min".
  A visually hidden sibling (`aria-live="polite"`) says "Focus. 24 minutes left." at every phase change and when 5
  minutes and 1 minute are left, not every minute (a minute-by-minute line through a 50-minute focus is chatter), never
  every second. The visible numeral is always there to read.
- **Presence orbit** (room only, 5.10): up to 20 pips on a circle `--lamp-d / 2 + 22px` from the centre, inside the
  Night glow. Every pip carries a 2 px halo in `--rms-ground` (a `box-shadow: 0 0 0 2px var(--rms-ground)`), so its ring
  is measured against the halo, not the glow (3.4: 4.41:1 at the lowest).

### 5.3 Room at 1280 (chunk 2)

```
┌ header: ← Leave │ Maya's room · [ABC123 ⧉] · ● │ [lamp view] [settings] ┐
├────────────────┬───────────────────────────────────────┬──────────────────────┤
│ YOUR TASKS     │                                       │ IN THE ROOM · 4      │
│ [field][+]     │            ·  ·    ·                  │ ● Maya  Host  Study… │
│ ☐ Ch. 4 notes  │         ·  ╭─────────╮  ·             │ ◎ Sam   On a break   │
│ ☑ 20 cards  🗑 │        ·  │   24:38  │   ·            │ ◌ Ana   Away      ⋯  │
│                │         ·  ╰─────────╯  ·             ├──────────────────────┤
│                │   📖 Focus · SESSION 2 OF 4           │ chat                 │
│                │   3 studying                          │                      │
│                │   [↺]   [ ❚❚ Pause ]   [⏭]            │                      │
│ Open flashcards│   Quiz the room                       │ [message    ][☺][➤]  │
└────────────────┴───────────────────────────────────────┴──────────────────────┘
```

- **Header** (`RmhStudyHeader`, 5.1): Leave (back glyph, the label "Leave room", 44 px under a coarse pointer, 5.14; it
  emits leave and returns to the landing), the title "{{host}}'s room" in `--rms-type-heading` serif, the invite chip
  (`inviteCode`: a kit `Button`, ghost, the code in mono with a `Copy` glyph, named "Copy invite link, {{code}}"; the
  code appears once, here, and the copy writes the invite link from `useLobbyLink`), the status dot. At the inline end,
  through `rightActions`: Lamp view (kit `IconButton`, `LampDesk` glyph, label "Lamp view"; its tooltip and
  `aria-keyshortcuts` carry the reader's own key for it from `useEffectiveKeys('rmhstudy.room.lamp-view')`, and nothing
  when single-key shortcuts are off, 5.16), then Settings.
- **Body**, three columns from 1200 px: `minmax(16rem, 20rem) minmax(0, 1fr) minmax(18rem, 22rem)`, column gap 24 px,
  padding 24 px. The side columns sit on the desk (`--rms-desk`, radius sheet); the stage is the ground with the pool.
  From 768 to 1199 px: two columns, the stage column scrolls with the tasks under the controls, the right column stays.
- **Stage** (centred on both axes, scrolls if short): the lamp with its orbit; under it, the phase line (`PhaseGlyph`
  plus the phase word in ink, `--rms-type-body` 500, then "SESSION 2 OF 4" in `--rms-type-label` muted); the presence
  line ("3 studying", `--rms-type-meta`); the controls; the quiz button.
- **Host controls:** a three-slot grid `[Reset] [primary] [Skip]` that never wraps. The primary is a pill 56 px tall, at
  least 10rem wide, filled with `--rms-phase-fill`, ink `--rms-on-fill`, glyph and word: "Start" (`Play`), "Pause"
  (`Pause`), "Resume" (`Play`); idle uses `--rms-act`. While a phase runs its `aria-keyshortcuts` names the pause key
  (5.16). Reset (`RotateCcw`) and Skip (`SkipForward`) are kit `IconButton`s with labels, `size-11` on every pointer
  (the kit's 36 px fine-pointer size is raised here, beside a 56 px pill). "Quiz the room" is a ghost kit `Button` on
  its own line, shown when no focus is running and no quiz is open (as today).
- **Guest view:** no controls; one line in their place, "{{host}} runs the timer." in `--rms-type-meta`.
- **Tasks** (left column): heading "Your tasks", a kit `Input` (label "New task", max 200) with an "Add task"
  `IconButton` (`Plus`). Each task is a row at least 44 px tall: a `<label>` filling the row holds the kit `Checkbox`
  (16 px on a fine pointer and 20 px on touch; the label is its 44 px hit area) and the task text (`dir="auto"`), and a
  Delete `IconButton` (`Trash2`, label "Delete {{task}}") sits outside the label at the inline end, always visible in
  muted, danger on hover and focus. Empty: "No tasks yet. Add what you plan to finish." At the column's foot, "Open
  flashcards" is a kit `ListRow` with `asChild` (5.14) around a real `<a href="/study" target="_blank" rel="noopener">`
  with the `ExternalLink` glyph: a link (middle-click, the link menu), opening a new tab as today.
- **People and chat** (right column): the roll (5.10) on top, at most 40% of the column, scrolling; `ChatPanel` under it
  on the desk, filling the rest.

### 5.4 Room at 390 (chunk 2)

```
┌ ← │ ABC123 ⧉ ● │ [24 min] [⚙] ┐   header 56 px; the readout chip shows off the Session tab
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
│  Session  │  People  │  Chat ● 2     │   kit Tabs, 56 px + safe area
└──────────────────────────────────────┘
```

- **Header:** Leave, the invite chip (the title hides below `sm` as `AppHeader` does today), the dot, then through
  `rightActions` the edge readout as a horizontal chip ("24 min" with a mini ring) when the Session tab is not shown,
  and Settings.
- **Tabs** (kit `Tabs`, at the bottom of the room's flex column, not `position: fixed`; padding block-end
  `var(--safe-bottom)`, inline `var(--safe-left)`/`var(--safe-right)`): Session, People, Chat. Chat carries the kit
  `NotificationBadge` dot in `--site-notify`, which the room re-points to `--rms-notify` (3.2: Day's `#c2185b` is 4.56:1
  on the desk, where the site's pink measured 2.31), and beside the dot the count as visible text in `--rms-type-data`,
  so the number shows and not only a dot. The visible count is `aria-hidden`; the badge's own hidden text (the kit's
  `notification-badge-unread`, "2 unread") names it once. The old "Cards" tab (an external link dressed as a tab) is
  gone; the link lives at the foot of the Session tab.
- **Session tab** scrolls inside its panel: the lamp, the phase line, the presence line with the Lamp view `Button`
  (ghost, `LampDesk`, the word "Lamp view") at its inline end, the controls (the same three-slot grid, which fits in 358
  px: 44 + 12 + 160 + 12 + 44 = 272), the quiz button on its own line, tasks, the flashcards link.
- **People tab:** the roll, full height. **Chat tab:** `ChatPanel`, the field above the tab bar, and above the software
  keyboard while typing (the shell's `--kb-inset`, 5.1).
- The break-time overflow (Quiz wrapping to three lines, Reset clipped) cannot recur: the quiz button never shares the
  controls row.

### 5.5 Room states (chunk 2)

| State                      | What shows                                                                                                                                                                                                                                                                                                                                                    |
| -------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Joining                    | the header, an unlit lamp (the ring's track at full edge, 4.67 / 4.03 / 21.00 against the disc; no arc, no numeral), "Joining the room…" under it in `role="status"`                                                                                                                                                                                          |
| Not found, removed, banned | `RoomGone` replaces the body: an unlit mini lamp, a heading and one sentence (7), a primary "Back to rooms". Driven by the store (5.15), not toasts                                                                                                                                                                                                           |
| Ready (idle)               | the unlit ring (track only), numeral = focus length + "min", "Ready", "Session 1 of 4" (not "0 of 4"); host sees Start                                                                                                                                                                                                                                        |
| Focus running              | arc in work, glow breathing (Night), pool, "Focus"                                                                                                                                                                                                                                                                                                            |
| Paused                     | arc held, glow still and at 50%, "Paused" with `Pause`, primary says Resume                                                                                                                                                                                                                                                                                   |
| Short break, long break    | arc in break or long, "Short break" or "Long break"; the glow does not breathe on breaks (rest is still)                                                                                                                                                                                                                                                      |
| Phase end                  | the exhale (6.6), and for 5 s a line under the controls in a polite live region, from `lastPhaseComplete` (stored and never shown before), worded by what comes next (7): "Focus done. Break for 5 minutes." when the break starts by itself, "Focus done. Start the break when you're ready." for the host, "Focus done. Maya starts the break." for a guest |
| Alone                      | the orbit holds one pip; the presence line says "Just you so far" with a Copy invite `Button` (ghost)                                                                                                                                                                                                                                                         |
| Guest                      | no controls, "{{host}} runs the timer."                                                                                                                                                                                                                                                                                                                       |
| Reconnecting, lost         | the shared banner (now a row, 5.1); the lamp keeps its last state, the glow stops                                                                                                                                                                                                                                                                             |
| Peer wait                  | the shared overlay with the heading "Room paused" (5.14)                                                                                                                                                                                                                                                                                                      |
| Quiz open                  | 5.9; the edge readout is plain text (5.7)                                                                                                                                                                                                                                                                                                                     |
| Lamp view                  | 5.6                                                                                                                                                                                                                                                                                                                                                           |

### 5.6 Lamp view (chunk 2)

A way to put the room away and keep only the light, for an hour of reading.

- **Enter:** the Lamp view control; the shortcut `rmhstudy.room.lamp-view` (default `F`, 5.16); or by itself when a
  focus phase starts and "Lamp view on focus" is on (5.8). The automatic entry is skipped when focus is in a text field
  (`isTypingTarget(document.activeElement)`), when a dialog or menu is open, or when the reader already left lamp view
  in this phase: a guest typing in chat as the host presses Start keeps typing, and the room stays as it is until they
  ask for the view.
- **What it is:** a layout state on the room (`data-view="lamp"`), not an overlay: the header, side columns and tab bar
  get `inert` and fade out; the stage takes the whole viewport; the lamp grows to the view size (5.2); the room name
  sits above it in `--rms-type-title` and the phase line under it; only "Leave lamp view" (ghost `Button`, `X` glyph)
  remains, at the block-end of the stage. Host controls are hidden: the host pauses and resumes with the pause shortcut
  (default `K`, 5.16), which the live region announces, or leaves the view to act.
- **Focus and announcement:** on entering, focus moves to "Leave lamp view" (the only control left, so focus is never
  stranded on an element that just became inert) and the polite region says "Lamp view on."; on leaving, focus returns
  to the control that entered, or to the header's Lamp view control when the view was entered by key or by itself, and
  the region says "Lamp view off."
- **Leave:** the button, `Escape` (a key handler on the view itself: `Escape` belongs to the browser and the registry
  never remaps it), or the lamp view shortcut again.
- **The switch** runs through `runViewTransition` in `lib/view-transition.ts`, which already takes any DOM update, keeps
  WebKit on the plain path (`nativeViewTransitionsAllowed`: snapshots freeze iOS Safari) and recovers a wedged
  transition. Under `isStill()` the state is set directly (6.5).
- **Wake lock:** while in lamp view and a phase is running, `requestScreenWakeLock()` from `lib/shared/platform.ts`
  keeps the screen on; it is released on leave, pause or unmount (it re-acquires on visibility as that helper does).
- **No browser fullscreen.** The view lives inside the page; the reader can still use the browser's own fullscreen.

### 5.7 The edge readout (chunk 2, `room/EdgeReadout.tsx`)

When the lamp is out of view the time is still one glance away.

- **Desktop:** when the stage's lamp is not visible (`useOnScreen` false: the quiz has taken the stage, or a short
  window scrolled the stage), a pill fixed to the inline-end edge of the stage column, vertically centred: a 28 px mini
  ring above the minutes ("24" in `--rms-type-data`, "min" under it), 1 px edge rim, desk ground, radius pill, 44 px
  wide. While the lamp is only scrolled away it is a button whose name is its text ("24 min left") with the description
  "Show the timer"; pressing it scrolls the lamp into view (instantly under Still). While a quiz holds the stage there
  is nothing to scroll to, so it renders as plain text with the same look: not focusable, no hover, no button role. No
  rotated text.
- **Phone:** the header chip described in 5.4, by the same rule.
- **The document title** reads "24 min left · RMH Study" while a phase runs, updated once a minute, and returns to the
  route's title when idle, paused or on leave.
- Each new value swaps with a 400 ms fade (6.1); under Still it swaps at once.

### 5.8 Settings dialog (chunk 1 builds the dialog, chunk 2 adds the room section)

One kit `Dialog` with `container` from `useDialogHost('.rmhstudy-theme')` (so it renders inside the theme and takes its
palette; the old hand-rolled modal had no dialog role, no focus trap and no Escape). Title "Settings". Width 32rem at
1280; a full-width sheet from the bottom at 390 (the kit's small-screen dialog). Its surface is opaque (3.3).

- **This room** (only inside a room, `roomSection` slot, chunk 2):
  - Host and idle: the rhythm fields (`RhythmFields`, chunk 1, shared with the landing, 5.11): the "Rhythm"
    `ChoiceGroup` (Classic, Deep work, Long haul, Custom), the line of numbers, and under Custom four kit `Slider`s with
    their values as text beside them: "Focus length" 5 to 120 min step 5, "Short break" 1 to 30, "Long break" 5 to 60
    step 5, "Sessions per long break" 1 to 12. Two kit `Switch`es: "Start breaks automatically", "Start focus
    automatically". A `Switch` "Public room" with the hint "Anyone can find and join it."
  - Not host, or the timer is running: the same controls, disabled, with the reason first in `--rms-type-meta` and a
    `Lock` glyph: "Only {{host}} can change these." or "Change these when the timer is stopped." (the old read-only list
    is gone). "Public room" stays live for the host while the timer runs, as the old public chip was.
  - Host: "Banned" with rows (name, date in `--rms-type-data`, Unban ghost `Button`) and the empty line "Nobody is
    banned." The shared `BanListModal` is no longer used by RMH Study.
- **On this device** (always):
  - "Appearance" `ChoiceGroup`: Night, Day, High contrast. It writes `rmhstudy-look` (3.1) and repaints at once.
  - `Switch` "Chime at phase end" (default off). Turning it on calls `resumeAudioContext()` inside that press, so the
    first chime is not lost to the autoplay policy (6.10).
  - `Switch` "Lamp view on focus" (default off).
- **No keyboard switch here.** The room's two shortcuts are in the site's shortcut registry, so the site's Keyboard
  settings (single-key shortcuts on, off or behind Alt, and remapping) govern them with every other shortcut (5.16).
- Every `ChoiceGroup` takes the room's colours through the kit's own `--choice-*` properties (5.14). In High contrast
  the scoped rules in 3.3 keep a chosen label apart from its thumb and a Switch's on apart from its off (pairs in 3.4).
- Values are sent as today (`ROOM_SETTINGS` for the room section); device settings are local.

### 5.9 Quiz (chunk 2)

- **Start dialog** (`QuizStartDialog`): kit `Dialog` with the same `container`, so it is no longer a white dialog with a
  blue button in Night. The deck `Select`, a "Questions" `ChoiceGroup` (5, 10, 15; replaces the radio pills), the
  private-deck `Checkbox`, Cancel and "Start quiz". States: loading (skeleton rows), no decks, error with retry.
- **Opening:** the polite region says "Quiz started. Question 1 of 10." to everyone in the room, guests included, since
  the stage changes under them. Focus moves to the quiz panel's heading (`tabindex="-1"`) for the host who started it
  (their "Quiz the room" control is gone) and for anyone whose focus was on the stage; focus anywhere else (chat, tasks)
  stays where it is.
- **During a quiz** the quiz panel takes the stage (in place of the lamp, not above it, so nothing is pushed below the
  fold); the lamp's time moves to the edge readout, as plain text (5.7). The panel: "Question 2 of 10" in
  `--rms-type-label`, a seconds ring (a mini lamp in the accent, drawn from the question's 20 s) with "12 seconds left"
  as visible text in `--rms-type-meta` (announced at 10 and 5 s as today), the prompt in `--rms-type-heading`
  (`dir="auto"`), four option buttons (kit `Button`, `default` variant, `h-14 w-full`: 56 px on every pointer, with
  `aria-pressed`) whose states carry glyph and word (3.5).
- **Reveal:** each option shows "{{count}} chose this" in `--rms-type-data`, the answer gets `Check` and "Answer", a
  wrong pick gets `X` and "Your pick", and one sentence ("You got it right.", "Not this time.", "You did not answer.").
  Standings as an ordered list with scores in mono.
- **Ended:** "Final standings", the list, the host's "Close the quiz". When it closes, focus that was inside the panel
  moves to the stage: the host's primary control, or for a guest the phase line (`tabindex="-1"`). The lamp returns to
  the stage with the scene cross-fade (6.5).
- The 1 s question countdown stays a `setInterval`, text only, cleared when the question closes or the tab hides.

### 5.10 Presence: making studying together visible (chunk 2)

- **Three of the four statuses are derived, not sent.** Every client already holds the room's phase and pause flag, so
  `PeopleRoll` and `PresenceOrbit` derive each connected member's status as they render: studying while the phase is
  `working` and not paused, on a break during either break, idle when idle or paused. A phase change sends no status
  message at all (6.9).
- **Only "away" is sent.** A new hook `room/useAwayStatus.ts` emits the existing `ROOM_STATUS` event (which nothing sent
  before, the reason every dot was grey) with `away` when the tab has been hidden for 60 s while the room is idle or
  paused, and `idle` when the tab comes back; on join it sends `idle` once, to clear an away left from an earlier visit.
  While a focus or a break runs it sends nothing: a member reading notes or a PDF in another tab is still studying,
  which is what sitting with other people is for. A member's `away` shows while the room is idle or paused; when a phase
  runs, the derived status wins. `offline` comes from the member's `isConnected` (the server's 15 s grace), as today.
- **The server drops repeats and limits the rest.** The handler in `server/socket-server/handlers/rmhstudy.ts` returns
  before broadcasting when the status equals the member's current one (today it calls `broadcastRoomState` for every
  status, changed or not), and `server/socket-server/config.ts` gains
  `'rmhstudy:room:status': { max: 30, windowMs: 60_000 }` beside the chat rule, checked with the same `checkRateLimit`
  call the other handlers use, dropping (not erroring) a status over the limit.
- **The orbit** (`room/PresenceOrbit.tsx`, `aria-hidden`): one pip per member on the lamp's orbit, evenly spaced from 12
  o'clock in join order, 24 px at 1280 and 20 px at 390: the avatar (`UserAvatar`, `useFreshUser` data) or initials on
  surface-2. The ring around it says the status without colour alone (3.5): studying is a solid 2 px ring in the work
  line with a 10 px `BookOpen` badge; on a break, a double ring (two 1 px rings, 1 px apart) in the break line with a
  `Coffee` badge; idle, a solid 1 px edge ring; away, dashed; offline, dotted, and the pip alone at 40%. The badge sits
  on the ring at the inline-end foot, an ink glyph on a surface-2 disc. Every pip carries a 2 px `--rms-ground` halo
  (`box-shadow: 0 0 0 2px var(--rms-ground)`), so its ring is read against the halo and not the Night glow it sits in
  (3.4: 4.41:1 at the lowest for a status ring, 3.64 for the edge ring). A pip arriving pops (6.3); a member leaving
  fades. The orbit is decoration: everything it says is in the roll.
- **The roll** (`room/PeopleRoll.tsx`): heading "In the room" with the count in `--rms-type-data`; one row per member:
  avatar 32 px, name (`dir="auto"`, truncates), `Crown` and "Host" for the host, the status word with its glyph in
  `--rms-type-label`, tasks "3 of 5" in `--rms-type-data` right-aligned in a fixed-width column so every row lines up
  (they did not). An offline member's row keeps the name in full ink and says "Offline" with `WifiOff` in muted (6.78 /
  5.35 / 15.61 on the desk); only the orbit's decorative pip dims. For the host, each other member's row ends in a 44 px
  "More for {{name}}" `IconButton` (`Ellipsis`) opening the kit `Menu` with "Remove from room" and "Ban" (danger):
  always visible, reachable by keyboard and touch (the old kick and ban were hover-only, 16 px, invisible on a phone).
- **Ban confirm:** kit `Dialog` (same host), title "Ban {{userName}}?", the existing description, a kit `Input` labelled
  "Reason (optional)", Cancel and a danger "Ban" `Button`.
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
  - **Rhythm fields** (`components/rmhstudy/RhythmFields.tsx`, chunk 1, also the room settings' fields, 5.8): the
    `ChoiceGroup` Classic (25 min focus, 5 short, 15 long, 4 sessions), Deep work (50, 10, 30, 3), Long haul (90, 20,
    30, 2), Custom. One line under it says the numbers ("25 min focus, 5 min breaks, 15 min long break after 4"). Custom
    opens the four kit `Slider`s in place (the native range inputs with dark tracks in Day are gone), each with its
    value as text. One table of limits and presets, `lib/rmhstudy/rhythm.ts` (pure, chunk 1), serves both: focus 5 to
    120 step 5, short 1 to 30, long 5 to 60 step 5, sessions 1 to 12, all inside the server's clamps. Chunk 1 already
    swaps the old landing's preset buttons and range inputs for `RhythmFields`, so its keys have a caller from chunk 1.
  - **Open a room**: kit primary `Button`, full width at 390, disabled until connected with the connection line beside
    it ("Connecting…" with the kit `Spinner`, which stops under Still and reduced motion, 6.7) instead of dimming the
    whole form to 50%. The payload is unchanged (`autoStartBreaks: true`, `autoStartWork: false`).
- **Join with a code:** one kit `Input` (label "Room code", 6 characters, mono, uppercased, `autocomplete="off"`,
  `enterkeyhint="go"`) and "Join". Errors under the field with `CircleAlert`.
- **Rooms open now:** heading with a Refresh `IconButton`; one kit `ListRow` per room (a `<button>`: joining is an
  action, emitted as today): a 28 px mini lamp showing the room's phase and time left, "{{host}}'s room" in
  `--rms-type-heading`, a meta line, and a chevron that mirrors. The browse result carries what the lamp needs:
  `PublicStudyRoomInfo` gains `remainingMs`, `totalMs` and `isPaused` (chunk 1: `lib/rmhstudy/types.ts` and the browse
  handler in `server/socket-server/handlers/rmhstudy.ts`, read from the room's timer as the room state reads it, with a
  handler test; the names match `TimerState`). A running room's line is "Focus · 12 min left · 3 people"; a paused
  room's is "Paused · 12 min left · 3 people" with the arc held; an idle room's lamp is unlit and its line is "Ready ·
  25 min focus · 3 people". Empty: an unlit mini lamp and "No open rooms right now. Open one and others can find it."
  The 10 s browse stays, paused while the tab is hidden.
- **Study with a buddy** (`BodyDoublePanel`): a desk sheet, no glass. The eight subject chips become the kit
  `FilterChips` row (the same `aria-pressed` semantics, 44 px, scrolling sideways at 390), the custom subject a kit
  `Input`, the 25 or 50 minute choice a `ChoiceGroup`, "When" a kit `Select`. Waiting rows with Cancel as ghost
  `Button`s; matched rows as kit `ListRow`s with `asChild` around the existing `<a href="/rmhstudy/{code}?bd={id}">`
  (5.14). The POST, DELETE, polling and match toast behave as today; the toast moves to the app toaster.
- **Desk links:** three kit `ListRow`s with `asChild` around router `Link`s (they were buttons calling `navigate`), in a
  three-column grid at 1280, stacked at 390: Flashcards ("Drill solo with spaced repetition and an AI tutor."), Exam
  planner, Focus history, each with its glyph and a chevron that mirrors.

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
  (`IconButton`, `Trash2`). Deleting now asks first (today it deletes at once): `planner/DeletePlanDialog.tsx`, a kit
  `Dialog` with `container` from `useDialogHost('.rmhstudy-theme')`, title "Delete {{name}}?", one sentence, Cancel and
  a danger "Delete plan". Not the shared `useConfirm`: its provider sits at the app root outside the theme, so it would
  paint in the site palette, the bug the old quiz dialog had.
- **1280:** two columns, 5fr form and 7fr ledger. **390:** kit `Tabs` "Plan" and "Edit" (a switcher is a tab strip),
  opening on Plan when a saved plan exists and on Edit for a new one.
- **Form** (a desk sheet): Plan name, Exam date (kit `Input type="date"`), Topics as rows that wrap at 390 (name on its
  own line; hours `Input` and the confidence kit `Slider` with its value as a word, "Shaky" to "Solid", on the next;
  Remove `IconButton`), "Add topic" ghost; "Hours per weekday" as seven number fields labelled with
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

Chunk 1 owns every item here except `ChatPanel` and `PeerWaitOverlay` (chunk 2), so chunks 2, 3 and 4 find them in
place.

- **`ChoiceGroup`** (`components/ui/choice-group.tsx`, `choice-group.css` and
  `components/ui/__tests__/choice-group.test.tsx`) is the RMH Calculator spec's kit primitive (its 5.6), already written
  in the working tree by the calculator's chunk 1. RMH Study adopts it exactly: its API, its `--choice-*` properties and
  their defaults, its test. Whichever unit merges first creates the file; the other imports it, and neither changes its
  contract. The room re-skins it once, in `base.css` (0,2,0 against the kit's 0,1,0; the pairs are in 3.4):

  ```css
  .rmhstudy-theme [data-slot='choice-group'] {
    --choice-track: var(--rms-ground);
    --choice-edge: var(--rms-edge);
    --choice-ink: var(--rms-ink);
    --choice-thumb: var(--rms-act);
    --choice-thumb-ink: var(--rms-act-ink);
    --choice-radius: var(--rms-radius-control);
    --choice-t: var(--rms-t-ui);
    --choice-ease: var(--rms-ease-ui);
  }
  ```

  Its line in `docs/design-language.md` section 5 is the calculator's.

- **`useOnScreen`** (an `IntersectionObserver` boolean that follows the element in and out, unlike
  `hooks/useNearViewport`, which latches) lives in `hooks/useOnScreen.ts`. The calculator's chunk wrote it as
  `components/rmhcalculator/useOnScreen.ts`; study chunk 1 moves it there with `git mv` and re-points the calculator's
  imports, or creates it there if the calculator has not merged, and the calculator imports it. One file in one place;
  the calculator spec is told.
- **`ListRow` gains `asChild`** (Radix `Slot`, as the kit `Button` has it): the same `min-h-11`, padding, hover and
  focus grammar on a real `<a>` or router `Link`, so a row that goes somewhere is a link (middle-click, a new tab, the
  link menu) and a row that acts stays a `<button>`. `components/ui/__tests__/list-row.test.tsx` (new) renders both and
  checks the element and its classes. Used by the room's "Open flashcards" (5.3), the landing's desk links and matched
  buddy rows (5.11) and Flashcards' "Review all" (5.17).
- **`Kbd`** (`components/ui/kbd.tsx`, `data-slot="kbd"`): the key cap `components/site/KeyboardShortcuts.tsx` draws
  locally, lifted to the kit with the same classes (muted text on `--site-bg-subtle` with a `--site-border` edge);
  KeyboardShortcuts imports it. Used by the room's key hints (5.16) and Flashcards (5.17). Inside the room
  `--site-bg-subtle` is the desk (3.3).
- **`AppHeader`** (shared; RMH Type, Tube and the other apps render it): the back control gains
  `pointer-coarse:min-h-11 pointer-coarse:min-w-11` (a text link with a 16 px glyph, about 20 px tall, before). Nothing
  else changes for other units. RMH Study stops handing it `roomCode` and renders its own invite chip (5.1), so the old
  28 px chip, whose action lived only in a `title`, is not used here. The RMH Type spec renders `AppHeader` too:
  whichever merges second rebases on the one line.
- **`--site-notify`** is re-pointed for the room by `--rms-notify` (3.2, 3.3); the kit badge itself does not change.
- **`ChatPanel`** (shared; RMH Type and Altair use it too), chunk 2:
  - Send becomes a kit `IconButton` (`Send`, label "Send", a new `send` key in the `shared` namespace) that keeps its
    `--{prefix}-accent` fill and white glyph through `style`, at the kit's sizes (36 px, 44 px under a coarse pointer).
  - Reaction chips gain `pointer-coarse:min-h-11`, `aria-pressed` and, when the reader has reacted, weight 600 and a 12
    px `Check` before the count, so reacted and not differ by more than the accent edge.
  - React becomes a kit `IconButton` (`SmilePlus`, the existing `react` key) in each message row's own flow, in place of
    the portal that followed `mouseenter`: always shown under a coarse pointer, shown on hover and on `focus-within` for
    a fine one (by opacity, not `display`, so it stays in the tab order). The reaction picker it opens keeps its portal
    but mounts in the panel's closest `.app-theme` (`closest('.app-theme') ?? document.body`), so its
    `var(--{prefix}-*)` colours resolve; in `document.body` they were undefined for every unit.
  - The emoji button gains `pointer-coarse:size-11`, and the field loses `outline-none`, so the kit focus ring shows.

  Chunk 2 shoots RMH Type and Altair once each to see the change land there too, and the RMH Type spec is told.

- **`PeerWaitOverlay`** (shared), chunk 2: an optional `heading` prop through `AppShell`'s `realtime` props, default
  unchanged ("Game paused"); RMH Study passes "Room paused".
- **`BanListModal`** (shared): RMH Study stops using it (5.8); RMH Tube and RMH Type keep it unchanged.

### 5.15 Socket notices (chunk 2)

`lib/rmhstudy/socket.ts` stops raising English toasts (they could never be translated: the i18n extractor reads only
`app/`, `components/` and `features/`). It records them in the store instead:
`notice: { kind: 'phase-done' | 'kicked' | 'error'; code?: RmhStudyErrorCode } | null` and
`roomGone: 'not-found' | 'kicked' | 'banned' | null`. A component, `room/RoomNotices.tsx`, renders them through `t()`:
`ROOM_NOT_FOUND` and `BANNED` set `roomGone` (5.5), `ROOM_KICKED` sets `kicked`, `ROOM_FULL`, `NOT_HOST`,
`TIMER_ACTIVE`, `RATE_LIMITED`, `INVALID_PAYLOAD`, `AUTH_REQUIRED` and `QUIZ_REFUSED` become app toasts with their own
keys (7; `NOT_HOST` names the host). Phase-end toasts are replaced by the phase-end line (5.5) and
`useStudyActivityNotification` (unchanged).

### 5.16 Keyboard and screen reader, room

The room's two keys are declared in the site's shortcut registry (`lib/shortcuts`), scope `'app'`, `ns: 'c-rmhstudy'`,
and bound with `useShortcuts(effectiveBindings(list, prefs))`, `prefs` from `useKeyboardPrefsStore`. So the site's
Keyboard settings govern them like every other shortcut: single-key shortcuts on, off, or moved behind Alt, and any
remap (WCAG 2.1.4). Each `when` is false while a kit dialog or menu is open (`OPEN_OVERLAY_SELECTOR` in
`lib/shortcuts/feed-nav.ts`), and the dispatcher already ignores keys typed into a field (`isTypingTarget`). Hints show
the reader's current keys (`useEffectiveKeys`, a kit `Kbd` or the control's tooltip and `aria-keyshortcuts`), and none
when a key is off.

| Key                                | Does                                                                             |
| ---------------------------------- | -------------------------------------------------------------------------------- |
| `rmhstudy.room.lamp-view`, `F`     | lamp view in and out                                                             |
| `rmhstudy.room.pause`, `K`         | pause or resume (host only: `when` is false for a guest and while no phase runs) |
| `Escape` (not a registry shortcut) | leaves lamp view (a handler on the view); closes a dialog or menu (kit)          |
| Tab order                          | header, tasks, stage (controls), roll, chat; on a phone the tab bar last         |

`K`, not `Space`: `Space` presses whichever button has focus, and in lamp view that is "Leave lamp view". `K` is the
video players' pause key, and no `global` or `app` shortcut uses it, so `findShortcutConflicts` stays empty (the feed's
`J` and `K` are scope `feed`, which never overlaps `app`).

Landmarks: `main` holds the stage; the tasks and the roll are `section`s with headings; one polite region carries the
timer's summaries (5.2), the phase-end line, lamp view on and off, and the quiz's start; nothing announces every second.

### 5.17 Flashcards (chunk 4, `/study`)

`/study` is a site page in `SiteShell` and `PageLayout`, so this part keeps the site's tokens, faces and page frame
(design.md section 1: colours and radii from `--site-*`, checked in Day and Night and every theme, not in the room's
three looks). From the lamp it takes the form and the motion: a ring that is the session, one sheet that is the card,
and the reveal and the step from the same references (REFERENCES.md). It changes the review, the one screen a reader
spends minutes on, in both places it is drawn, and the practice test's frame. Contrast pairs are from `flashcards.mjs`,
Day then Night.

- **One review stage.** The review is written twice today, in `components/study/ReviewAll.tsx` (`/study/review`) and in
  the review half of `components/feed/DeckStudyColumn.tsx` (a deck's own study, `/study/$deckId`), with different grade
  buttons (the column colours each grade's word danger, warning, accent and success; Review all does not). Chunk 4 draws
  both through one `components/study/review/ReviewStage.tsx` with `review.css` beside it. The callers keep their data,
  queue and grading; the stage takes the card, the side showing, the position, the busy flag and the callbacks.
- **Header:** the deck title (`t-meta`, `dir="auto"`) at the inline start; at the inline end a 28 px session ring and "3
  / 11" (`t-meta`, `dir="ltr"`, as today). The ring (an SVG, `aria-hidden`) has a track in the kit's edge mix,
  `color-mix(in oklab, var(--site-text) 60%, var(--site-bg))` (6.02 and 5.76 against the page, 6.29 and 5.46 against a
  surface), and an arc in `--site-text` (18.64 and 17.16). The arc is the share of the batch graded, drawn from 12
  o'clock clockwise with the lamp's dash rule (5.2), and grows one step per graded card over 320 ms on `--ease-morph`.
- **The card** is one sheet, `.study-card` in `review.css` (design.md: a boxed surface is built once in the feature's
  own stylesheet): `--site-surface` with a 1 px `--site-border` hairline, `--site-radius`, at least 16rem tall, padding
  32 px (24 px at 390), its content centred. The front in `t-heading`, the back in `t-prose`, in the reader's own faces
  (no Literata on `/study`), both in ink (19.46 and 16.29 on the sheet): the answer moves from muted to ink, since it is
  what the reader came to read. Occlusion, cloze, pictures and sounds render inside the sheet as today.
- **Show answer:** the kit primary `Button`, full width, with a `Kbd` of the reveal key at its inline end and
  `aria-keyshortcuts`.
- **The reveal:** a 64 px rule draws between front and back (`scale` 0 to 1 on the inline axis from the inline start,
  240 ms, `--ease-morph`); the answer rises 8 px and unblurs from 4 px over 320 ms on the reveal curve
  (`cubic-bezier(0.16, 0.84, 0.24, 1)`, `EASE.reveal` in `lib/motion.ts`, chunk 1). Both end within 320 ms: a reader
  passes the reveal a hundred times a session, so it is TYSHA's reveal shortened, not its 1100 ms.
- **Grades:** four kit `default` `Button`s in a row (two by two at 390), each its word ("Again", "Hard", "Good", "Easy")
  with a `Kbd` of its key (1 to 4) and `aria-keyshortcuts`. No colour per grade (the column's `g.cls` goes): four equal
  choices, told apart by word and key. The kit's sizes, 36 px on a fine pointer and 44 px on touch. The `Kbd` reads 5.02
  and 5.68 (muted on `--site-bg-subtle`).
- **The next card** steps in from 24 px along the reading direction (mirrored under `dir="rtl"`) over 240 ms on
  `--ease-morph`, TYSHA's step. The first card of a session renders in place, so the page's largest text never waits.
- **Keys.** The review's keys join the site registry beside the existing `study.review.card-info` (`I`), scope `'app'`:
  `study.review.reveal` (`space`) and `study.review.reveal-enter` (`enter`; one sequence per id, so the two keys that
  show the answer today are two entries), `study.review.grade-1` to `study.review.grade-4` (`1` to `4`),
  `study.review.play-sound` (`P`), `study.review.say-again` (`A`), bound through `effectiveBindings`, so the Keyboard
  settings turn them off, move them behind Alt or remap them; the hints come from `useEffectiveKeys`. Their behaviour is
  kept: reveal acts only when focus is not on a button or link (its `when` reads `document.activeElement`, because the
  dispatcher prevents the default before `run`); `I`, `P` and `A` keep the `g` chord guard (their `when` reads the same
  last-key-was-`g` flag) and yield while card info is open; grades act only once the answer shows and nothing is busy.
  `useReviewKeys` is retired when both callers use the stage.
- **Practice test** (`PracticeTest.tsx`, `/study/$deckId/practice`): the same header and ring (questions answered over
  the total), each question on a `.study-card` sheet, the next stepping in as cards do. `Verdict` keeps its glyph and
  word. Setup and results keep their look.
- **"Review all"** (`ReviewAllLink` in `DueCount.tsx`, shown on the study home and the flashcards column): today a
  `Button` inside a `Link`, two nested controls. It becomes one kit `ListRow` with `asChild` around the `Link`:
  `GraduationCap`, "Review all", the due count in mono at the inline end, and a chevron that mirrors.
- **Still and reduced motion:** the rule, the rise, the step and the ring's step sit under
  `@media (prefers-reduced-motion: no-preference) { html:not([data-jelly-motion='still']) … }` (6.2); otherwise
  everything is in place at once.
- **Out of chunk 4:** browse, the deck editors (DeckEditor, CardForm, OcclusionEditor, ImportPanel), the folder list and
  stats keep their look; the pull request names that boundary for the owner.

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
`AWAY_AFTER_MS`) and re-exports `isStill()` and `useStill()`. `isStill()` is true under the site's Globe motion setting
Still (`motionStill()`, `html[data-jelly-motion='still']`) or the OS's `prefers-reduced-motion: reduce`; `useStill()`
follows both (a `MutationObserver` on the attribute and the media query's `change` event). RMH Cars wrote exactly these
two in `components/rmh-cars/motion/still.ts`; chunk 1 moves them to `lib/appearance/still.ts`, beside `motionStill()`,
and leaves the Cars file as a re-export, so there is one copy. `lib/motion.ts` gains
`EASE.reveal = [0.16, 0.84, 0.24, 1]` beside `EASE.globe`, so the new curve has one number in CSS and one in JS.

### 6.2 Keyframes (ten in the room, three in Flashcards, each registered)

Every `@keyframes` is declared at the top level of its sheet (`base.css`, `room.css`, `desk.css`, and chunk 4's
`review.css`): CSS Nesting allows only conditional group rules inside a style rule, so a `@keyframes` written inside a
selector block would be dropped and no mode would animate. What is gated is the use. Every `animation`, `transition` and
`view-transition-name` declaration in the unit sits inside

```css
@media (prefers-reduced-motion: no-preference) {
  html:not([data-jelly-motion='still']) .rmhstudy-theme … { … }
}
```

(Flashcards: the same with its own root in place of `.rmhstudy-theme`), so under the Still setting or the OS's reduced
motion nothing runs and nothing needs `!important` to stop it. `lib/__tests__/keyframes-sanctioned.test.ts` gains each
row in the chunk that adds it:

| Name              | Chunk | What                                                                                                                   | Reason line for the register                                                                                         |
| ----------------- | ----- | ---------------------------------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------- |
| `rmhstudy-breath` | 1     | `scale` 1 to 1.035, 6 s ease-in-out, alternate, infinite                                                               | RMH Study lamp glow breathes while focus runs; stops when paused, on a break, hidden, offscreen and under Still      |
| `rmhstudy-exhale` | 1     | glow `scale` 1 to 1.08 to 1 and opacity 1 to 0.4 to 1, 1400 ms                                                         | RMH Study lamp flares once when a phase ends; one-shot; off under Still                                              |
| `rmhstudy-draw`   | 1     | `stroke-dashoffset` from `var(--draw-from, -1)` to `var(--draw-to)`, reveal curve                                      | RMH Study ring and rhythm ring draw from 12 o'clock on arrival and phase change; one-shot; drawn at once under Still |
| `rmhstudy-step`   | 1     | from `translate: 0 var(--step, 24px)` and opacity 0, 400 ms ease                                                       | RMH Study minute numeral and edge readout value arrive when the minute changes; one-shot; off under Still            |
| `rmhstudy-rise`   | 1     | from `translate: 0 16px`, `filter: var(--rms-rise-filter)`, `opacity: var(--rms-rise-o, 0)`; transform 1300, rest 1100 | RMH Study arrival of titles, sheets and rows (TYSHA's reveal); one-shot; off under Still                             |
| `rmhstudy-scene`  | 2     | from `filter: var(--rms-scene-filter)` and opacity 0, 1400 ms scene curve                                              | RMH Study lamp view cross-fade in and out; one-shot; off under Still                                                 |
| `rmhstudy-pip`    | 2     | from `scale: 0.78` and opacity 0, 420 ms pop curve                                                                     | RMH Study presence pip arrives on the lamp's orbit; one-shot; off under Still                                        |
| `rmhstudy-fill`   | 3     | from `scale: 1 0` (origin block-end), 520 ms press curve, delay by column                                              | RMH Study week shelf vessels and planner bars fill to their level; one-shot; drawn full under Still                  |
| `rmhstudy-today`  | 3     | `outline-color` accent to a 30% mix and back, 2.4 s ease-in-out, 2 iterations                                          | RMH Study today's vessel breathes twice then stops (SevenGrid); bounded; off under Still                             |
| `rmhstudy-wipe`   | 3     | `clip-path: inset(0 100% 0 0)` to `inset(0)`, 1100 ms ui curve (mirrored under rtl)                                    | RMH Study year band wipes in; one-shot; off under Still                                                              |
| `study-rule`      | 4     | `scale: 0 1` to `1 1` from the inline start, 240 ms `--ease-morph`                                                     | Flashcards rule draws between question and answer on reveal; one-shot; off under Still                               |
| `study-answer`    | 4     | from `translate: 0 8px`, `filter: blur(4px)` and opacity 0, 320 ms reveal curve                                        | Flashcards answer rises into place on reveal; one-shot; off under Still                                              |
| `study-step`      | 4     | from `translate: var(--step-x, 24px) 0` and opacity 0, 240 ms `--ease-morph`                                           | Flashcards next card or question steps in (mirrored under rtl); one-shot; off under Still                            |

Two custom properties keep `rmhstudy-rise` to one keyframe. Titles set `--rms-rise-o: 1`, so they rise by transform and
blur only and never start from opacity 0 (6.3). `--rms-rise-filter` is `blur(6px)` and `--rms-scene-filter` `blur(8px)`,
and both are `none` under `.rms-shell[data-low-end]` (5.1), where a blur on a sheet-sized layer costs more than it
gives.

### 6.3 Arrival

- **Room:** the ring draws from 12 o'clock to the current remaining fraction over 1100 ms on the reveal curve; the pips
  arrive on the orbit 90 ms apart with the pop; the side columns rise (16 px, unblur) 90 ms after the stage. The numeral
  never waits: it renders at once (it is the page's largest content), so arrival never delays LCP.
- **Landing:** title, lede, and each sheet rise 90 ms apart; the rhythm ring draws; open-room rows step 36 ms. Titles
  rise by transform and blur only (`--rms-rise-o: 1`), never from opacity 0, so they still count as painted.
- **History:** the shelf fills column by column (62 ms each on a 520 ms base), then today breathes twice; the band wipes
  1100 ms; the figures rise. **Planner:** day rows step 36 ms; bars fill.
- **Flashcards:** nothing arrives but the next card (5.17); the first card renders in place.
- Data that arrives later (rooms open now, history query) arrives with `useArrival`/`useArrivingKeys` as today, and the
  skeletons hold their shape so nothing shifts (`arrival-coverage` keeps passing).

### 6.4 Pointer and press

- Kit controls keep their own press and hover. Unit rows: hover fill on surface over 200 ms on the ui curve; pressed
  fill 140 ms.
- **Pointer depth on the lamp:** under `(pointer: fine)` only, a `pointermove` listener on the stage (passive, no rAF)
  writes `--px` and `--py` (−1 to 1) on the glow and the pool only. Both are registered with `@property` (`<number>`,
  `inherits: false`, initial 0), so a move restyles those two elements and not the stage's subtree. The glow translates
  by `--rms-depth-near` times them, the pool by `--rms-depth-far`, both opposite to the pointer, through a 200 ms
  transition on `translate`. The disc, ring and numeral never move. Off under Still and while paused.
- **The rhythm ring** re-proportions over 320 ms on the press curve when the choice or a slider changes (each arc's
  `stroke-dasharray` and rotation transition).
- **The choice thumb** slides 240 ms on the ui curve (the kit's `--choice-t` and `--choice-ease`, re-pointed in 5.14).

### 6.5 How one view becomes the next

- **Phase change:** the ring's colour, the pool and the glow cross-fade to the new phase over 1400 ms on the scene
  curve. The room root sets `--rms-phase`; each lamp part (the arc, the glow, the pool, the phase pill) sets its own
  registered `--rms-phase-now` and `--rms-phase-glow-now` (`@property`, `<color>`, `inherits: false`) from it and
  carries its own transition, so a phase change restyles those four elements for 1.4 s, not the room (3.2). The arc
  refills by drawing from 12 o'clock (1100 ms reveal), after the exhale.
- **Lamp view in and out:** the side columns and header fade and blur out, the stage's lamp scales to its new size, the
  room name and leave control rise in, all on the scene curve over 1400 ms. The state change is
  `runViewTransition(() => flushSync(() => setView(next)))` from `lib/view-transition.ts`: no new helper, since it takes
  any update, holds WebKit to the plain path and recovers a wedged transition. Its `prefersReducedMotion()` returns
  false by design, so the unit checks `isStill()` first and, when still, sets the state directly. Only the stage lamp
  carries `view-transition-name: rms-lamp` (5.2), and only inside the motion gate (6.2); without view transitions the
  keyframes do the same.
- **Quiz in and out:** the lamp and the quiz panel cross-fade on the stage (`rmhstudy-scene`), and the edge readout
  steps in.
- **Phone tabs:** the kit `Tabs` panel change (no extra motion).
- **Pages** (landing, room, history, planner): the router's transition as today; each page's arrival (6.3) does the
  rest.

### 6.6 Signature: the lamp

The room's light is its clock.

1. **Burn.** While a phase runs, the lit arc is eaten clockwise from 12 o'clock as the server's tick arrives. Each tick
   sets the negative `stroke-dashoffset` (5.2) with no transition: at 440 px a 25-minute focus moves the arc's end 0.87
   px a second (a 1299 px circumference over 1500 s), under the eye's notice and one paint of the ring a second. A jump
   (skip, reset, settings change, join mid-phase) eases over 600 ms on the press curve instead.
2. **Breath.** While focus runs and is not paused, the Night glow (and in Day the pool) breathes, scale 1 to 1.035, a 6
   s half-cycle: five breaths a minute, a resting rate you can breathe with. Breaks do not breathe; rest is still.
3. **Minute.** When the minutes change, the new numeral steps in 24 px and fades in over 400 ms; the seconds change in
   place (tabular, no motion).
4. **Exhale.** When a phase ends the glow flares once (1400 ms), the colour cross-fades to the next phase, the arc draws
   itself full from 12 o'clock, and the phase-end line appears. If the chime is on, it sounds once (6.10).
5. **The people.** Pips settle onto the orbit as people arrive; a pip's ring takes its status over 200 ms when someone
   starts or stops.

### 6.7 The still path (Globe motion Still, or the OS's reduced motion)

Nothing is lost:

| Moving                                                                         | Under Still or reduced motion                                            |
| ------------------------------------------------------------------------------ | ------------------------------------------------------------------------ |
| Arrival (rise, pips, draw)                                                     | none; everything in place, the ring at its current fraction              |
| Burn                                                                           | unchanged (one step a second is not motion; it is the timer); jumps snap |
| Breath                                                                         | none; the glow is drawn at rest                                          |
| Minute step                                                                    | the numeral changes in place                                             |
| Exhale and colour fade                                                         | the new phase's colour at once; the phase-end line still shows for 5 s   |
| Pointer depth                                                                  | off                                                                      |
| Lamp view                                                                      | the layout switches at once; no blur, no view transition                 |
| Edge readout swap                                                              | at once                                                                  |
| Rhythm ring, choice thumb                                                      | jump                                                                     |
| Shelf fills, bars                                                              | drawn full                                                               |
| Today's two breaths                                                            | none; the outline and the word "Today" carry it                          |
| Year band wipe                                                                 | none                                                                     |
| The kit `Spinner` while connecting (`animate-spin`)                            | stopped; the word "Connecting…" carries the state                        |
| `ConnectionBanner`'s spinner while reconnecting (`app-spin`, 800 ms, infinite) | stopped; the word "Reconnecting…" carries the state                      |
| Flashcards: rule, answer rise, card step, ring step                            | none; the answer and the next card are in place at once                  |

The two spinners stop in the unit with one rule each, unlayered in `base.css`, since the kit's `RadialLoader` stops only
under the OS preference (`motion-reduce:animate-none`) and `ConnectionBanner` under neither:

```css
html[data-jelly-motion='still'] .rmhstudy-theme :is(.animate-spin, .app-spin) {
  animation: none;
}
@media (prefers-reduced-motion: reduce) {
  .rmhstudy-theme :is(.animate-spin, .app-spin) {
    animation: none;
  }
}
```

(A site-wide fix in `RadialLoader` and `ConnectionBanner` is the owner's call and is noted in the pull request.) CSS is
gated by the media query and the selector (6.2). JS reads `isStill()`, which covers both, before `runViewTransition`,
before attaching the pointer listener, and for scroll behaviour (`'auto'`).

### 6.8 Loops and when they stop

| Loop                                       | Runs while                                         | Stops                                                                                                                                                                                            |
| ------------------------------------------ | -------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| The breath                                 | focus is running and not paused                    | pause, a break, idle; the lamp off screen (`useOnScreen` sets `data-offscreen`, `animation-play-state: paused`); the tab hidden; Still or reduced motion (not declared); High contrast (no glow) |
| Today's breath                             | two iterations after arrival                       | by itself after 4.8 s                                                                                                                                                                            |
| The kit `Spinner` (`animate-spin`)         | the landing is connecting                          | connected; Still or reduced motion (6.7)                                                                                                                                                         |
| `ConnectionBanner`'s `app-spin`            | the room is reconnecting                           | reconnected or lost; Still or reduced motion (6.7)                                                                                                                                               |
| Browse rooms (`setInterval` 10 s, network) | the landing is open                                | the tab hidden (skips while hidden); unmount                                                                                                                                                     |
| Quiz countdown (`setInterval` 1 s, text)   | a question is open                                 | the question closes; unmount                                                                                                                                                                     |
| Away timer (one `setTimeout`, 60 s)        | the tab is hidden while the room is idle or paused | the tab returns; a phase starts; unmount                                                                                                                                                         |

There is no `requestAnimationFrame` in the unit, no canvas and no WebGL. The server's 1 s tick re-renders the lamp only:
chunk 2 moves the tick's subscribers so the tick updates the lamp and the edge readout, not the whole room (the room
page re-rendered every second before).

### 6.9 Cost and dependencies

- **Dependencies:** none added. CSS animations, `@property`, `IntersectionObserver`, view transitions (progressive) and
  the Screen Wake Lock (through `lib/shared/platform.ts`) are native. No framer-motion added to the unit.
- **Bytes:** Literata Latin 52,496 B, preloaded; other Literata subsets fetched only for their glyphs. New JS (Lamp,
  PhaseGlyph, PresenceOrbit, RhythmRing, RhythmFields, WeekShelf, the room parts): budget +14 KB gzip across the route's
  chunks, measured from `pnpm build` in each chunk's pull request against `scripts/check-bundle-budget.ts`. Chunk 4's
  stage replaces two copies of the review with one and adds no family.
- **Frame time, measured in each chunk's pull request** with a Chrome performance trace of the 1280 room at 4x CPU
  slowdown over 30 s of focus, then one phase change and one lamp view toggle:
  - the breath is a transform on one composited layer, and so is the Day pool's (`will-change: scale` on the pool, so a
    stage-sized gradient is scaled by the compositor and never repainted for the length of a focus);
  - the burn repaints the ring's box once a second; a tick costs under 2 ms of scripting (it re-renders the lamp only);
  - the minute step and the exhale are one-shots on small layers;
  - a phase change restyles the four lamp parts for 1.4 s (6.5), not the room;
  - the pointer depth restyles the glow and the pool per `pointermove` (registered, non-inherited `--px` and `--py`) and
    repaints neither (their change is a `translate` on composited layers);
  - lamp view's blur cross-fade paints for at most 1.4 s per toggle; arrival's blur runs once per element for 1.1 s; on
    `lib/low-end.ts` devices neither blurs (6.2).
- **Network:** a phase change sends no status (5.10: three statuses are derived on each client). A member going away
  sends one status, which the server broadcasts as the room state to the N members (N at most 20; each message carries
  the whole room state, chat history of up to 50 lines included, as every room broadcast does); coming back sends one
  more: two broadcasts per absence, never a burst. A repeated status broadcasts nothing; a client past 30 a minute is
  dropped. (Had every client sent its status at a host's Start, as first drafted, a 20-member room would have taken up
  to 20 broadcasts of 20 messages each, 400 full-state messages in a second.)

### 6.10 Sound

The chime (off by default, "Chime at phase end" in Settings) is one short synthesised tone through `getAudioContext()`
in `lib/shared/platform.ts` (no audio file, no new `AudioContext`): a soft two-partial bell, 600 ms, gain 0.12, a lower
pitch for a break starting than for focus starting. It plays only on a phase end the reader saw happen in this tab, at
most once per phase, never while the tab is hidden (the system notification from `useStudyActivityNotification` covers
that). Browsers start an audio context suspended until a gesture, and a phase end is not one, so turning the chime on
calls `resumeAudioContext()` inside that press, and while it is on each `pointerdown` in the room calls it again (a
no-op once running), which covers a reload. If the context is still suspended when a phase ends, the chime is skipped
without a sound or an error. It is not motion and plays under Still.

---

## 7. Words

Every string through `t()` with a literal `defaultValue`; changed wording is a new key; `pnpm i18n:extract` in each
chunk. Budgets from design.md section 6: a button at most three words, a label four, a heading eight, a toast or empty
state two short sentences, an error two sentences. None uses an em dash, an exclamation mark, a mid-sentence colon,
hype, "not X but Y" or interface-explaining text. Headings and labels in sentence case (the old "Create Study Room",
"Public Study Rooms", "My Tasks", "Room Settings", "MEMBERS (n)" go). Existing keys are reused where their words still
fit (`start`, `pause`, `resume`, `skip`, `reset`, `join`, `cancel`, `hosts-room`, `session-counter`, `phase-ready`,
`ban-confirm-title`, `ban-confirm-desc`, `field-new-task`, `field-room-code`, `unban`, `open-flashcards`, `refresh`,
`n-minutes`, the whole of `rmhstudy-focus` except where listed, the whole of `room-quiz` except where listed).

**`c-rmhstudy`, chunk 1** (shell and header, lamp, rhythm fields, settings device section, phase words)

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
| `copy-invite-code`    | Copy invite link, {{code}}                                                            |
| `invite-copied`       | Invite link copied.                                                                   |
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

| Key                     | English                                                          |
| ----------------------- | ---------------------------------------------------------------- |
| `leave-room`            | Leave room                                                       |
| `lamp-view`             | Lamp view                                                        |
| `lamp-view-leave`       | Leave lamp view                                                  |
| `settings-room`         | This room                                                        |
| `settings-host-only`    | Only {{host}} can change these.                                  |
| `settings-stop-first`   | Change these when the timer is stopped.                          |
| `auto-breaks`           | Start breaks automatically                                       |
| `auto-focus`            | Start focus automatically                                        |
| `public-room`           | Public room                                                      |
| `public-room-hint`      | Anyone can find and join it.                                     |
| `banned-heading`        | Banned                                                           |
| `banned-empty`          | Nobody is banned.                                                |
| `guest-line`            | {{host}} runs the timer.                                         |
| `studying_one`          | {{count}} studying                                               |
| `studying_other`        | {{count}} studying                                               |
| `in-room_one`           | {{count}} in the room                                            |
| `in-room_other`         | {{count}} in the room                                            |
| `just-you`              | Just you so far                                                  |
| `copy-invite`           | Copy invite                                                      |
| `people`                | People                                                           |
| `in-room-heading`       | In the room                                                      |
| `host`                  | Host                                                             |
| `status-studying`       | Studying                                                         |
| `status-break`          | On a break                                                       |
| `status-idle`           | Idle                                                             |
| `status-away`           | Away                                                             |
| `status-offline`        | Offline                                                          |
| `tasks-of`              | {{done}} of {{total}}                                            |
| `member-more`           | More for {{name}}                                                |
| `remove-member`         | Remove from room                                                 |
| `ban-member`            | Ban                                                              |
| `tasks-heading`         | Your tasks                                                       |
| `task-add`              | Add task                                                         |
| `task-delete`           | Delete {{task}}                                                  |
| `tasks-empty`           | No tasks yet. Add what you plan to finish.                       |
| `joining`               | Joining the room…                                                |
| `gone-not-found-title`  | No room with this code                                           |
| `gone-not-found-body`   | The host left or the code is wrong. Open a room or join another. |
| `gone-kicked-title`     | You were removed from this room                                  |
| `gone-kicked-body`      | You can join another room or open your own.                      |
| `gone-banned-title`     | You can't rejoin this room                                       |
| `gone-banned-body`      | The host banned you from it. Other rooms are open to you.        |
| `back-to-rooms`         | Back to rooms                                                    |
| `done-focus-auto_one`   | Focus done. Break for {{count}} minute.                          |
| `done-focus-auto_other` | Focus done. Break for {{count}} minutes.                         |
| `done-focus-host`       | Focus done. Start the break when you're ready.                   |
| `done-focus-guest`      | Focus done. {{host}} starts the break.                           |
| `done-break-auto_one`   | Break over. Focus for {{count}} minute.                          |
| `done-break-auto_other` | Break over. Focus for {{count}} minutes.                         |
| `done-break-host`       | Break over. Start the next focus when you're ready.              |
| `done-break-guest`      | Break over. {{host}} starts the next focus.                      |
| `done-long-auto`        | Long break over. A new cycle starts.                             |
| `done-long-host`        | Long break over. Start a new cycle when you're ready.            |
| `done-long-guest`       | Long break over. {{host}} starts the next cycle.                 |
| `room-paused`           | Room paused                                                      |
| `error-room-full`       | This room is full. It holds 20 people.                           |
| `error-not-host`        | Only the host can do that. Ask {{host}}.                         |
| `error-timer-active`    | Stop the timer first.                                            |
| `error-rate-limited`    | That was too fast. Try again in a moment.                        |
| `error-invalid`         | That did not go through. Try again.                              |
| `error-auth`            | Sign in again to keep studying.                                  |
| `error-quiz-refused`    | The quiz could not start. Try another deck.                      |
| `readout-left_one`      | {{count}} min left                                               |
| `readout-left_other`    | {{count}} min left                                               |
| `readout-show`          | Show the timer                                                   |
| `doc-title_one`         | {{count}} min left · RMH Study                                   |
| `doc-title_other`       | {{count}} min left · RMH Study                                   |
| `ban-reason`            | Reason (optional)                                                |
| `lamp-view-on`          | Lamp view on.                                                    |
| `lamp-view-off`         | Lamp view off.                                                   |
| `shortcut-lamp-view`    | Lamp view                                                        |
| `shortcut-pause`        | Pause or resume                                                  |

**`room-quiz`, chunk 2:** `option-yours` "Your pick", `option-answer` "Answer", `questions-choice` "Questions" (reuses
`questions` if equal; the extractor keeps one), `quiz-started` "Quiz started. Question {{index}} of {{total}}."

**`shared`, chunk 2:** `send` "Send" (ChatPanel's send button, which had no name).

The nine phase-end lines are picked by the phase that ended (`lastPhaseComplete.completedPhase`), the room's
`autoStartBreaks` (after a focus) or `autoStartWork` (after a break), and whether the reader is the host: `-auto` when
the next phase starts by itself, `-host` and `-guest` when it waits for the host, so a guest is never told to start what
only the host can.

**`c-rmhstudy`, chunk 3** (landing)

| Key                      | English                                                           |
| ------------------------ | ----------------------------------------------------------------- |
| `landing-title`          | Study together                                                    |
| `landing-lede`           | Open a room, share the code, and keep time with the people in it. |
| `start-heading`          | Start a room                                                      |
| `open-room`              | Open a room                                                       |
| `cycle`                  | a cycle                                                           |
| `join-heading`           | Join with a code                                                  |
| `rooms-open`             | Rooms open now                                                    |
| `rooms-open-empty`       | No open rooms right now. Open one and others can find it.         |
| `room-meta_one`          | {{phase}} · {{minutes}} min left · {{count}} person               |
| `room-meta_other`        | {{phase}} · {{minutes}} min left · {{count}} people               |
| `room-meta-paused_one`   | Paused · {{minutes}} min left · {{count}} person                  |
| `room-meta-paused_other` | Paused · {{minutes}} min left · {{count}} people                  |
| `room-meta-ready_one`    | Ready · {{focus}} min focus · {{count}} person                    |
| `room-meta-ready_other`  | Ready · {{focus}} min focus · {{count}} people                    |
| `flashcards-line`        | Drill solo with spaced repetition and an AI tutor.                |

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
`plan-confidence-solid` "Solid", `plan-hours-weekday` "Hours per weekday" (replaces `plan-hours`, whose six words were
over the label budget), `plan-delete-title` "Delete {{name}}?", `plan-delete-body` "Its topics and planned days go with
it." (the confirm's danger button reuses `plan-delete`, "Delete plan").

**`study-queue`, chunk 4** (the review stage, Flashcards): `review-all` "Review all" and `due-count_one` /
`due-count_other` "{{count}} due" (replace `review-all-due`, whose count moves into the row's mono figure),
`shortcut-reveal` "Show answer" (both reveal entries), `shortcut-grade-again` "Grade as Again", `shortcut-grade-hard`
"Grade as Hard", `shortcut-grade-good` "Grade as Good", `shortcut-grade-easy` "Grade as Easy", `shortcut-play-sound`
"Play the sound", `shortcut-say-again` "Say it again". The stage's other words are the existing `study-queue` keys
(`show-answer`, `grade-again` to `grade-easy`, `suspend-card`) and `card-history`'s `card-info`; the `feed` keys that
only the column's old review called are dropped by the extract.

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

| Gate                                                                          | Entry today                                                                                                                                                                      | Change, and the chunk                                                                                                                                                                                                                                                                                                                                                                                                                                                                                          |
| ----------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `lib/__tests__/design-references-baseline.json`                               | `"rmhstudy"`                                                                                                                                                                     | Deleted, with `components/rmhstudy/REFERENCES.md` written (done with this spec; `design-references.test.ts` passes).                                                                                                                                                                                                                                                                                                                                                                                           |
| `lib/__tests__/type-ratchet.test.ts`                                          | no entry                                                                                                                                                                         | Counts 1 family (`Literata`), 0 widths. No baseline entry. Chunk 1. Chunk 4 adds no family.                                                                                                                                                                                                                                                                                                                                                                                                                    |
| `lib/__tests__/words-ratchet-baseline.json`                                   | `c-rmhstudy` em dash `flashcards-subtitle`, exclamation `invite-link-copied` and `no-public-rooms`; `f-calendar` `request-matched`; `f-tools` `plan-shortfall`, `_one`, `_other` | Chunk 2 deletes `invite-link-copied`; chunk 3 deletes the other six, each with the key it retires. No new entry.                                                                                                                                                                                                                                                                                                                                                                                               |
| `lib/__tests__/keyframes-sanctioned.test.ts`                                  | no `rmhstudy-` or `study-` row                                                                                                                                                   | Five rows in chunk 1, two in chunk 2, three in chunk 3, three in chunk 4 (6.2).                                                                                                                                                                                                                                                                                                                                                                                                                                |
| `lib/__tests__/css-split-contract.test.ts`                                    | `rmhstudy.css` 71 lines                                                                                                                                                          | Every new sheet under 1500 lines. `rmhstudy.css` becomes an entry of imports; add it to `ENTRIES` only if its imports follow that test's partial-directory shape.                                                                                                                                                                                                                                                                                                                                              |
| `lib/__tests__/important-ratchet.test.ts`                                     | none                                                                                                                                                                             | Stays none: the High contrast rules (3.3), the colour-vision blocks and the spinner rules (6.7) win by specificity and order, not `!important`.                                                                                                                                                                                                                                                                                                                                                                |
| `lib/__tests__/raf-loop-allowlist.test.ts`                                    | none                                                                                                                                                                             | Stays none (no rAF anywhere).                                                                                                                                                                                                                                                                                                                                                                                                                                                                                  |
| `lib/__tests__/fouc-contract.test.ts` and the `lib/prepaint` tests            | no `/rmhstudy` entry                                                                                                                                                             | Chunk 1 adds `APP_ROUTE_THEME_BG['/rmhstudy']` with `defaultDark: true` ("every APP_ROUTE_THEME_BG entry declares how its page opens" fails an entry with neither `defaultDark` nor `system`), and `useStudyLook` takes both grounds from that entry ("every page that paints the document ground reads its colours from APP_ROUTE_THEME_BG"); High contrast keeps the Night entry's document ground and paints black on the app root only (3.1). Chunk 1 runs `fouc-contract.test.ts` and the prepaint tests. |
| `lib/__tests__/persist-ratchet.test.ts`                                       |                                                                                                                                                                                  | `look.ts` uses `lib/core/persist.ts`; no raw `localStorage` plus `JSON.parse`.                                                                                                                                                                                                                                                                                                                                                                                                                                 |
| `lib/__tests__/audio-context-ratchet.test.ts`                                 |                                                                                                                                                                                  | The chime uses `getAudioContext()` and `resumeAudioContext()` (chunk 2).                                                                                                                                                                                                                                                                                                                                                                                                                                       |
| `lib/__tests__/catalog-contract.test.ts` snapshot                             | the old description and longDescription                                                                                                                                          | Updated with 8 (chunk 1).                                                                                                                                                                                                                                                                                                                                                                                                                                                                                      |
| `lib/__tests__/arrival-coverage.test.ts`                                      | rmhstudy and study files that draw a `Skeleton`                                                                                                                                  | Every new file that draws a `Skeleton` uses an arrival tool (chunks 2, 3, 4).                                                                                                                                                                                                                                                                                                                                                                                                                                  |
| `lib/__tests__/ui-handrolled-ratchet.test.ts` and its baseline                | `ChatPanel`, the study review and others                                                                                                                                         | Only falls: ChatPanel's send becomes a kit `IconButton` (chunk 2); `ReviewAllLink` stops nesting a `Button` in a `Link`, and the stage adds no raw control (chunk 4). `.study-card` lives in the feature's stylesheet, not a call site's class list.                                                                                                                                                                                                                                                           |
| `lib/__tests__/game-viewport-consistency.test.ts`                             | `rmhstudy` in `FULLSCREEN_DIRS`                                                                                                                                                  | Holds: the shell's `100vh` line comes before its `100dvh` line (Rule 3, 5.1), no `aspect-ratio` beside a clamp (the lamp uses `inline-size` and `block-size` from `--lamp-d`), `items-center-safe` on the stage and on lamp view, which centre and scroll.                                                                                                                                                                                                                                                     |
| `lib/__tests__/stacking-consistency.test.ts`                                  | `rmhstudy` in `NON_SITE_DIRS`                                                                                                                                                    | No new z-index layer: lamp view is a layout state, dialogs and menus are the kit's, the reaction picker keeps its portal.                                                                                                                                                                                                                                                                                                                                                                                      |
| `ios-edge-contract.test.ts`                                                   |                                                                                                                                                                                  | Nothing new is fixed flush to an edge: the tab bar is in the flex column with safe-area padding; the edge readout is fixed to the stage column's inline end, mid-height.                                                                                                                                                                                                                                                                                                                                       |
| `lib/__tests__/design-consistency.test.ts`                                    | tablist, underline and accent-bar rules scan the unit                                                                                                                            | The phone tab bar and the planner's switcher are kit `Tabs`; `ChoiceGroup` is the kit's sanctioned radiogroup of Buttons.                                                                                                                                                                                                                                                                                                                                                                                      |
| `components/ui/__tests__/choice-group.test.tsx`, `group-conversions.test.tsx` | the calculator's                                                                                                                                                                 | Pass untouched: RMH Study adopts the primitive and does not edit it (chunk 1).                                                                                                                                                                                                                                                                                                                                                                                                                                 |
| `components/ui/__tests__/list-row.test.tsx`                                   | none                                                                                                                                                                             | New in chunk 1: `asChild` renders the child element with the row's classes; without it, a `<button>`.                                                                                                                                                                                                                                                                                                                                                                                                          |
| `lib/__tests__/shortcut-registry.test.ts`                                     | the site's shortcuts; `study.review.card-info` registers at mount                                                                                                                | Chunk 2 adds a case that registers the room's two shortcuts and expects `findShortcutConflicts()` to return none for them; chunk 4 adds the same for the review's eight new ones. Each declares a label and namespace.                                                                                                                                                                                                                                                                                         |
| `server/socket-server/handlers/__tests__/`                                    | chat-restricted, quiz, streak, window                                                                                                                                            | Chunk 1 adds `rmhstudy-browse.test.ts`: the browse result carries `remainingMs`, `totalMs` and `isPaused` from each room's timer, a paused room included. Chunk 2 adds `rmhstudy-status.test.ts`: a status outside the four is ignored, a repeat of the member's current status broadcasts nothing, and a 31st status in a minute is dropped. The existing four pass.                                                                                                                                          |
| `realtime-auth.test.ts`, `scheduler-ratchet.test.ts`                          | `lib/rmhstudy/socket.ts`; the handler's row                                                                                                                                      | Unchanged: no new socket, no new server interval.                                                                                                                                                                                                                                                                                                                                                                                                                                                              |
| i18n gates (`i18n-default-drift`, catalog integrity)                          |                                                                                                                                                                                  | Every chunk extracts and runs them.                                                                                                                                                                                                                                                                                                                                                                                                                                                                            |
| `pnpm fonts:check`                                                            |                                                                                                                                                                                  | Chunk 1 regenerates `app/fonts/rmhstudy.css`.                                                                                                                                                                                                                                                                                                                                                                                                                                                                  |
| Tests pinning old markup                                                      | `components/study/__tests__/occlusion-review.product.test.tsx`                                                                                                                   | Chunk 4 runs it; the occlusion view renders inside the sheet unchanged. None in `components/rmhstudy`.                                                                                                                                                                                                                                                                                                                                                                                                         |

---

## 10. Implementation plan

Four chunks, each its own pull request. Chunk 1 lands first and owns everything the others share (the kit additions in
5.14 but ChatPanel and the overlay heading, the High contrast and colour-vision rules, the notify re-point, the still
rules, the browse payload, `RhythmFields`). Chunks 2, 3 and 4 depend only on chunk 1 and may be built in parallel. They
share files at different lines (`locales/en/c-rmhstudy.json` for 2 and 3; `lib/rmhstudy/store.ts`, chunk 1 the settings
and chunk 2 the notices; `lib/__tests__/keyframes-sanctioned.test.ts` for all four;
`lib/__tests__/ui-handrolled-baseline.json` for 2 and 4): whichever merges later rebases and re-extracts. Each key is
listed in 7 under the chunk whose component calls it, so every extract keeps it. Builders read design.md sections 1, 3,
6, 8 and 9 themselves. Nobody starts a second dev server; shots go to the scratchpad only, with `shoot.mjs` for the
documents and the map's harness (`design/rmhstudy/scripts/room.mjs` for two-user rooms, `inject.mjs` to draw
reconnecting, peer-wait, quiz and not-found states through the store; the shared socket server needs
`--disable-web-security` from `127.0.0.1`, as those scripts do).

### Chunk 1: foundation (scheme, look, type, shell, lamp, kit)

Files owned:

- `components/rmhstudy/rmhstudy.css` (becomes the entry, 3.1), `components/rmhstudy/styles/base.css` (new: the scheme in
  three looks, the re-pointed contracts with their selector list, the surface-role accent repeat, the flattening rule,
  the High contrast control rules, the colour-vision blocks, the ChoiceGroup re-skin, type steps, motion tokens, the
  motion gate, the spinner still rules, the lamp, `:lang(ar)` rules), `styles/room.css` and `styles/desk.css` (new,
  header comments only; chunks 2 and 3 fill them).
- `scripts/gen-self-hosted-fonts.ts` (the group in 4.2), `app/fonts/rmhstudy.css` (generated), `app/fonts/CREDITS.md`.
- `app/routes/rmhstudy.tsx` (font sheet and preload).
- `lib/rmhstudy/look.ts` (new), `components/rmhstudy/useStudyLook.ts` (new), `components/rmhstudy/RmhStudyShell.tsx`
  (the room's flex column with `--kb-inset`, `data-low-end`), `stores/themeStore.ts` (the entry with
  `defaultDark: true`), `lib/rmhstudy/store.ts` (settings: `theme` and the unused fields out, `chime` and `lampOnFocus`
  in; it keeps its `merge`), `lib/rmhstudy/rhythm.ts` (new: limits and presets).
- `lib/rmhstudy/types.ts` and `server/socket-server/handlers/rmhstudy.ts` (the browse result's three fields only),
  `server/socket-server/handlers/__tests__/rmhstudy-browse.test.ts` (new).
- `components/ui/choice-group.tsx` (adopted as the calculator wrote it, 5.14), `hooks/useOnScreen.ts` (moved, with the
  calculator's imports), `components/ui/list-row.tsx` (`asChild`) and `components/ui/__tests__/list-row.test.tsx` (new),
  `components/ui/kbd.tsx` (new) and `components/site/KeyboardShortcuts.tsx` (imports it),
  `components/shared/AppHeader.tsx` (the back control's coarse-pointer size).
- `lib/appearance/still.ts` (new: `isStill`, `useStill`) and `components/rmh-cars/motion/still.ts` (re-exports them).
- `components/rmhstudy/Lamp.tsx`, `PhaseGlyph.tsx`, `RhythmFields.tsx`, `SettingsDialog.tsx` (device section and a
  `roomSection` slot), `motion.ts` (all new), `RmhStudyHeader.tsx` (Settings button, `leftActions` and `rightActions`,
  `inviteCode` and its chip, status only where a socket is open, history icon removed), `lib/motion.ts` (`EASE.reveal`).
- `components/rmhstudy/RmhStudyRoomPage.tsx` (only the timer swapped for `Lamp` at stage size in its current card, and
  `inviteCode` passed to the header; chunk 2 rebuilds the page) and `components/rmhstudy/RmhStudyLanding.tsx` (only the
  presets and range inputs swapped for `RhythmFields`; chunk 3 rebuilds the page).
- `lib/catalog/apps/rmhstudy.ts` and the catalog-contract snapshot.
- `locales/en/c-rmhstudy.json` (extracted).
- Gate edits: `keyframes-sanctioned.test.ts` (five rows).
- In the scratchpad, not the repository: `design/rmhstudy/scripts/probe-contract.mjs` (3.3).

Screens: the shell and header on every screen in the three looks; the existing room, landing, history and planner
re-paletted by the scheme alone (flat opaque sheets, ink controls, the chat send button visible in Day); the old room's
timer replaced by `Lamp`; the landing's rhythm fields; the settings dialog with the device section from every header.

Verification: `shoot.mjs` for `/rmhstudy`, `/rmhstudy/history`, `/rmhstudy/planner` at
`--themes day,night --widths 390,1280`, with `--ls rmhstudy-look={"dark":true,"contrast":true}` for High contrast,
`--lang ar`, `--still`, and once with the OS's reduced motion emulated (Playwright `reducedMotion: 'reduce'`, the
setting left on Full: nothing breathes or rises); High contrast shots of the settings dialog open (each Switch on and
off, the Appearance choice) and of the landing's rhythm choice; Day and Night with the colour-vision setting on
deuteranopia (the success and danger retints, 3.3); `probe-contract.mjs` in Night, Day before and after hydration and
High contrast, which must pass; `room.mjs` for a working room in the three looks (the lamp burns, breathes in Night, the
send button shows in Day); a throttled load showing the Literata preload and swap without a jump (the fallback metrics);
a Day reload showing no Night flash; the design gates line from the agent environment notes plus `keyframes-sanctioned`,
`game-viewport-consistency`, `css-split-contract`, `persist-ratchet`, `catalog-contract`, `i18n-default-drift`,
`pnpm test lib/__tests__/fouc-contract.test.ts` and the prepaint tests;
`pnpm test components/ui/__tests__/choice-group.test.tsx components/ui/__tests__/group-conversions.test.tsx components/ui/__tests__/list-row.test.tsx`;
`pnpm test server/socket-server/handlers/__tests__/rmhstudy-browse.test.ts`; the calculator's shots once (its
`useOnScreen` import moved); `pnpm fonts:check`; oxlint on the changed files; `flock <lock> pnpm typecheck`;
`pnpm check:consistency --working --fast`.

### Chunk 2: the room

Files owned: `components/rmhstudy/RmhStudyRoomPage.tsx` (becomes the composition), `components/rmhstudy/room/` (new:
`RoomLayout.tsx`, `LampStage.tsx`, `HostControls.tsx`, `TaskList.tsx`, `PeopleRoll.tsx`, `PresenceOrbit.tsx`,
`EdgeReadout.tsx`, `useLampView.ts`, `useRoomShortcuts.ts`, `RoomSettingsSection.tsx`, `BanDialog.tsx`, `RoomGone.tsx`,
`PhaseEndLine.tsx`, `RoomNotices.tsx`, `useAwayStatus.ts`, `usePhaseChime.ts`, `useDocumentTitle.ts`),
`RoomQuizPanel.tsx`, `QuizStartDialog.tsx`, `app/routes/rmhstudy/$roomId.tsx` (stale comments), `styles/room.css`,
`lib/rmhstudy/socket.ts` and `lib/rmhstudy/store.ts` (notices, `roomGone`), `server/socket-server/config.ts` (the rule),
`server/socket-server/handlers/rmhstudy.ts` (the status handler's early return and limit),
`server/socket-server/handlers/__tests__/rmhstudy-status.test.ts` (new), `components/shared/ChatPanel.tsx` (5.14),
`components/shared/ConnectionStatus.tsx` and `components/shared/AppShell.tsx` (the optional heading),
`locales/en/c-rmhstudy.json`, `locales/en/room-quiz.json`, `locales/en/shared.json` (`send`), and the gate lines:
`keyframes-sanctioned.test.ts` (two rows), `words-ratchet-baseline.json` (`invite-link-copied`),
`ui-handrolled-baseline.json` (ChatPanel's send), `lib/__tests__/shortcut-registry.test.ts` (one case). The
`--rmhstudy-work/break/long-break` aliases are removed once nothing reads them.

Screens: every room state in 5.5 at 390 and 1280 (joining, gone in its three forms, ready, focus, paused, short break,
long break, phase end as host and as guest, alone, guest, reconnecting, peer wait), the three phone tabs with unread
chat, lamp view, the edge readout (desktop pill, phone chip, and as text during a quiz), the settings dialog with the
room section (host idle, host running, guest), ban confirm, the member menu, the quiz (start dialog, question, reveal,
ended).

Verification: `room.mjs` with two users for every state above at the four theme and width combinations, plus High
contrast at 1280, `--lang ar` for focus, people and quiz reveal, and `--still` and reduced motion for focus, phase end
and lamp view. Keyboard only: Tab through header, tasks, controls, roll, chat; `F` into lamp view (focus lands on "Leave
lamp view") and out (focus returns), `K` pauses and resumes for the host and does nothing for a guest, `Escape`; with
single-key shortcuts set to Off in the site's Keyboard settings `F` and `K` do nothing, and set to Alt `Alt+F` and
`Alt+K` work; a key pressed with the ban dialog or the member menu open does nothing; with "Lamp view on focus" on, a
guest typing in chat as the host starts focus keeps the field and stays out of lamp view. A screen-reader pass of the
minute summaries, the phase-end line, lamp view on and off, and the quiz's start. On a 390 touch emulation: every
control at 44 px (the header's back control, the invite chip, Reset and Skip, task rows, chat send, reaction chips,
React and the emoji button among them), and with the keyboard inset set, the chat field stays above the keyboard while
typing. Presence: the host starts focus and the socket frames show no status message; the guest hides the tab for 60 s
while idle and shows as Away on the host's roll, then Idle on return; the guest's pips change as the host starts, pauses
and breaks. The design gates; `keyframes-sanctioned`, `game-viewport-consistency`, `stacking-consistency`,
`audio-context-ratchet`, `arrival-coverage`, `words-ratchet`, `ui-handrolled-ratchet`, i18n gates;
`pnpm test server/socket-server/handlers/__tests__/rmhstudy`; `pnpm test lib/__tests__/shortcut-registry.test.ts`; the
ChatPanel users (RMH Type, Altair) shot once each with a reacted message, and the RMH Type owner told; oxlint;
typecheck; `check:consistency --working --fast`; a performance trace of 30 s of focus at 1280, one phase change and one
lamp view toggle (numbers in the pull request).

### Chunk 3: landing, history, planner

Files owned: `components/rmhstudy/RmhStudyLanding.tsx` (becomes the composition), `components/rmhstudy/landing/` (new:
`StartRoom.tsx`, `RhythmRing.tsx`, `JoinRoom.tsx`, `OpenRooms.tsx`, `DeskLinks.tsx`), `BodyDoublePanel.tsx`,
`StudyStreakPrompt.tsx`, `HistoryLink.tsx`, `PlannerLink.tsx`, `FocusHistory.tsx`, `components/rmhstudy/history/` (new:
`WeekShelf.tsx`, `HistoryFigures.tsx`), `FocusGoal.tsx`, `FocusSessions.tsx`, `StudyPlanner.tsx`,
`components/rmhstudy/planner/` (new: `PlanForm.tsx`, `PlanLedger.tsx`, `DeletePlanDialog.tsx`), `styles/desk.css`,
`locales/en/c-rmhstudy.json`, `locales/en/rmhstudy-focus.json`, `locales/en/rmhstudy-streaks.json`, the planner keys of
`locales/en/f-tools.json`, the study keys of `locales/en/f-calendar.json`, and the gate lines:
`keyframes-sanctioned.test.ts` (three rows), `words-ratchet-baseline.json` (six entries).

Screens: the landing (connecting, connected, rooms open empty and filled with a running, a paused and an idle room,
Custom rhythm open, streak prompt shown, a buddy request waiting and matched), history (loading, empty, error, filled;
this week and a past week; goal set, reached, editing), planner (no plans, a new plan in Edit, a saved plan in Plan,
shortfall, the delete confirm).

Verification: `shoot.mjs` for each screen and state at the four combinations, High contrast at 390 (the real `StartRoom`
rhythm choice and the delete confirm), `--lang ar` for the landing, history filled and the planner (weekday labels and
durations translated through `Intl` and `t()`, the shelf and band mirrored), `--still` and reduced motion for history
filled (vessels full, no wipe) and the landing while connecting (the spinner still); at 390 no page is wider than the
viewport (`document.documentElement.scrollWidth` is 390 on every screen, the planner included); the desk links and
matched buddy rows open in a new tab on middle-click; the design gates; `keyframes-sanctioned`, `words-ratchet`,
`arrival-coverage`, i18n gates; `pnpm test:product lib/rmhstudy` and the `calendar-core` study-buddy tests; oxlint;
typecheck; `check:consistency --working --fast`.

### Chunk 4: Flashcards review and practice test

Depends on chunk 1 (`Kbd`, `ListRow` `asChild`, `EASE.reveal`); parallel with chunks 2 and 3.

Files owned: `components/study/review/ReviewStage.tsx`, `components/study/review/review.css` and
`components/study/review/SessionRing.tsx` (new), `components/study/ReviewAll.tsx` and
`components/feed/DeckStudyColumn.tsx` (their review halves draw `ReviewStage`; their data, queues and grading stay),
`components/study/useReviewKeys.ts` (deleted once unused), `components/study/PracticeTest.tsx` (the frame only),
`components/study/DueCount.tsx` (`ReviewAllLink`), `locales/en/study-queue.json`, `locales/en/study-tests.json` if a key
changes, the `feed` keys the old column review called (dropped by the extract), and the gate lines:
`keyframes-sanctioned.test.ts` (three rows), `ui-handrolled-baseline.json` (the entries that fall),
`lib/__tests__/shortcut-registry.test.ts` (one case). `components/rmhstudy/REFERENCES.md` already carries the Flashcards
paragraph (written with this spec).

Screens: `/study/review` and `/study/$deckId` with a front showing, the answer revealed, between two cards, a cloze, an
occlusion and a card with sound; the practice test (a question, a verdict); the study home with "Review all" (and the
flashcards column, where it also shows). Day and Night at 390 and 1280, Arabic, `--still` and reduced motion.

Verification: keyboard only through a batch: `Space` and `Enter` reveal (and do not when focus is on a button or link),
`1` to `4` grade, `I`, `P` and `A` act and stay quiet straight after `g`; with single-key shortcuts Off none fires, and
with Alt each works behind Alt; the hints show the reader's keys. The ring grows one step per graded card. "Review all"
is one link in the tab order. `pnpm test components/study` (the occlusion product test with `pnpm test:product`),
`pnpm test lib/__tests__/shortcut-registry.test.ts`; the design gates; `keyframes-sanctioned`, `ui-handrolled-ratchet`,
`arrival-coverage`, i18n gates; oxlint; typecheck; `check:consistency --working --fast`.

---

## Review notes

An adversarial review of the first draft raised 26 issues. Every valid one is fixed in the sections above. Where the
spec took a different route from the reviewer's suggested fix, or the reviewer's premise was partly wrong, the reason is
here.

- **High contrast controls (3.3).** Partly wrong in one detail: the ChoiceGroup's options do not get opaque fills over
  the thumb, because the kit's own unlayered option rule
  (`[data-slot='choice-group'] > [data-slot='button'][role='radio']`, 0,3,0) already beats the shared High contrast fill
  (0,2,0). The chosen option's ink does tie at 0,4,0 and then depends on stylesheet order, and the Switch and primary
  findings stand, so all three get scoped rules. Those rules are local to RMH Study rather than an exemption in the
  shared repaint: RMH Tube relies on that repaint for its High contrast Create and Join, and the RMH Type spec writes
  its own scoped rules; changing the shared rule would change both.
- **Lamp view transition (6.5).** No new helper in `lib/view-transition.ts`: `runViewTransition(update)` already takes
  any update, same-document, and does the WebKit guard and the recovery the reviewer asked for. The unit checks
  `isStill()` itself because that module's `prefersReducedMotion()` returns false by design.
- **Keyboard (5.16).** No local "Keyboard shortcuts" switch. The site already has the registry and Keyboard settings
  that make single-character shortcuts turnable off, movable behind Alt and remappable (WCAG 2.1.4); a second, local
  switch would disagree with the site's. The room's keys and the flashcards' review keys join that registry.
- **Presence (5.10).** Studying, break and idle are derived on each client rather than on the server: every client
  already holds the phase and pause flag, so deriving them costs no message at all, where a server-side derivation would
  still broadcast. Only `away` (sent only while the room is idle or paused) and offline remain member state.
- **Browse payload (5.11).** In chunk 1, not chunk 2, so that chunks 2 and 3 stay parallel (the reviewer's chunk
  separability issue asks for the same). The new field is `totalMs`, as in `TimerState`, rather than `phaseDurationMs`.
- **ChoiceGroup and useOnScreen (5.14).** The line quoted from the calculator spec ("feature-local until a second
  product needs it") is not in it; it is removed. The calculator's ChoiceGroup is already a kit file in the working
  tree, so this spec adopts it as written. The calculator spec still names `components/rmhcalculator/useOnScreen.ts`; it
  is outside this unit and was not edited here, and its owner should note the move to `hooks/useOnScreen.ts`.
- **OS reduced motion (6.2, 6.7).** The repository guide's "do not add reduced-motion preference branches" is about
  framer-motion's global `MotionConfig`; for CSS and the still path, the shipped precedent is RMH Cars, which honours
  both the setting and the OS preference. The unit follows RMH Cars, and lifts its two functions into
  `lib/appearance/still.ts` rather than writing a second copy.
- **First paint (3.1).** Of the two options offered for High contrast, the document ground stays at the Night entry and
  black is painted on the app root only; no second named constant is added beside the map.
- **The invite chip (5.1, 5.14).** Rather than enlarging AppHeader's own code chip for every app, RMH Study renders its
  own chip (a kit `Button` named "Copy invite link, {{code}}") and AppHeader changes only its back control.
- **Flashcards scope (5.17).** Included as chunk 4, scoped to the review in both its places, the practice test's frame
  and "Review all". Browse, the editors, the folder list and stats keep their look, because they are forms and lists the
  lamp's language has nothing to add to, and redesigning them would double the unit; the pull request names the boundary
  for the owner.
- **Today's outline (3.4).** The dip under 3:1 at the low point of each of the two breaths is kept and recorded: it
  lasts a moment twice on arrival, and the word "Today" carries the state throughout.
