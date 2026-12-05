# 17 — Tumbling cubes

Surface: the margins of every flyover surface. Wave 6 (slot B). No strings. Family `cubes`. Depends on 01, 02, 05.

## User story

As a member flying over the feed, I want small patches of wireframe cubes in the margins that roll from cell to cell,
pause, and roll again, light up when I point at them and scatter when I knock them, so that the margins have a quiet,
mechanical life of their own.

## Requirements elicitation

- **What exists (verified):** 01's margins, canvas tiles, hit regions (`pointer` cursor), physics and ambient channels;
  02's sheet geometry (a lying canvas tile on the sheet).
- **Reference (traced):** REF-F30 and E16 (small wireframe cubes, about 1/30 of the strip width, in patches of 5 × 4
  cells in the margins; each rolls one cell, pauses 0.6–2.4 s, rolls again; 12 % odd pauses; lights up when hovered,
  leaning 6°; a click knocks them — 2 knocks, strength 0.35; drawn at 0.3 alpha when far; cursor `pointer`).
- **Owner decisions:** O-16-4, O-16-6.
- **Decisions:**
  - **Patches:** `CUBE_PATCH` 5 × 4 cells, cube edge = strip width / 30 (min 10 px), one patch per 2.5 H on the end side
    mostly (alternating every third patch), reserved in the margin; phones: none (tier 1 hides the family).
  - **Rolling:** each cube rolls one cell in one of four directions about its leading bottom edge (a 90° rotation over
    280 ms with an ease-in-out), then pauses `CUBE_PAUSE` (0.6–2.4 s, uniform), with probability `CUBE_ODD` (12 %) an odd
    pause (×2.5); never into an occupied cell or out of the patch; on the ambient clock (they stop with ambient).
  - **Ink:** edges 1px `--site-text-muted`; far patches (beyond 6 H along the sheet) step to `--site-border` (the
    reference's 0.3 alpha, as a token step); hovered cubes draw in `--site-text` and lean `CUBE_LEAN_DEG` (6°) toward the
    pointer.
  - **Knock:** a click in a patch knocks the cubes within two cells of the pointer: each gets an impulse of
    `CUBE_KNOCK` (0.35 of a cell) away from the pointer and rolls up to `CUBE_KNOCKS` (2) cells immediately, ignoring
    pauses; the click is swallowed (it never reaches the page).

## Functional requirements

- FR-1 `lib/flyover/families/cubes.ts` (`minTier` 2, `ambient: true`): patches, a lying canvas tile per patch, the roll
  state machine per cube (seeded per surface path so patches look the same on each visit), drawing each cube from its
  rotation (8 vertices, 12 edges, back edges muted), hover lean, knock.
- FR-2 One hit region per patch (`pointer` cursor) handling hover and click.
- FR-3 Register under `// s16-17 tumbling-cubes`; stylesheet `components/flyover/cubes.css`.

## Non-functional requirements

- **Cost:** ≤ 3 patches (≤ 60 cubes) in the window; one patch redraw ≤ 0.3 ms; redrawn only on ambient ticks while a cube
  is rolling or on hover changes; nothing at rest.
- **Never over content;** patches live in reserved slots.

## Testing requirements

- Product suite `lib/flyover/__tests__/cubes.product.test.ts`: rolls stay inside the patch and never collide; the pause
  distribution (mean within 5 % of 1.5 s over 10 000 draws, odd pauses at 12 % ± 1 %); knock impulses and the two-roll
  cap; seeded stability.
- Browser (`--case tumbling-cubes`): a patch at 1280, Day and Night, `ar`; hover (lean, ink), click (knock; the page did
  not receive the click); rest after the idle timeout; absent at 390.

## Acceptance criteria

- [ ] Patches of wireframe cubes roll, pause and roll again in the margins.
- [ ] Pointing lights and leans them; a click knocks them; the page never gets that click.

## Out of scope

Solids (16), models (18).
