# References: the hubs (/ventures, /services)

The hubs are RMH Studios' own directory pages in the site shell: site tokens, DM Sans and DM Mono, `PageLayout`. Their
only colours are each destination's, shown on the thing that stands for it, and each destination's wordmark is drawn as
an outline in its own face (`wordmarks/`), so the hubs load no font of their own. Ideas and measurements only (SR2): no
markup, styles, script, pictures or copy left any of these.

## A drawer and a table (2026-12-27)

The owner found both pages plain, and the folders unlike folders. Both were redesigned, each with an object of its own.
`/ventures` is a file drawer you riffle. `/services` is a table of eight small things, each with a trick. Found with the
Awwwards MCP; its page-measuring tools could not find a browser that day, so the timings are a Playwright reading of the
computed transitions on each page at 1280px. The script stayed in the scratchpad.

- [DISC, a 3D CD archive](https://discarchive.art/): taken, the drawer. A collection is a rack of real objects you riffle,
  one in front at a time, and the rest show only an edge. Measured: opacity 0.22s and 0.42s, transform 0.24s and 0.155s
  on `cubic-bezier(0.22, 1, 0.36, 1)`. That curve is `--hub-in`. Left its WebGL, its dark room and its
  type.
- [Recto / Verso](https://recto.bratiiev.com/): taken, the table. An exhibition of ordinary things (a ticket, a tag),
  each shown as itself on a plain ground with a line of text. Measured: things leave in 0.32 to 0.45s on
  `cubic-bezier(0.5, 0, 0.9, 0.5)`, arrive in 0.9 to 1.35s on `cubic-bezier(0.16, 1, 0.3, 1)`, and cross in 0.55s on
  `cubic-bezier(0.65, 0, 0.25, 1)`. Leaving faster than arriving is the rule both pages keep; the crossing curve is
  `--hub-arc`. Left its scans, its scroll and its captions.
- [Eugene Tykva](https://eugenetkv.com): measured, a second reel. Transform 0.5s on `cubic-bezier(0.25, 1, 0.5, 1)` and
  0.7s on `cubic-bezier(0.16, 1, 0.3, 1)`. Taken as the check that a step between two items reads as one move at 500 to
  700ms.
- [File folder, Wikipedia](https://en.wikipedia.org/wiki/File_folder): taken, the anatomy. A back with a cut tab, a
  shorter front hinged at the foot, tabs staggered so that every one can be read, papers standing out of the top.
- [Matchbook, Wikipedia](https://en.wikipedia.org/wiki/Matchbook): taken, the anatomy of Rebar & Rutabaga's thing. A
  comb of matches stapled behind a striking strip, under a cover that tucks into it.
- [Guilloche, Wikipedia](https://en.wikipedia.org/wiki/Guilloch%C3%A9): taken, the banknote's rosette, one closed line
  drawn by a circle rolling on a circle.

### What the browsers taught us

Measured at 1280x800 on software rendering, each engine alone, as the gap between animation frames.

- The drawer was first a pinned stage that the page scrolled past. Chromium kept 17ms a frame. Firefox took 234ms (p95
  450ms). With one flat folder left in it, Firefox still took 67 to 83ms a frame, so the cost was the pinning. The
  drawer now turns in place and the page does not move.
- A blurred shadow or a gradient on a moving layer is drawn again every frame in Firefox. Both pages are flat colour.
- Planes that share one 3D context are cut along each other in Firefox. That left hairlines across the paper houses and
  dropped the ground they stand on. Each face now carries the whole camera in its own transform.
- Firefox 155 has no scroll-driven animations, so nothing here depends on them.
- Seven open folders falling at once took Firefox 134ms a frame at p95. A folder that is only passed on the way now stays
  shut, as it would in a drawer, and the same trip is 17 to 33ms.
- After, median 17ms a frame everywhere. At p95, one turn of the drawer is 17ms in both engines, and the whole drawer in
  one go is 17 to 33ms (33 to 50ms on the way back in Firefox). Six wheel notches in a row reach 50ms in Firefox. The
  eight tricks on `/services` are 17ms in both. Scrolling `/services` in Firefox costs what `/terms` costs, with the
  eight things drawn or hidden.

## Before that: the sample book and the directory (2026-12-08 to 2026-12-26)

Replaced on 2026-12-27. Kept from it: the chip registry and its keyline, the 160ms state change and the 120ms arrow.

- [Munsell atlas, Public Domain Review](https://publicdomainreview.org/collection/munsell-atlas/): taken, the sample
  book. A set of different things is shown by mounting each one, in its own colour, on one neutral page with one
  keyline. The chips, the keyline (`--hub-edge`) and the three-square swatch strip come from it. Left its numbering and
  its plates.
- [Fonts In Use, local US telephone directory](https://fontsinuse.com/uses/6554/local-us-telephone-directory): taken,
  the directory grammar of `/services`. A listing is found by what you want done (the verb head), then the name, a dot
  leader and the address (the path), with a boxed display ad beside it. Left the faces and the yellow stock.
- [File folder, Wikipedia](https://en.wikipedia.org/wiki/File_folder): taken, staggered folder tabs. `/ventures` keeps a
  stagger over four positions (22% of the column per step, 13% on a phone) and drops the manila. In a stack each tab row
  is the page's own paper, so a stuck folder shows only its tab and the folder under it is hidden, never sliced.
- [Thumb index, Wikipedia](https://en.wikipedia.org/wiki/Thumb_index): taken, half-round notches cut into the page edge,
  one per section, numbered. The `/services` thumb index (44px notches, a row of 44px squares on a phone).
- [Linear changelog](https://linear.app/changelog): measured and taken, the timing. Its index rows change border over
  0.16s on `cubic-bezier(0.25, 0.46, 0.45, 0.94)` (an ease-out quad, 18 rows), text colour over 0.1s, and a small
  glyph's transform over 0.12s (37 elements); its date column is sticky at 96px. The hubs use 160ms on that curve for a
  row's state (the Services inversion, the Ventures lift and rule) and 120ms for the arrow's lean (`--hub-dur`,
  `--hub-dur-arrow`, `--hub-ease` in `app/styles/hub-chips.css`).
- [Vercel templates](https://vercel.com/templates): measured, a second index. Its cards change colour over 0.1s to 0.15s
  on `cubic-bezier(0.4, 0, 0.2, 1)` (128 elements): taken as the check that a directory answers the pointer in 100 to
  160ms, and nothing longer.
- [Klim Type Foundry, retail fonts](https://klim.co.nz/retail-fonts/): measured, its family index sets no transition on
  any row or link (0 of the links and rows counted), and only its navigation is sticky. Taken, the rule that a whole row
  is the target and nothing moves at rest.
- [CSS scroll-driven animations, Chrome for Developers](https://developer.chrome.com/docs/css-ui/scroll-driven-animations):
  taken, the `view()` timeline and its ranges. The chip mount uses `entry 10% cover 35%` for strokes and three
  overlapping `entry` ranges for the swatches, so the motion is tied to the scroll and costs no script.

## The picture menu (2026-12-09, removed 2026-12-20)

A folder on either hub used to open a morph panel of three picture cards (`HubMenu.tsx`, on the
`components/ui/morph-menu` primitive), measured on PrimeAsia Leather, Porsche and Rivian. The owner removed it on
2026-12-20: pressing a folder now goes straight to the destination. Each folder is one link stretched over the whole
folder (`.hub-link`, hubs.css), so the whole card is the target and a keyboard user has one stop per folder. The panel,
its stylesheet, its photographs (`public/images/hubs-menu`) and its page lists went with it; the primitive stays in
`components/ui/`.
