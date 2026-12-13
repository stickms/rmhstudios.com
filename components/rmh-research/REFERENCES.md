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

Type and colour are our own choices on top of these: Fraunces, Public Sans and JetBrains Mono (see CREDITS.md), and the
`--rr-*` tokens in `rmh-research.css`, each text pair checked at 4.5:1 or better in Day and Night.
