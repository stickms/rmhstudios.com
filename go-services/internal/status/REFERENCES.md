# RMH Status references (SR1)

The field: one eye, whose centre is now and whose edge is three months ago. Ideas and measurements only (SR2): no
markup, styles, script, pictures, fonts or copy came from any of these. The owner's brief (2026-12-30) was a page
"ingrained into the human brain as much as it is an interface", so its first references are about seeing and not about
websites.

## What the design is built on

- **Klüver's form constants and the map from eye to cortex.** Bressloff, Cowan, Golubitsky, Thomas and Wiener,
  [Geometric visual hallucinations, Euclidean symmetry and the functional architecture of striate cortex](https://pubmed.ncbi.nlm.nih.gov/11316482/)
  (2001), and their shorter
  [What geometric visual hallucinations tell us about the visual cortex](https://pubmed.ncbi.nlm.nih.gov/11860679/)
  (2002). The eye is mapped to the visual cortex roughly as a complex logarithm, so an even lattice in the cortex is
  seen as tunnels, spirals and honeycombs. Took the map itself: the field is a hexagonal lattice in (angle, log radius).
  Every mark is as wide as it is long at every distance, the arms are logarithmic spirals, and the marks grow outward
  as the eye's own grain does.
- **Pop-out.** Treisman and Gelade,
  [A feature-integration theory of attention](https://www.cs.princeton.edu/courses/archive/spring08/cos598B/Readings/TreismanGelade1980.pdf)
  (1980), and Treisman and Souther,
  [Search asymmetry](https://moodle2.units.it/pluginfile.php/379169/mod_resource/content/0/TreismanSouther1985.pdf)
  (1985): one thing that differs from its field in a single feature is found in about the same time however many things
  surround it. Took the rule that well is the field and is never marked: trouble differs from it in shape, in size and
  in hue, and nothing else on the first screen does. The theory has been revised since, and nothing here depends on the
  two stages it proposed.
- **Eigengrau and the ganzfeld.** [Eigengrau](https://en.wikipedia.org/wiki/Eigengrau) is the dark grey seen with no
  light at all, and a ganzfeld is a field of one even light. Took them as Night and Day. The value `#16161D` is the one
  commonly given and is a convention: no source states a measured colour, and it differs between people.
- **Opponent colour.** Well is blue and trouble is yellow, the pair the eye sends to the brain as opposites and the one
  most colour-blind readers keep. Shape carries the state as well, so neither is needed.

## Websites looked at

Found with the Awwwards MCP (`search_sites`, tag `data-visualization`) on 2026-12-30.

- **[Web Labs](https://web-labs.rs/).** One orange line in a field of even pale ones on blue. Took the proof that a
  single stray is enough when everything else keeps still. Left the line drawing and its headline split by the figure.
- **[The Website Ecosystem 2027](https://coreconcepts.design/website-ecosystem/).** A radial system filling the window,
  entered by scrolling. Took that scrolling can be depth. Left the names scattered over the picture: here words stand
  only at the centre and on its rim, so a reader never searches for a label.
- **[GitHub Status](https://www.githubstatus.com/).** Took the order a reader in trouble expects: the verdict first, in
  words, in the page before any script. Its banner and rows of bars are what this page does not look like.

## Motion

| Move         | What it does                                                                                      | Timing                                          |
| ------------ | ------------------------------------------------------------------------------------------------- | ----------------------------------------------- |
| Opening      | The rings come in from the edge as the page opens; the verdict is there from the first paint      | a chase, time constant 170 ms                   |
| Breathing    | The whole field swells and settles while the page is live, and stops when it is paused or offline | 10 s, transform only, on the compositor         |
| A check      | One ripple leaves the centre with every refresh                                                  | 2.6 s                                           |
| Scrolling    | Time: the rings are drawn into the centre, and the middle says how long ago                       | the scroll itself, chased at 55 ms              |
| Pointing     | An arm lights and the centre says what the mark is                                                | 60 ms; old words leave before the new ones come |
| Another page | This page fades and the next opens (a cross-document view transition)                             | 160 ms, then 420 ms                             |

Still (`html[data-motion='still']`, the Display menu's "Still motion" or `m`, stored as `rmh-status:motion`, and
settable from rmhstudios.com with `?motion=still`) turns every one of these off, and the page is complete without them.
"Listen" is sound and is only ever started by its button or `l`.

## Cost, measured 2026-12-30

- **Bytes** (9 services, gzipped): the page 31 KB, the script 13 KB and the font 11 KB, 56 KB in all for a first visit.
  The script and font are cached for good, so the refresh every 30 seconds asks for the page alone.
- **Frames.** One draw call of one triangle, and only while something moves: at rest there is no
  `requestAnimationFrame`. Breathing is a compositor transform. Chromium and Firefox with no graphics card, at 1280 by
  800, held 60 frames a second at rest, scrolling through time and pointing (p95 16.8 and 17.3 ms, longest frame 33.4
  and 17.3 ms). A machine that falls behind while the field moves is given fewer pixels until it rests.
- **Not measured:** Safari on a real phone, and screens faster than 60 Hz.
