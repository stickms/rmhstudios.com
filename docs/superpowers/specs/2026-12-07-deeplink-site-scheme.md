# Deeplink site scheme: lapis (2026-12-07)

Status: chunk A shipped on `pi/deeplink-lapis-a` (thread, tools, Index, Atlas, Region, Bibliography, Glossary, Charter,
404). Chunk B (Capabilities, Capability, Co-scientist, Instrument, Methods, Ethics, Open problems) keeps its page
palettes under `data-dl-scheme="legacy"` until it lands.

The owner asked for three things: "ensure each venture/service that we touched has a consistent design scheme overall
but distinct from the others", "i like the old look of deeplink but still upgrade it according to MCP/the shelf", and
"ensure mobile friendliness for all pages". This scheme answers them. It revises section 1 of the page-identities design
([2026-12-07-deeplink-page-identities-design.md](2026-12-07-deeplink-page-identities-design.md)) and leaves its page
concepts, data and interactions alone.

## Scheme row (from the cross-site programme)

| Site     | Ground                                                                 | Accent                                   | Display          | Text           | Figures                   | Material                                              | Mark and ornament                                  | Illustration                                            | Motion                                                                     |
| -------- | ---------------------------------------------------------------------- | ---------------------------------------- | ---------------- | -------------- | ------------------------- | ----------------------------------------------------- | -------------------------------------------------- | ------------------------------------------------------- | -------------------------------------------------------------------------- |
| Deeplink | lapis `#0b1640` with hatch and two blooms; deep `#050b24` on Atlas/404 | gilt `#d9b65c`; one pigment per page, carmine `#b3263a` first | IM Fell English (French Canon in the hero) | EB Garamond (real small caps, old-style figures) | JetBrains Mono, figures only | vellum `#f1e6c8` plates only on lapis, 4px double gilt frame | astrolabe and error-bar mark, filigree corners, counted ornament | found engravings, printed as a gilt mask on lapis; no photographs | one-shot draw-ins (Atlas 700ms), astrolabe at rest, numerals fill on scroll |

Decisions folded in from the programme: Deeplink owns gilt (titles, frames, ornament) and keeps claret out; vellum is
always an object on lapis inside a double gilt frame; every visual atlas also has a plain list view.

## The thread

- **Ground.** Lapis with a diagonal hatch and two blooms (mirrored in RTL). Atlas and the 404 use the deep ground
  (`data-dl-ground="deep"`). `Layout` writes `data-dl-scheme` (`lapis` or `legacy`) and `data-dl-ground`.
- **Gilt.** Flat gilt for everything small. Foil (found gold leaf, `gilt-foil.webp`, applied with `background-clip:
  text`, class `dl-foil-text`) only for large display type. Gilt on lapis is at least 8:1; text pairs are asserted in
  `components/deeplink/__tests__/contrast.test.ts`.
- **Vellum.** The tooth picture is the leaf background; ink `#2b1e10` on vellum. Pigments come from one table
  (`components/deeplink/palette.ts`: `PIGMENTS` with a lapis and a vellum variant, `SERIES` per ground).
- **Type.** Self-hosted, route-scoped Latin faces (Deeplink Garamond subset with `smcp c2sc onum lnum`, IM Fell English,
  IM Fell French Canon, JetBrains Mono for figures). Arabic falls back to the system stack. `.dl-sc` is real small caps
  with synthesis off.
- **Ornament is found, never drawn.** Corners, rosettes, vine and astrolabe are CSS masks over flat gilt, cut from
  public-domain and CC0 pictures through `pnpm shelf:fetch` and `pnpm shelf:build` (WebP), each with a row in
  `public/deeplink/CREDITS.md`. Drawing is kept for information graphics only.
- **Numerals.** `plateNumeral(n, lang)` gives Roman numerals in English and Arabic digits elsewhere.

## Pages in chunk A

| Page          | Identity                                                                                                                   |
| ------------- | -------------------------------------------------------------------------------------------------------------------------- |
| Index         | The frontispiece: IM Fell French Canon title over a found astrolabe, vellum plates for the entry points.                    |
| Atlas         | A planisphere on the deep ground. `?view=chart` or `?view=list` (list by default under 600px), Lateral/Medial tablist under 800px. |
| Region (8)    | The specimen plate: vellum leaf in a double frame, one pigment per region (`REGION_ACCENT`).                                |
| Bibliography  | The shelf list: marbled band, filter disclosure under 900px, category by rule plus word, never colour alone.                |
| Glossary      | The lexicon: tab rail (vertical from 900px, scrolling row with arrows on phones), focusable letter headings.                |
| Charter       | The illuminated leaf: vine and rosette border, foil numeral that wipes in on scroll.                                       |
| 404           | The missing star: scatter on deep lapis.                                                                                    |

## Mobile (hard gates at 390 and 360, in English and Arabic)

No horizontal overflow; 44px touch targets; sticky only at `min-width: 900px` and `min-height: 600px`; content
containment on the plates; one-column fallbacks for every two-column layout; no hover-only information. Checked with
`scratchpad/mobile/audit.cjs` and contact sheets at 1280, 390 and RTL 390.

## Acceptance (chunk A)

Contrast pairs asserted; ornament counts per page; reduced motion leaves a still page; keyboard focus ring visible on
every control; every string through `t()`; `pnpm check:consistency --base main` clean; route bytes within the bundle
budget.
