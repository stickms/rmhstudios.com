# RMH Cars: one site scheme (2026-12-07)

The owner's new instruction: "ensure each venture/service that we touched has a consistent design scheme overall but
distinct from the others". It replaces the premise of `designs/cars.md` section 2 ("the thread is chrome and nothing
else") and its contact-sheet test in section 6 ("no two share a ground, grammar or face"). The page metaphors stay as
`program.md` section 1 and the design doc assign them. Fares keeps the receipt strip and the seven-segment digits.
Rideshare keeps the cab rank seen from above at night.

Sources:

- `designs/cars.md`.
- Branch `pi/cars-3` (approved, head `7ff3f7b12`): `components/rmh-cars/rmh-cars.css` (palettes at lines 722-979),
  `components/rmh-cars/pages/*.css`, `app/routes/rmh-cars*`, `app/fonts/rmh-cars*.css`, the Cars block of
  `scripts/gen-self-hosted-fonts.ts` (lines 265-326) and `public/images/rmh-cars/CREDITS.md`.
- Contact sheets and captures:
  - the pre-redesign look: `shots/cars/c2/pre-sheet-1280.png`, `base/*`;
  - chunk 1: `c1/_sheet-1280.png` (index, models, the model pages, fares);
  - chunk 2: `c3/r2/*` (rideshare, ownership, safety);
  - chunk 3: `c4/s-sheet-1280.png`, `c4/idx-sheet-1280.png`, `c4/m-ride-1280.png`, `c4/m-drive-1280.png` and
    the 390 and RTL sheets.
- Ratios are WCAG 2.x, computed with `scratchpad/cr-rc.py`; the programme v2 values with `scratchpad/v2/col.py`.

**Programme v2 (2026-12-07, `program-v2.md`), applied in this file.** Cars ships its approved `pi/cars-3` chunks first,
then this scheme pass with these changes:

- **Ground.** Lacquer moves from `#120b0d` to a redder `#180a0e`. The old value was 4.6 CIEDE2000 from Datacenter's
  graphite and 3.6 from Rebar's steel. It stays darker and less purple than RMH Capital's wine `#2b111b` (8.5), which
  this site must not copy. The panel moves to `#2a1b21`, so it still reads as raised on the new lacquer.
- **Gilt is a line, never type or a fill.** Deeplink owns gilt as title type, frames and ornament, and Capital sets
  gold type on wine. So Cars keeps gilt for the pinstripe, keylines, underlines, the route line and the focus ring
  only. Kickers are muted ivory, and links are ivory with a gilt underline.
- **Apps.** DM Sans leaves the apps, because it is the main site's face. App controls are Lora 500 at 15-16px, labels
  are Marcellus SC, figures are DM Mono.
- **Released faces stay vendored.** Besley goes to Rebar and Atkinson Hyperlegible to Datacenter. Chunk A deletes
  their Cars font entries but not their vendor folders.

## 1. Diagnosis

The Royal Mews has the strongest brand of the touched ventures, and today only the bar shows it. Every page shares the
coach-black bar with the gilt hairline, the crown, the Marcellus SC wordmark, the gilt RIDE block and the livery-board
footer. Inside, each page is its own site:

| Page | Ground today | Display face | Material | Reads as |
| --- | --- | --- | --- | --- |
| Index | purple-black `#0f0c14`, brick photo, claret board | Cormorant | lamp-lit mews wall, coach doors | the Royal Mews (on brand) |
| Models | pale blue `#e6edf3`, blue `#1c4fd1` | Pathway Extreme | drafting sheet | an engineering supplier |
| Model x7 | full-bleed livery: red `#b3201d`, wine, black, green, ivory, ochre `#d9a93a`, slate | Abril Fatface | circus poster | seven unrelated poster sites |
| Fares | graphite `#202124`, white receipt | Cutive Mono | taximeter, thermal paper | a fintech app |
| Heritage | parchment `#e8dcc0`, rust `#8a2f14` | Besley | road map | a history society |
| Ownership | racing green `#123326`, orange `#ff8a3d` | Bevan | licence booklet | a DVLA form |
| Safety | motorway blue `#0b3d91`, sign yellow `#ffd200` | Atkinson Hyperlegible | gantry signs | a highways agency |
| Rideshare | night tarmac `#0c1117`, line yellow `#f2c230` | Saira Extra Condensed | painted road | a taxi app |
| Ride app | slate `#16212b`, hail amber `#ffc533` | DM Sans / DM Mono | night map | a generic ride app |
| Drive app | black `#060908`, phosphor `#6dffb0` | B612 Mono | cockpit | a terminal |

What the sheets show:

