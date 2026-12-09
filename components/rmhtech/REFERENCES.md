# Adaptive Intelligence: references (SR1)

The unit is the `/adaptive-intelligence` microsite (`components/rmhtech`, routes under
`app/routes/adaptive-intelligence*`). Its scheme, "the recording", is in
[`docs/superpowers/specs/2026-12-07-adaptive-intelligence-site-scheme.md`](../../docs/superpowers/specs/2026-12-07-adaptive-intelligence-site-scheme.md);
the page concepts are in the page-identities spec beside it. Ideas and measurements were taken; no markup, styles,
script, pictures, fonts or copy (SR2). Motion was measured with the Awwwards MCP on 2026-12-09.

- [AI for Devs](https://aifordevs.org/) (Awwwards, Data Visualization tag): took the figure as the content, numbered
  "FIG. n" with a mono label and a one-line source under it, and readout wells of real numbers beside a chart. Measured
  with `analyze_hover_census`: controls change fill and ink over 400ms on `cubic-bezier(0.22, 1, 0.36, 1)`, which is
  the site's pointer answer (buttons, bar links, Index rows, footer links); `analyze_scroll_map` found 103 CSS keyframe
  animations staggered at 200ms steps and no scroll scrub, which kept our figures to one-shot arrivals. Left: its
  isometric illustrations and its lime ground.
- [Never Just a Building](https://neverjustabuilding.org) (Awwwards, Data Visualization tag): took the story that traces
  one number back to its source, which the Ledger and the Simulation listings follow. Measured with `get_motion_dna`:
  31 uses of `cubic-bezier(0.2, 0.8, 0.2, 1)` at a median of 1200ms. The spike that fires along the title rule uses
  the same family of curve, `cubic-bezier(0.2, 0.7, 0.1, 1)`, shortened to 560ms because it runs on every navigation;
  the Atkins plate's one exposure keeps the 1200ms. Left: its WebGL scene.
- [Shelter Dog Wait Times](https://furlyo.com/t/shelter-dog-wait-times/) (Awwwards, Data Visualization tag): took
  one real figure per scroll step, as on the index odometer and the Ethics statement stack. Measured with
  `get_motion_dna` and `analyze_scroll_map`: one GSAP ScrollTrigger, no pin and no scrub, durations 800 to 1600ms. We
  do the scroll work with CSS `view()` timelines (Ethics) and an IntersectionObserver (index, recorder) instead, and
  nothing is scrubbed while unseen. Left: Lenis smooth scrolling and its three.js scene.
- [Anna Atkins, Photographs of British Algae](https://en.wikipedia.org/wiki/Anna_Atkins) and Cajal's drawings
  ([Commons category](https://commons.wikimedia.org/wiki/Category:Santiago_Ram%C3%B3n_y_Cajal)): took the plate as a
  numbered figure with a scale and a source line. The two pictures on the site are these public-domain plates
  (`public/images/adaptive-intelligence/CREDITS.md`).
- [Oscilloscope graticules](https://en.wikipedia.org/wiki/Oscilloscope) and strip-chart recorders: took the 8 by 10
  graticule inside a figure only, the flat phosphor screen without glow, the printed chart-paper grid (minor 8px, major
  40px) and two pens in two inks. Left: the red grid and grey housings of real recorders.

## The hover census, kept

The Awwwards MCP's hover-census output was not saved with the first pass, so the pointer timing was measured again on
2026-12-09 with a small Playwright census: every visible link and button on the home page at 1440px, counted by its
computed transition (property, duration, curve). The lines below are its output, unedited.

AI for Devs, the source of the pen timing (`--ai-pen-dur`, `--ai-pen-ease` in `shell.css`):

```text
https://aifordevs.org/ elements with a transition: 58
18 text-decoration-color | 0.3s | ease-out
15 opacity | 0.2s | ease-out
6 color | 0.3s | ease-out
6 color | 0.3s | cubic-bezier(0.22, 1, 0.36, 1)
5 background-color, color | 0.4s, 0.4s | cubic-bezier(0.22, 1, 0.36, 1), cubic-bezier(0.22, 1, 0.36, 1)
4 background-size, color | 0.4s, 0.2s | cubic-bezier(0.22, 1, 0.36, 1), ease-out
4 background-color, color | 0.3s, 0.3s | cubic-bezier(0.22, 1, 0.36, 1), cubic-bezier(0.22, 1, 0.36, 1)
```

Never Just a Building, the source of the plot curve family (`--ai-plot-ease`): its one non-default curve is
`cubic-bezier(0.2, 0.8, 0.2, 1)` on the underline growth; ours flattens the tail to `(0.2, 0.7, 0.1, 1)`.

```text
https://neverjustabuilding.org/ elements with a transition: 54
12 color | 0.3s | ease
10 color, opacity | 0.3s, 0.3s | ease, ease
7 border-color, color | 0.25s, 0.25s | ease, ease
7 color, box-shadow | 0.35s, 0.35s | ease, ease
7 color, background, box-shadow | 0.25s, 0.25s, 0.25s | ease, ease, ease
6 border-color, color | 0.3s, 0.3s | ease, ease
2 border-color | 0.3s | ease
2 background-size, color | 0.5s, 0.3s | cubic-bezier(0.2, 0.8, 0.2, 1), ease
1 color | 0.35s | ease
```

What the site does with them (scheme section 5): every control's fill and ink change over 400ms on
`cubic-bezier(0.22, 1, 0.36, 1)` and one spike runs along its foot in the same time; the bar's rule carries one pulse
per navigation and the page's spike rule fires as it lands, 560ms on the plot curve; blocks on the index are plotted in
from the inline start over 720ms on the same curve.
