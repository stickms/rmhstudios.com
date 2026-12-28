# References: Progress, Achievements, Week and Year (/progress)

Four tabs in the paper of Today and Streaks (`components/today/REFERENCES.md`): the level as growth rings, the season as
a strip of punched tickets, achievements as a stamp album, the week as the strip of a music box, the year as twelve
sheets of cut paper. Everything is drawn in code from the member's own numbers; the numerals are the ones recorded in
`components/today/CREDITS.md`. Ideas and measurements only (SR2): no markup, styles, script, pictures or copy left any of
these.

The sites were found with the Awwwards MCP on 2026-12-28. Its page-measuring tools could not run here, so the timings are
our own reading of the computed transitions on each page at 1280px.

- [Playback 2026](https://playback.design/2026): taken, the year told one plain fact at a time, with the drawing doing the
  talking. Measured: opacity 0.25s and `stroke-dashoffset` 0.3s, both on `ease`. Left its cards and its commentary.
- [RUNOUT](https://runout.ooo): taken, a personal collection drawn as lanes against time, and sound that belongs to the
  drawing. Measured: transform 0.3s, colour 0.2s, both on `ease`; the stamps lift in 0.28s.
- [Moooi Paper Play](https://moooi.com/paper-play): taken, paper that behaves as an object. Transform 1.3s on
  `cubic-bezier(0.19, 1, 0.22, 1)`; our nearest curve, `--ease-out-expo`, stands the sheets up over 0.76s.
- [Web Labs](https://web-labs.rs/): taken, the one coloured line among many plain ones: the ring being grown, the busiest
  month. Measured: opacity 0.5s with transform 0.7s on `cubic-bezier(0.34, 1.56, 0.64, 1)`. Left the overshoot.
- [Dendrochronology, Wikipedia](https://en.wikipedia.org/wiki/Dendrochronology): taken, the anatomy of a ring. The wood
  inside a ring is what was earned, so its radius is the square root of the XP, and the heart sits off the middle.
- [Ticket punch, Wikipedia](https://en.wikipedia.org/wiki/Ticket_punch): taken, that a used ticket has a hole in it, and
  that the piece has to fall somewhere.
- [Guilloché, Wikipedia](https://en.wikipedia.org/wiki/Guilloch%C3%A9): taken, the rosette of a lathe that turns and
  swings at once. One closed line laces over itself, and its two counts come from the achievement's id.
- [Music box, Wikipedia](https://en.wikipedia.org/wiki/Music_box): taken, the comb, one tine to a note, lifted and let go.
  A tine's partials are not harmonic, which is what makes it sound like steel.

## What each part says

- Every ring is a level and every line between two rings is the same amount of XP, named beside the drawing.
- A ticket has a free half and a premium half. A hole is a reward taken; the ink along the top is the season's XP.
- A printed stamp is unlocked, its price is the coins it paid, and its tier is written on it. The edge of a stamp still to
  come is inked as far as the member has got. No two of the achievements share an engraving (`journey.test.ts`).
- A hole in the strip is two hours in which something happened, and a taller hole is more of it. The scale is pentatonic,
  so no week can sound wrong. It plays only when the button is pressed.
- A hill is a day. Heights are logarithmic, or the day of one liked post would flatten the other 364.

## Cost

At rest nothing runs: no loop, no canvas, no layer held. The rings, the sheets and the punched piece move once. Playing
the week moves one strip and six tines with the Web Animations API, on the compositor, for sixteen seconds. Under the
Still setting the week plays with the day marked instead of moved. The album's chapters are skipped while off screen.

- Firefox kept 35 frames of a scroll of the tickets while the scroller had rounded corners, and 86 with square ones: the
  clip became a mask over the whole strip on every frame.

Measured in a production build on software rendering (no graphics card), as the gap between animation frames:

| Median / 95th percentile, ms | Rings | Tickets, scrolled | Year | Week, playing |
| --- | --- | --- | --- | --- |
| Chromium, 1280px | 16.7 / 16.7 | 16.7 / 16.7 | 16.7 / 16.7 | 16.7 / 16.8 |
| Chromium, 390px at 2x, processor slowed 4 times | 16.7 / 16.8 | 16.7 / 16.8 | 16.7 / 16.8 | 16.7 / 16.8 |
| Firefox, 1280px | 16.7 / 17.2 | 17.1 / 17.2 | 16.4 / 17.2 | 16.9 / 17.2 |

Firefox's first swipe of the tickets is the exception: it paints them then, with single gaps of up to 0.28s on software
rendering, and every swipe after that is the figure in the table.
