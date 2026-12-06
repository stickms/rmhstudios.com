# 01 — Cursor Curling in RMHBox

Surface: RMHBox (`/rmhbox`), a new minigame in the lobby's game list, its match history detail, and its awards. Wave 1.
Namespace `cursor-curling`. App tier (L8).

**Who, how often, what before:** the groups who play RMHBox together every week get a physics minigame they can play
with a mouse or a thumb; before, the 13 live minigames were word, drawing, trivia and two memory/typing rounds
(Sequence Sam, Human Keyboard) with no physics at all, and Cursor Curling was a commented-out stub in the registry.

## User story

As a member who plays RMHBox with friends, I want a quick physics round where we take turns sliding stones toward a
target — and can sweep a friend's stone to carry it further — so that a party night has something to play that is not
another prompt.

## Requirements elicitation

- **What exists (verified):**
  - `lib/rmhbox/minigame-registry.ts` holds the commented stub `'cursor-curling'` (about line 691: 2–8 players, about
    150 s, `category: 'action'`, `joinInProgressPolicy: 'spectate_only'`), after `human-keyboard` (sprint 15 01, the last
    minigame added; it is the model to copy: `lib/rmhbox/human-keyboard/{rules,settings,schemas,data-loader}.ts`,
    `server/rmhbox/minigames/human-keyboard/{handler,index,types}.ts`,
    `components/rmhbox/minigames/human-keyboard/HumanKeyboardGame.tsx` and `HumanKeyboardHistoryDetail.tsx`).
  - The design is written: `docs/rmhbox/design-spec/minigames-3.md` §3 "Cursor Curling" (line 1075 on): three ends, a
    vertical rink 400 × 600 with the house at (200, 100) and ring radii 15/40/70/100; a throw is `{ angle, power }`; the
    server simulates (friction 0.98 per 33 ms tick, top speed 15 px a tick, stop under 0.1, restitution 0.7, wall
    bounce); sweeping is a 60 px zone in front of a moving stone, a 500 ms window and 6 strokes to count, friction 0.995
    while swept; scoring 100/60/30/10 by ring plus 50 for the stone closest to the button; events `THROW_STONE` and
    `SWEEP`; aim and power are hidden from other players until the throw.
  - Wiring every minigame needs: `server/rmhbox/game-coordinator.ts` (handler map),
    `components/rmhbox/minigames/MinigameRenderer.tsx` and `minigame-loaders.ts` (lazy chunks),
    `components/rmhbox/minigame-icons.ts`, `lib/rmhbox/history-display-registrations.ts` (match history detail), the
    hub's rate limits (`SOCKET_RATE_LIMITS` in `server/rmhbox/config.ts`), and `lib/rmhbox/audio.ts` for sounds.
