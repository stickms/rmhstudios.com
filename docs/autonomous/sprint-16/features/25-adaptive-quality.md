# 25 — Adaptive quality and the performance budget

Surface: every flyover surface, every device. Wave 9 (slot A). Namespace `flyover` (keys prefixed `quality-`, for the
debug panel only). Module `lib/flyover/quality.ts` (01's static tiers; this feature adds measurement), the steel-rest
frame budgets, the bundle ledger. Depends on every earlier feature.

## User story

As a member on a slow phone or an old laptop, I want the flyover to notice it is struggling and quietly draw less —
fewer drawings, no ambient motion, and in the end just the bent page — rather than stutter; and as the owner I want
numbers that prove the default-on experience is fast enough everywhere it is on.

## Requirements elicitation

- **What exists (verified):** 01's static tiers (`quality.ts`: pointer, width, `deviceMemory`, `hardwareConcurrency`,
  `saveData`) and `setTier()`; each family's `minTier`; the scheduler's frame timing; 02's two drivers; the steel-rest
  flyover pass (01) and the harness probes (`frameTimes`, `rest`; Wave 0); `scripts/check-bundle-budget.ts` (the
  critical-path budget) and the Steel §17 ledger (`docs/plans/2026-11-11-steel-design-implementation.md`); the
  long-animation-frame API where available.
- **Reference (traced):** REF-N01 (frames only when needed), N03 (refine resolution after stillness), N05, N12, §6
  (the design target is evidently 60 fps; all motion time-based), §8 (phones run the same scene by URL), F50.
- **Owner decisions:** O-16-9 (frame budget targets, e.g. 60 fps on a mid laptop, adaptive quality on phones; idle when
  not scrolling; the critical path and the site CSS unchanged).
- **Decisions:**
  - **Measure, then step:** the scheduler records each frame's main-thread duration (from the rAF callback's start to
    the end of the family loop) and, where the long-animation-frame API exists, long frames' durations. Over a sliding
    2 s window of active frames: p95 > 20 ms (FrameDriver) or > 3 long frames > 50 ms drops one tier; 30 s with p95 <
    10 ms raises one, never above the static ceiling. A drop to tier 0 that still measures p95 > 33 ms for 5 s is a
    **fallback** (01's failure path, cause `budget`; announced, telemetry `fallback`).
  - **Driver choice by measurement:** on a browser where the ScrollDriver is supported but its scroll frames measure
    worse than the FrameDriver's (a 3 s probe on the first scroll), switch drivers once and remember it for the tab.
  - **Phone defaults:** tier 1, ambient at 15 Hz, at most 60 posed planes, canvas tiles at `min(devicePixelRatio, 2)`.
  - **Refine after stillness** (N03 adapted): canvas tiles drawn at 1× DPR while the camera moves fast (glide, the
    game) and redrawn at full DPR 150 ms after it stops.
  - **Budgets** (the browser harness, production build, the harness machine and a CPU-throttled phone emulation):
    settled scroll on `/` p95 ≤ 16.7 ms at 1280×800 (tier 3) and ≤ 20 ms at 390×844 with 4× CPU throttling (tier 1);
    the lift ≤ 16.7 / 22 ms; posed layer count ≤ 120 at 1280 and ≤ 60 at 390; heap growth after 5 minutes of scripted
    scrolling ≤ 10 MB; rest: nothing pending after the idle timeout, on every enabled surface.

## Functional requirements

- FR-1 `lib/flyover/quality.ts`: the measurement window, step rules, the fallback cause, the driver probe, the DPR
  refine; exposes the current tier and the last window's numbers to 23's panel and telemetry.
- FR-2 Families honour tier changes live (01 unmounts and mounts them); a test raises and drops tiers with every family
  mounted and checks no leak (node counts return to their earlier values).
- FR-3 `testing/e2e/steel-rest.mjs`: the flyover pass adds the frame-time budget at 1280 and 390 (throttled) on `/`
  and the rest check on every enabled surface.
- FR-4 `testing/e2e/flyover.mjs --case adaptive-quality`: the budgets above on every enabled surface; a forced slow
  device (CPU 8×) steps down to tier 0 without visible stutter and falls back only beyond it; screenshots of tiers 0–3
  on `/` at 1280 and 390, Day and Night.
- FR-5 The ledger: a "flyover" row in the Steel plan's §17 ledger with the critical-path bytes (entry and closure,
  brotli) and the site-tier CSS bytes before Wave 0 and after Wave 9 (the CSS must be identical), and the flyover's lazy
  chunk sizes (engine, each family, the game); `summary.md` gets the frame-time table.

## Non-functional requirements

- **Never stutter to stay pretty:** a tier drop happens within 2 s of sustained overrun and is not announced.
- **No regression for Off readers:** with the setting Off, every budget of the site (critical path, CSS, steel-rest's
  original checks) is identical to the base.
- **Determinism in tests:** the measurement takes an injected clock.

## Testing requirements

- Product suite `lib/flyover/__tests__/quality.product.test.ts`: step down and up rules, the ceiling, the fallback, the
  driver probe decision, DPR refine timing.
- Main suite `lib/flyover/__tests__/tier-churn.test.ts`: mount every family, cycle tiers 3 → 0 → 3, node and listener
  counts return.
- Browser: FR-3 and FR-4; the numbers go into the report and `summary.md`.

## Acceptance criteria

- [ ] On every enabled surface the flyover meets the frame budgets at 1280 and on a throttled phone, or steps down
      until it does.
- [ ] A device that cannot keep up even with the bent page alone gets the flat page, announced.
- [ ] The critical path grows only by the installer and the pre-paint step; the site-tier CSS is byte-identical.

## Out of scope

New drawings; telemetry transport (23).
