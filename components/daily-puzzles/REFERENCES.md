# Daily Puzzles references

The Seven Inks edition (each puzzle an ink plate, solving a puzzle prints it, a colour bar of seven plates under a Sofia
Sans Extra Condensed masthead, Fraunces for the printed matter) is recorded in
`docs/superpowers/specs/2026-12-09-daily-redesign.md`. These are the references it was measured against. Ideas and
measurements only (SR2): no markup, styles, script, pictures, fonts or copy came from any of them, and none of them is a
puzzle product.

- [Andy Reff, A Portfolio You Can Play](https://andrewreff.com/): took the edition as one course of short rounds, with
  one shared card frame and a mono header row per card (12 px, uppercase, 0.14 em tracking, a hairline 9 px below),
  which became the plate frame and its "No. 3" row (set in our condensed display face, since the edition uses no mono).
  Took the stamp (260 ms on cubic-bezier(.16,1,.3,1), scale 1.9 to 1, -9 to -3 deg, with a second mark 140 ms behind),
  the deal (340 ms on cubic-bezier(.2,.85,.25,1.12)) and undeal (200 ms on cubic-bezier(.6,0,.9,.3)), the stepped
  type-on, the 120 ms tick, the 300 ms leaderboard grow and the 200 ms stroke write. Its census (171 transitions at 180
  ms and 44 at 420 ms, 226 of 248 on cubic-bezier(.2,.8,.2,1)) set `--dp-fast`, `--dp-slow` and `--dp-ease`; its
  card-to-page view transition set the plate-to-page one.
- [Table Tales](https://tabletales.crz.studio/): took the tiles that answer like card stock (translateY(-3%) and a -1.2
  deg turn at 640 ms on cubic-bezier(.16,1,.3,1), 25 transitions at that length), the colour strips staggered 45 ms
  apart that became the plates' deal, the play-log row (number, date, game, outcome, the date sliding 10 px) for past
  editions and the stats history, and arrival by stagger (letters rising 33 to 38 ms apart over about 850 ms, rules
  drawn in about 285 ms) for the masthead and the skyline.
- [Degrees of Consequence](https://degreesofconsequence.com): took the stats screen as a scrubber with a fixed step (100
  px of scroll a year, the number changing in one frame with no tween), which became one day per step on a slider; one
  display-size tabular number (170 px, weight 800, -0.01 em) for the streak; the whole series as a skyline along the
  bottom edge; corner ticks as the frame of the live region; and state shown by inversion, not colour alone.
- [Weiss & Lameraner Media Group](https://www.weisslameraner.com/en): took the weight contrast of one family in one
  headline (800 against 300, uppercase, line height 0.9) for the masthead's "Daily Puzzles" beside its light edition
  number, progress as a bar (theirs follows scroll; ours fills a patch per solve), figures in columns with vertical
  hairlines, and the hover curve cubic-bezier(0,0,.2,1) (172 of its transitions) for `--dp-ease-hover`. The 800 ms rise
  of its arrivals is kept; the 12 px blur is not.

Measured on 2026-12-09 with a computed-style census of each live page in Chromium at 1280 by 800 with
`reducedMotion: 'no-preference'` (transition durations, timing functions and animations on every element), a hover
probe, a scroll and reveal probe sampled every 30 ms, and a requestAnimationFrame count at rest. Andy Reff's page turns
on its own calm mode in a headless browser (every transition 10 ms), so its numbers were read with that class removed.
None of the always-running loops seen (60 to 180 frames a second at rest on all four) was taken.