- **Decisions:**
  - **Turn order:** players throw in seat order, one stone per player per end, three ends (two ends with seven or more
    players, so a round stays under three minutes). The order is reversed each end so nobody always throws last.
  - **Deliberate departures from `minigames-3.md` §3 (validation):** the spec's separate 3 s aim and 2 s oscillating
    power phases become one aim phase (drag-back sets both, 10–20 s by setting), because an oscillating meter is an idle
    animation (R5 applies inside the app tier's chrome-free rink too, and it is hard on touch); the spec's random throw
    order becomes seat order reversed each end (fair and testable); position broadcasts are 15 Hz instead of 30 Hz
    (the client interpolates); the angle is clamped to ±30° (±π/6 in radians, the unit the spec's schema uses) because
    wider throws only hit the side walls of a 400 px rink. Everything else (rink, rings, friction, restitution, sweep
    window and threshold, scoring, events, hidden aim) is the spec's.
  - **The server is authoritative.** The client sends only `{ angle, power }` (angle −30°…30° from straight up, power
    0–1) and sweep strokes; the server runs the fixed-step simulation in `lib/rmhbox/cursor-curling/physics.ts` (pure,
    shared with the client for the preview line only) and broadcasts stone positions at 15 Hz during motion and a final
    settle. A client never reports where a stone stopped.
  - **Sweeping:** any player other than the thrower may sweep the moving stone; strokes are counted by the server in a
    500 ms window from `SWEEP` events (each a pointer movement across the zone, rate-limited), and while at least 6 land
    the stone uses friction 0.995. Sweeping your own stone is not allowed (the spec allows teams; this design ships
    free-for-all only, `supportsTeams: false` as the stub says).
  - **Scoring** is the spec's: per end, each stone in the house scores by ring, and the stone closest to the button
    gets +50; totals over the ends decide the placing. Ties share a place.
  - **Awards** (the spec's list): "Button" (most closest-stone bonuses), "Broom" (most sweep strokes that changed a
    ring), "Takeout" (most opponents' stones knocked out of the house).
  - **Touch and mouse:** aiming is drag-back-and-release on the rink (pointer events), with keyboard fallback (arrow
    keys aim, Space holds power, Enter throws) bound only while the rink has focus.
  - **Sound:** a stone's slide and clack through `lib/rmhbox/audio.ts` (which uses `getAudioContext()` from
    `lib/shared/platform.ts`), only after the first gesture.

## Functional requirements

1. FR-1 `lib/rmhbox/cursor-curling/` (new): `physics.ts` (pure fixed-step simulation, collisions, walls, and the
   interpolation helper the client uses), `rules.ts`
   (turn order, scoring, awards), `settings.ts` (`CURSOR_CURLING_SETTINGS`: ends 2–3, aim time 10–20 s),
   `schemas.ts` (zod for `THROW_STONE`, `SWEEP`).
2. FR-2 `server/rmhbox/minigames/cursor-curling/{handler,index,types}.ts` (new): phases instructions → aim → slide →
   settle → end summary → results; a throw not received in the aim time is thrown with power 0 (a "pass").
3. FR-3 The registry entry is un-commented and completed with `settingsSchema`; the coordinator, renderer, loader,
   icon, history registration and rate limits (`cc:throw` 1 per 2 s, `cc:sweep` 20 per second) gain their lines.
4. FR-4 `components/rmhbox/minigames/cursor-curling/` (new): `CursorCurlingGame.tsx`, `Rink.tsx` (SVG: rings, stones,
   preview line, sweep zone), `CursorCurlingHistoryDetail.tsx` (final positions per end and the scores).
5. FR-5 Match results are stored through the existing `RMHboxMatch.results` path (no schema change); player names in
   results are display names as every minigame stores them.

## Non-functional requirements

- **Bandwidth:** position broadcasts carry at most 8 stones × 2 numbers rounded to 0.1 px, 15 Hz, only while a stone
  moves.
- **Determinism:** the physics is pure and tick-based; a test replays a throw and gets the same final position.
- **App tier (L8)** inside RMHBox's own theme; the rink is SVG, not a canvas, so nothing renders at rest (the hub sends
  nothing between throws).
- **Nothing runs at rest (R5, validation):** the server's simulation interval exists only while a stone moves and is
  cleared on settle, on a phase timeout and on lobby teardown (a test asserts no timer is left after `cleanup()`); the
  client's interpolation `requestAnimationFrame` runs only between a `CU_STONE_LAUNCHED` and the last stone's
  `CU_STONE_STOPPED` and is cancelled on unmount; aiming redraws on pointer input only. A handler test and a component
  test (`react-dom/server` plus the pure interpolation function) hold both.
- **Accessibility:** the rink has an `aria-label`; each end's result is announced in a polite live region; aim and power
  have visible text values.

## Testing requirements

- Product suite `lib/rmhbox/cursor-curling/__tests__/physics.product.test.ts`: friction to stop, wall bounce,
  restitution in a head-on collision, the sweep friction, determinism.
- Product suite `lib/rmhbox/cursor-curling/__tests__/rules.product.test.ts`: ring scoring, the closest bonus, ties,
  reversed order per end, two ends at seven players, awards.
- Main suite `server/rmhbox/minigames/cursor-curling/__tests__/handler.test.ts`: a throw outside the aim window or out of
  turn is ignored; a client cannot send a position; aim and power of the thrower are not broadcast before the throw;
  the pass on timeout; sweep strokes from the thrower ignored.
- The registry and loader tests RMHBox already has (`lib/rmhbox/__tests__/`), and the socket rate-limit entries.

## Acceptance criteria

- [ ] Four players can play a full three-end round of Cursor Curling from the lobby and see the placings and awards.
- [ ] Sweeping a friend's slow stone carries it into the house when it would have stopped short.
- [ ] The match history shows each end's final stone positions and scores.
- [ ] Nothing a player sends can place a stone; replaying a throw gives the same result.

## Out of scope

Teams, a single-player practice mode, spectator sweeping, changing the rink size.
