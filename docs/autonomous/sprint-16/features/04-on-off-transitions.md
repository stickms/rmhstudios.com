# 04 — Lifting into the flyover and setting it down

Surface: every flyover surface. Wave 2 (slot A). Namespace `flyover`. Depends on 01 and 02.

## User story

As a member opening the feed, I want the flat page to lift into the flyover in one smooth, deliberate movement —
tilting back, curling into its wall, with the drawings growing out of the margins — and to set itself down just as
smoothly when I turn it off, so that the change reads as the page moving, not the site breaking.

## Requirements elicitation

- **What exists (verified):** 02's `camera(vp, progress)` is the flat page at 0 and settled at 1; `curves.ts` (Wave 0)
  has `easeInOutCubic`, `easeOutCubic`, `remap`, `rise(t)` (0 until 0.35, then `easeOutCubic` over the rest) and
  `fade(t)` (`min(1, 3t)`); the scheduler (01) has a `transition` channel; the engine's states include `entering` and
  `leaving`. The router subscribes route changes (`onResolved`); M8 says a route change swaps content with no
  transition.
- **Reference (traced):** REF-F10 (240 ms crossfade, then an 800 ms progress-driven tilt; bend and camera on
  `easeInOutCubic`; rise from 35 % on `easeOutCubic`; the chrome hands over in the first third), F11 (the same
  animation reversed, a 320 ms crossfade, full teardown, reading position preserved), F01, F05 (exit by navigation);
  analysis §2.4 (the frames at 0.11, 0.31, 0.50, 0.70, 0.91), §2.5.
- **Owner decisions:** O-16-4 (the flyover's transitions may run to the reference's timings, beyond M's 360 ms cap,
  inside the flyover only), O-16-3 (reduced motion: off entirely, so never animated), O-16-1 (on by default: the
  page-load entrance).
- **Decisions:**
  - **No view transition.** The reference crossfades because it swaps the DOM for a canvas; we never swap anything
    (P-1). The 240 ms crossfade becomes the host layers' opacity 0 → 1 over `FADE_IN_MS` at the start of the lift (the
    drawings appear as the page starts to move), and the 320 ms crossfade becomes their 1 → 0 at the end of the set-down.
  - **Page-load entrance:** once per document, when the engine is ready, the lift plays from the flat page the reader is
    looking at. If the reader is mid-scroll (a scroll in the last 150 ms), the lift waits for the scroll to settle (up to
    1 s) so the page does not move under a moving finger. It never plays on a client navigation between surfaces (the
    scene stays settled and the new page's planes are posed settled; M8), and a navigation to a non-surface page drops
    the scene at once with no set-down (M8).
  - **Turning off** (the setting, the dock toggle, `Shift + ~`): the set-down plays (reversed lift), then teardown.
    Reduced motion and Still turn it off with no animation at all.
  - **Interrupting:** a toggle during a transition reverses it from its current progress (playback rate −1), never
    jumps.
  - **Chrome hand-over** (`fade`): in the first third, the sidebar's and margin column's backgrounds become `--site-bg`
    over the scene (01's raise) and the sidebar's rule extends as the scene's frame edge; nothing of the chrome fades
    away (the globe and navigation stay, O-16-5).

## Functional requirements

- FR-1 `lib/flyover/transition.ts`: `playLift(handle)`, `playSetDown(handle)`, `reverse()`, driven by the scheduler's
  `transition` channel with `t` = elapsed / `TRANSITION_MS` (800 ms, linear), feeding `camera(vp, easeInOutCubic(t))`,
  `cam.rise = rise(t)`, `cam.fade = fade(t)` to every frame; the FrameDriver poses during the transition, the
  ScrollDriver takes over at `t = 1` (02 FR-3).
- FR-2 The host's layers: opacity 0 → 1 over `FADE_IN_MS` (240 ms, `cubic-bezier(.33,1,.68,1)`) from `t = 0`; 1 → 0
  over `FADE_OUT_MS` (320 ms, `cubic-bezier(.65,0,.35,1)`) ending with the set-down. WAAPI on the layer boxes (no
  `@keyframes`).
- FR-3 Families receive `cam.rise` and `cam.fade` and must use them: nothing rises in the first 35 % (280 ms), then
  slabs, headings, keycaps and annotations grow out of the sheet over 520 ms (each family's spec says how); the grid and
  the rulers fade with `fade`.
- FR-4 The engine's states: `loading → entering → active` on the lift, `active → leaving → off` on the set-down;
  announcements per 01 (silent on the page-load entrance).
- FR-5 The bridge raises `transition` progress for listeners (03's `FlyoverIcon` follows it).
- FR-6 Route rules: subscribe to the bridge's `route` (raised by `installFlyover`'s `onResolved`): same-surface or
  surface-to-surface navigations keep `active` and re-measure; surface-to-non-surface calls `stop()` with no set-down.
- FR-7 Debug: under `?flyover-debug`, `window.__flyover.seek(t)` holds the transition at `t` (for the screenshot
  sequence).

## Non-functional requirements

- **Timings exact:** 800 ms linear progress; 240 ms and 320 ms fades with the reference's curves; nothing rises before
  280 ms.
- **Frame time during the lift:** p95 ≤ 16.7 ms at 1280×800 and ≤ 22 ms at 390×844 (tier 1) on the harness machine.
- **Reading position:** after a set-down, `scrollY` is unchanged and the row that was at the reading line is still
  there (P-1; tested).
- **No transition under reduced motion or Still:** they never reach `entering` or `leaving`.

## Testing requirements

- Product suite `lib/flyover/__tests__/transition.product.test.ts`: progress, curves at the reference's sample points
  (0.11, 0.31, 0.50, 0.70, 0.91), reversal from mid-progress, the mid-scroll wait, route rules.
- Main suite `lib/flyover/__tests__/transition-states.test.ts`: state sequence and announcements for each entry and
  exit cause.
- Browser (`--case on-off-transitions`): the lift captured at t = 0, 0.11, 0.31, 0.50, 0.70, 0.91 and settled (via
  `seek`), and the set-down at 0.98 → 0.12 and after, at 1280 and 390, Day and Night, `ar` (a contact sheet like the
  reference's `sheet-on.png`); frame times during a real lift; `scrollY` and the row at the reading line identical
  before and after a set-down; a navigation from `/` to `/settings` drops the scene with no set-down frame; reduced
  motion emulated: no `entering`.

## Acceptance criteria

- [ ] On load the page lifts into the flyover in 800 ms, drawings appearing over the first 240 ms and rising after
      280 ms.
- [ ] Turning it off sets the page down in 800 ms and leaves the reader exactly where they were.
- [ ] Navigating between surfaces keeps the scene; leaving to a non-surface page drops it at once.

## Out of scope

The setting and its controls (03), what each family draws while rising (each family's feature).
