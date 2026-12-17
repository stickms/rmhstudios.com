# Rebar & Rutabaga: maximalist redesign

Date: 2026-12-17. Status: draft for the owner's approval.

## Intent

The owner wants the whole Rebar & Rutabaga site (`/rebar-rutabaga/*`) turned from its current restraint (a hall at
nine per cent light, one candle, silver-graded photographs, deep dark space) into its opposite: a maximalist site.
That means clashing colour, many thematically unrelated pictures and objects, almost no empty space, organic and
erratic shapes in place of lines and boxes, most of the page moving at all times, and many scroll effects. Nothing that
is on the site today may be lost, and new information should be added everywhere it can be.

The owner chose **hand-building each page** over a shared collage kit: every page is its own composition, with its own
palette, its own picture set, its own shape language and its own motion. Variety between pages is the point.

## Goals

1. All eleven pages redesigned: home, menu, course (one page per course, nine courses), house, kitchen, rooms, cellar,
   visit, reservations, private dining, and the error/not-found page. The site chrome (nav, menu overlay, footer,
   page-to-page wipe) is redesigned too, because it is on every page.
2. **Clashing colour.** Each page has its own palette of at least five saturated hues that fight (complements and
   near-complements side by side, e.g. acid chartreuse against hot vermilion against cobalt). No two pages share a
   palette.
3. **Very little empty space.** In any viewport at 390px and 1280px, no empty region larger than roughly 10% of the
   viewport. Gaps are filled with pictures, colour fields, annotations or moving matter.
4. **No large repeated patterns.** No tiled backgrounds, no repeated motif filling an area. A shape or picture may
   recur, but never as a field of copies.
5. **Erratic, organic shapes and layout.** No straight lines, rectangles, arcs, circles or simple bezier curves
   anywhere the reader sees them: panel outlines, picture masks, dividers, buttons, underlines, the sphere drawings,
   the tally marks, the floor plan. Outlines are irregular paths with many points and several scales of wobble (torn
   paper, blobs, cell membranes, coastlines, splats). The layout is a broken, overlapping collage, not a grid.
6. **Many unrelated pictures.** Each page draws its pictures from several unrelated worlds (botany, astronomy,
   industry, deep sea, anatomy, old adverts, woodblock prints, insects, minerals, maps and others). Target: at least
   15 distinct pictures per page and more than 120 across the site, all public domain or openly licensed, each cut
   out with an irregular mask.
7. **Most of the page moves at all times.** On a typical viewport most of the visible area is in motion at rest:
   drifting, wobbling, breathing, morphing outlines, crawling marginal text, rotating cut-outs.
8. **Many scroll effects.** Every page has several scroll-driven effects: layers at different parallax depths,
   outlines that deform with scroll speed, pictures that fly in, scatter, peel or reassemble, colour fields that sweep,
   type that breaks apart and comes back, pinned scenes that play through.
9. **No information lost, more added.** Every fact, figure, link, control and piece of copy on today's site stays. Each
   page gains new material: annotations, captions, footnotes, side facts, comparisons and labels (see per-page
   sections).

## Non-goals

- No change to the booking flow's behaviour, API, validation or data (`/api/services/rebar-reservations`,
  `BookingLedger` logic). Only its look changes.
- No change to the restaurant's facts (`lib/rebar-rutabaga/menu.ts`, `prices.ts`, `hours.ts`, `dining.ts`,
  `producers.ts`, `plan.ts`). New facts are added; existing ones are not edited.
- The main RMH Studios site and its other services are not touched.

## Anti-goals (a failure even if it technically works)

- Something that reads as tidy, minimal or templated: a grid of cards, a clean hero with lots of breathing space, a
  repeated wallpaper pattern.
- Eleven pages that look like one design in different colours.
- A page where the reader cannot find what to read or do next. Maximalism is layered around one clear focus per view:
  the reservation form, the menu's prices and the address must stay easy to find and use.
