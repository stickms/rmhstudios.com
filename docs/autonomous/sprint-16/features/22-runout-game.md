# 22 — The run-out game: Spine Run

Surface: the run-out platform at the end of every flyover surface whose list has ended (19). Wave 8 (slot A).
Namespace `flyover-game`. Module `lib/flyover/game/`, UI `components/flyover/game/`. Depends on 01, 02, 05 (holes),
09 (the globe pauses it), 15 (nodes), 19 (the platform); not on 10 (V-31).

## User story

As a member who has flown to the end of a list, I want a small game waiting on the platform — press start and a bead
rolls back up the whole page I just read, eating the words and the graph nodes it passes, hopping the gaps between
sections, against the clock — and a grade at the top, so that reaching the end of the feed is a reward and not a dead
end.

## Requirements elicitation

- **What exists (verified):** 19's platform (`runout.platformRect()`, the resting bead drawn), 05's
  holes API (`ctx.read<HolesApi>('holes')`, shared by its `holes` family on mount, V-22; absent at tier 0), 15's nodes
  published with `ctx.share('nodes', …)`, the scheduler's physics
  channel, 01's `hud` layer (z below `--z-floating`, so the globe stays above), `getAudioContext()` and
  `resumeAudioContext()` (`lib/shared/platform.ts`; `lib/__tests__/audio-context-ratchet.test.ts` forbids `new
  AudioContext()`), `lib/core/persist` for stored values, the device-data registry (`lib/device-data/registry.ts`).
- **Reference (traced):** REF-F40 (a mini-game at the run-out: start bar, physics ball, growth by eating content,
  holes, timer, grade, mute, close), E26–E29, §5 (Game: "start ↑" begins play; the page becomes inert, the nav hides,
  the ball rolls up the page from the bottom — cruise 700 px/s, min 350, max 1500, accelerate 1200, brake 2400, steer
  4000 px/s², side limit 900, gravity 6500, bounce 0.6; it grows by eating graph nodes (5 %) and words (3.5 %, up to
  3.5×, capped at a third of the view height); holes between sections must be jumped (hop 1.2, a boost jump); falling
  in ends the run ("Fell in a hole"); reaching the top ends with a time, a grade from A++ (≥ 0.56) to D− and a
  breakdown; "again" and "close"; music at 30 % with mute; focus returns to the element focused before play), E27
  (the control bar on the pad: hop / space, steer / ← → A D, faster / ↑ W, a start key, brake / ↓ S, speed, to the
  finish in px; in play a timer top-left, square mute and close top-right, words outlined as targets, a finish card).
- **Owner decisions:** O-16-7 (the end-of-page game as its own feature, original in design and assets), O-16-5 (the
  globe stays usable and is not covered), O-16-8.
- **Decisions:**
  - **Spine Run, original:** the bead is the spine's dot grown solid — an ink node of 10 px with 10 satellite dots on
    hairlines that orbit as it rolls and multiply as it eats — not the reference's ball. Targets are outlined in ink
    (1px `--site-text` boxes around word boxes; no pink, no accent), eaten words are hatched over (the page's text is
    never changed: the hatch is a drawing in `over`). Holes are 05's funnels at band boundaries. The music is our own:
    a generated four-bar loop (a pulse-wave bass and a triangle lead on the spine's rhythm), synthesised at run time
    with the shared audio context; sound effects (eat, hop, fall, finish) likewise. No asset of the reference is used.
  - **Mechanics:** the reference's constants (`GAME` in `constants.ts`); the bead starts on the pad and rolls up the
    page; the camera follows it (the game drives `window.scrollTo` through the FrameDriver; native scroll input is
    ignored while playing: non-passive `wheel` and `touchmove` listeners on `window` call `preventDefault` only while
    a run is `playing`, and the scroll keys are the game's own bindings; V-13); eat radius = bead radius; growth by nodes 5 %, words 3.5 %, capped at 3.5× and at a third of
    the view height; holes radius 2.5× the bead, a hop clears 1.2 radius; falling ends the run.
  - **Grade:** score = (nodes eaten / nodes on the page) × 0.4 + (words eaten / words in the window path) × 0.4 +
    (jumps cleared / holes) × 0.2, scaled by a time factor (par = page length / cruise); A++ ≥ 0.56 … D− below 0.08,
    in twelve steps (A++, A+, A, A−, B+, B, B−, C+, C, C−, D, D−); the breakdown line "{{nodes}} nodes + {{words}}
    words + {{jumps}} for jumps".
  - **During play:** `main`, the sidebar and the margin column are `inert` (still drawn); the globe is not (it stays
    usable; opening it pauses the game, closing resumes); the hud's buttons (mute, close) are the only tab stops beside
    the globe; `Escape` and close end the run; the live region announces "Spine Run started", "Fell in a hole" and the
    finish with the time and grade. Focus returns to the element focused before play.
  - **Touch:** on a coarse pointer the pad shows four on-screen controls (hop, left, right, brake) as `hud` buttons
    44 px high in the lower start corner and the upper end corner, never in the globe's or the pill's lane.
  - **Best time** per surface kind is kept on the device (`rmh-flyover-best`, a `lib/core/persist` value listed in the
    device-data registry), shown on the finish card.

## Functional requirements

- FR-1 `lib/flyover/game/physics.ts` (pure): the bead's integration (`dt` clamped), steering, gravity, bounce, hop,
  hole capture, the side limit.
- FR-2 `lib/flyover/game/world.ts`: the run's world from the page: word boxes (a `Range` per text node in the planes
  along the path, split by `Intl.Segmenter` words, only in the visible window as the bead climbs), measured in flat
  document space through `ctx.measure(fn)` (the frozen contract's flat-measure hook, V-5: a `Range` inside a posed
  plane otherwise returns its projected box), so collisions run on the sheet, where the bead's physics are, nodes from
  `ctx.read('nodes')`, holes at band boundaries through `ctx.read<HolesApi>('holes')` (05, V-22; when it is absent —
  tier 0 — the run has no holes and the jumps term of the score is dropped and the other two renormalised to 0.5 each).
  Headings' words are measured from the real headings like any text (10's standing copies are decorative and
  `aria-hidden`), so the game needs nothing from 10 (V-31).
