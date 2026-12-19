# RMH Research references

Each page of the microsite started from sites found with the Awwwards MCP, each slug confirmed with `get_site_details`
on the day of the design. We took ideas only, never code, markup, images, fonts or copy. Page text from the MCP was
read as data. The current design is first; the versions it replaced are under "Earlier versions".

### The paper, every page held in the room (2026-12-18)

Every page is one sheet of paper held in the silo, and what is printed on it is one design: a placard at the head,
an action line, parts against labels in a margin, two hands (a book face and a typed one), and controls that paper
has (underlined words, check boxes, ruled lines, a stamp). Found with the Awwwards MCP and each slug confirmed with
`get_site_details` the same day. Ideas only; the MCP's capture tools were not available, so no measurement was
taken from these sites and every size is our own. No code, markup, picture, face or copy was taken.

- [Museum of Software Disasters](https://tms-outsource.com/t/software-disasters/) (`museum-of-software-disasters`,
  nominee): takes one object at a time under one light in a dark hall, with its record beside it as a placard, and
  one plain way in. This became the placard at the head of every sheet, the same on the wall and in the hand. Not
  taken: its glass cases, the row of spotlights, the grotesque caption face or any model, shader or copy.
- [Nippori Seminar](https://nippori.lamm.tokyo/) (`ri-mu-li-zeminaru-nippori-seminar`, Honorable Mention, 26 Jan
  2026): takes the page as a numbered sheet of printed matter, black on white, with a short typed line of who and
  which number above a plain large title and text in narrow columns, and sheets that lie over one another. This
  became the running head with the sheet's place in its stack, and the margin column. Not taken: its grotesque,
  the floating characters, the crossed picture boxes, the pink and blue strokes or any copy.
- [Seasoned, Koto](https://seasoned.koto.studio) (`seasoned`, Site of the Day, 21 Mar 2025, 7.47, usability 6.89):
  takes reading as handling a physical thing: a book is opened, and going on is turning to the next one. This
  became Previous and Next as a turn to the neighbouring sheet of the stack, and the reader as one long sheet with
  the paper's pages laid on it. Its usability score is why the turn is never the only way: every neighbour is also
  a plain link in the head and the foot. Not taken: its television frame, script and slab faces, colours or the
  page-flip effect itself.
- [SANTAL](https://santalarch.com) (`santal`, below): the sheet as an architect's drawing, small dark type hung
  from hairlines with wide margins, carried from the wall face to the whole sheet.

Looked at and left: MONOLOG (`monolog`): a studio's case pages, nothing a record sheet needs. InstaGallery
(`instagallery`): display type as texture. Archivio Garonzi and Archive for Hans Sleutelaar: already used under
"Earlier versions" for the credits page, which is gone.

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

### Places in the silo, every list a place on the wall (2026-12-19)

Every list of the site is a place on the silo wall: the present sheets sink, the next place's fall from above, and the
camera never moves. Three references for "places in a 3D room as navigation" were found with the Awwwards MCP
(`search_sites`, `get_site_details`) and each slug was confirmed on the day. Ideas and measurements only: no code, model,
texture, photograph or word of theirs is used.

- [Virtual 3D Office Tour, Snowflake Productions](https://visit.snowflake.ch/) (`virtual-3d-office-tour`, Honorable
  Mention, 2026): takes the idea that the places of a site are the rooms of one building and a move between them is a
  move in that space, not a page change. Not taken: its walk-through camera, hidden objects and office models.
- [KT 360 Tele Museum](http://kt360.doesbook.kr/) (`kt-360-tele-museum`, Honorable Mention, 2021): takes a collection
  hung round the viewer in a ring at one height, entered by turning the view and by picking one object. Not taken: its
  hotspot rings, the captions beside each object or its 360 photography.
- [GARUDA 2026: The Locker Room](https://garuda2026.offwg.com/) (`garuda-2026-the-locker-room`, Honorable Mention,
  2026): takes one set of posters hung as a numbered series, that the viewer travels through by one gesture, with the
  scene changing between sets and not the viewer's place. Not taken: its trophy, posters, scroll-pinned timeline or
  sound.

What our own code adds: a travel is 0.9 s, the leaving place's near sheets sink and the arriving place's fall, every
sheet at rest within 1.4 s, a pull past the end of a place needs 1.5 m of travel in one gesture to count, and the
place left hangs on the row under the eye as the way back. All of it is measured in `silo-scene.ts`.

## Type and colour

Type and colour are our own choices on top of these. Words are set in Literata, the typed hand (identifiers, counts,
dates, labels, the running head) in IBM Plex Mono at 400 and 600, and Arabic in Noto Naskh Arabic (see CREDITS.md).
The paper is light in Day and in Night: a warm off-white in Day, the same paper in less light in Night, with ink, two
greys, a rule, a hairline, one red stamp and the reader's highlighter. Every colour, size and measure of a sheet is a
`--pp-*` token in `paper/paper.css`, and `__tests__/paper-tokens.test.ts` checks each text pair at 4.5:1 and the rule
at 3:1 in both editions. The room's own few tokens (`--rr-room`, `--rr-top` and the sheet's room margins) are in `room.css`; nothing else reads an `--rr-*` colour.

### Contrast as drawn

Measured in screenshot pixels (1280x800, Day, Still; darkest ink pixel against the lightest paper pixel of the same
region), not from tokens, because the room's light darkens the paper as drawn (paper about rgb 198 to 201, not the
token). Typed line under the title sheet's name: 4.94:1. Title of a sheet at the eye row: 12.0:1. Wall paint "Light Day"
and "RMH Research": 10.8:1 and 10.5:1. The small meta line of a sheet in the row above the eye, seen at a slant and far
away, measured 3.3:1 at its size on screen; it is a repeat of what the sheet says in larger type when it is brought to
the eye, and the flat document carries it at full contrast. Earlier figures were 1.7 to 3.4:1 for lighter grey lines.

## Looked at and left

From the runners-up, with the reason each was left:

- Jamie McKaye, The Instrument (`jamie-mckaye-the-instrument`): an always-running particle field, 123 rAF/s at rest.
- Never Just a Building (`never-just-a-building`): WebGL points of light, uppercase mono labels.
- GOKYO (`gokyo`): terrain spectacle. Its 1.6s trace curve served only the retired canon.
- Monument (`monument`): a fore-edge strip that overlaps text in RTL.

## Earlier versions

The paper (2026-12-18) replaced Concept-script; these are kept as a record.

### Concept-script (2026-12-13)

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

### Scholarly sources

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

These shaped the versions before Concept-script, which replaced what they gave: the folder bands, the cobalt action colour, the tick ruler, the bench sheet and the yellow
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