- **Worst offenders.**
  - The model pages (`c1/_sheet-1280.png`, second row): seven full-bleed fat-face posters in red, green, ochre and
    ivory, each a different site and none of them a coach-house.
  - Safety (`c4/s-sheet-1280.png`): a blue highways page with a yellow kicker.
  - The Drive app (`c4/m-drive-1280.png`): green phosphor on black.
  - Models (`c4/s-sheet-1280.png`): a pale-blue drawing office in an electric blue.
- **Next.** Rideshare's condensed yellow road paint (`c3/r2/rs-0.png`) and Fares' graphite and white
  (`c1/t-fares.png`) read as a startup. Ownership's form is close to the brand in spirit (a numbered licence form with
  an APPROVED stamp) but sits on racing green with orange.
- **Already on brand.** The Index (claret board, brick, gilt, arched coach doors, Lora italic epithets) and the chrome.
  The pre-redesign site (`c2/pre-sheet-1280.png`) was one coherent look: coach lacquer, claret, gilt and ivory, with
  Marcellus SC and an italic serif. It failed only because every page was the same framed hero with acanthus friezes.
  The palette and faces were good; the template was the fault. This scheme brings the palette back and leaves the
  template out.
- **Pictures.** Three recipes are in use:
  - `door-*.webp`: livery-ramp duotones with glow, vignette and grain;
  - `ride-*.webp`: inverted, slate to hail amber;
  - `ancestor-*.jpg`: JPEGs toned in CSS with `mix-blend-mode`, red multiply on RMH-X.

  They need one recipe, and the JPEGs should be WebP.

## 2. The site scheme: "the Royal Mews in lacquer and gilt"

Every page is a room or a document of one royal coach-house. The rooms are coach lacquer, near-black with claret, lined
in gilt. The documents (the drawing sheet, the tariff receipt, the road book, the licence) are buff paper with a gilt
keyline edge. The seven liveries appear as painted coach panels, never as page grounds. The type is Marcellus for the
house voice and Lora for reading.

### 2.1 Grounds and inks (three grounds plus the livery panels)

| Token | Hex | Use |
| --- | --- | --- |
| `--c-lacquer` | `#180a0e` | the ground of every page and both apps |
| `--chrome-bg` | `#0b0809` | bar, menu, footer (kept), always with the gilt hairline |
| `--c-claret` | `#3a0d16` | boards and panels on lacquer: the index board, the fare meter body, the gantry sign plates, the app sheets' header, the footer's livery strip |
| `--c-panel` | `#2a1b21` | quiet raised surfaces: app sheets, form fields on lacquer, table rows |
| `--c-buff` | `#ebdfc4` | document paper: models sheet, tariff receipt, heritage road book, ownership licence form. Always an object with a gilt keyline, never edge to edge |

Inks and their ratios:

| Pair | Ratio |
| --- | --- |
| ivory `#f2ead6` on lacquer / bar / claret / panel | 16.09 / 16.64 / 14.02 / 13.71 |
| muted `#c2b39a` on lacquer / claret / panel | 9.38 / 8.17 / 7.99 |
| gilt `#d4af5a` on lacquer / bar / claret / panel (lines only: pinstripe, keyline, underline, route, focus ring; never type) | 9.26 / 9.57 / 8.07 / 7.89 |
| control edge `#7a6a58` on lacquer | 3.70 |
| ivory on claret-filled button `#6e1424` (the site CTA) | 9.79 |
| paper ink `#2a1a14` on buff | 12.64 |
| paper muted `#65543f` on buff | 5.49 |
| claret `#7a1626` on buff (links, stamps, accent text on paper) | 8.06 |
| gilt keyline `#8a6a28` on buff (edges, control boundaries on paper) | 3.81 |
| ok `#7fe0a6` / alert `#ff8d8d` on lacquer (apps only, always with glyph and word) | 12.05 / 8.68 |

**Livery panels.** The seven model colours are the index door paints (`pages/index.css` `--door-paint`), which become
the one livery table for the whole site, in `lib/rideshare/livery.ts` or as `--livery-<model>` in `rmh-cars.css`:

| Model | Paint | Ivory on it | Gilt line on it |
| --- | --- | --- | --- |
| x | `#5c1714` | 11.03 | 6.35 |
| comfort | `#3d1020` | 13.54 | 7.79 |
| black | `#161310` | 15.44 | 8.88 |
| green | `#123a28` | 10.54 | 6.07 |
| xl | `#17305a` | 10.90 | 6.27 |
| bike | `#705412` | 5.91 | 3.40, lines only, labels in ivory |
| heli | `#26384a` | 10.03 | 5.77 |

A livery panel is a coach door or body panel: paint, a double gilt pinstripe inset 8px, text in ivory. It is used for
the index doors, the model page's plate, the models sheet's selected row marker, the rideshare bay's car roof, the
heritage chapter marker and the app class chip. The livery is never a page ground.

### 2.2 Accents

