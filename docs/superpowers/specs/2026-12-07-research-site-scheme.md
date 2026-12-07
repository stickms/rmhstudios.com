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

## Known exemptions

- The index sky draws 168 papers as star links 7 to 11px wide; they are a plotted figure with keyboard roving and the same
  papers are reachable from 44px rows in the archive.
- The seal ring text is 7.4 user units inside a viewBox scaled to 150px, which renders at 11px or more; the mobile audit
  reads the unscaled value.
