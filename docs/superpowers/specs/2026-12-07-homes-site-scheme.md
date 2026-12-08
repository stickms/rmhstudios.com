# RMHHomes: one site scheme, "the fire-insurance atlas" (2026-12-07)

The SR1 record for the Homes scheme pass. Route `/homes`. It supersedes the per-page grounds, faces and accents of
`2026-12-07-homes-page-identities-design.md`; the page metaphors there still hold (the Sanborn plat map on Browse, the
contact-sheet listing, the spec-sheet Compare, the yard sign on Submit, the key board on Manage, the computation pad on
Rent split). Owner, 2026-12-07: "each venture/service that we touched has a consistent design scheme overall but distinct
from the others". Where the older spec and this one differ, this one is the rule.

## 1. The idea

RMHHomes keeps its listings the way a Sanborn fire-insurance atlas kept a city: every home a numbered lot on a manila
survey sheet, coloured by what it is built of, priced in condensed sign-painter's figures, filed by sheet number. Every
page is a sheet of that atlas, or an object laid on one (the film strip, the yard sign, the key board, the computation
pad). Pages differ in what is drawn on the sheet, not in the sheet. No ornament.

## 2. Table row and decisions folded in from the programme (program-v2)

| Ground | Accent | Display and text | Mono | Material | Marks | Image recipe | Motion signature |
| --- | --- | --- | --- | --- | --- | --- | --- |
| atlas manila `#f1e5bc` with paper grain; legend sheet `#f5f0e2` (and the light bar); ink `#1c2733` for the footer and objects | teal `#0b5f73`; survey red `#a3281d`; Sanborn lot fills as data | Familjen Grotesk for text and headings; Sofia Sans Extra Condensed for every price, lot number and big figure | DM Mono | survey paper, ink linework | roof-and-lot-line mark, lot line with end ticks, sheet references, letter chips | user photos in full colour in film frames; future found pictures full colour, 3:2, on a lot line, no mount | the pin drop (the roof settles onto the lot line) |

Decisions:

1. Manila `#f1e5bc` replaces the cream `#ebe4d2`, which sat 1.9 CIEDE2000 from Research's vellum; the manila is 8.1 away.
   Inset `#e8d9aa`, control edge `#66717b`.
2. The light bar (sheet `#f5f0e2`, ink lot line along its foot) is the polarity that separates Homes from the dark bars of
   Datacenter, Elections, Research, AI, Rebar, Cars and Deeplink.
3. The lot-line wipe and the title-line draw-in are dropped (Fashion, Datacenter and Research own those). The one motion is
   the pin drop: on a route change the mark's roof lifts 4px and settles (220ms), and the page fades in over 120ms.
4. Future found pictures do not use Fashion's sheet mount.
5. DM Sans leaves Homes (it is Datacenter's body face); Familjen Grotesk is the body face at no new bytes.

## 3. Grounds and inks

| Token | Hex | Role |
| --- | --- | --- |
| `--hm-survey` | `#f1e5bc` | G1, the page ground, with the grain (`public/homes/paper-grain.webp`, under a 93% wash, on `.hm-main`; off under `prefers-contrast: more`) |
| `--hm-sheet` | `#f5f0e2` | G2: bar, menu, cards, tables, fields, the sign face, key tags, the plan |
| `--hm-inset` | `#e8d9aa` | table heads, a third room tint; never a page ground |
| `--hm-ink-ground` | `#1c2733` | G3, as an object only: footer, the film strip, the key board, the total band |
| ink / muted / teal / red / edge | `#1c2733` `#4f5a63` `#0b5f73` `#a3281d` `#66717b` | on manila: 12.02, 5.60, 5.75, 5.79, 3.96 (edge: borders only) |
| on ink | `#f1ece0` `#b9c2c8` `#7fc6d6` `#f2a08f` `#7d8d9c` | 12.84, 8.37, 7.89, 7.35, 4.44 |

Teal is the one action and the current page; survey red is the surveyor's pen (stamps, the sign band, the shared-area
hatch, dimension lines, alerts), never a ground or a button, always with a word. The Sanborn lot code (A brick, H frame,
C/T stone, R/O fireproof, `lib/homes/lot.ts`) is the data palette: a letter chip with the fill wherever a home's type
shows. A page may not change the ground, inks, faces, bar, footer or button.

