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

## The picture menu (2026-12-09)

A folder on either hub is the trigger (`HubMenu.tsx`, on the `components/ui/morph-menu` primitive): pressing it anywhere
morphs the folder into a panel of three picture cards (the owner's correction, 2026-12-09: the header button with a list
of fourteen rows was dropped). The
Awwwards MCP connected on 2026-12-09, but its site and element indexes returned no menu of this kind ("mega menu",
"navigation image preview hover" and the navigation category were empty), so the three below were found by browsing and
measured in a browser: the stylesheet and script read as text, and `getComputedStyle` and `document.getAnimations()`
sampled after opening each menu. Ideas and measurements only (SR2).

- [PrimeAsia Leather, Highlights](https://www.primeasialeather.com/highlights): measured and taken, the menu and its
  timing (the owner's choice, 2026-12-09). The box grows from the folder in 600ms on `cubic-bezier(.86,0,.07,1)`, its
  height 40ms behind its corner radius; the close button scales in over
  400ms after 200ms and its label at 600ms; the backdrop fades over 400ms; closing reverses the box over 600ms while
  the cards fade together in 300ms. Its rows, footer card and round marker belonged to the list and are not used. Each picture card arrives 400 + 40 × index ms after the
  press: opacity, a 48px rise and a 48px `clip-path` inset, 400ms each on the ease-out cubic; a leaving card fades in
  300ms; a card's picture scales to 1.025 over 400ms under the pointer. Left: its photographs, its copy, its type, its
  yellow, and its phone layout (a bottom sheet with a drag handle; ours replaces the list and has a back button).
  Ours starts the box on the folder's own colour (a tint layer that fades into the sheet) and its own corner. Ours starts the box on the folder's own top and
  bottom edges and ends it filling the window's height between its margins (16px, 8px on a phone), so the panel is fully
  expanded whichever way the folder sat; the two edges move as insets, 40ms behind the corner radius.
- [Porsche](https://www.porsche.com/international/): measured, a double drawer. The list is one drawer and the model
  pictures a second drawer beside it, each moving by `translate` over 400ms on `ease`; a tile's picture answers the
  pointer in 240ms. Taken: the second panel stands beside the list at the list's own height, and the list stays put
  while the pictures change. Left its slide-in from the window edge and its car cut-outs.
- [Rivian](https://rivian.com/): measured, a header pill that opens into a panel of picture cards. The pill's lower
  corners change radius over 300ms on `cubic-bezier(.83,0,.17,1)` as the panel opens under it, and four cards arrive on
  a spring curve over 400ms, 50ms apart. Taken: the corner radius is part of the morph (ours runs from the button's
  pill to the sheet's 20px), and cards arrive in order rather than at once. Left its hover trigger (ours opens on a
  press, so a keyboard and a touch reach it the same way) and its spring on the cards.

## Rebar & Rutabaga's entry (2026-12-17)

The restaurant was redesigned as a maximalist collage the same day, so its ad and panel on `/services` apply that
site's recipe rather than the chip's: its palette, torn and organic outlines from `lib/rebar-rutabaga/organic.ts`, its
own credited cut-outs (`public/rebar-rutabaga/collage/index/CREDITS.md`) and its Bagel Fat One wordmark. The references
are that redesign's (`docs/superpowers/specs/2026-12-17-rebar-rutabaga-maximalist-design.md`): Monument (colour slabs
cut across pictures), Patrappa the trapper (density, everything moving) and Petitmoulin Studio (palettes that fight).
Ideas only; nothing left those sites.
