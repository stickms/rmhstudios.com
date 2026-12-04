# 12 — The post you read faces you: reading lift and input parity

Surface: every flyover surface. Wave 4 (slot C). Namespace `flyover` (keys prefixed `reading-`). Module
`lib/flyover/pose.ts`. Depends on 01, 02, 04, 06, 07.

## User story

As a member reading in the flyover, I want the post I point at, the post I move to with the keyboard and the box I am
typing in to turn and face me, and everything I do on the flat page — clicking, selecting text, tabbing, using the feed
keys, finding a word, using a screen reader — to work exactly the same, so that the flyover never makes reading or
writing harder.

## Requirements elicitation

- **What exists (verified):** 02's reading lift (geometry) faces the row at the reading line; 02's drivers take a
  `setRaise(plane, raise)` (a composited `composite: 'add'` animation); the feed keys `j k o l r t s x Escape` move
  focus between posts (`components/feed/feed-nav.tsx`, `focusPost`, `registerWindowedList`; tested in
  `components/feed/__tests__/feed-nav.test.tsx`); focus rings are global (K10); 07's slabs take `SLAB_LIFT_RAISED`.
- **Reference (traced):** REF-F31 and E17 (clicking a non-interactive block raises the card toward the viewer by up to
  55° over 350 ms; it settles back as the reader scrolls 0.9 viewport away or clicks another), F41 (pointer to DOM),
  F42 and E30 (cursors), F43 (Tab order, the focus ring, hash links), E31 (selection and the focus ring drawn in
  place), N08 (accessible DOM), §5 (interaction model), §7 (accessibility).
- **Owner decisions:** O-16-8 (everything that works in the original works in the flyover: links, buttons, menus,
  composer, infinite scroll, arrival fades, focus order, screen readers — the 3D presentation must not change the
  accessibility tree or tab order — text selection, find-in-page if feasible).
