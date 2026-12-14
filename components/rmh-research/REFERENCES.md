# RMH Research references

The bench redesign (2026-12) started from these four sites, found through the Awwwards MCP and measured with
Playwright in the browser (computed styles, transition curves, type sizes). We took ideas and measurements only, never
code, markup, images or copy.

- [Mosby's Files](https://www.mosbyfiles.com/): takes the folder-tab index. Stacked colour bands become the four
  domains, each field is a tab on the band's top edge, tabs lift on hover and the band opens over 0.65s on
  cubic-bezier(.33,1,.68,1). Not taken: its colours, faces or content.
- [AI for Devs](https://aifordevs.org/): takes the primary-source-first layout. The two-tone display head (an ink line,
  then a muted line) at about 1.0 line height and -0.03em, mono uppercase labels at 11 to 13px with wide tracking,
  figure panels with a "Fig." caption, and the 70ms linear row hover. Not taken: Geist, its illustration or copy.
- [WhaleMix](https://whalemix.vercel.app/firm): takes the research-instrument palette. One cobalt as the only action
  colour on a pale ground and ink, and scored tables with an inline bar per row (the register and the r-index sieve).
  Not taken: its imagery.
- [The Lookback](https://tlb.betteroff.studio/): takes the tick ruler. A year ruler draws publication and citation
  years on paper and researcher pages, its ticks growing over 0.7s on cubic-bezier(.19,1,.22,1). Not taken: content.

The reader and the library (2026-12, the second chunk) started from three more, found the same way:

- [The Fold](https://thefold.news/): takes the sheet as an object on a darker ground. Each PDF page is a white sheet
  with a hard 1px ink edge and an offset shadow, laid on the bench, and the paper card sits beside it like boxed
  marginalia. Not taken: its type, colour or content.
- [Archivio Garonzi](https://archivio.garonzi1925.com/): takes hairlines and parenthetical labels. The page counter
  reads `( 3 / 18 )`, sheet numbers sit under each page in the same form, and the desk bar is ruled, not boxed. Not
  taken: its images, type or copy.
- [Coping With Capitalism](https://copingwithcapitalism.com/): takes a quiet bone ground with pill controls and one
  cobalt line, which became the reading-progress line under the desk bar and the library's status marks. Not taken:
  its illustration or content.

Type and colour are our own choices on top of these: Fraunces, Public Sans and JetBrains Mono (see CREDITS.md), and the
`--rr-*` tokens in `rmh-research.css`, each text pair checked at 4.5:1 or better in Day and Night.

The sources work (2026-12-13) adds no new visual treatment, so SR1 needs no new references. The sources page reuses the
fields page's list recipe and the rail's key-value block; the note under search results and the paper's sources panel
reuse the rail meta block and `.rr-panel`; the researcher's facts panel reuses the rail lists; and the index and type
pickers reuse `.rr-select` and `.rr-tabs`. All of it takes its colours from the `--rr-*` tokens.
