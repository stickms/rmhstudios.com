# RMH Calculator references

The plotting bench (a bench ground, square sheets of graph paper for the readout and the plot, a printing tape for the
reasoning and the history, one signal orange for "live", Geist Mono for the instrument and STIX Two Math for the typeset
echo, the pen that draws each returned curve) is recorded in
`docs/superpowers/specs/2026-12-09-rmhcalculator-redesign.md`. These are the references it was measured against. Ideas
and measurements only (SR2): no markup, styles, script, pictures, fonts or copy came from any of them.

- [Marble Imaging](https://www.marble-imaging.de/): took the instrument's single curve and its duration ladder, the line
  drawn by its dash offset, the hard-stepped live mark and the pointer bracket. 348 of its 349 transition declarations
  use `cubic-bezier(0.16, 1, 0.3, 1)`, which is the site's existing `--ease-out-expo` and the calculator's one curve
  (`--calc-ease`) for every answer, settle, land, wipe and draw. Its running durations (240 ms for a control's answer,
  450 ms for a reveal and its clip-path wipe, 600 ms for a first arrival, 120 ms between heading lines, 40 ms between
  list rows) became `--calc-t-answer`, `--calc-t-wipe`, `--calc-t-arrive`, `--calc-stagger-line` and
  `--calc-stagger-row`. Its long rules draw from a 1280 px dash offset to 0 over 2400 ms, 200 ms apart: the plot's pen
  takes the 2400 ms (`--calc-t-draw`) and the 200 ms between series. Its tracking mark blinks hard every 1.6 s
  (`steps(2)`, no fade), taken for the live chip with its word beside it. Its pointer box fades in 200 ms, taken for the
  plot's reticle readout.
- [AI for Devs](https://aifordevs.org/): took the trace that writes itself, the caret and the ticker's asymmetry. Each
  new row of its agent trace lands under an accent fill that fades to nothing in 300 ms, which is the reasoning tape's
  newest-row wash (`--calc-t-wash`, the signal at 14% in Day and 18% in Night, the share that keeps ink-2 at 4.5:1 under
  it). Its caret steps between full and 15% opacity every 1.1 s and never disappears, taken for the tape's write head.
  Its ticker brings a new item in over 400 ms from 8 px after 120 ms and sends the old one out in 140 ms on an ease-in
  to minus 8 px: the new answer lands on `--calc-t-land` and the old one leaves on `--calc-t-exit` with
  `--ease-exit-in`. Its 70 ms linear fills set `--calc-t-press`, the key's pressed fill. It also gave the rule that the
  accent is a fill behind dark text, never thin text on white.
- [The Exponential Edition](https://www.shopify.com/editions/fall2026): took the pulse that travels along a line, the
  corner sweep and the tooltip that flips at the edge. Its wires carry a 3.6 px dash with a 200 px gap whose offset runs
  from 3.6 px to minus 96.4 px in 4 s linear, in two phases 2 s apart: that is `rmhcalc-travel`, the pulse along the
  plot's guides while a graph is being computed. Its corner mark sweeps in over 450 ms on
  `cubic-bezier(0.65, 0, 0.35, 1)`, the site's `--ease-in-out`, taken for the sheet's registration marks. Its tooltip is
  at most 268 px wide and flips to the pointer's other side near the edge, taken for the reticle readout. Its blueprint
  field (one hue, ink in alpha steps, hairlines at 10 and 20%) is the Night sheet.

Runners-up, measured and set aside: [Productivity (2021 to 2026)](https://xianzhaoduan.com/undergrad-vis/) (figure
captions in small mono capitals; a scroll-jacked 3D desk whose rhythm could not be measured) and
[RuntimeWire](https://runtimewire.com) (a 360 ms value flash; the tape's wash already does that job).

Found on 2026-12-09 through the Awwwards MCP (`search_sites` by tag and technology, `get_site_details`), and measured
with a computed-style census of each live public page in Chromium at 1280 by 800: the page scrolled in 400 px wheel
steps and the pointer swept across it, with no form, shop or sign-in touched. Colours are described as relationships; no
palette, screenshot or score from any site is kept in the repository.