- **Gilt** `#d4af5a` (and `#8a6a28` on buff) is the line colour of the house: hairlines, keylines, pinstripes, the
  focus ring on dark, link underlines, the active nav underline, the route line in the apps, the lit segments' bezel.
  It is not a big fill. The RIDE button in the bar changes from a solid gilt block to a claret block with a gilt
  keyline and ivory text (9.79:1). This keeps Cars apart from Datacenter's amber fills and from Deeplink's gilt
  surfaces.
- **Claret** `#6e1424` (fills) / `#7a1626` (text on paper) is the action colour: the site CTA, the APPROVED and PAID
  stamps, selected chips, the meter's MINIMUM APPLIED flag.

The safety-sign blue, sign yellow, line yellow, hail amber, phosphor green, racing green, orange and electric blue go.
State is never colour alone: the apps' ok and alert always come with a glyph and a word, as now.

### 2.3 Type (two families and one mono)

- **Marcellus** (with its small-caps cut **Marcellus SC**, one design, vendored, preloaded) is the house display
  face. It sets the wordmark, every H1 and H2, kickers in SC, the model names, the road-book chapter heads, the
  licence form title, the gantry sign legends, the rideshare bay names, and the app titles. Sizes vary by page; the
  family never does. The H1 recipe is Marcellus SC `clamp(44px, 8vw, 128px)` / 0.95 with tracking 0.02em; a page
  may use Marcellus (upper and lower case) instead for a sentence title.
- **Lora** (variable, roman and italic, vendored, preloaded) for all reading text, the italic epithets ("The hackney",
  "The state landau"), captions, the receipt's prose lines and the letter-like copy on Ownership.
- **DM Mono** (site mono) for the meter readouts, tariff figures, dimensions on the drawing sheet, form field
  numbers, road-book distances, the apps' fares, ETAs and earnings.
- **Apps:** no exception face. Controls and small UI text are Lora 500 at 15-16px (13px floor for meta), headings,
  class names and labels are Marcellus SC, and figures are DM Mono, so the apps read as the Mews. DM Sans is the main
  site's face and does not appear on a Cars route.
- **Kept:** Marcellus, Marcellus SC, Lora, DM Mono.
- **Dropped from the site (nine families):** Cormorant, Pathway Extreme, Abril Fatface, Cutive Mono, Besley, Bevan,
  Atkinson Hyperlegible, Saira Extra Condensed, B612 Mono. `faces.md` Cars rows become "site faces: Marcellus (+SC) /
  Lora / DM Mono". Besley now belongs to Rebar and Atkinson Hyperlegible to Datacenter (programme v2). This also releases Cutive Mono, which `faces.md` reserved for Cars fares.
- Arabic: Noto Naskh Arabic as now, no letterspacing under `[lang=ar]`.

### 2.4 Chrome (identical on every page and in the apps)

- **Bar.** As built, `#0b0809` with the 1px gilt hairline, crown, Marcellus SC wordmark, nav, active underline with
  `aria-current`. RIDE becomes claret with a gilt keyline; DRIVE stays outlined in gilt. 44px targets. In the apps the
  same bar is used, without a separate app header.
- **Menu.** The coach-door overlay as built (240ms two-leaf door, still path a cut). Each link shows its page's
  figure glyph in gilt line.
- **Footer.** The livery board as built, on `#0b0809`: the seven names with Lora italic epithets, tariff line,
  disclosure, back link. The apps keep the footer below the fold of the page frame, as now.
- **Page head.** Marcellus SC kicker 13px +0.12em in muted `#c2b39a` (9.38) under a 1px gilt hairline, then the H1 in ivory (or paper ink on a buff document), then
  the Lora lede in muted. Same on every editorial page. Today each page has its own kicker colour (yellow on safety and
  rideshare, rust on heritage, blue on models).
- **CTA.** One button recipe site-wide: claret fill, 1px gilt keyline, ivory Marcellus SC 14px, 2px radius (the existing
  `--c-radius`). The secondary is a gilt outline with ivory text. Delete each page's own button colours.
- **Focus.** `outline: 2px solid` gilt `#d4af5a` on dark, claret `#7a1626` on buff, offset 3px, one rule in
  `rmh-cars.css`. Delete the per-page `.rmhc-pg` focus overrides at line 740.
- **404 / error.** The shut coach door as built.

### 2.5 Material

**Coach lacquer, lined in gilt, and buff paper.** Lacquer is flat deep colour, with one sheen allowed: a 1px inner top
highlight `inset 0 1px 0 #ffffff14` on claret boards and livery panels, as on a varnished panel. There are no glossy
gradients, no glass and no 3D bevels. Gilt is always a line (1px, or the double pinstripe 1px + 3px gap + 1px). Buff
paper documents carry a 1px `#8a6a28` keyline 6px inside the edge, and sit on lacquer with 32-48px of margin at 1280
and 12px at 390. Radius is 2px on controls and 0 on boards and paper. The brick wall photograph stays on the Index
only, as the mews wall.

