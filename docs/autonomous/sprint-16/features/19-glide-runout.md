# 19 — Glide and the run-out

Surface: every flyover surface: wheel and anchor scrolling on desktop; the end of every list that ends. Wave 7
(slot A). Namespace `flyover` (keys prefixed `runout-`). Modules `lib/flyover/glide.ts`, `lib/flyover/runout.ts`;
family `runout`. Depends on 01, 02, 04, 05 (holes and floor), 06 (`data-fly-end`), 09 (the `globe-kick` bridge event).

## User story

As a member on a desktop, I want the mouse wheel to glide the flyover instead of stepping it, and when I reach the end
of a list I want to keep going a little past it, onto a platform that measures the page I have just flown over, where
a game is waiting if I want it.

## Requirements elicitation

- **What exists (verified):** native document scrolling everywhere (the site adds no smooth scrolling;
  `scrollPageToTop` in `components/ui/back-to-top.tsx`); `useFeedStore`'s `hasMore` and 06's client-only
  `data-fly-end` on the home feed's list root when the feed has ended; other surfaces end when their list renders no
  "load more" and no sentinel (20, 21, 24, 26 set `data-fly-end` the same way); 05's floor; 09's `globe-kick` event.
- **Reference (traced):** REF-F44 (smooth scroll while the pointer is fine and reduced motion is off: wheel eased to its
  target in 0.75 s with `min(1, 1.001 − 2^(−10t))`; a trackpad detected at ≥ 50 wheel events a second over 10 events gets
  0.1 s; in-page hash links glide 1.2 s `easeInOutCubic`; "scroll to top" glides `clamp(scrollY/8000, 1.2, 3)` s; no
  snapping; dialogs and popovers stop it), F39 and E26 (at the end, scrolling past it adds up to `0.7H − min(250,
  0.34H)` px of over-scroll, eased with a time constant 0.8 s / 6.93, while the camera keeps moving to frame a platform:
  a dimension line spanning the page width "page W = 1,440 px", a raised pad with side wings; scrolling back releases;
  `Space`, `PageDown` (0.875 H), `ArrowDown` (40 px) and `End` extend it).
- **Owner decisions:** O-16-4, O-16-8 (native behaviours keep working), O-16-3 (reduced motion is off anyway).
- **Decisions:**
  - **Glide is narrow on purpose:** only while the flyover is active, only for a fine pointer, only for wheel events
    with no modifier (Ctrl/⌘ zoom untouched), only when the wheel's target has no scrollable ancestor below the document
    (a nested scroller — a code block, a menu, a map — scrolls natively), never for keyboard, scrollbar, touch or
    programmatic scrolls (they stay native), and stopped by any `pointerdown`, `keydown`, focus change or an overlay
    opening. It writes `window.scrollTo` per frame through the scheduler's `scroll` channel; the ScrollDriver follows
    natively. **Review (2026-12-03): narrower still — only a mouse wheel's notches glide.** A trackpad's pixel-precise
    events (and the rest of their gesture) stay native, momentum and all, because easing them again adds latency and
    fights the inertia (scroll is sacred, O-16-8); the 0.1 s time now applies to a fast stream of notches. Hash links
    are left to the browser, which already scrolls them smoothly (`docs/flyover.md` §19).
  - **Over-scroll without fake scrolling:** the run-out is a real spacer — a `div` of `0.7H − min(250, 0.34H)` px
    appended **inside the tail** (in flow after the frame — the host's layers are absolutely positioned and the shell
    is clipped, so a spacer there would add no scroll height; V-3) (so the document gets taller only while the flyover is active, only at the end of an
    ended list, and the flat page never has it) — that the camera flies onto; its height is eased in when the end comes
    into the window (no jump at the boundary) and removed on teardown with the scroll clamped. Keyboard extension works
    because it is real scroll.
  - **The platform:** drawn on the sheet below the last row: a dimension line across the strip's full width with end
    ticks and the label "page W = {{w}} px" (the strip's real width, e.g. 640, in the locale's digits), a raised pad
    (a slab with side wings) 0.5 H deep, and on it a resting bead (22's ball) and, when 22 is merged, its start bar.
  - **The globe feels it:** a `globe-kick` at the over-scroll's release.

## Functional requirements

- FR-1 `lib/flyover/glide.ts`: wheel smoothing with the reference's easing and durations, trackpad detection
  (`TRACKPAD_EVENTS_PER_S` over a 10-event window), hash-link and back-to-top glides (intercepting same-page
  `a[href^='#']` clicks only while active, focusing the target with `preventScroll` after the glide; `scrollPageToTop`
  gains an optional glide hook it calls when one is registered), the stop conditions above.
- FR-2 `lib/flyover/runout.ts`: watches for `[data-fly-end]` on the surface's list root (read on `layout`), adds the
  spacer, eases it, clamps on teardown; `runout.platformRect()` and `runout.onPad(mount: (pad: { plane: DrawingPlane; hud: DrawingPlane; ctx: FamilyContext }) => () => void)`
  (the hook 22 mounts its start bar through; `plane` is the pad drawing in `under`, `hud` a `div` plane in the tail's
  `hud` layer posed with the pad, the only place real buttons may go, because the drawing layers are `inert`, V-2;
  until 22 merges nobody calls it).
- FR-3 `lib/flyover/families/runout.ts` (`minTier` 0): the platform drawing (dimension line, label, pad, wings, the
  resting bead) as posed drawing planes.
- FR-4 `components/flyover/labels-runout.ts`: `runout-page-width` ("page W = {{w}} px"), `runout-end` ("End of the list"
  for the debug name).
- FR-5 Register under `// s16-19 glide-runout`; stylesheet `components/flyover/runout.css`.

## Non-functional requirements

- **Native first:** keyboard, scrollbar, touch, find-in-page and `scrollIntoView` are never intercepted; a test drives
  each with glide active and checks no `scrollTo` from glide ran.
- **No layout change to the flat page:** the spacer lives in the tail and exists only while active at an ended list.
- **Wheel listener cost:** glide needs a non-passive `wheel` listener (to `preventDefault`), which routes wheel scrolling
  through the main thread in Chrome; it is attached only while active on a fine pointer, and the frame-time budget is
  measured with it attached.
- **Frame time during a glide:** p95 ≤ 16.7 ms at 1280.
- **Rest:** a glide ends; nothing pending after it settles (< 0.75 s after the last wheel event, 0.1 s on a trackpad).

## Testing requirements

- Product suite `lib/flyover/__tests__/glide.product.test.ts`: the easing curve, durations, trackpad detection at the
  threshold, nested-scroller and modifier exclusions, stop conditions.
- Product suite `lib/flyover/__tests__/runout.product.test.ts`: spacer height for H = 800, 844, 900; easing time
  constant; clamp on teardown.
- Browser (`--case glide-runout`): wheel glide on `/` (frame times); a trackpad-like burst (0.1 s); a nested code
  block scrolls natively; `/u/<seeded member>` with few posts (once 21 merges; before, a seeded short home feed): scroll
  to the end and past it onto the platform, `End` and `PageDown` extend it, scrolling up releases; screenshots of the
  platform at 1280 and 390, Day and Night, `ar`; setting Off: the page ends where it always did.

## Acceptance criteria

- [ ] On a desktop, the wheel glides the flyover; everything else scrolls natively.
- [ ] At the end of a list, the reader can carry on onto a platform that measures the page's width.
- [ ] With the setting Off, nothing about scrolling or the page's length changes.

## Out of scope

The game on the platform (22).