- Losing any existing fact, link or control, or contradicting an existing fact with a new one.
- A site that stutters, drains a phone, or breaks under the Still motion setting.

## Constraints (from design.md section 1; these hold in a maximalist page too)

- **Readable.** Every text pair holds 4.5:1 at its worst point. Text never sits directly on a picture or on moving
  matter. It sits on its own solid organic field, so the field behind the type is flat even though its outline is
  ragged.
- **Not colour alone.** States (open/closed sign, taken/free seats, chosen room) keep a glyph or label.
- **Keyboard and reader.** The focus ring (`outline: 2px solid`, offset 2px) shows on everything and is never hidden.
  An irregular button may draw its visible shape however it likes, but the focus ring must stay readable on it. All
  pictures are decorative (`alt=""`) unless they carry information. Added information is real text in the DOM, not
  pictures of text.
- **Touch.** Targets stay 44 by 44px, whatever the drawn shape.
- **Still path.** Under the Still motion setting (`motionStill()`), every page is a complete still composition with no
  movement and nothing lost. Every loop pauses when the tab is hidden or the element is off screen. The site follows
  only the Still setting, not the OS reduced-motion preference (commit 044704a5).
- **Every language.** Every new string goes through `t()` with a literal key and `defaultValue` in
  `c-rebar-rutabaga`, then `pnpm i18n:extract`. Layout mirrors for Arabic (logical properties). New strings show in
  English in other languages until they are translated.
- **Server HTML is whole.** Every page's content, including the new information, renders in server HTML. Script adds
  motion only. The existing `pages.test.tsx` contracts stay true.
- **Stated cost.** Bytes, frame time and long tasks are measured and written in the pull request. Bundle and
  performance budgets hold. Pictures are WebP, sized per breakpoint and lazy-loaded below the first screen. The
  existing panorama keeps its WebGL and weak-device fallbacks.
- **Sources and credits.** At least three references per design (SR1; named below). Every picture comes from a
  source on the design-sources shelf, or a source added to the shelf first, and gets a row in
  `public/images/rebar-rutabaga/CREDITS.md`. The old silver-graded pictures stay credited.