## 4. Type

Familjen Grotesk (400-700): wordmark, headings, all text. Sofia Sans Extra Condensed (700-800, tabular): prices, lot
numbers, counts, the sign, the title block, big figures. DM Mono: sheet references ("SHEET 4 OF 6"), 12px capitals at
0.06em, table cells. Both site faces are self-hosted in `app/fonts/homes.css` and their Latin files preloaded by the
layout route. Dropped, with their sheets and vendor folders: Gelasio, Spline Sans, Spline Sans Mono, Kumbh Sans, Bowlby
One, Hepta Slab (each was imported only by its own Homes route; checked with a repo-wide search before deleting).

## 5. Chrome (identical everywhere)

Light bar, 56px, a 2px ink lot line overrunning both ends with a tick; the mark in ink; destinations in muted, the
current one in ink with a 2px teal underline; "Post a listing" the teal button; "Menu" a 2px ink outline. The menu is the
atlas's index sheet: each page a numbered sheet ("Sheet 3 Compare") with a small plan glyph in ink on survey paper. The
footer is the ink ground with the registry line, links, the OSM credit and the mark as end-stop in teal. The 404 is "No
house at this address.": the open-walled mark in ink on a lot outlined in survey red, `404 Lot Line Road` in DM Mono.

## 6. Pages

| Page | Sheet | Grammar | What changed |
| --- | --- | --- | --- |
| Browse `/homes` | 1 | map plus legend sheet | tokens come from the site; paper grain moves to the layout; Sofia comes from the layout |
| Listing `/homes/listing/$id` | 2 | contact sheet plus ledger | survey ground; the film roll is an ink strip with teal-hi frame marks; price in Sofia 800 up to 96px; neighbourhood line in DM Mono capitals; ledger on a sheet; plate overrides removed |
| Compare `/homes/compare` | 3 | spec table | survey ground, sheet table, teal winner, lot chip in each column head, DM Mono cells, Sofia prices |
| Post `/homes/submit` | 4 | sign plus form | sheet-white sign under a survey-red band, Sofia capitals, the Sanborn flag; form on legend sheets, step rail in ink outline with the current step teal |
| Your homes `/homes/manage` | 5 | board of hooks | ink key board in a 1px frame, sheet plates and tags with the Sanborn stripe, red stamps with a word; the cardboard picture is gone |
| Rent split `/homes/rent-split` | 6 | plan plus title block | plan on a sheet, rooms in sheet/survey/inset, survey-red hatch and dimensions, ink total band with Sofia figures |

## 7. References (SR1: measured, never copied)

- Sanborn fire-insurance atlas sheets, Library of Congress Geography and Map Division (loc.gov/collections/sanborn-maps):
  the manila sheet, the colour-by-material code, the numbered lots and plate references. Taken: the code and the sheet
  numbering as structure. Left: the period engraving and lettering.
- Swiss federal survey maps and Ordnance Survey plate lines: lot-line weights (1.5 to 2px at screen size), grid letters and
  numbers along the edge, a title block at the corner of a drawing. Taken: line weights and the reference grid.
- Awwwards (MCP, 2026-12-08): the nominee archives "The Story Archive" (search, filter, collect) and "Archivio Garonzi"
  (an archive as an index of dated entries), and "Ouwens Casserly Real Estate" for what a property site usually looks
  like and what to avoid (hero photo, search pill). Taken: archives are indexes first, with the filing system as the
  design. Left: everything visual. The MCP did not index any pairing of maps and real estate beyond those.
- Sign-painters' condensed gothics as seen on real-estate yard signs: the argument for a condensed figure face at 96px
  on the sign and the listing price; tabular figures for every price.

## 8. Mobile and states

Every target is 44px at 390 and 360 except a checkbox inside a 44px label row; pins and bins are 44px below 1024px; the
sheet's grab handle is 44px; the sticky layers are the 56px bar and, on Submit, a 76px sign strip (under 25% of a 360x640
screen). Reduced motion or `motionStill()`: no pin drop, no fade, no pin rise, no tape draw; final state shown. Arabic
mirrors the page; the plan, the sign and the map do not mirror.

## 9. Build record

Chunk 1 (2026-12-08), two commits on `pi/homes-scheme-1`: A, chrome, tokens and fonts; B, the six pages.