- **Decisions:**
  - **Click opens, it does not raise** (F31 adapted): on our surfaces a click on a post opens it (the row is a link to
    its thread); stealing that click would break the site. Raise has four sources instead, combined by `max`:
    **reading** (02's geometry, always), **hover dwell** (the pointer rests on a row for 300 ms on a fine pointer: raise
    to 1 over `RAISE_MS`), **focus** (`focusin` on or inside a row, from Tab or the feed keys: raise 1 at once, and
    the row is kept in the window), **typing** (focus in an editable element — the composer, a reply box, a search
    field inside a surface — raises its plane to 1 and holds the camera's focus row on it, so the box being typed in is
    square to the reader and does not move under the caret; ambient motion is suspended while typing). A raised row
    settles back (`RAISE_SETTLE`: after the reader scrolls 0.9 H away, or another row raises, or focus and pointer
    leave).
  - **A raised row hides what is behind it** (V-18): raising tilts a row toward the camera about its near edge, so on
    screen it grows over the farther rows. Their text would show through a transparent face; 01's opaque faces
    (`data-fly-face`, zero specificity) and painter's order make the raised row cover them, as a card lifted off a
    table does. The browser case checks it (no farther-row text pixels inside the raised row's box).
  - **Native parity is the design** (plan P-2) and this feature proves it with tests, not code: hit testing, `:hover`,
    selection, the context menu, drag of links and images, Tab order, the focus ring, `scrollIntoView` from the feed
    keys, hash links, infinite scroll and the arrival fades all work because the DOM is the flat page's.
  - **Find in page:** the browser scrolls a match's (flat) box into view; the camera follows `scrollY`, so the match
    lands near the reading row and is raised by the reading lift. Supported where the browser highlights matches in
    transformed content (Chrome, Safari, Firefox all do); checked in Chrome by `window.find` in the browser case.
  - **Cursor feedback** (E30): the page's own cursors on content; `grab` / `grabbing` / `pointer` on drawings is 01's
    hit module; this feature checks they never leak onto content.

## Functional requirements

- FR-1 `lib/flyover/pose.ts`: the raise sources, their combination, `RAISE_MS` easing, settle rules, and the driver
  calls (`setRaise`); exposes `holdFocusRow(plane)` / `releaseFocusRow()` for typing.
- FR-2 Event wiring through 01: `pointerover`/`pointerout` dwell on row planes (fine pointers only), `focusin`/
  `focusout` (capture, on `main`), the editable check (`isTypingTarget` from `lib/shortcuts/registry.ts`), scroll
  distance for settling; all passive, no new observer.
- FR-3 Typing: while a plane holds the focus row, the camera's `focusY` is that plane's centre (the scene does not move
  under the caret while the page scrolls only as the browser scrolls it), and the scheduler's ambient is suspended.
- FR-4 Feed keys: `registerWindowedList` and `focusPost` keep working; when a focused post is outside the posed window
  the window is widened to include it before focus moves (a bridge `invalidate`).
- FR-5 Live region: none new (focus and reading make no announcements).
- FR-6 Zoom and text spacing (V-15): page zoom (Ctrl/⌘ +, 200 % and 400 %) is a resize, so 01 re-measures and 02
  re-poses (at a CSS viewport under 768 px the phone constants apply); a user stylesheet or text-spacing override
  (WCAG 1.4.12) changes box sizes and reaches 01's `ResizeObserver`; pinch zoom (`visualViewport.scale > 1`) is left to
  the browser — the engine keeps the scene as it is and suspends ambient motion and the hover-dwell raise until the
  scale returns to 1, so nothing moves under a magnified reader.
- FR-7 Typing hold and the drivers: while a plane holds the focus row (FR-3) the camera no longer follows `scrollY`,
  so the engine poses with the FrameDriver for the hold and hands back to the ScrollDriver on release (02 FR-3's rule
  for any pose that cannot be composited).

## Non-functional requirements

- **Accessibility tree identical** On and Off on `/` and every enabled surface (the harness's `a11ySnapshot` — `ariaSnapshot()` plus the CDP AX tree — deep
  equal), and Tab visits the same elements in the same order (a 40-stop walk compared).
- **Raise response:** a focused row is facing the reader in the next frame; hover dwell begins after 300 ms and
  completes in 350 ms; nothing raises on a coarse pointer's touch (touch reads with the reading lift).
- **Typing stability:** while typing in the composer, its plane does not move on screen by more than 1 px per second
  (measured with a scripted 300-character input).
- **No cursor leak:** every content element's computed `cursor` is identical On and Off.
- **Zoom:** at 200 % page zoom on a 1280×800 window the reading-lift scale bound (≥ 0.82) still holds and Tab, the
  feed keys and find-in-page behave as at 100 % (browser case).

## Testing requirements

- Product suite `lib/flyover/__tests__/pose.product.test.ts`: source combination, settle after 0.9 H, the dwell timer,
  focus precedence, typing hold and release.
- Browser (`--case reading-lift`): hover a post (raised after 300 ms), Tab through the first ten posts (each raised,
  ring visible, same order as Off), `j`/`k` the feed (focus and raise), type in the composer (stable), select text
  across two lines of a raised post and copy it (clipboard equals Off), right-click a link, follow a hash link on an
  article once 26 merges (skipped before), `window.find` a word in a post 3000 px down (it lands raised near the reading
  row), the a11y snapshot comparison and the cursor comparison; Day and Night, 390 and 1280, `ar`.

## Acceptance criteria

- [ ] The post at the reading line, the post the pointer rests on, the focused post and the box being typed in each
      face the reader.
- [ ] Clicking, selecting, copying, tabbing, the feed keys, find-in-page and the screen reader behave as on the flat
      page.
- [ ] The accessibility tree and tab order are identical with the flyover On and Off.

## Out of scope

Raising on click (dropped: a click opens the post), drawing objects' grab and throw (16–18), keycaps' press (11).