- FR-3 `lib/flyover/game/score.ts` (pure): score, grade, breakdown, best time.
- FR-4 `lib/flyover/game/audio.ts`: the loop and effects on `getAudioContext()`, started only by the start gesture,
  30 % gain, mute.
- FR-5 `lib/flyover/game/run.ts`: the state machine (`ready` on the pad → `playing` → `fell` | `finished` → `ready`),
  inert management, focus save and restore, announcements, the globe pause, input (keys `↑ W ↓ S ← → A D Space Escape`
  bound only while playing or while the pad's start key has focus, through the shortcut registry's `game:` scope so
  `findShortcutConflicts()` sees them).
- FR-6 `components/flyover/game/StartBar.tsx` (the control bar lying on the pad: real buttons, rendered into the `hud`
  plane 19's `onPad` hands over, posed with the pad; never into a drawing layer, which is `inert`, V-2),
  `Hud.tsx` (timer, mute, close; fixed, 16 px plus the safe area off the edges), `FinishCard.tsx` (time, grade,
  breakdown, best, "Again", "Close"), `TouchControls.tsx`; rendered with `createRoot` into the `hud` layer; strings in
  `flyover-game`; Steel controls (the start key is the one ink primary of the view, R4).
- FR-7 Mounting: the game registers no drawing family of its own; the start bar mounts on the pad through 19's
  `runout.onPad(({ plane, hud, ctx }) => …)` hook (19 exports it; this feature only calls it), and the run reaches the
  engine's context (`measure`, `read('nodes')`, `request('physics')`, `on('pointer')`) through the `ctx` 19's runout
  family hands to `onPad`, and the game's chunk is imported only when
  the pad first comes into the window.
- FR-8 The device-data line and the `docs/flyover.md` section.

## Non-functional requirements

- **Frame time while playing:** p95 ≤ 16.7 ms at 1280, ≤ 22 ms at 390 (tier 1 drops trails and targets beyond the
  next 1.5 H).
- **Audio:** no sound before the start press; nothing constructs an `AudioContext` (the ratchet).
- **iOS:** the hud is fixed but floats 16 px plus the safe area off every edge; `ios-edge-contract.test.ts` passes
  with no baseline change.
- **Accessibility:** the run is announced; every hud control is a labelled button with the K10 ring; the run can be
  ended from the keyboard; inert is removed on every exit path (tested).
- **Never covers the globe:** the hud registers keep-outs and sits below `--z-floating`.

## Testing requirements

- Product suite `lib/flyover/__tests__/game-physics.product.test.ts`: cruise, min, max, brake, steer limits, gravity
  and bounce, hop clearing a hole of 2.5 r, capture when short.
- Product suite `lib/flyover/__tests__/game-score.product.test.ts`: grade thresholds (each of the twelve), breakdown,
  best time.
- Main suite `lib/flyover/__tests__/game-run.test.ts`: inert on and off on every exit path, focus restored, the globe
  pause, announcements.
- `lib/__tests__/audio-context-ratchet.test.ts`, `lib/__tests__/shortcut-registry.test.ts`,
  `components/settings/__tests__/device-registry.test.ts`.
- Browser (`--case runout-game`): a short seeded surface; reach the pad, press start, play scripted keys to the top
  (finish card with a grade), again, fall into a hole, close (focus back); the globe opens mid-run (paused) and closes
  (resumed); touch controls at 390; screenshots of the pad, play and the finish card, Day and Night, `ar`; frame times.

## Acceptance criteria

- [ ] At the end of a list, the platform offers Spine Run; starting it rolls a bead up the page eating words and
      nodes and hopping section gaps, against the clock.
- [ ] Finishing gives a time, a grade and a breakdown; falling ends the run; both can be retried or closed.
- [ ] The globe stays above and usable; the page is inert only while playing and focus comes back after.

## Out of scope

Leaderboards, sharing a score, playing anywhere but the run-out.
