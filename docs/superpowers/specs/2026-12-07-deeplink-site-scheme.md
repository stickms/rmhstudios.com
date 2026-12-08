# Deeplink site scheme: lapis (2026-12-07)

Status: chunk A shipped on `pi/deeplink-lapis-a` (thread, tools, Index, Atlas, Region, Bibliography, Glossary, Charter,
404). Chunk B, on `pi/deeplink-lapis-b`, moves the remaining pages (Capabilities, Capability, Co-scientist, Instrument,
Methods, Ethics, Open problems) onto the same scheme; no page is left on `legacy`.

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

## Pages in chunk B

| Page            | Identity                                                                                                                                                       |
| --------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Capabilities    | The cabinet: six vellum and brass leaves on lapis, one pigment each (`CAP_PIGMENT`); `?view=cabinet` or `?view=list`, the list by default under 600px.          |
| Capability (6)  | The protocol folio: a vellum plate in the capability's pigment, numbered steps on a gilt rail, its figure on vellum (figure tokens scoped to the leaf).        |
| Co-scientist    | The notebook: vellum pages on lapis, the demo's states marked by word and position as well as colour.                                                          |
| Instrument      | The astrolabe bench: a 4:3 enamel glass in the mater's limb (360 gilt ticks, scale read inward, a ring ≥600px and arcs under it); gilt-hi trace, verdigris second series, gilt-lo hairlines at the 25% stops; calculators as lapis-2 panels. |
| Methods         | The engraved plate: stages under gilt numerals on a rail; a buff plate in Figs. I to VI with letter keys, no grid, the engraver's hatch on the highlighted span, every layer faint at rest; sticky from 900px by 600px unless motion is reduced. |
| Ethics          | The deed: the data-use request as a 760px vellum deed at the start with its wax seal (whole, Sealed; broken, Withheld; announced in a status region) and the sources beneath it, the co-scientist's rules in the end column; the deed comes first under 1000px. |
| Open problems   | Eight vellum cards (one material, no buff) under lapis fields holding a foil numeral, "Unsolved" stamped once on the title band and written on every card; two per row from 1000px, plain blocks below, nothing sticks. |

Retired with the legacy plates: the aluminium, bench and board pictures, the old gray plates (now shelf recipes
`deeplink-plate-lateral` and `-medial`), and the page-only faces (Antonio, Chivo Mono, Fira Sans, Zilla Slab, Michroma,
Share Tech Mono, Oxanium, League Gothic). Every Deeplink page now loads the one pair and the mono for figures only.

## References (SR1)

Found with the Awwwards MCP (`search_sites`, 2026-12-07) and read for ideas and measurements only; no code or asset was
taken from any of them.

- Cipher Museum (https://www.awwwards.com/sites/cipher-museum): objects presented as exhibits on a dark ground, which
  is the Capabilities cabinet and the leaf-on-lapis rule.
- Archivio Garonzi (https://www.awwwards.com/sites/archivio-garonzi): typographic archive indexing with strict rules,
  taken for the Open problems sheet headers and the Ethics clause rules.
- The Story Archive (https://www.awwwards.com/sites/the-story-archive): a long narrative with a progress rail, taken
  for the Methods stage rail.
- Frontier Dialogues (https://www.awwwards.com/sites/frontier-dialogues): a technical programme with a vertical menu and
  flat panels, taken for the Instrument faceplate grouping.
- Non-web: an eighteenth-century encyclopaedia plate (the plate-mark inset line, Methods), a rack-mounted instrument
  faceplate (jack labels, Instrument), a notarial deed (lettered clauses, Ethics).