### 2.6 Ornament and marks

- **The crown** (existing glyph) is the only emblem: bar, footer, 404, the licence form's seal, the receipt header.
- **The double gilt pinstripe** frames boards and livery panels. It replaces `FrameOrnament`, `AcanthusFrieze` and
  the corner flourishes, which stay deleted.
- **The gilt hairline** above every section head.
- **The arch**: the coach-door arch (`index.css` door shape) is the mount shape for photographs (2.7).
- No other ornament: no wheels in backgrounds, no friezes, no stock icons. Pictograms on the safety signs and the
  road markings on rideshare are information and stay.

### 2.7 Image treatment (one recipe)

Every found picture on the site is a 19th- or early 20th-century vehicle, drawing or print (Met, LoC, Commons), plus
the brick wall texture. One recipe for all, baked into WebP files by one script
(`scripts/gen-rmh-cars-pictures.mjs`, replacing `gen-rmh-cars-door-plates.mjs` and `gen-rmh-cars-ride-cards.mjs`):

1. Crop to the subject.
2. Greyscale with levels stretched 2-98%.
3. Map through a three-stop albumen ramp: `#1a0f0a` (shadow), `#7a5a3c` (mid), `#ebdfc4` (highlight, the buff).
4. No grain, no vignette, no glow baked in. The Index's lantern stays a live CSS light mask over the uniform picture.
5. WebP, two widths through `pnpm images:variants`.
6. Shown in an arched-top mount: a gilt 1px keyline following the coach-door arch, with the Lora italic caption plate
   beneath ("Brewster & Co., Landau #923, design drawing").

This replaces:

