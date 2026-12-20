# References: the hubs (/ventures, /services)

The hubs are RMH Studios' own directory pages in the site shell: site tokens, DM Sans and DM Mono, `PageLayout`. Their
only colour is each destination's, shown on its chip, and each destination's wordmark is drawn as an outline in its own
face (`wordmarks/`), so the hubs load no font of their own. Ideas and measurements only (SR2): no markup, styles,
script, pictures or copy left any of these.

The Awwwards MCP did not connect on 2026-12-08 or 2026-12-09 (connection timeout), so the motion timings below were
measured another way: a Playwright census of the computed `transition` of every link, button and row on the page at
1280px, and of every sticky element, run on 2026-12-09. The script stayed in the scratchpad.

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

## Rebar & Rutabaga's entry (2026-12-17)

The restaurant was redesigned as a maximalist collage the same day, so its ad on `/services` applies that
site's recipe rather than the chip's: its palette, torn and organic outlines from `lib/rebar-rutabaga/organic.ts`, its
own credited cut-outs (`public/rebar-rutabaga/collage/index/CREDITS.md`) and its Bagel Fat One wordmark. The references
are that redesign's (`docs/superpowers/specs/2026-12-17-rebar-rutabaga-maximalist-design.md`): Monument (colour slabs
cut across pictures), Patrappa the trapper (density, everything moving) and Petitmoulin Studio (palettes that fight).
Ideas only; nothing left those sites.
