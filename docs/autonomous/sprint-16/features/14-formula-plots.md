# 14 — Formulas with live plots

Surface: the margins of every flyover surface. Wave 5 (slot B). Namespace `flyover-marks` (keys prefixed `formulas-`).
Family `formulas`. Depends on 01, 02, 05.

## User story

As a member flying over the feed, I want small formulas written in the margins — each with a tiny live plot of its
curve and a readout of the parameter that is changing it — so that the drawing feels alive and mathematical, the way a
designer's notebook does.

## Requirements elicitation

- **What exists (verified):** 01's `ctx.margins.reserve`, `ctx.plane({ kind: 'canvas' })` (a 2D tile with a
  device-pixel backing store), the ambient clock (`FrameContext.time`, frozen when ambient is off) and ink tokens.
- **Reference (traced):** REF-F28 and E14 (every ~700 px down the page, alternating sides, 110 px out from the strip:
  a formula in mono — "y = e^(−x) cos(ωx + φ)", "y = sin(2πx + φ)", "y = e^(−(x−μ)²/σ²)", "σ(x) = 1 / (1 + e^(−kx))",
  "y = x³ − x · cos φ", "y = Σ sin((2k+1)x) / (2k+1)" — with a live mini-plot beside it and a parameter readout such as
  "φ 4.79" that changes over time; also inspector readouts like "Y = 12.0°", "exp(2.10) ≈ 8.2", "θ 30°").
- **Owner decisions:** O-16-4 (ambient motion while active and visible), O-16-6, O-16-7.
- **Decisions:**
  - **Twelve formulas, original selection:** the reference's six forms are common mathematics, used here with our own
    parameters, plus six of ours tied to the flyover itself: the bend `θ(u) = 80° · (e^(6.54u) − 1)/(e^6.54 − 1)` (the
    curve the page is bent on), the reading lift `r(d) = ½(1 + cos(πd/w))`, a spring `x(t) = e^(−ζωt) cos(ω_d t)` (the
    keycap's press), a Lissajous pair `x = sin(3t + φ), y = sin(2t)`, a logistic map step `x' = r x (1 − x)` (plotted as
    a cobweb), and a rose `r = cos(kθ)`. Each is a pure function in `lib/flyover/formulas/catalogue.ts`.
  - **Typography:** the formula is upright DM Mono 12 px (`t-meta` metrics) in `--site-text-muted`, set as text with
    Unicode maths characters (no italics, no images, no MathML), always left-to-right (`direction: ltr`) even in `ar`;
    the readout is `t-meta` in `--site-text` (e.g. `φ 4.79`, numbers with `ctx.format.number`, two decimals).
  - **The live plot:** a 96 × 40 px canvas tile beside the formula, the curve in `--site-text` 1px over a 4 × 2 hairline
    grid in `--site-border`; its parameter advances with the ambient clock (so it stops when ambient stops) and, when
    ambient is off, follows the scroll position instead (so a still reader still sees the plot change as they move).
  - **Placement:** every `FORMULA_STEP` px, alternating sides, `FORMULA_OFFSET` px out from the strip's edge, reserved
    through `ctx.margins` (priority below callouts); phones show one formula per 1400 px in the edge band, tier 1.

## Functional requirements

- FR-1 `lib/flyover/formulas/catalogue.ts` (pure): twelve entries `{ id, text, param: { name, min, max, rate },
  sample(x, p): number | [number, number] }`, sampled by the plot into ≤ 96 points.
- FR-2 `lib/flyover/families/formulas.ts` (`minTier` 2, `ambient: true`): placement, a lying drawing plane per formula
  holding the text (SVG `<text>`) and a canvas tile for the plot, redrawing the plot at `AMBIENT_HZ` while ambient runs
  and on scroll frames otherwise (only the visible formulas, at most 8).
- FR-3 Inspector readouts: two short lines beside the reading row's slab, updated on scroll: the bend's angle at the
  reading row (`Y = 12.0°`) and `exp(u·6.54) ≈ …` for the same `u`; these use the same placement and plot code.
- FR-4 `components/flyover/labels-formulas.ts`: only the readout templates that contain words (none of the formulas
  themselves are words); `formulas-readout-angle` ("Y = {{deg}}°").
- FR-5 Register under `// s16-14 formula-plots`; stylesheet `components/flyover/formulas.css`.

## Non-functional requirements

- **Cost:** ≤ 8 plots, each ≤ 96 points, redrawn at `AMBIENT_HZ` only while ambient runs: ≤ 0.6 ms per redraw of all
  plots at 1280.
- **Rest:** after the idle timeout the plots stop; nothing pending.
- **Ink only;** canvas colours read from `ctx` ink on every `theme` event.
- **Numbers are numbers:** formulas render left to right in every locale; readout digits follow the locale.

## Testing requirements

- Product suite `lib/flyover/__tests__/formulas.product.test.ts`: each catalogue function is finite over its domain and
  parameter range; the plot sampler; placement alternation and spacing; the scroll-driven parameter when ambient is off.
- Browser (`--case formula-plots`): screenshots of several formulas at 1280 and one at 390, Day and Night, `ar` (left to
  right inside the right-to-left page); two frames 1 s apart differ in the plot while ambient runs; equal after the idle
  timeout.

## Acceptance criteria

- [ ] Formulas with live plots and readouts hang in the margins every 700 px, alternating sides.
- [ ] They move while the reader is engaged and stop when the page is left alone.

## Out of scope

The marks on slabs (13), graphs (15).
