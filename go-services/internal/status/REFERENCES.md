# RMH Status references (SR1)

The bulletin's scheme (one blue paper, one grotesque, five state symbols) and its motion (the re-issue). Ideas and
measurements only (SR2): no markup, styles, script, pictures, fonts or copy came from any of these. Motion figures were
measured on 2026-12-09 with the Awwwards MCP CLI client (`get_motion_dna`, `analyze_hover_census`,
`analyze_scroll_map`); the raw output is not committed.

- **Never Just a Building** (https://neverjustabuilding.org). Took one data field as the page's whole image (the sky
  row of symbols) and, from `analyze_scroll_map`, that its sections arrive as they enter the screen on one decelerating
  curve, `cubic-bezier(0.2, 0.8, 0.2, 1)` at 1100 to 1200 ms (24 CSS keyframe reveals, no scroll library). Status keeps
  the idea of a reveal tied to entry and the decelerating shape, and drives it by the scroll position itself
  (`animation-timeline: view()`, entry 0 to 80 percent) so it costs no script and never lags the reader.
- **Linear** (https://linear.app/). From `analyze_hover_census`, 158 hover rules, and the sampled controls answer the
  pointer in 100 ms on `cubic-bezier(0.25, 0.46, 0.45, 0.94)`; `get_motion_dna` puts the page's median motion at 420 ms.
  Took the split between a quick answer to the pointer and a slower page move: the 2px rule under a control wipes in
  over 240 ms, and every page-level move is 360 ms. Left the looping grid-dot animations: nothing on Status loops.
- **GitHub Status** (https://www.githubstatus.com/) and the **Met Office UK warnings page**
  (https://www.metoffice.gov.uk/weather/warnings-and-advice/uk-warnings). `get_motion_dna` found no animation on either
  (zero keyframes, transitions or scroll timelines). Took the genre's rule that a reader must never wait on motion to
  read a state: the arrival is done within 640 ms, the verdict text is in the page before any of it, and under Still
  there is none. From GitHub Status, the verdict-first order a reader expects; its green banner and 90 identical bars
  are what the bulletin avoids.
- **Shelter Dog Wait Times** (https://furlyo.com/t/shelter-dog-wait-times/). Took the lede that states a counted fact
  before any chart ("7 of 9 services responding" before the strips).
- **Japan Meteorological Agency warnings** (https://www.jma.go.jp/bosai/warning/). Took that a warning level is a word,
  a pictogram and a fixed place in a list, readable without the colour.
- **NOAA Space Weather scales** (https://www.swpc.noaa.gov/noaa-scales-explanation). Took a state as a word and a
  shape that stay legible in monochrome.

Non-website references, from the design doc: the BBC Radio 4 Shipping Forecast (run-in grammar, "no warnings in force",
issue time), the WMO station model (a circle filled by amount, a slashed circle for missing; redrawn as plain geometry),
and a barograph trace (height encodes state).

## The motion this gives (style.go, Motion block)

| Move | What it does | Timing |
| --- | --- | --- |
| Arrival | Issue line, label, H1, lede and the sky row's symbols print in from the inline-start edge, once per page load | 360 ms each on `cubic-bezier(0.2, 0, 0, 1)`, delays 0, 60, 120, 200, 280 ms |
| Pointer | Pointing at a row re-prints its symbol; a 2px ink rule wipes in under a control | 360 ms; 240 ms |
| Scroll | Strips, plots, the record rail, the duration ruler and the timing bars print in as they enter | tied to scroll, entry 0 to 80 percent |
| View change | The next sheet wipes over this one (cross-document view transition); the topbar stays | 360 ms |
| Live refresh | A changed symbol and the issue time re-print | 360 ms |

Still (`html[data-motion='still']`, the Display menu's "Still motion" or `m`, stored as `rmh-status:motion`, defaulted
from `prefers-reduced-motion`, and settable from rmhstudios.com with `?motion=still`) turns every one of these off and
the page is complete without them. Measured cost, Chromium headless with 4x CPU throttling, scrolling `/` and
`/services/rmhbox` at 1280 and 390: frame p95 16.7 ms with motion and with Still alike, no long task added by motion,
no `requestAnimationFrame`, and nothing runs while the tab is hidden.
