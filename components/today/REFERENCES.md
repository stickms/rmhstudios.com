# References: Today and Streaks (/progress)

The daily check-in as a tear-off calendar, the days kept as a pile of its sheets, and the coin wheel at its real odds.
Site tokens, DM Sans and DM Mono; the numerals are outlines (`CREDITS.md`). Ideas and measurements only (SR2): no
markup, styles, script, pictures or copy left any of these.

Found with the Awwwards MCP on 2026-12-27. Its page-measuring tools need a Playwright of their own and could not run, so
the timings are our own reading of the computed transitions on each page at 1280px.

- [Moooi Paper Play](https://moooi.com/paper-play): taken, the wheel. Pleated paper opens into a disc whose folds are
  the whole drawing, so a hundred plain lines can be an object. Measured: transform 1.3s on
  `cubic-bezier(0.19, 1, 0.22, 1)`, opacity 0.5s. Left its photographs, its colour and its scroll.
- [By a Thread](https://bythread.vercel.app/): taken, the piles. One line stands for one thing, and many of them are the
  picture. Measured: 0.25s on `ease`; an overshoot of 0.5s on `cubic-bezier(0.3, 1.5, 0.5, 1)`, which is the hop the
  count takes when a sheet lands; a clip opening in 0.6s on `cubic-bezier(0.22, 1, 0.24, 1)`.
- [Recto / Verso](https://recto.bratiiev.com/): taken, the flight. Printed matter shown as itself, and picked up. The
  crossing takes 0.55s on `cubic-bezier(0.65, 0, 0.25, 1)`; that curve carries the sheet to the pile, over 0.72s because
  it goes further and turns edge on.
- [DISC, a 3D CD archive](https://discarchive.art/): taken, the reading of one edge among many. Transform 0.24s and
  0.155s on `cubic-bezier(0.22, 1, 0.36, 1)`; the puzzle tiles take the 0.24s on the site's nearest curve,
  `--ease-out-expo`. Left its WebGL.
- [Tear-off calendar, Wikipedia](https://en.wikipedia.org/wiki/Tear-off_calendar): taken, the anatomy. A block of
  sheets under a binding, a perforation at the top, Sundays in a second colour, tomorrow showing under today.

## What each part says

- A sheet is a UTC day, because the check-in is. Tomorrow's numerals are only outlined until 00:00 UTC prints them.
- One line in a pile is one day, a Sunday is in the signal colour, and a missed day starts the next pile.
- The wheel has a hundred spokes and a prize has as many of them as its chance in a hundred. A spoke's length is its
  prize. The server picks the prize; the wheel already turns when the answer comes and brakes from that same speed.

## What the browsers taught us

- Turning a hundred thin spokes at 500 degrees a second strobes. The spokes now fade into a still ring that is their
  true motion blur, since a turning disc blurs only around its middle.
- The wheel was first an SVG layer turned by `transform`. In a production build Firefox took 50 to 67 ms a frame for the
  first two seconds: the shell's page-tall background gradients were painted again behind every tile the layer turned
  through. Hiding them brought it to 17 ms, and so did `drawImage` of a picture of the wheel on one canvas, which is
  what it does now. The SVG is back the frame it stops, so the wheel at rest is sharp at any zoom.
- A 2D canvas is enough for paper. A fold is an affine map of a strip, about thirty `drawImage` calls a frame. The canvas
  covers the pad and the pile only and is cleared when the sheet has landed.

## Cost

At rest nothing runs: no loop, no canvas content, no layer held. Measured in a production build on software rendering (no
graphics card), as the gap between animation frames while the thing moves:

| Median / 95th percentile, ms | Tear | Wheel |
| --- | --- | --- |
| Chromium, 1280px | 16.7 / 16.7 | 16.7 / 16.7 |
| Chromium, 390px at 2x | 16.7 / 16.8 | 16.7 / 16.7 |
| Chromium, 390px at 2x, processor slowed 4 times | 16.7 / 66.7 | 33.3 / 50.1 |
| Firefox, 1280px | 16.4 / 17.3 | 17.1 / 33.3 |

Firefox's wheel draws at 30 frames a second for its first 0.6s and at 60 after that.