- **Gates that change.** `site-scheme.test.ts` enforces one shared scheme ("no page ground, no per-page face, no
  page-wide light ground", "keep the candle out of UI") and `design.test.ts` and `pages.ts` assume a single steel room.
  These gates are rewritten in the same commits to state the new rules (per-page palettes, every pair still measured),
  with the reason in the commit message.

## References (SR1)

- [Monument](https://monument.tv/) (Awwwards SOTD): slanted colour slabs cut across video with huge type over them.
  Taken: colour fields slicing through pictures, type over a field rather than over the picture.
- [Patrappa the trapper](https://patrappa.wtf/) (SOTD): non-stop illustrated chaos. Taken: density, everything animated.
- [Petitmoulin Studio](https://www.petitmoulinstudio.com/) (SOTD): clashing graphic colour. Taken: palettes that fight.
- [Two26 Studio](https://two26.studio/) (SOTD): type and loose hand-drawn loops layered together. Taken: labels and
  annotations floating over the composition.
- Written guidance: [DaisyUI on maximalism](https://trends.daisyui.com/trend/maximalism/) (layering around a focal
  hierarchy), [the broken-grid collage pattern](https://chrislemke.github.io/website_designs/examples/Maximalism.html)
  (overlap, no negative space, full-bleed grounds), [Framer](https://framerwebsites.com/blog/maximalist-web-design)
  (scroll, hover and cursor-follow; the cost warning).

The builder measures timings and easings from these with the Awwwards motion tools before choosing their own.

## Approaches

1. **Shared collage kit, dressed per page.** One shape generator, cutter, motion engine and annotation layer, varied
   by palette and picture set. Cheapest and most consistent, but it risks eleven pages that look alike. *Not chosen.*
2. **Each page drawn in WebGL.** Most fluid warping, but text in a canvas cannot be translated, read aloud or kept
   readable, and it is heavy on phones. *Rejected.*
3. **Hand-build each page.** Each page composed on its own, with its own shapes, palette, pictures and choreography.
   Most variety and closest to "no repeated patterns", at roughly eleven times the work. **Chosen by the owner.**

Builder's latitude within approach 3: small pure helpers may be shared where sharing changes nothing visible (a seeded
noise function, the existing motion-allowed/visibility guard, a picture-loading helper). Shapes, palettes, layouts and
choreography are written per page. GSAP with ScrollTrigger is already a dependency and may be used; CSS scroll-driven
animations are preferred where they suffice, since they cost no main-thread time.

## The pages

Each page below names its world (the mix of unrelated themes it collides), its palette direction, its picture
families, the information it gains, and its signature motion. Exact pictures, hex values and timings are the
builder's, within the constraints above.

### Chrome (on every page)

- **Nav:** a hand-torn strip of clashing colour that wobbles at rest; each link sits on its own lumpy patch.
- **Menu overlay:** today's contact sheet becomes an exploding scrapbook spread. Each page's glyph is redrawn
  organically, with a cut-out picture from that page and a one-line teaser of what that page holds.
- **Footer:** the mill certificate keeps every line and gains a stamped, overlapping pile of extras: opening hours,
  phone, address, a tally of the courses' total grams, a local weather proverb, credits for the pictures on the page.
- **Wipe between pages:** an irregular splash or torn-paper flood in the destination page's palette (replacing the
  pearl wipe).

### Home

- **World:** a cabinet of curiosities. Victorian botanical plates of rutabaga and turnip, NASA planets (as the nine
  spheres' cousins), steelworks photographs, a woodblock-print wave, beetles, anatomical eyes.
- **Palette:** acid chartreuse, hot vermilion, cobalt, bubblegum pink, oxblood.
- **Keeps:** the live panorama (now seen through a torn hole), the premise, the nine spheres on the crane rail at true
  size, the running sentence about the house, the three doors, the call to the book.
- **Gains:** each sphere is paired with a planet or object of similar proportion and a one-line comparison; a margin
  almanac (seatings tonight, season, the rutabaga's history in Sweden); footnotes on every figure.
- **Motion:** the title's letters scatter and reassemble on scroll; six or more parallax depths; blob outlines that
  stretch with scroll speed; cut-outs that orbit slowly at rest.

### Menu

- **World:** a seed catalogue meets a chemistry lab and a mineral cabinet. Seed-packet art, apothecary jars, lab
  glassware engravings, mineral specimens.
- **Palette:** turquoise, mustard, magenta, moss green, tangerine.
- **Keeps:** the calibration plate (spheres on the ruler at true size), the ledger of courses, the three bath drawings,
  the prices with pairings.
- **Gains:** for every course, a specimen label with the ingredients' Latin names, a "the size of…" comparison, and
  its bath chemistry in a sentence; a margin glossary of the techniques.
- **Motion:** the ruler and plate redrawn with wobbling, hand-drawn strokes; jars that bob; labels that peel in on
  scroll; the bath drawings bubble at rest.

### Course (nine pages, one template)

- **World:** one world per course, keyed to its ingredient (for example birch sap: Nordic forest engravings, insect
  plates, ice-core photos). Each course gets its own picture set and its own clashing palette derived from its
  existing stage tint.
- **Keeps:** the pinned sphere that can be bitten, the type whose size is the diameter and whose weight is the
  temperature, the datasheet, both pairings, origin, the neighbours.
- **Gains:** a "field notes" layer per course: the ingredient's season, the distance travelled, a historical use, a
  related object from a museum collection with its caption.
- **Motion:** the specimen's outline breathes; cut-outs from its world swarm around it and scatter on scroll; the
  datasheet rows slide in on torn strips.

### House (history, 1963 to now)

- **World:** a scrapbook of the decades. Factory and foundry photographs, period adverts, space-race photographs,
  newspaper fragments, railway timetables.
- **Palette:** shifts by decade as you ride the rail (sixties orange and avocado, seventies brown and mustard, nineties
  teal and purple, now: electric neon), each a clash.
- **Keeps:** the crane rail you ride sideways, each dated load, the spring swing of each plate, the arrows and keys,
  the before/after hall wipe, the stacked list on phones.
- **Gains:** beside every date, what else happened in Göteborg and in the world that year; each load gets a
  scrapbook caption and a ticket-stub fact.
- **Motion:** plates swing (kept) and now flutter like paper; scrapbook cut-outs pile up as you ride; the decade
  palette floods in on scroll.

### Kitchen

- **World:** a market bazaar crossed with a Dutch still-life and a railway signal box. Rijksmuseum still-life
  paintings, tinned-goods labels, signal diagrams, vegetables from botanical plates.
- **Palette:** tomato red, teal, lemon, ultramarine, plum.
- **Keeps:** the ticket rail with the seating clipped across, one docket per course with time leaving the pass, size
  and glass; the prep sheet, stations and suppliers rails; the map slip of where the food comes from.
- **Gains:** each docket gets a live "on the pass now" marker worked out from the time of day; each supplier gets an
  anecdote and the distance; each station a tool drawing and a note.
- **Motion:** dockets flap as if in a draught; the stepped print on scroll is kept and made louder; produce tumbles
  across the rails.

### Rooms

- **World:** an atlas of the sky and the earth. Celestial charts, architectural elevations, geological cross sections,
  sea charts.
- **Palette:** ultramarine, safety orange, hot pink, lime, deep violet.
- **Keeps:** the 1:100 plan, the title block, the scale bar, the live coordinate readout, the room buttons with the
  glide and dimension lines, the four rooms' words, the materials schedule as a table.
- **Gains:** each room gets a constellation name, its acoustics, how many it seats, its light at seven in the evening,
  and a history line.
- **Motion:** the plan is redrawn with wobbling ink; constellations drift over it; choosing a room makes its outline
  bloom; scroll turns the sky.

### Cellar

- **World:** a descent from soil to the deep sea. Soil strata, fossils, then Haeckel's deep-sea creatures and
  bioluminescence.
- **Palette:** from ochre and rust at the top to neon cyan, magenta and acid green on black-violet at the bottom.
- **Keeps:** the section drawing read downwards, the depth and temperature gauge, the pairings as racks, one dot per
  bottle (1,400).
- **Gains:** at each depth, a geological layer and a fact about it; each rack gets a grape, a soil and a vintage note;
  the bottle field gets a count by region.
- **Motion:** creatures drift and pulse; strata sway; the gauge (kept) drops; bubbles rise at rest; the bottle field
  lights as you reach it.

### Visit

- **World:** a travel-poster wall. Vintage travel posters, old maps of Göteborg, tram tickets, migratory birds, harbour
  photographs.
- **Palette:** sea green, coral, sunflower, navy, fuchsia.
- **Keeps:** the oversized address, the live status sign in Stockholm time (text first), the you-are-here street
  diagram with marching arrows, the four pictogram panels.
- **Gains:** tram and bus lines with walking times, parking, the nearest landmarks, sunset tonight, a note per season.
- **Motion:** posters peel and flap; birds cross the page; arrows march (kept, now along a wobbly path); the map
  unrolls on scroll.

### Reservations

- **World:** a carnival ledger. Circus posters, playing cards, calligraphy specimens, fortune-teller charts.
- **Palette:** scarlet, royal purple, gold, emerald, candy pink.
- **Keeps:** the open month with nights, seatings and tally marks, seats left as numbers, the working form, the booking
  facts, the five house rules, the email route for large parties, a signed-in guest's own tables.
- **Gains:** each night shows its moon phase and the Swedish name day; the season's produce per week; a margin note
  on every house rule saying why.
- **Focus:** the form and the chosen night sit on the calmest field on the page; the chaos stays around it, never
  over it. Form controls stay the shared kit's, restyled.
- **Motion:** cards shuffle at rest; the tally marks are redrawn as wobbly strokes; choosing a night throws confetti
  cut-outs (none under Still).

### Private dining

- **World:** a banquet painting. Renaissance and Baroque feast paintings, tableware engravings, chandeliers,
  botanical garlands.
- **Palette:** cherry, peacock blue, saffron, rose, forest green.
- **Keeps:** the table drawn from above that lays itself for the number chosen (shop table or whole hall), total and
  deposit, the two rooms, the four steps by email, the mailto link.
- **Gains:** a menu card per party size, a seating diagram note, what a deposit covers, a toast for the occasion.
- **Motion:** garlands sway; candles flicker; places land on the table on scroll; feast cut-outs drift.

### Error and not-found

- **World:** the pearl has rolled off the bar into a pinball machine. Pinball art, marbles, comets, pachinko.
- **Palette:** the loudest on the site.
- **Keeps:** the message, "try again", the nav, the footer, the voice.
- **Gains:** a list of every page with a one-line description, so a lost guest can go anywhere.
- **Motion:** the pearl bounces through the scene.

## Decisions after review

**Owner's decisions (2026-12-17):**

- **New facts are real wherever they can be checked.** Transit lines, walking times, landmarks, sunset times, moon
  phases, Swedish name days, Latin names, what happened in Göteborg and the world in a given year, and museum objects
  with their captions are researched and sourced. The sources are kept in a sources file beside the copy
  (`components/rebar-rutabaga/SOURCES.md`). Facts internal to the fictional restaurant (supplier anecdotes, room
  acoustics, toasts, why a house rule exists) may be invented, as long as they match the site's existing facts and
  never look like outside information. Time-dependent facts (sunset, moon phase, name day, "on the pass now") are
  computed from the date rather than hard-coded. Server HTML shows them for the render date; the client updates them.
- **Each page brings its own clashing typefaces.** Each page adds two or three open-licence display faces (SIL OFL, or Apache 2.0)
  that fight each other and the site's existing three. They are self-hosted and credited in `app/fonts/CREDITS.md`, and
  only that page's route preloads them. Body text and anything a reader must parse (prices, times, the form) stays in a
  face with Arabic, Cyrillic and Greek fallbacks that still render. The ban on per-page faces in
  `site-scheme.test.ts` is rewritten to require instead that each page's faces are licensed, self-hosted and
  page-scoped.

**Second pass (owner, 2026-12-17, after seeing the first pages):** "I need way more assets. Way more variety in shapes
and images and everything. There should never be an area with too much text. I don't want to see a wall of text.
Break it up a bit with assets and shapes and vary the way the text is shown more than just tilting slightly. Use even
more colors and even more assets. I'm also seeing too much blank space in places. Fill all available space. Minimize
areas with just plain filled color. Add background images, add foreground images, find more more more images."

What that means for every page, measured (each rule has a number so a builder can check it, not guess):

- **Pictures, about three times as many.** At least 60 distinct pictures per page (the nav and footer at least 40, the
  error page at least 45, the nine course pages at least 200 between them with at least 18 seen on each). They come
  from at least ten worlds per page that have nothing to do with each other, from every source the shelf reaches,
  the Art Institute of Chicago now among them. `maximal.test.ts` counts them from the recipes (`pictures` on each
  surface).
- **Three layers of picture.** Background pictures fill the grounds: large, non-repeating, duotoned or tritoned into
  the page's palette, under the colour fields and torn slips (never tiled). Middle pictures sit beside the text.
  Foreground pictures overlap the edges of slips and fields and cross the seams; they never cover a word and never
  take pointer events.
- **No flat colour, no blank space.** In any viewport at 390 and 1280, at most 12% of the screen is flat colour (24 px
  tiles with almost no variation), and no flat region is larger than 5% of it. Paper slips carry a paper, newsprint or
  card scan behind their text, light enough that the text still measures 4.5:1. Every viewport shows at least six
  pictures.
- **No wall of text.** No block runs longer than 45 words; a longer passage is broken by a picture, a shape or a
  change of treatment. Text line boxes cover at most 30% of any viewport.
- **Text in many treatments, not only tilted slips.** Each page uses at least eight of these, mixed: words set along
  a wobbly path (SVG `textPath` on an organic path), vertical and sideways runs, a rubber stamp, a ticker, a ransom
  note (each word in a different face and colour), a speech or thought balloon cut from organic.ts, text knocked out
  of a picture (picture-filled letters), outlined giant numerals, a label on a luggage tag or a price tag, text flowing
  round a cut-out (`shape-outside`), a typed index card, marginal notes with hand-drawn wobbly arrows, a column split
  into fragments of different widths and faces. Everything stays selectable, in reading order and translated.
- **More colours.** Each page keeps its five named colours and adds at least five more that clash with them; every
  text pair still measures 4.5:1.
- **More shapes.** Beyond blobs and torn sheets: starbursts, splats, ribbons, zigzag bolts, scribbles, lumpy stars,
  cut-paper confetti, tape strips, wobbly arrows, all from organic.ts's straight steps. No two neighbouring shapes
  repeat.
- **Checked by a script.** `node scripts/rr-density.cjs <url> <width> <height>` walks the page a viewport at a time
  and fails any stop over the flat, picture, text-cover or word-run limits above. Every page passes it at 1280x800
  and 390x844 before it is committed, with any stop it cannot pass named and argued in the hand-back.
- **The cost, restated.** Three times the pictures raises the weight. Pictures stay WebP at two widths, lazy below
  the first screen, small cut-outs at 360 px. The first screen stays under 1.5 MB on the wire; a whole page after
  every lazy load may now reach 6 MB (was 4 MB). Frame targets are unchanged: background pictures do not move per
  frame unless the tier is full, and only by transform.

**Builder's calls (the owner can overrule):**

- **Spheres and the bottle field.** The nine spheres keep their true sizes, but their outlines are drawn as lumpy,
  wobbling blobs, not circles. The diameter is still the measured value; the outline wobbles around it by a few per
  cent. The 1,400 bottle marks are each a different irregular speck, in varied colours and sizes, not a field of
  identical dots.
- **Weak devices and data saver.** Where `lib/low-end.ts` reports a weak device, or the browser asks to save data,
  each page shows a lighter tier: the Still composition plus a few cheap compositor-only drifts (transform and
  opacity), and its smaller images. Every page is designed with that tier from the start.
- **Performance targets.** Desktop (1280px, mid-range laptop): 60fps while scrolling, with no long task over 50ms
  after load. Phone (390px, mid-range Android in Playwright CPU throttle 4x): no frame over 32ms in the typical
  scroll, and an interaction-to-paint under 200ms. First screen under 1.5MB on the wire, each page under 6MB in
  total after lazy loads (4MB before the second pass). Numbers are measured and written in the pull request.
- **Day and Night.** The site is dark-only today and ignores the main site's editions. That precedent stays: each
  page's palette is its own and the Day/Night switch does not change it.

## Order of work

Chrome and home first, then the other pages, each its own commit, on one branch. The owner approved the design on
2026-12-17 and asked for the whole redesign to be built without stopping for review, so the pilot checkpoint planned
earlier is dropped: the shared helpers, gate rewrites, picture pipeline and fonts are settled in a foundation commit and
every page follows straight on.

## Left to the builder

- Exact pictures from each world, their crops and masks, and their credits.
- Exact hex values, so long as every text pair measures 4.5:1.
- Timings, easings and choreography details, taken from measured references.
- How each page's organic shapes are generated.
- The wording of the new information, so long as it is consistent with today's facts and follows the real-facts rule
  above.
- Which typefaces each page uses, from OFL sources on the shelf.

## Measured (2026-12-17, production build)

`pnpm build`, served by `node .output/server/index.mjs`, measured with headless Chromium on a 4-core machine at load
1.5–2.5. "First screen" is every byte on the wire until the network is idle after load (text counted at its brotli
size), so it includes the pictures the browser's own lazy-loading fetches about a screen and a half ahead. Frames are a
scripted scroll of the whole page at 2,400 px/s. Headless Chromium composites and rasterises in software, which on
the home page is most of the frame (commit 5.8 s, GPU 4.8 s, raster 3.6 s of a full scroll), so a real device with a
GPU does better than these frame numbers.

| Page (1280×800) | First screen | of it: pictures / fonts / script | Median frame | p95 | Frames over 33 ms |
| --- | --- | --- | --- | --- | --- |
| Home | 2.96 MB | 1.70 / 0.42 / 0.55 MB | 33 ms | 83 ms | 121 of 304 |
| Menu | 2.30 MB | 1.07 / 0.37 / 0.56 | 33 | 50 | 29 of 158 |
| A course (gravel) | 2.30 MB | 1.14 / 0.39 / 0.54 | 17 | 33 | 5 of 157 |
| Kitchen | 2.53 MB | 1.16 / 0.39 / 0.69 | 17 | 17 | 2 of 335 |
| House | 1.86 MB | 0.77 / 0.34 / 0.53 | 17 | 33 | 18 of 218 |
| Rooms | 2.20 MB | 0.89 / 0.43 / 0.64 | 17 | 33 | 18 of 247 |
| Cellar | 2.36 MB | 0.95 / 0.48 / 0.68 | 17 | 34 | 19 of 179 |
| Visit | 2.52 MB | 1.26 / 0.36 / 0.68 | 17 | 17 | 1 of 288 |
| Reservations | 2.31 MB | 1.06 / 0.34 / 0.69 | 17 | 17 | 1 of 225 |
| Private dining | 2.70 MB | 1.29 / 0.44 / 0.68 | 17 | 17 | 1 of 171 |
| Error page | 2.17 MB | 1.03 / 0.48 / 0.51 | 17 | 50 | 12 of 100 |

| Page (390×844, CPU 4× slower) | First screen | Median frame | p95 | Frames over 33 ms |
| --- | --- | --- | --- | --- |
| Home | 1.97 MB | 33 ms | 50 ms | 329 of 1,582 |
| A course (gravel) | 1.71 MB | 33 | 67 | 169 of 391 |
| Kitchen | 2.19 MB | 17 | 33 | 128 of 1,257 |
| Reservations | 1.94 MB | 33 | 50 | 82 of 488 |
| House | 1.60 MB | 33 | 100 | 452 of 818 |

Every page stays under 6 MB in total. The 1.5 MB first-screen target is missed on every page, by 0.1 to 1.5 MB. The
site's shared script (0.46–0.69 MB, about what the site's own home page sends) and the faces (0.34–0.48 MB) leave less
than half a megabyte for pictures, and the second pass tripled the pictures. On the home page only about 0.5 MB of
pictures is in the first viewport; the rest is the browser's lazy-load lookahead. The frame targets are met at 1280 on
seven pages and missed on home and menu, and on phones at 4× throttle most pages run near 30 fps. Before these numbers
the home page measured a 33–50 ms median with 1.4–1.8 s of long tasks; pausing bands off screen
(`motion/useOffscreenPause.ts`) and boiling two outlines at a time brought it to the figures above. Still holds 17 ms
everywhere. Left for later: fewer composited layers on home (its commit and raster cost), and a per-page face
budget.