- the livery ramps of `door-*.webp` (the door's livery is now the painted panel around the picture, not a tint in it);
- the inverted amber `ride-*.webp` (the app class cards use the same albumen picture at 360x216 on panel);
- the CSS blends on the model pages (`model.css`, the red multiply on RMH-X);
- `ancestor-*.jpg` and `brick-wall.jpg`, which become `.webp`. The brick wall keeps its CSS darkening on the Index only,
  as the wall is a texture, not a picture.

The CREDITS "Changes" column is rewritten to name the one recipe and script.

Information graphics are drawn in SVG in ivory, gilt, claret, muted and the livery paints: the drawing sheet, the
meter, the road line, the form, the signs, the bays, the map route. The OSM map tiles in the apps get the scheme
through a MapLibre raster paint (`raster-saturation -0.85`, `raster-brightness-max 0.55`, `raster-hue-rotate` toward
warm). This is a style property, not a re-hosted tile.

### 2.8 Motion signature

Two curves, three durations and one signature: **the coach door**. The tokens are in `rmh-cars.css` (and, for script,
`lib/rmh-cars/motion.ts`), and every transition and animation on the site goes through them:

- `--c-ease`, `cubic-bezier(0.25, 0.74, 0.22, 0.99)`: every reveal and settle (the fare unroll, the showroom rows, the
  rank pull-forward, the odometer, the route draw, the fare roll).
- `--c-door`, `cubic-bezier(0.7, 0, 0.4, 1)`: every door leaf and wipe (the arrival, the page wipe, the menu, the index
  doors' swing, the ownership stamps).
- `--c-t-hover` 180ms (every hover and state change), `--c-t-door` 240ms (a coach door), `--c-t-reveal` 520ms (a
  reveal, or a leaf the reader watches swing, such as the index doors).

How a page moves:

- **Arrives.** On a direct load, or on entering the site from elsewhere, two chrome-black leaves with gilt edges stand
  shut at first paint, hold 80ms and part from the centre on `--c-door` over 240ms. They scale on the compositor, and
  their resting state is open, so a visit without script is never covered.
- **Becomes the next view.** On a navigation inside the site the same leaves close over the page and open on the next
  (240ms on `--c-door`, closed for the middle tenth).
- **Answers the pointer.** On the index the pointer is a lantern: the door it lights swings open (520ms on `--c-door`).
  Links draw their gilt underline and the actions fill in 180ms on `--c-ease`.
- **Changes with scroll.** The index wall sticks and the doors travel sideways, 1px for 1px of scroll, easing toward the
  scroll position with a 120ms time constant; the safety gantry, the heritage road and the showroom rows follow scroll
  too. Elsewhere interaction drives the turntable, the meter roll, the licence stamp and the app route.

**Measured, and still under Still (2026-12-09).** The values come from three live references, recorded in
`components/rmh-cars/REFERENCES.md`: the door's 240ms sits one beat under Coachman's 250-300ms menu and page
transitions, `--c-ease` is Pyzhevsky's reveal curve and `--c-door` its wipe curve, both as measured, and the 180ms
hover is the short end of Celebrity Hotels' 180-300ms. The still path follows the Globe motion setting Still
(`html[data-jelly-motion='still']`) as well as the OS preference (`components/rmh-cars/motion/still.ts`): no arrival,
no wipe, no sticky wall, no lantern, no gantry camera, no road, no roll, no stamp, no route draw, and the turntable
stands.

**Frame cost** (Chromium at 1280 by 800, dev build, 2026-12-09). At rest every Cars page runs 0 frame callbacks a second,
the index included, at the top, mid-travel and past the wall. The index wall uses no animation library: a passive
scroll listener asks for one frame, and the loop ends as soon as the doors are within half a pixel of the scroll
position, and while the wall is off screen or the tab hidden nothing is asked for. While scrolling, a frame's callback
takes 0.1ms at the median and 0.6ms at the 95th percentile, and style recalculation came to 0.09s over 1.8s of steady
scrolling. The lantern writes its two variables only on the two layers that read them, and reads before it writes: a
pointer frame costs 0.1ms at the median and 0.3ms at the 95th percentile, with 0.09s of style recalculation over 2.3s
of continuous movement (it was 12.7ms a frame and 1.77s while the variables sat on the wall). The arrival and the page
wipe are transform-only, 320ms and 240ms, once each.

### 2.9 What a page may vary

- Its layout grammar.
- Its metaphor and figure types.
- Whether its main object is a lacquer board or a buff document.
- Which livery panel leads.

These are enough at thumbnail size, in greyscale:

| Page | Grammar | Main object | Leads with |
| --- | --- | --- | --- |
| Index | horizontal mews wall | arched coach doors on brick, claret board | all seven liveries in turn |
| Models | drafting sheet catalogue | buff drawing sheet, turntable on lacquer | the selected model's panel |
| Model x7 | split: plate and picture | livery panel (the coach-builder's plate) beside the arched picture | its own livery |
| Fares | meter and receipt | claret meter with seven-segment digits, buff receipt strip | none |
| Heritage | one vertical road line | buff road book on lacquer | chapter markers in each livery |
| Ownership | tabbed booklet | buff licence form with claret stamp | none |
| Safety | gantry approach | claret sign plates over lacquer road | none |
| Rideshare | cab rank from above at night | seven bays on lacquer tarmac, cars with livery roofs | all seven |
| Ride app | map and sheet | warm-dark map, panel sheet | the chosen class |
| Drive app | instrument panel | panel gauges, earnings readout | none |

A page may not vary the ground, inks, accents, faces, chrome, head recipe, CTA, focus ring, paper recipe or picture
recipe.

### 2.10 Cross-site guard

- **Datacenter** (graphite `#101214`, amber fills, Anybody): Cars is red lacquer `#180a0e` (CIEDE2000 8.2 from
  graphite) with claret, its gilt is a line and never a fill, and its faces are Marcellus and Lora.
- **Rebar** (`schemes/rebar.md`: tempered violet-black steel `#161220`, a lilac-white card with a hard edge, violet,
  Besley, a Clarendon; 7.4 from Cars' lacquer):
  Cars has claret and gilt where Rebar has violet and candle. Cars' paper is warm buff with a gilt keyline where Rebar's
  is a cool card. Cars' pictures are albumen in arched mounts where Rebar's are cool silver with hard edges.
- **Deeplink** (lapis and gilt, restoring its old look): gilt is shared as a hue. Cars uses it only as a line on
  red-black and never on blue, and Deeplink's grounds are lapis. Ask the Deeplink scheme not to use claret.
- **Research** (vellum `#f3ebdb`, walnut, wax red, gilt hairline): the buff `#ebdfc4` is 1.12:1 from vellum, so the two
  papers alone are close. They separate by context: Cars' paper is always a keylined object on lacquer and never a
  page ground, its red is claret, not wax vermilion, and it has no walnut.
- **RMH Capital** (excluded, not ours to change, never to be copied: gold Bodoni type on wine `#2b111b`): Cars sets no
  gold type, its ground is darker and redder (8.5 apart), its display is a glyphic roman, not a Didone.
- **Fashion** (rose paper, rose `#9e2450`): Fashion's rose is a pink on paper, Cars' claret a deep red fill on lacquer
  (11.5 apart), and Fashion has no gilt.
- **Status / Elections**: not near.

## 3. Per-page deltas

Common to every editorial page:

- In `rmh-cars.css`, the `.rmhc-pg[data-pg=…]` groups (lines 749-979) collapse to one site group, plus
  `--pg-paper*` for pages with a document, plus `[data-model]` setting only `--livery`.
- Each `pages/<page>.css` loses its `--xx-display` / `--xx-font` / `--xx-mono` variables, its own kicker and button
  colours, and any hex outside the token table.
- Each `head()` loses its font sheet link and preload. For the `$page` record, remove the `fontsCss` per slug in
  `app/routes/rmh-cars/$page.tsx`.

Content, data, URLs, i18n keys, the turntable, `FareEstimator`, the road line, the licence form, the gantry scene,
the rank, both app flows and their tests do not change. Strings that named a removed colour get new keys.

| Page / files | Change | Keep |
| --- | --- | --- |
| **Chrome** `rmh-cars.css` (lines 1-720), `Layout.tsx`, `shared.tsx`, `StatusPage.tsx`, `ornament.tsx` | Declare the token table once. RIDE becomes claret with a gilt keyline. One CTA recipe `.rmhc-cta` and its secondary. One focus rule. One head recipe `.rmhc-head` (kicker, H1, lede). Menu links get gilt-line glyphs. `ornament.tsx` keeps only the crown and the pinstripe. | Bar, hairline, door wipe, livery footer, 404 door, skip link |
| **Index** `/rmh-cars` (`HomePage.tsx`, `pages/index.css`) | Ground `#0f0c14` purple-black becomes lacquer `#180a0e`. Cormorant goes: "RMH CARS" on the board is Marcellus SC, door names Marcellus, epithets Lora italic. The yellow "Request a ride" block (`--pg-accent #f6c667`) becomes the claret CTA. `--mh-paint #e9c773` gilt numerals stay gilt. `door-*.webp` re-baked to albumen, so the door's livery comes from `--door-paint` on the panel around it. `brick-wall.jpg` becomes `.webp`. | Mews wall, lantern, arched doors, horizontal scroll and its still path, board copy |
| **Models** `/rmh-cars/models` (`ShowroomPage.tsx`, `Plan.tsx`, `Elevation.tsx`, `Turntable.tsx`, `pages/models.css`) | The pale-blue page `#e6edf3` goes. The page is lacquer, and the drawing sheet is one buff document with the gilt keyline: zone letters, title block and grid in `#8a6a28` at 40%, silhouettes and dimension lines in paper ink, length bars in claret. Pathway Extreme goes: "The Showroom" is Marcellus SC; row names, title block and the turntable chips are Marcellus SC 14px; dimensions DM Mono. The electric-blue selected chip `#1c4fd1` becomes the claret fill; the selected row gets its livery panel swatch beside the name. The turntable stage sits on lacquer below the sheet. | Sheet furniture, seven rows to scale, overlay at one scale, turntable picker and GSAP Flip, title block content |
| **Model x7** `/rmh-cars/models/$model` (`ModelPage.tsx`, `pages/model.css`, `rmh-cars.css` lines 780-833) | The full-bleed livery ground goes. The page is lacquer; the left field is a livery panel (paint from the table, double gilt pinstripe, 1px top sheen) with "RMH X" in Marcellus SC ivory at `clamp(72px, 12vw, 176px)` instead of Abril Fatface, the epithet in Lora italic and the engraved plate (`rmhc-caption` table) as a gilt-keyline box in claret. The right field is the ancestor picture, albumen, in the arched mount on lacquer, without blend modes. XL's ivory page and bike's ochre page become their navy `#17305a` and ochre `#705412` panels. On bike, gilt is lines only and labels are ivory (5.91:1). The two buttons become the site CTA and secondary. | Split grammar, plate content, caption table and its tests, pictures and captions, prev/next |
| **Fares** `/rmh-cars/fares` (`FaresPage.tsx`, `pages/fares.css`) | Graphite `#202124` becomes lacquer. The meter body is claret with a gilt bezel line, and the drawn seven-segment digits stay with lit segments in ivory and unlit at 8% ivory. Cutive Mono goes: the tariff header "RMH Cars hire tariff" is Marcellus SC, figures and the receipt lines are DM Mono. The receipt strip is buff paper with the gilt keyline down both long edges, perforated end kept, with the crown in its header. `--pg-stamp #b3261e` becomes claret `#7a1626` with the word. Sliders and class chips use the control edge and the claret selected fill. | `FareEstimator` and its DOM contract, the meter, receipt structure, MINIMUM APPLIED flag (word plus mark) |
| **Heritage** `/rmh-cars/heritage` (`HeritagePage.tsx`, `pages/heritage.css`) | The parchment page ground `#e8dcc0` becomes lacquer with the road book as a long buff document centred on it (48px of lacquer each side at 1280, 12px at 390). Besley goes: chapter heads are Marcellus, dates DM Mono, text Lora. Rust `#8a2f14` becomes claret on paper. Each chapter's stone/marker (`.hr-stone[data-model]`) takes its livery paint. Pictures follow the albumen recipe in arched mounts. | The single road line and its scroll draw, chapters, lexicon and `CoachHouseHalls` text, dates |
| **Ownership** `/rmh-cars/ownership` (`OwnershipPage.tsx`, `pages/ownership.css`) | Racing green `#123326` and orange `#ff8a3d` go. The page is lacquer, and the licence form is the buff document it already is (`--pg-paper`), now with the gilt keyline and the crown as its seal. Bevan goes: "What we ask about your car" and "Licence to work a coach" are Marcellus SC; field numbers DM Mono. The APPROVED stamp becomes claret `#7a1626` (word plus stamp shape). Tabs use the claret selected fill and gilt underline. | Tabbed booklet, numbered fields, stamp interaction and its feature-detected filter, every string |
| **Safety** `/rmh-cars/safety` (`SafetyPage.tsx`, `pages/safety.css`) | Motorway blue `#0b3d91` and sign yellow `#ffd200` go. The road at night is lacquer with ivory lane paint at 70%. The gantry sign plates are claret with a double gilt pinstripe border, legends in Marcellus SC ivory, body in Lora (16px floor). The step number badge is a gilt-keyline square with a DM Mono numeral. Arrows stay as drawn pictograms in ivory. Atkinson Hyperlegible goes (Marcellus SC at sign sizes and Lora at 16px+ pass the 4.5:1 floor at 14.02:1 on claret). The red `--pg-red #e0262d` becomes claret plus the word. | Gantry approach, pin and scroll, five steps, sign copy, reduced-motion stacked layout |
| **Rideshare** `/rmh-cars/rideshare` (`RidesharePage.tsx`, `pages/rideshare.css`) | Tarmac `#0c1117` becomes lacquer tarmac `#180a0e` with kerbs in `--c-panel`. The bay markings are ivory paint at 85%, and line yellow `#f2c230` goes. Saira Extra Condensed goes: "The hire coach" is Marcellus SC, bay names Marcellus SC stretched with `transform: scaleY(1.6)` as road lettering, and live fares (`fareBreakdown`) DM Mono. Each car drawn top-down gets its livery on the roof. The selected bay's frame is a gilt double line, not a yellow box. "Request a ride" and "Drive with us" use the site CTA. | The rank, seven bays, live fares, pull-forward and sample trips, how-it-runs columns, driver section |
| **Ride app** `/rmh-cars/ride` (`RidePage.tsx`, `components/rideshare/*`, `pages/ride.css`) | `--pg-bg #16212b` slate becomes lacquer, the sheet `--pg-panel` becomes `#2a1b21`, hail amber `#ffc533` (route, accent, `--site-accent-hover #ffd35c`) becomes gilt for the route line (4px gilt, 2px ivory casing) and claret for the primary button. Map tiles get the raster paint (2.7). "Request a ride" and the class name are Marcellus SC; the fare is DM Mono at its current size; DM Sans stays for controls. `ride-*.webp` re-baked to albumen. Status steps keep their glyphs. | The whole flow (request, match, chat, trip, tip, rate, history), MapLibre, sign-in notice, tests |
| **Drive app** `/rmh-cars/drive` (`DrivePage.tsx`, `pages/drive.css`) | Black `#060908` and phosphor `#6dffb0` go. The ground is lacquer, gauges and toggles on `--c-panel` with gilt keylines. The take-home odometer digits are ivory DM Mono 700 in claret windows (in place of B612 Mono). ONLINE / ON TRIP / LINK OK keep their glyphs, with ok `#7fe0a6` used only for the glyph dot and the word in ivory. Alerts use `#ff8d8d` plus glyph plus word. The duty switch uses the claret on-state with a gilt thumb. "Drive with RMH" is Marcellus SC. | Every handler, requests list, accept, location share, earnings, payout, tests |
| **404 / error** `StatusPage.tsx` | Lacquer ground, door unchanged. | Copy, retry |

Docs: the repo copy of `designs/cars.md` gets a section "Site scheme (owner, 2026-12-07)" that supersedes section 2's
"thread is chrome only", the per-page palettes and faces in 5.x and the contact-sheet test in 6. `faces.md` Cars rows
change as in 2.3.

## 4. Implementation chunks

**Chunk A: tokens, chrome, pictures and the editorial pages (Index, Models, Model x7, Fares, Heritage, Ownership,
Safety, Rideshare).**

- `components/rmh-cars/rmh-cars.css` (token table, collapse the `.rmhc-pg` groups, CTA, focus, head, livery table),
  `ornament.tsx`, `shared.tsx`, `Layout.tsx`.
- `pages/{index,models,model,fares,heritage,ownership,safety,rideshare}.css` and their components: `HomePage.tsx`,
  `ShowroomPage.tsx`, `Plan.tsx`, `Elevation.tsx`, `ModelPage.tsx`, `FaresPage.tsx`, `HeritagePage.tsx`,
  `OwnershipPage.tsx`, `SafetyPage.tsx`, `RidesharePage.tsx`.
- Routes: `app/routes/rmh-cars/index.tsx`, `models/index.tsx`, `models/$model.tsx`, `$page.tsx` lose per-page font
  links. `app/routes/rmh-cars.tsx` keeps `rmh-cars.css` (Marcellus, Marcellus SC, Lora) and its two preloads.
- Pictures: a new `scripts/gen-rmh-cars-pictures.mjs` (albumen ramp) replaces `gen-rmh-cars-door-plates.mjs` and
  `gen-rmh-cars-ride-cards.mjs`. Re-bake `door-*.webp` and `ride-*.webp`, convert `ancestor-*.jpg` and
  `brick-wall.jpg` to `.webp` (update the imports and `pnpm images:variants`), rewrite the CREDITS "Changes" column.
  Remove the CSS blend and filter tinting from `model.css` and `heritage.css`.
- Fonts: in `scripts/gen-self-hosted-fonts.ts`, delete the entries `rmh-cars-index`, `-models`, `-model`, `-fares`,
  `-heritage`, `-ownership`, `-safety` and `-rideshare` (lines 275-313). Remove those `app/fonts/rmh-cars-*.css` files
  and the vendor folders `@fontsource-variable/cormorant`, `@fontsource-variable/pathway-extreme`,
  `@fontsource/abril-fatface`, `@fontsource/cutive-mono`, `@fontsource/bevan` and `@fontsource/saira-extra-condensed`,
  each after `git grep` confirms no other venture uses it. Keep `@fontsource-variable/besley` (Rebar) and
  `@fontsource/atkinson-hyperlegible` (Datacenter). Cormorant was listed as "already vendored" in `faces.md`, so check other users first. Add
  `@fontsource/dm-mono` 400 to `rmh-cars.css` if the site mono is not already global on these routes.
- Tests: the palette-pair unit test moves to the token and livery tables. `ModelPage` caption and `FareEstimator` DOM
  tests stay green.

**Chunk B: the two apps (Ride, Drive).**

- `pages/ride.css`, `pages/drive.css`, `RidePage.tsx`, `DrivePage.tsx`, the MapLibre style in
  `components/rideshare/RideMap*` (raster paint, gilt route layer), `rmh-cars.css` `[data-pg=ride|drive]` groups
  replaced by the site tokens with `--site-*` mapped to them.
- Fonts: delete the `rmh-cars-drive` entry and `app/fonts/rmh-cars-drive.css`, and the vendor folder
  `@fontsource/b612-mono` if unused elsewhere. Reduce `rmh-cars-ride.css` to DM Mono (DM Sans leaves the apps) or fold it into
  `rmh-cars.css`, and link the result from the drive route too.
- Run the rider and driver flows by hand against the local database (request, claim, chat, end, tip, rate, report,
  block) and keep `components/rmh-cars/__tests__` and `lib/rideshare/__tests__` green.
- `pnpm i18n:extract`. Contact sheets at 1280, 390 and RTL. The thumbnail test is now that all ten pages and both
  apps read as one coach-house and no two pages share a grammar or a main object.

## 5. References (SR1) and what shipped

References found with the Awwwards MCP on 2026-12-08 (`search_sites`, `get_site_details`). They gave ideas and measurements
only; no code or asset was taken.

| Reference | What was taken |
| --- | --- |
| Coachman Luxury Transport (awwwards.com/sites/coachman-luxury-transport) | A transport service that presents itself as a coach house: restrained dark ground, the fleet as the content, one calm accent. Confirmed that the fleet pictures, not effects, carry the page. |
| Celebrity Hotels (awwwards.com/sites/celebrity-hotels) | Typography-led editorial layout with a single serif voice over photographs; the head recipe (kicker, large title, lede) and the generous margin around documents. |
| Pyzhevsky (awwwards.com/sites/pyzhevsky) | Luxury restraint: thin keylines and gilt-like rules as the only decoration, framed photographs. Taken for the keyline-on-paper recipe and the arched albumen mount. |
| Rivian Automotive (awwwards.com/sites/rivian-automotive) | The app side: one calm instrument surface for a vehicle service, state shown with shape and word. Taken for the Drive signal room. |

Also read: the galleries and shelves in `docs/design-sources.md`; the photographs are Library of Congress and Met items
(rows in `public/images/rmh-cars/CREDITS.md`).

Shipped as two commits on `pi/cars-scheme-1`: chunk A (tokens, chrome, albumen pictures, the eight editorial pages and the
index) and chunk B (the Ride and Drive apps, the map style, the font and vendor clean-up, the palette test). Vendored
faces no page uses any more (B612 Mono, Abril Fatface, Cutive Mono, Bevan, Saira Extra Condensed) were removed; Besley and
Atkinson Hyperlegible stay. DM Mono 400 and 500 join the Cars font sheet for figures and app readouts.
