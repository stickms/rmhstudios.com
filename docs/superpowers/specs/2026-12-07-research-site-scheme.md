# RMH Research: the folio scheme, chunk 1 (SR1 record, 2026-12-07)

Owner instruction: each venture has one scheme across its pages, distinct from the other ventures. RMH Research keeps one
ground family (vellum, vellum-2, walnut), one ink set, three faces and one motion, and every page keeps its own idea on top
of it. Chunk 1 covers the index, archive, paper, authors, author, fields, field, cabinet and plate pages. The later pages
(r-index, academy, methods, colophon, psychology, reports) are chunk 2 and still carry their own faces.

## Scheme

| Part       | Decision                                                                                                                                     |
| ---------- | -------------------------------------------------------------------------------------------------------------------------------------------- |
| Grounds    | vellum `#f3ebdb`, vellum-2 `#e8dcc3`, walnut `#20140d`. A laid-paper line texture drawn in CSS on vellum; no image                            |
| Inks       | ink `#1d1712`, ink-2 `#463a2f`, sepia `#6a543e`; wax oxblood `#8a1c1c` is the accent (wax-hi `#e89c8c` on walnut); gilt only as a hairline on vellum |
| Faces      | Playfair Display for display, Spectral for text (600 caps as small labels), Courier Prime for data only (call numbers, ticks, cards)         |
| Dropped    | The gilt bar rule and bright gilt on walnut; nine per-page face sheets and eight vendored families                                           |
| Shape      | One shadow (`.lift`), the folio double rule under titles (`.folio-rule`), engraved corner marks only on framed objects                       |
| Motion     | "Ink settles": the title rises and the rule draws once, CSS only, no-preference only. Still under reduced motion                             |
| Page hook  | `--pg-tint`: a field's pigment or the page's assigned tint. Menu chips show it, so the nine pages read as leaves of one book                  |

## Tap targets fixed

Footer links, crumbs, field chips, the archive card meta links, "Cited by" links, the field strip blocks and the author
waffle columns are 44px at phone widths. The waffle scrolls along its own axis inside `.at-fig-scroll` so each column link
keeps 44px.

## SR1 references (Awwwards MCP, measured, nothing copied)

| Reference (slug)         | Taken                                                                                              |
| ------------------------ | -------------------------------------------------------------------------------------------------- |
| `archivio-garonzi`       | An archive that leads with one typographic voice and a quiet ground; we kept captions small and sparse |
| `the-story-archive`      | Search, filter and collect as the first act on an archive page; the archive page keeps search first |
| `los-angeles-public-library` | A warm, distinct brand carried by one colour and generous tap targets; the wax accent is used once per view |
| `the-explora-journal`    | A magazine page that holds one display serif over a calm text column; the paper page follows that ratio |

Per page: index (archive, library), archive (story archive), paper (Explora journal), authors and author (archive),
fields, field, cabinet and plate (library, Garonzi). Each was used for rhythm and hierarchy measurements only.

## Chunk 2: the folio (r-index, academy, methods, colophon, psychology, both reports, the 404)

Decisions: every page above is laid vellum (#f3ebdb) with vellum-2 (#e8dcc3) for cards and insets, and at most one walnut
scene (#20140d) where the page has a scene: the r-index sky, the academy hall, the feature-leak light-box table. Playfair
Display sets titles and numerals, Spectral the text, Courier Prime (the site mono, program v2) every label, stamp and
source line. Wax (#8a1c1c) is the one accent; gilt is a hairline on vellum only; on walnut the text colours are
on-walnut #f1e6cf and wax-hi #e89c8c (gilt-hi is retired). Each page keeps one tint for its kicker rule and chips
(`page-keys.ts` `PAGE_SWATCH`, 12 keys now that the two reports are leaves of the archive). The motion is "ink settles":
the folio double rule draws and the title rises once; the seal presses on a route change; nothing else paints per frame.
Every picture is the folio print recipe (`scripts/gen-rmh-research-folio-print.mjs`, ink #1d1712 to vellum #f3ebdb, a 1px
ink frame and an 8px vellum mat, a Spectral italic caption, a Courier source line); the old cyanotype, wine-and-gilt and
greyscale recipes are deleted. The Colophon is the folio's colophon page and documents the scheme (three faces, a weight
axis, 16 leaves, 8 swatches, the ornaments, the motion). Both reports moved to `app/routes/rmh-research/reports/` so they
sit under the site layout and chrome. The feature leak is a case file (a light-box table of five numbered facts, the map
plate, nine departures as a contact strip with names withheld); the optimization report reads its four headline figures
off a chronograph drawn from the real numbers. Dropped: Sono, Saira Stencil One, Roboto Flex, Gloock, the Charis SIL
sheet for the academy (the vendor folder stays, the choice stylesheet uses it), and `app/fonts/covid.css`.

SR1 references for this chunk (Awwwards MCP, measured, nothing copied):

| Reference (slug)               | Taken                                                                                                              |
| ------------------------------ | ------------------------------------------------------------------------------------------------------------------ |
| `online-museum-archive`        | Collection items shown as objects with a label beneath: the folio print and its caption (r-index, academy, psychology) |
| `jamie-mckaye-the-instrument`  | Verified case data plotted as the figure rather than quoted beside it: the leak map and the chronograph read real numbers |
| `the-explora-journal`          | One display serif over a calm text column: the head of every leaf                                                   |
| `archivio-garonzi`             | An archive that speaks in one typographic voice: the colophon specimen and the 16-leaf table                          |
| `the-story-archive`            | Filtered, numbered lists as the page: the contents with leader dots on the feature leak, the lap table             |

Per page: r-index and academy (online-museum-archive, Explora), methods (Garonzi), colophon (Garonzi), psychology
(online-museum-archive), feature leak (instrument, story archive), optimization (instrument), the 404 (unchanged, already
on the scheme).

## Known exemptions

- The index sky draws 168 papers as star links 7 to 11px wide; they are a plotted figure with keyboard roving and the same
  papers are reachable from 44px rows in the archive.
- The seal ring text is 7.4 user units inside a viewBox scaled to 150px, which renders at 11px or more; the mobile audit
  reads the unscaled value.
- Chunk 2: the academy's inner year rings (2008 to 2011) are plotted arcs 15 to 40px wide at phone widths; the same years
  are in the 44px year list below the figure. The pinned scene figures on the r-index and the academy (a sticky stage
  that holds 44 to 58 percent of a 360px phone screen) are the page's scene by design; the text scrolls under them.
- Chunk 2 gate note: `tsc -b` and `pnpm build` are killed by the container's memory limit (exit 137, other dev servers hold
  the rest); the site project was checked with a scoped `tsc -p` over every touched file, and the bundle budget script
  could not run for lack of a build. The changes are route-level (lazy chunks), CSS and deleted code.
