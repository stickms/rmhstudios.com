# RMH Research references

The Concept-script redesign (2026-12) started from these sites, all found with the Awwwards MCP. Each slug was
confirmed with `get_site_details` on the day of the design, and the measurements come from Playwright notes taken in
the browser (computed styles, transition curves, type sizes). We took ideas and measurements only, never code, markup,
images, fonts or copy. Page text from the MCP was read as data.

- [ARS Type, ARS Region "Try" page](https://www.arstype.com/typefaces/ars-region/try) (`ars-type-foundry`, Honorable
  Mention, 5 Jun 2026): takes an editable specimen line set large under a 1px rule that carries its own controls at its
  end (139px on 1.0, -0.03em at 1440). This became the composer row with Drop at the row's end and the r-index equation
  with its editable argument. Not taken: its faces, colour-coded navigation, shop or pill buttons.
- [Smart Things](https://smartthings.de) (`smart-things`): takes scroll-driven stroke drawing, the single curve
  `cubic-bezier(.2,.7,.2,1)` at 0.35 to 0.6s (the `--rr-ease` token), and one motion idea per section. Not taken: Fira
  Sans, the black stage or the false ending.
- [The grid to the page, consider.digital](https://consider.digital/story/) (`the-grid-to-the-page`): takes every line
  drawn in code, never images, and the cost colophon ("one request, 14 kB, no images"). Its body of 17.28px on 27.65px
  set the `--rr-type-m` step at 17px. Not taken: system-ui, the dark palette or mono capitals.
- [Gonski Data Lab](https://gonskidatalab.com.au) (`gonski-data-lab`): takes a sentence used as the query, with its
  variable words substitutable. This became the pencil argument places, marked in the one blue pencil. Not taken: the
  dropdown chrome, charts or palette.
- [FORMAT, Obys](https://format.obys.agency/) (`format`, SOTD 19 Oct 2026, 7.59): its notes-mode switch is taken as the
  lens switch (Text, With its sources, Its commentary), and its decimal contents support decimal addresses. Not taken:
  its block display face or the physics.
- [Grafiche Turato](https://graficheturato.it) (`grafiche-turato`): takes a glossary held as its own column beside the
  main text. This became the index of this page beside the results (the `--rr-gloss` column). Not taken: Neue Haas
  Grotesk (commercial), lowercase-everything or the colour bars.
- [Degrees of Consequence](https://degreesofconsequence.com) (`degrees-of-consequence`): takes a year silhouette along
  the base used as a scrubber with a live readout. This became the transit handles and readout on n(ξ), on a linear
  scale. Not taken: the melting-ice spectacle or the 170px number.
- [Tracing Art, Getty](https://www.getty.edu/tracingart/) (`tracing-art`, SOTD 22 Jul 2025, 7.68, usability 7.25):
  takes time as a spatial dimension of provenance. This grounds "Its time", the past to one side and what follows to
  the other. Its usability score is why every figure here has a table twin. Not taken: cinematic depth or
  scroll-pinned scenes.
- [The Illusion of Separateness](https://the-illusion-of-separateness.netlify.app/) (`the-illusion-of-separateness`):
  takes "Draw a line around yourself", the drawn boundary as the argument. This became "A question draws a line around
  the literature". Not taken: the WebGL particle cosmos and night-sky imagery (a counter-reference).
- [ZUI_OS](https://zui.ooo/) (`zui-os-1`): takes a prompt as the primary way to move, kept as the composer on every
  page, and hover feedback at 100ms (the `--rr-t-hover` token). Not taken: the OS metaphor, windows or the page fade.

### The credits page and the plates (2026-12-14)

The credits page is a catalogue raisonné: each plate an entry hung from its numeral, the plate drawn small beside its
record. Found with the Awwwards MCP (`search_sites` "archive", `get_site_details`), measured in the browser the same
day.

- [Archive for Hans Sleutelaar](https://sleutelaar.xyz/) (`archive-for-hans-sleutelaar`, Honorable Mention, 30 Sep
  2026): an archive of a writer's life where each entry leads with its year and then its record, one face at one size
  (32px on 38.4px, weight 500) for heading and record alike. Takes the entry led by its number (here the plate's
  numeral in the Formula hand) and a record set in the body size, not a caption size. Not taken: ABC Monument Grotesk
  (commercial), the black stage or the loading screen.
- [Archivio Garonzi](https://archivio.garonzi1925.com/) (`archivio-garonzi`, nominee): every project shown as a picture
  with a small record of its name, place and kind (12px on 14.4px). Takes the picture and its record kept together as
  one item, and the record as fields rather than a sentence. Not taken: the 256px display word, uppercase mono labels or
  full-bleed photographs.
- [Tracing Art, Getty](https://www.getty.edu/tracingart/) (`tracing-art`, above): provenance told as a chain of
  holders. Takes the order of the record: who made it, who holds it, where we took it from, under what licence, what we
  changed. Not taken: its cinematic scenes.

## Type and colour

Type and colour are our own choices on top of these. The text face is Literata, the Formula hand is the unmodified
KaTeX Main and Math faces, and Arabic is set in Noto Naskh Arabic (see CREDITS.md). The palette is ink on an offprint
ground with one blue pencil, the copy editor's non-reproducing pencil, held as one token so it can be switched back to
the earlier yellow in one line. The `--rr-*` tokens live in `rmh-research.css`, and each text pair is checked at 4.5:1
or better in Day and Night.

The sources work (2026-12-13) adds no new visual treatment, so SR1 needs no new references. The sources page reuses the
fields page's list recipe and the rail's key-value block; the note under search results and the paper's sources panel
reuse the rail meta block and `.rr-panel`; the researcher's facts panel reuses the rail lists; and the index and type
pickers reuse `.rr-select` and `.rr-tabs`. All of it takes its colours from the `--rr-*` tokens.

## Looked at and left

From the runners-up, with the reason each was left:

- Jamie McKaye, The Instrument (`jamie-mckaye-the-instrument`): an always-running particle field, 123 rAF/s at rest.
- Never Just a Building (`never-just-a-building`): WebGL points of light, uppercase mono labels.
- GOKYO (`gokyo`): terrain spectacle. Its 1.6s trace curve served only the retired canon.
- Monument (`monument`): a fore-edge strip that overlaps text in RTL.

## Scholarly sources

Ideas only, all public domain:

- Frege, _Begriffsschrift_ (1879), _Grundlagen_ (1884), _Function and Concept_ (1891), _Sense and Reference_ (1892,
  Its names) and _Grundgesetze_ II §56 (a concept must decide every object: the uncounted stub rather than a guess).
- The Port-Royal _Logic_ (1662, the inverse law of intension and extension).
- Wittgenstein, _Tractatus_ decimal numbering (addresses).
- Spinoza, _Ethics_ in geometric order (the r-index demonstration).
- The Glossa Ordinaria and the Vilna Talmud page (the folio and its continuation).
- Lachmann's critical apparatus and sigla (witnesses).
- Minkowski's light cone of 1908 (Its time).
- Hirsch's h-index diagram (2005, the course of values and its cut).
- The back-of-book index with locators (the index of this page).
- The copy editor's non-reproducing blue pencil (the reader's hand).

### The silo, the landing page (2026-12-17)

The landing page is a room: a tall concrete silo, lit from its opening, with the site's sections and records as sheets
of paper on the wall. These three were found with the Awwwards MCP and each slug was confirmed on the day. Ideas and
measurements only. The concrete, the light, the sheets and every word are drawn by our own code.

- [Yogi Suria, One Thread](https://ysuriadesign.co/) (`yogi-suria-one-thread`, Site of the Day, Developer Award): takes
  objects set in a ring round one light on a dark ground, with dust in the beam and nothing else on screen at arrival.
  Not taken: its red crosshair, the rocks, the numbered chapter list, the sound switch or any model, shader or copy.
- [SANTAL](https://santalarch.com) (`santal`, Site of the Day, Developer Award): takes the sheet as an architect's
  drawing, near-white paper with small dark type hung from hairlines and wide empty margins, and a scroll with no end
  stop. Not taken: its grotesque face, the cropped wordmark, the plus mark or the diagonal construction lines.
- [Puratos Sourdough Library](https://sourdoughlibrary.puratos.com/en) (`puratos-sourdough-library`, Honorable Mention):
  takes a collection you stand inside, where the wall is the index and daylight from one opening is the only lamp. Not
  taken: its wood slats, plinths, trees, the country picker or the walk-through camera.

## Earlier versions

These references shaped earlier versions of the microsite and are kept as a record. The Concept-script redesign
replaced what they gave: the folder bands, the cobalt action colour, the tick ruler, the bench sheet and the yellow
signal are retired.

The bench redesign (2026-12, earlier version) started from four sites:

- [Mosby's Files](https://www.mosbyfiles.com/) (earlier version): took the folder-tab index, stacked colour bands as the
  four domains with each field a tab on the band's top edge. Now retired; the bands render as ink until phase B
  removes them.
- [AI for Devs](https://aifordevs.org/) (earlier version): took the primary-source-first layout, the two-tone display
  head, mono uppercase labels and the 70ms linear row hover. The mono labels are retired.
- [WhaleMix](https://whalemix.vercel.app/firm) (earlier version): took the research-instrument palette, one cobalt as
  the only action colour, and scored tables with an inline bar per row. Cobalt is retired.
- [The Lookback](https://tlb.betteroff.studio/) (earlier version): took the tick ruler of publication and citation
  years. Retired in favour of n(ξ).

The reader and the library (2026-12, earlier version, the second chunk) started from three more:

- [The Fold](https://thefold.news/) (earlier version): took the sheet as an object on a darker ground, with a hard 1px
  ink edge and an offset shadow.
- [Archivio Garonzi](https://archivio.garonzi1925.com/) (earlier version): took hairlines and parenthetical labels, the
  `( 3 / 18 )` page counter and a ruled desk bar.
- [Coping With Capitalism](https://copingwithcapitalism.com/) (earlier version): took a quiet bone ground with pill
  controls and one cobalt line under the desk bar.
