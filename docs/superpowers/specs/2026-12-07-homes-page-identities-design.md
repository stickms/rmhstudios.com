<!-- Spec of record for the RMHHomes redesign. Built in chunks; see "Build record" at the end. Grounds, faces, accents and chrome were superseded by one site scheme: see 2026-12-07-homes-site-scheme.md. -->

# RMHHomes: design document (2026-12-07)

Route `/homes`. Six page templates plus the 404/error page. This is the design record (SR1) for the redesign; chunk 1 (index, listing, compare, rent split) is built, submit and manage keep a working frame until chunk 2.
Sibling docs read for face and palette collisions: `rebar.md`, `datacenter.md`, `cars.md`, `fashion.md`, `ladder.md`, `research.md`.

## 0. What exists now, and what repeats

| URL | Route file | Components | Notes |
| --- | --- | --- | --- |
| `/homes` | `app/routes/_site/homes/index.tsx` (395 lines) | `LocationSearch`, `FiltersBar`, `DistanceFilter`, `ListingGrid`, `ListingCard`, `ListingsMap` (MapLibre, OSM raster desaturated), `WatchButton`, `AffordabilityPanel` | Filters mirror to the URL (`lib/homes/query.ts`); All/Rent/Buy tabs; "Map + list view" and "Grid view"; below 1024px one column that switches list/map; paging; empty state |
| `/homes/listing/$id` | `listing.$id.tsx` (loader gives meta only, so unfurls work) | `ListingDetailView` (517), `ListingGallery`, `PriceHistory`, `FavoriteButton`, `FavoriteNote`, `WatchButton`, `RentSplitPanel`, `RoommateMatch` (741), report, status, AI-image disclaimer, owner actions | `status` ACTIVE/RENTED/SOLD/REMOVED; `removedByModerator`; `reducedByCents`; 404 shows "This listing is no longer available." |
| `/homes/compare` | `compare.tsx` | `CompareTable` (322), `DistanceFilter`, `compare-place.ts`, `compare.contract.ts` | Up to N saved homes (`?ids=`), distance to a place that stays on the device, mi/km, signed-out prompt, empty, error, "not in your saved homes" notice |
| `/homes/submit` (`?edit=<id>`) | `submit.tsx` | `ListingForm` (433), `ImageUploader` (308), alt text per photo, `ai-image.server.ts` | Sign-in gate; edit mode only for the owner; "Save anyway" confirm for undescribed photos |
| `/homes/manage` (`?tab=listings|saved|alerts`) | `manage.tsx` | `SavedShelf`, `WatchManager`, owner listing rows, compare hand-off | Three tab panels behind one sign-in gate |
| `/homes/rent-split` (`?rent=&shared=&rooms=`) | `rent-split.tsx` | `RentSplitPage`, `RentSplitCalculator` (317), `lib/homes/rent-split*.ts` | Rent, shared share, rooms with features, per-room arithmetic shown, cent-exact rounding, share link |
| 404 / error | none of its own; the site's | | |

Public URLs in the sitemap (`urls.txt`): `/homes`, `/homes/rent-split`. Listing pages are in the sitemap when ACTIVE (per the route's own comment). `compare`, `submit`, `manage` are personal or private pages and not in it; they are in scope.

**What repeats now (read from the captures).** Every page is the main site's near-white page with the left-hand section list, the docked globe, a "Who to follow" column and the cookie bar. Inside, the same `PageLayout` title in DM Sans 28px, the same grey rounded ghost button for every action, the same boxy inputs, the same hairline tabs. The map is a grey OSM raster with nothing of RMHHomes on it. The rent split reads as a form. The only thing that says "homes" is the word in the title. At thumbnail size the six pages are one page, and none says "housing".

## 1. Site decision and brand thread

### 1.1 Its own site, outside `_site` (decision and why)

RMHHomes becomes its own site: a top-level layout route `app/routes/homes.tsx` (a sibling of `rebar-rutabaga.tsx`) with its pages as children in `app/routes/homes/`, every URL kept (`/homes`, `/homes/listing/$id`, `/homes/compare`, `/homes/submit`, `/homes/manage`, `/homes/rent-split`). Reasons:

1. The index is a map application. A map beside a list is the one page where the left section list and the docked globe cost real width (the current page already calls `<NoMargin />` and still hands the map 430px at 1280). A full-bleed map needs the viewport.
2. Six pages with six grounds (paper, dusk, cool white, signal red, walnut, graph paper) cannot sit inside `SiteShell` without fighting the main site's Day/Night tokens; the scoped palettes are designed as whole-page grounds.
3. It is a marketplace with its own vocabulary (lots, listings, plats). A visitor should know they are on RMHHomes, with a way back to RMH Studios.

What moves with it: `app/routes/_site/homes/*` to `app/routes/homes/*` (same route ids minus `_site`, `createFileRoute('/homes/')` etc.); a `homes.tsx` layout with `head()` defaults, chrome, a `notFoundComponent` and `errorComponent`; `lib/sitemap.ts` entries unchanged (URLs unchanged); the `SECTIONS`/ventures lists that link to `/homes` unchanged; `components/homes/__tests__/homes-layout.test.ts` (it pins the `_site` frame and `NoMargin`) is rewritten to pin the new layout. Sign-in redirects (`callbackURL`) keep working because the paths do not change. "Back to RMH Studios" lives in the chrome (nav left corner and footer).

### 1.2 What stays shared (chrome only)

1. **The mark: a roof and a lot line.** A 24px SVG: a pitched-roof pentagon outline whose floor line extends past both walls as a survey lot line with two small tick marks. `currentColor`, about 300 bytes. It is the nav emblem, the footer rule's end-stop, the favicon-sized glyph in the menu overlay and the 404's subject. On the index, the same pentagon is the map pin (see 3.1), so the mark and the product are one object.
2. **The wordmark.** "RMHHomes" in **Familjen Grotesk** 700 (Fontsource variable, OFL-1.1), 20px, `letter-spacing:-0.02em`, "RMH" in regular 500 and "Homes" in 700. Chosen because no sibling doc uses it and it is not in `app/fonts/`. Chrome only: no page uses it as display.
3. **Chrome palette `.hm-chrome` (graphite and brass porch light).** bg `#17191c`, ink `#f1efe9` (15.32:1), muted `#a8aaa6` (7.52:1), accent brass `#e9b949` (9.65:1 on bg; ink `#17191c` on a brass fill 9.65:1). The nav bar, menu overlay, footer, 404 and error use it. Brass appears only as a chrome accent (the "Post a listing" button and focus ring on dark bars); no page uses brass as its own accent.
4. **Nav.** One 56px bar: mark and wordmark (links to `/homes`), then four plain words at the start side (Browse, Compare, Rent split, Your homes), then `Post a listing` as a solid brass block at the end. At 390px: mark, `Post`, and a `Menu` button; the four words go into the overlay. A 28px "RMH Studios" link with an arrow sits above on desktop only if the user came from the main site; otherwise it is in the footer and overlay. The skip link stays first.
5. **Menu overlay as the site's contact sheet.** Six rows. Each has a 40x28 swatch drawn in that page's own ground with its accent as a dot and its signature as a 3-line glyph (pin, filmstrip frame, bar, sign, tab, room), then the page name in Familjen Grotesk 24px and one muted line ("A map of every home posted by members"). Roving focus, `Esc` closes and returns focus to the button, 48px rows. It uses `components/ui` `Dialog` semantics. A guest sees that each page is a different kind of object.
6. **Footer.** A "land registry stamp" strip in DM Mono 12px on the chrome ground: the house-number format `RMH-HOMES / sheet 1 of 6`, links (Post a listing, Your homes, Rent split, RMH Studios, Privacy, Terms, Report a listing), the OpenStreetMap credit line ("Map data © OpenStreetMap contributors", required because of the ODbL source) and, when the viewer is looking at an AI-image listing, nothing else. Mark on the rule.
7. **Page transition: the lot-line wipe.** On internal navigation a 2px line in the destination page's accent runs across the viewport top to bottom in 260ms (`transform: scaleY`, `cubic-bezier(.2,0,0,1)`), then the destination ground replaces the old one behind it in a 180ms cross-fade. The destination ground comes from `PAGE_BG` in `lib/homes/pages.ts`. Still path: instant cut, no line. It removes itself on `transitionend` and on a 700ms timer.
8. **404 and error (chrome palette).** "No house at this address." The mark's roof sits on the lot line with its right wall missing (the pentagon drawn open); the line is the address `404 Lot Line Road`. Links: Browse homes, Post a listing, home. The listing-specific "This listing is no longer available." (a RENTED/SOLD/REMOVED or unknown id) is the listing template's own state (3.2), not this page. The error page keeps its `reset()` button ("Try again").
9. **Scoped palette mechanism.** Each page root is `<div class="hm-page hm-p-<name>">` and one stylesheet per page defines the whole group:

   ```css
   .hm-p-index { --p-bg:#ebe4d2; --p-ink:#1c2733; --p-muted:#4f5a63; --p-rule:#1c2733; --p-accent:#0b5f73; --p-accent-fg:#ffffff;
                 --p-display:'Sofia Sans Extra Condensed Variable', 'DM Sans', sans-serif; --p-body:var(--font-dm-sans); --p-mono:var(--font-dm-mono); }
   ```

   Components read `--p-*`, never hex, so `no-raw-palette-color` holds (colours live in the CSS groups; the per-instance colours of 3.2 live in one typed data file listed in `PALETTE_BASELINE`). A layout effect on route change sets `html` background from `--p-bg` so overscroll shows the page colour. The cookie bar and toasts keep their own tokens and are tested on all six grounds.
10. **Per-page assets in per-page chunks.** `homes.tsx` loads only the chrome stylesheet and Familjen Grotesk. Each route's `head()` adds its own CSS file and font CSS and preloads the Latin file of its display face. MapLibre, the treemap, the filmstrip and the sign are `React.lazy` or route-chunk. The `_site` entry loses nothing; the `/homes` entry gains only the chrome (about 6 KB CSS, 4 KB JS).

## 2. References (SR1)

Site as a whole:

- [Sanborn Fire Insurance Maps, Library of Congress](https://www.loc.gov/collections/sanborn-maps/): took the idea that a city is drawn lot by lot, every lot numbered, every building filled with a colour code for what it is built of (pink brick, yellow frame, blue stone) and a house-number set small inside the lot. This is the index's colour logic. Left the maps themselves, their lettering and the insurance iconography.
- [NYC ZoLa (zoning and land use map)](https://zola.planning.nyc.gov/) and the Ordnance Survey Landranger sheet: took the information hierarchy of a working map: a thin chrome, a bottom-sheet of facts about the lot under the cursor, a legend that is also the filter. Left their symbols and map data. Look only.
- [Ernst Neufert, Architects' Data](https://en.wikipedia.org/wiki/Ernst_Neufert): took the idea of the dimensioned plan: every figure in the drawing sits on a dimension line with ticks, units in the drawing's own hand. This is the language of the rent split's plan and, in small, of the compare table. Left the drawings.
- [Awwwards real estate / architecture inspiration](https://www.awwwards.com/inspiration_search/real-estate/): looked at what property sites do (full-bleed hero photo, centred search box, three feature cards) to leave those moves out. Nothing taken. The Awwwards MCP was not queried for this document; the references are non-web and gallery looks, and the MCP step (`get_motion_dna` on one strong map site for easing and timing) is left to the build as an optional measurement.

Per template:

- Index. Eduard Imhof, [Cartographic Relief Presentation](https://en.wikipedia.org/wiki/Eduard_Imhof): took the rule that a map's ground is a warm light paper and that quiet colour carries the base while the thematic layer is the strongest thing on the sheet. Left his hill shading. And [Tufte on small multiples](https://www.edwardtufte.com/) for the histogram that doubles as the price filter (a distribution you drag a range across).
- Listing. [Magnum contact sheets](https://www.magnumphotos.com/arts-culture/contact-sheets-magnum/) and 35mm film rebate: took the idea of the whole roll shown at once with frame numbers and edge codes, marked frames, and the editor's grease-pencil. Left the photographs. And Tufte's [sparkline](https://www.edwardtufte.com/) for the price history as a stair profile.
- Compare. [Braun/Dieter Rams product specification sheets](https://www.vitsoe.com/gb/about/good-design) and [Consumer Reports comparison tables](https://www.consumerreports.org/): took the neutral spec sheet where one column is one product, the unit is in the row label and the best value in each row is marked by a symbol. Left the layouts. And the tape-measure bar for relative magnitude inside a cell.
- Submit. [Sign Painters, Faythe Levine and Sam Macon](https://en.wikipedia.org/wiki/Sign_painting) and the American FOR RENT / FOR SALE yard sign: took one thick sans in a single colour on a flat ground, big numerals, a phone number set larger than anything else. Left their lettering. Leave: Typeform-style one-question-per-screen forms and Zillow's listing wizard.
- Manage. The [library card catalogue and steel filing cabinet](https://en.wikipedia.org/wiki/Library_catalog) (Library Bureau): took the stagger of folder tabs, the index card with a typed line and a handwritten note, the drawer that pulls out. Left the Dewey classification and the typefaces.
- Rent split. [Squarified treemaps, Bruls, Huizing and van Wijk (2000)](https://www.win.tue.nl/~vanwijk/stm.pdf) and the engineer's computation pad (green eye-ease paper with a 5mm grid): took the area-proportional layout algorithm (a published method, our own implementation) and the pale green pad as the ground. Left the paper's printed rules and every reference's code. Rebar & Rutabaga's Rooms uses a Prussian-blue cyanotype for a different subject; this page is deliberately not blue.

The self-check: the index was set in the mind's eye beside a Sanborn sheet, the listing beside a Magnum contact sheet, the compare beside a Braun spec sheet, the submit beside a painted yard sign, the manage beside a card-catalogue drawer and the rent split beside a computation pad. No two of the six share a ground, a face or a skeleton.

## 3. Templates

Shared rules for every template (not repeated below): text 4.5:1 and non-text 3:1 at the worst point (text over photographs and over the map sits on a flat scrim or a paper plate measured at its worst pixel); state by glyph or label as well as colour; 44px targets; focus ring `outline: 2px solid var(--p-ink)` (or `var(--p-accent)` where it holds 3:1 on the ground; on Submit the ring is the cream `#fff7ec`); logical CSS properties so Arabic mirrors (the plan, the filmstrip and the tabs mirror with `dir`, numerals stay Latin tabular); every string `t('key', { defaultValue })`, new keys for changed wording, then `pnpm i18n:extract`; `text-wrap: balance` on display, `pretty` on paragraphs; `font-variant-numeric: tabular-nums` on all prices and figures; measure 55-72ch. Body face stays DM Sans and data face DM Mono (site faces) unless stated. Palettes are `.hm-p-*` groups. Every motion has a still path (`motionStill()`), every loop stops when hidden or off screen. Money formats use `lib/homes/format.ts`.

### 3.1 Index `/homes`

**Concept.** The county plat sheet: every listing is a lot on a survey map, coloured by what it is built of, and the sheet is also the search.

**Layout grammar.** Map-first full-bleed application. 100dvh below the 56px chrome bar. The map fills the viewport. A fixed 380px "legend sheet" (paper, 1px ink rule on its end edge) sits at the start edge on desktop and holds, top to bottom: the location search, the All / Rent / Buy strip, the price histogram, the filter controls, then the results as numbered lot rows. A 64px "title block" strip along the bottom edge of the map (like the corner block of a drawing) holds the count, the median price and Watch this search. At 390px the map is the page and the legend sheet is a bottom sheet with three detents (peek 96px showing the count, half, full) built on `components/ui` `Sheet`; the list/map switch of today disappears because the map is always there. "Grid view" stays as a third view in the title block: it replaces the map with a 3-column grid of plan-less lot cards (at 390px, a single column).

**Palette** (`.hm-p-index`, "survey paper"). bg `#ebe4d2`; ink `#1c2733` (11.94:1 on bg); muted `#4f5a63` (5.57:1); accent teal `#0b5f73` (5.71:1 on bg; white on a teal fill 7.24:1). Property-type lot fills (Sanborn code, always paired with a glyph and a letter): Apartment brick `#e9a79a`, House frame `#ecd472`, Condo/Townhouse stone `#a9c4d6`, Room/Other fireproof `#c9c5bd`. Ink `#1c2733` on those fills: 7.54 / 10.25 / 8.33 / 8.80. The legend sheet is `#f5f0e2` with ink 13.4:1 (computed from the same ink).

**Typography.** Display **Sofia Sans Extra Condensed** (Fontsource variable, OFL-1.1; `@fontsource-variable/sofia-sans-extra-condensed`), used for the lot numbers, prices on the lot rows and pin labels, at 22/26px weight 700, and for the title-block count at 40px weight 800, tracking 0.01em, `font-variant-numeric: tabular-nums` (checked at build that the face has tnum; otherwise DM Mono). Never above 40px: this page is a tool. Labels in DM Mono 12px uppercase tracking 0.06em. Body DM Sans 14/1.45. Not in `app/fonts/`, not used by any sibling doc.

**Signature element: lots, not pins; and the price ruler.**
(a) *The lot pin.* Each listing is a house-shaped pin (the mark's pentagon, 28x30px SVG as a MapLibre `Marker` element) filled with its Sanborn code colour, its price in Sofia Sans Extra Condensed inside, a letter `A H C T R` in the bottom-right corner (state not by colour alone), and a 1.5px ink outline. The active (hover or list-focus) pin lifts 4px, turns teal with white text and its lot number appears. Pins collide-resolve by price rank with MapLibre `Marker` and a simple greedy overlap pass (about 40 lines, cheaper than a symbol layer): the lower-ranked collide to a small ink dot with the count.
(b) *Aggregation as plat blocks.* Below zoom 11 the pins are replaced by lot-bins: a square grid (bin size from zoom, 64 to 8 px screen) drawn as thin ink squares, each filled with the code colour of its commonest type at 55% opacity and labelled with its count and median price ("14 / $1.9k"). This is the "aggregation" feature, computed client-side over the current result set (it already has lat/lng and price; one `Map<string,...>` pass, O(n)). Clicking a bin zooms to it.
(c) *The price ruler.* The histogram in the legend sheet: 24 bars of the current results by price (SVG, 120px tall, ink 1px stroke bars, filled stone-grey `#c9c5bd` outside the range, teal inside), with two draggable handles (keyboard: arrow keys step 1 bar, `Shift` 5; each handle `role="slider"` with `aria-valuetext`). It is the min/max price filter and the aggregation display in one object: the data are the listings in view, so panning the map redraws it. The median is a labelled tick.
(d) The map ground. The existing OSM raster style is kept (`ListingsMap`'s `OSM_STYLE`) but placed on a MapLibre `background` layer of `#ebe4d2` with `raster-opacity: .55`, `raster-saturation: -1`, `raster-brightness-max: .9` and `raster-contrast: -0.1`, so streets read as ink on paper. A fixed 1px survey grid is drawn as a CSS `background-image` repeating-linear-gradient overlay (`pointer-events:none`) every 96px with tick labels in the margin (`A`, `B`, `1`, `2`: grid references, computed from the viewport). The footer's OSM credit stays visible on the map's attribution control too.

Built with: `react-map-gl/maplibre` (installed), SVG for pins, bins and ruler, no new JS dependency. Data: `browseHomeListingsApi` results, `center`, `total`, filters.

**Motion + still path.** Pins arrive staggered 12ms each with a 160ms 6px rise and fade (cap 40 pins; the rest appear at once). Bins cross-fade 200ms when zoom crosses 11. The ruler's selected range is shaded by `scaleX` 180ms. The sheet detents animate 240ms `cubic-bezier(.2,0,0,1)`. Still path: no stagger, no rise; the map itself uses `animate: false` for `flyTo`/`fitBounds` and jumps. No loops anywhere.

**Assets.**
- Paper grain: [ambientCG Paper001](https://ambientcg.com/a/Paper001), CC0-1.0 (shelf: ambientCG, `ship`; read the item's page again at commit, my fetch did not return the licence line), the colour map only, 512px, converted to a 24 KB greyscale JPEG at 8% multiply over `--p-bg`. Record row in `public/homes/CREDITS.md`: `paper-grain.jpg | ambientCG Paper001 | CC0-1.0 | index ground | cropped, greyscale`.
- Map tiles: OpenStreetMap raster (already in use in `ListingsMap` and `RideMap`; shelf row is `ask`, so this is existing behaviour that the owner already accepted, not a new use; flagged in risks). Credit shown.
- Fonts: Sofia Sans Extra Condensed (OFL-1.1) with `OFL.txt` beside the files in `app/fonts/homes/`; rows in `app/fonts/homes/CREDITS.md`. About 28 KB WOFF2 for Latin, variable.
- Pins, bins, ruler, mark: own SVG and CSS, no outside art. Record row: `own work, no outside source`.

**Keeps.** Location search with suggestions and the URL-mirrored filters (`lib/homes/query.ts`), All/Rent/Buy, beds, sort, the Filters panel (price range moves into the ruler, the rest stay), `DistanceFilter`, the paging, `WatchButton` ("Watch this search"), `AffordabilityPanel` (re-skinned as a "can I afford it" drawer in the legend sheet: paper, DM Mono figures, its privacy line and erase button kept verbatim), favorites on every row, the results count with `aria-live`, empty state (with the "Post a listing" action), the signed-out redirect to `/login?callbackURL=/homes/submit`, `Grid view`, the hover sync between rows and pins, the keyboard path (rows are links; `Enter` opens the listing, `m` or the "Show on map" button focuses the pin; every pin is a button with the label "Lot 12, $1,900 a month, 2 bed, house").

**Instances.** Not a param route. Its content varies with the data: the ruler redraws, the legend counts by type, the title block shows the median of the viewport.

### 3.2 Listing `/homes/listing/$id`

**Concept.** The house as a roll of film: every photo is a numbered frame on one strip, with the facts printed on the rebate edge, and its price history is the staircase up to the door.

**Layout grammar.** Horizontal scroller on top, ledger below. A 78dvh horizontal filmstrip (scroll-snap, wheel scrolls it sideways while the pointer is over it, arrow keys and 44px previous/next buttons) of the listing's photos at full height; under it a two-column "particulars" ledger (facts on the start side at 360px, long text, amenities and location on the other). At 390px the strip is 62dvh and the ledger is one column; a sticky bottom bar carries price, `Save` and `Message`.

**Palette** (`.hm-p-listing`, "dusk with the windows lit"). bg `#1b1522`; ink `#f4eef2` (15.60:1); muted `#b8aab8` (8.05:1); accent peach `#ffb27a` (10.11:1 on bg; ink-on-peach fill 10.11:1). The film rebate is `#0e0a13` with ink 17.5:1 for frame numbers. A frame the owner marked (first photo) gets a 2px peach grease-pencil rectangle plus the text "Cover".

**Typography.** Display **Brygada 1918** (Fontsource variable, OFL-1.1; `@fontsource-variable/brygada-1918`), roman 600 for the title and the price at 56px/1.02 with `font-feature-settings: "lnum","tnum"`, tracking -0.01em; italic 400 for the neighbourhood line at 22px. Frame numbers and edge code in DM Mono 11px uppercase tracking 0.1em. Body DM Sans 16/1.6. Not used elsewhere.

**Signature element: the contact roll and the stair profile.**
(a) *The roll.* A flex row of frames, each `aspect-ratio: 3 / 2` (portrait photos keep their ratio inside the 3:2 frame, `object-fit: contain` on `#0e0a13`, never cropped away), separated by 20px of rebate carrying the frame number (`12A`, `13`) and a fake-but-labelled edge code `RMHHOMES 400 ▸` printed in DM Mono along the rebate's top. Sprocket holes are two rows of 6x8px rounded rects as a CSS `radial`/`repeating-linear-gradient` mask on the rebate strip, 12px each side, purely decorative (`aria-hidden`). The active frame (centre-most, found by `IntersectionObserver`) is lit, the rest at 62% brightness (`filter: brightness`; a rule keeps text contrast since there is no text on photos). Below the strip a 2px progress ruler with one tick per frame. Each frame's accessible name is its `imageAlts[i]` (from `lib/homes/photos.ts`), and a frame with no description shows "Photo 4 of 9, no description" visibly in the rebate, preserving the existing alt policy. An AI-generated image (`aiImages`) carries a visible "AI image" label in the rebate and keeps the existing disclaimer.
(b) *The stair profile.* `PriceHistory` is redrawn as a staircase: each price point is a tread whose length is the time it held and whose rise is the change; a drop goes down (and is labelled "Reduced $X", with a down-arrow glyph, not colour alone, with `reducedByCents` for the latest). One 120px SVG, peach 2px stroke, a small door glyph at the end, DM Mono labels. Built from `lib/homes/prices` data; no chart library.
(c) *The status stamp.* RENTED/SOLD/REMOVED set a diagonal ink-on-peach rectangle stamp over the first frame ("RENTED, 3 Dec 2026") with `role="status"`; it is text in the DOM, not an image.

**Instances: how each listing differs by its data.**
- **Accent** from the cover photo: a client-side 8x8 canvas reads the mean hue of `images[0]`; the accent keeps that hue, saturation 70%, lightness solved so it holds 4.5:1 on `#1b1522` (loop to the bound; falls back to peach `#ffb27a`). With no photo, the peach stays. The accent is one CSS variable on the root, so the focus ring and stamp follow.
- **No photos:** the roll is replaced by an *elevation drawing* generated from the data: SVG of `propertyType` (APARTMENT = a block with `beds` windows per floor, HOUSE = gable with chimney, CONDO = slab, TOWNHOUSE = a terrace of 3, ROOM = a single window in a wall) in 1.5px peach lines on the ground with the sqft as a dimension line and the label "No photos yet" (visible text).
- **Rent vs sale:** RENT shows price as "$1,900 / month" with "Available 1 Jan" and the rent-split panel; SALE shows the price with the affordability line and an estimated monthly figure from `affordability.ts` and a stamp-style "FOR SALE" tag in the ledger.
- **One photo vs many:** one photo fills the strip as a single large frame (no rebate, no sprockets, no progress ruler); 2+ photos show the roll.
- **Owner view:** an owner toolbar (Edit, Mark rented/sold, Delete via `useConfirm`) sits under the roll as a ruled row, not a card.

**Motion + still path.** The roll scrolls natively with snap; the lit frame changes brightness over 200ms; the stair profile draws its path with `stroke-dashoffset` over 600ms once when it enters view. Still path: no draw, brightness fixed at 100% on all frames, snap kept (it is scrolling, not an effect).

**Assets.** Brygada 1918 (OFL-1.1, `OFL.txt` beside it; about 36 KB WOFF2 Latin, variable roman and italic subset to Latin). The listing's own photos (user content, not shelf; unchanged `ListingGallery` pipeline and variant sizes). Rebate and sprocket pattern, elevation drawings, stair profile: own SVG/CSS. Row: `own work`. No texture file on this page.

**Keeps.** Everything in `ListingDetailView`: price and type, beds/baths/sqft, address, availability, pets, amenities, description, the map of the location (a smaller `ListingsMap` with one lot pin, in the paper style of the index but rendered inside a paper plate on the dusk page, to keep the map's contrast), `FavoriteButton`, `FavoriteNote` (the private note), `WatchButton` (price alert), `PriceHistory`, message the poster, report ("Report this listing"), `RentSplitPanel`, `RoommateMatch` (its 741 lines unchanged in behaviour; re-skinned as a ruled section), owner actions, view count, the AI-image disclaimer, the loading skeleton (seeded with the card's price like now), the "no longer available" state, and the loader-based `head()` with OG data (title, city, price line, first image).

### 3.3 Compare `/homes/compare`

**Concept.** A printed specification sheet in which one column is one home and every row has a ruler, so the best value in the row can be read at a glance.

**Layout grammar.** Ledger and table first. One wide sheet; rows are specifications, columns are homes (2 to N). The header row is a 190px "photo and title" band; the first column (labels with units) is sticky at the start edge. At 390px columns are 78vw wide with scroll-snap, and the label column pins as a 96px strip; a "Row by row" toggle swaps to a transposed per-row layout (each row is a block with the homes stacked, bars intact), which is the composed phone version, not a squeezed table.

**Palette** (`.hm-p-compare`, "spec sheet"). bg `#f2f4f5`; ink `#0f1419` (16.78:1); muted `#505a63` (6.38:1); accent print magenta `#b0147a` (5.90:1 on bg; white on a magenta fill 6.51:1). Row rules `#0f1419` at 1px; zebra rows are not used; the winner cell is marked by the glyph and a 2px magenta underline.

**Typography.** Display and data **Spline Sans Mono** (Fontsource variable, OFL-1.1; `@fontsource-variable/spline-sans-mono`) at 15/1.3 in cells with tabular figures, 600 for values; the home titles in **Spline Sans** (Fontsource variable, OFL-1.1) 600 at 20/1.15 uppercase off, tracking -0.01em; the page title is a single 11px DM Mono uppercase line "Specification, 4 homes, 3 Dec 2026" as a sheet header and the sheet's real headline is the winners summary (below), set in Spline Sans 34/1.05. Spline faces are not used elsewhere.

**Signature element: the tape rows.** Every numeric row (price, price per sqft, beds, baths, sqft, distance to the chosen place, days listed, last price change) draws, inside each cell, a horizontal bar whose length is the value normalised across the shown homes (min at 12%, max at 100%, so a bar is never zero), 6px tall, ink at 100% and the best value's bar in magenta with a filled-circle glyph and the visually hidden text "Best in this row". "Best" is defined per row (lowest price, lowest $/sqft, highest sqft, shortest distance, most beds...), with the definition in a DM Mono 11px note under the row label ("lower is better"), and a tie marks all. A summary line above the sheet in plain words ("Home 2 is cheapest and nearest to Work; Home 1 is largest") is generated from the same winners. CSS grid plus inline `--v` custom properties for bar lengths (`width: calc(var(--v) * 1%)`), no chart library. Data: `CompareTable`'s existing row model and `compare-schema.ts`.

**Instances.** The sheet's columns carry each home's own identity: the cover photo cropped to the header band 4:3 and a 6px top rule coloured by property type with the Sanborn codes from the index (the same four fills, with the type name as text), so a house and an apartment in the same comparison read differently. Homes missing a value show "not given" in the cell (text, no bar).

**Motion + still path.** Bars draw from the start edge by `scaleX` over 280ms with a 30ms stagger across columns on first view, and re-animate 160ms when the unit toggles. The hover state of a column highlights it with a 2px ink outline (and focus does the same). Still path: bars at final length, no animation.

**Assets.** Spline Sans and Spline Sans Mono (OFL-1.1, files and `OFL.txt` in `app/fonts/homes/`; about 26 KB and 30 KB WOFF2 Latin). Listing photos (user). Nothing else; no texture. Row: `own work` for the bar and glyph system.

**Keeps.** Choose-up-to-N-saved-homes from `?ids=`, the distance place input with its "stays on this device" sentence (`compare-place.ts`), mi/km Tabs, the table rows and their order, per-column remove, links to each listing, the signed-out prompt, empty ("Nothing to compare yet", "Tick up to {{max}} homes on your Saved tab, then choose Compare."), error with Try again, the "not in your saved homes" notice, and the loading skeleton (a ghost sheet with grey bars).

### 3.4 Submit `/homes/submit`

**Concept.** You are painting the yard sign, and the form is its back room: whatever you type appears on the sign as you type it.

**Layout grammar.** Split screen, one side poster and one side stepped form. The poster half (sticky, 50dvw at 1280, the start side) holds the live sign; the other half is a four-step form (What / Where / Photos / Review) with a numbered step rail at its top. At 390px the sign is a 148px sticky strip under the nav that stays visible while the form scrolls beneath; tapping it expands it to full height (Dialog) for review.

**Palette** (`.hm-p-submit`, "signal red sign"). bg `#b3211a`; all text cream `#fff7ec` (6.28:1 on bg); accent paint yellow `#ffe08a` for graphics and for text only on the dark panels (3 at least on the red: 5.17:1 shape contrast; text in yellow sits on `#1a0a08` at 14.93:1). Form fields are a `#1a0a08` panel with cream text (18.12:1) and a 1px cream border (non-text 18:1). The sign itself is cream `#fff7ec` with ink `#1a0a08` letters (18.12:1) and a red top band. Muted text on red is avoided on purpose (a muted grey would fall under 4.5:1): hints are cream at 100% in 13px.

**Typography.** Display **Bowlby One** (Fontsource static 400, OFL-1.1; `@fontsource/bowlby-one`) for the sign's headline "FOR RENT" / "FOR SALE" (96px at 1280, 56px at 390) and the price at 72px, tracking 0; the step rail and field labels in DM Mono 12px uppercase; body DM Sans 16/1.5. Nothing else in the site uses Bowlby One, and no sibling doc does.

**Signature element: the live sign.** An SVG yard sign on a stake (cream board 4:5, red band, the stake as a 14px wide ink rectangle going off the bottom). The board's text lines are bound to the form state: type (`FOR RENT` / `FOR SALE`), price (formatted, `/ MO` for rent), `3 BED / 2 BATH`, the city, and below that the poster's name as the "phone number" line. Text is real SVG `<text>` with `textLength`/auto-fit by measuring the string in a `ResizeObserver` and scaling `font-size` between 28 and 72px so long values never overflow. If the title field is edited, the sign shows it in small caps under the price. Photos uploaded show as a row of three small frames under the sign "taped to the post". The sign is `aria-hidden` and a visually hidden live summary (`role="status"`, politely, debounced 600ms) reads the same facts, so a screen reader is told what is typed without double reading. Data: the `ListingForm` state, no new fields.

**Motion + still path.** The board "settles" once on each step change: 6px rotation to 0 over 240ms from a start of -0.8deg (a hammered sign finding its place; the one deliberate bit of play). Value changes snap, no per-keystroke animation. Still path: no settle.

**Assets.** Bowlby One (OFL-1.1, `OFL.txt` beside; about 19 KB WOFF2 Latin). No texture; the stake and board are SVG. Row: `own work`.

**Keeps.** The full `ListingForm` fields (type, property type, title, description, price, beds, baths, sqft, address, city, state, postal, location picker with lat/lng, amenities, pets, availability), `ImageUploader` with per-photo descriptions and the "Save anyway" confirm for undescribed photos, AI-image labelling, edit mode `?edit=<id>` (owner only, with its disabled-until-loaded behaviour), the signed-out `SignedOutPrompt` (poster half shows a blank sign "FOR RENT" with the sign-in call to action), "You can only edit your own listings." empty state, validation messages next to fields, Save and Cancel. The four steps are in one route and one form (no step is skippable by the server; Review shows every field and submits), and all steps are reachable by keyboard from the rail.

### 3.5 Manage `/homes/manage`

**Concept.** Your homes in a steel filing cabinet: three folders, a tab each, and every home an index card you can write on.

**Layout grammar.** Card-deck / filed catalogue. A single drawer view: three staggered folder tabs (My listings, Saved, Alerts) stand above a manila folder whose content is a vertical deck of index cards (5:3 each, 640px wide on desktop, full width on a phone). The cabinet front (a walnut panel) frames it at 1280 with a drawer handle bar at the bottom holding the counts; at 390 the tabs become a 3-slot stagger at the top (names abbreviated by `Saved`, `Alerts`, `Mine`), still tabs.

**Palette** (`.hm-p-manage`, "walnut cabinet and manila"). bg `#3a2a24`; ink `#f4ede3` (11.76:1); muted `#cdbfb2` (7.61:1); accent manila `#e3cf9f` (8.91:1 on bg). The cards are manila `#e3cf9f` with ink `#1c1410` (11.83:1) and a red hole-punch rule `#a3281d` as a 1px line (the red line carries a text label, not meaning by colour). Selected tab: manila fill; others: walnut-lighter `#4a362d` with ink `#f4ede3` (9.0:1).

**Typography.** Display **Hepta Slab** (Fontsource variable, OFL-1.1; `@fontsource-variable/hepta-slab`) at 30/1.1 weight 700 for the tab names and card titles (the typewriter-slab of a catalogue), 20px weight 600 for card titles; the card's typed line (address, price, beds) in DM Mono 14px; the user's note is in DM Sans italic 15px with a handwritten-style underline rule drawn by an SVG squiggle, to avoid a handwriting font. Not used by siblings.

**Signature element: the cabinet drawer.** Tabs are CSS-offset blocks (`translateX(var(--i) * 28%)`) with a 1px ink border and a notch cut by `clip-path`; switching a tab pulls the current folder out (translate -24px, 140ms) and slides the new one in (translate 24px to 0, 220ms). Each tab shows a live count in a small punched label ("Saved 7"). Cards are `article`s with a punched hole (`radial-gradient` 10px circle at the start edge) and a red rule line 28px from the top. Manila grain: `background-image` of the cardboard texture at 10% multiply. Cards carry their data: the Sanborn code stripe on the card's top (same four fills as the index, with a text type label), the status word as a stamp ("ACTIVE", "RENTED"), and on Saved cards the `FavoriteNote` textarea sits on a ruled lines background (`repeating-linear-gradient`) with a 1000-character counter. Compare is a "Clip together" mode: tick cards (the checkbox is a paper clip glyph with a text label) and the bottom handle bar's "Compare 3" button opens `/homes/compare?ids=`. Built with CSS, SVG glyphs and the existing `Tabs` semantics (`role="tablist"`, arrow keys, `?tab=`). Data: the three existing queries.

**Instances (by tab).** My listings: cards show views, price-drop history link and Edit/Mark rented/Delete as a ruled row; Saved: note field and price-alert switch (`priceAlerts`), compare tick; Alerts: each saved search as a card with its filter summary in typed lines (`WatchManager`), "Stop watching" and frequency. Each tab has its own tab-colour edge (manila, `#d4b46a`, `#c9a37b`; all paired with the tab name in text) so the three folders look different when stacked, plus its own empty state drawn as an empty drawer ("Nothing filed under Saved. Save a home from the map.").

**Motion + still path.** Folder pull 140ms out, 220ms in, `cubic-bezier(.2,0,0,1)`; a card added to the folder drops 8px with a 160ms fade. Still path: tab switch is an instant swap; no drop.

**Assets.** [ambientCG Cardboard001](https://ambientcg.com/a/Cardboard001), CC0-1.0 (shelf `ship`; item page to be re-read at commit), colour map only, 512px greyscale JPEG about 28 KB, at 10% multiply over manila; row in `public/homes/CREDITS.md`. Hepta Slab (OFL-1.1, `OFL.txt`, about 34 KB WOFF2 Latin variable). Glyphs: paper clip, punched hole, drawer handle as own SVG (Lucide is allowed for the delete/edit icon buttons; `ship`, already installed).

**Keeps.** The sign-in gate, the three `?tab=` panels (listings, saved, alerts; old `/homes/saved` and `/homes/alerts` redirects if they exist stay), owner listing rows with edit/mark/delete confirms, `SavedShelf` (notes, price-alert switch, export of saved homes via `saved-export.server`, compare hand-off), `WatchManager` (create, pause, delete, notification options), counts, empty and error states.

### 3.6 Rent split `/homes/rent-split`

**Concept.** The floor plan you draw on a computation pad, where each room's area is its share and its dimension line is what it pays.

**Layout grammar.** Instrument / plan canvas with a sticky ledger. The plan (a 640px-square SVG) is the main object on pale green pad paper with a 5mm grid; the ledger (inputs: total rent, shared slider, per-room rows) sits at the end edge, 360px, sticky, with the cent-exact total pinned at its foot. At 390px the plan is first (75vw square), then the ledger below with a sticky bottom total bar.

**Palette** (`.hm-p-split`, "engineer's computation pad"). bg `#d8e7d3`; ink `#14231a` (12.68:1); muted `#3d5143` (6.63:1); accent pencil red `#b0391a` (4.73:1 on bg; only for the shared hallway hatching, dimension arrowheads and the total, with labels in ink so no text relies on it). The grid is `#14231a` at 12% (decorative). Room fills are three tints of the ground `#cfe1c9`, `#c3d9bc`, `#e7f0e2` with ink on them at 10.9, 10.2 and 14.3:1; each room also has its letter (A, B, C) in the corner so colour never distinguishes rooms.

**Typography.** Display **Josefin Sans** (Fontsource variable, OFL-1.1; `@fontsource-variable/josefin-sans`), an architects' geometric capital, 600, uppercase, tracking 0.08em, at 13px for dimension labels and room names and at 44px for the page title "RENT SPLIT" in the plan's title block (a 3-row ruled rectangle at the plan's bottom corner: title, scale "1 cell = 10 sqft", date). Figures in DM Mono 15px tabular. Not used by siblings.

**Signature element: the plan that is the arithmetic.** A squarified treemap (Bruls et al., our own 60-line implementation, deterministic by room order) lays the rooms out inside a square: one rectangle per room, area proportional to *points* (area times feature multipliers, exactly the number `lib/homes/rent-split.ts` computes). In the centre, a fixed-proportion hallway/kitchen core (hatched in pencil red 45 degrees) has area proportional to the *shared* share of the rent, so moving the shared slider makes the core swell and the rooms shrink: the page's sum can be seen. Each room carries its name, its letter, area input shown on its top dimension line (ticks at both ends, Neufert style, "150 ft2"), and on the bottom dimension line "$1,368.00 / month". Features are symbols drawn inside the room: private bath (a toilet-and-sink plan symbol), balcony (hatched outside strip on one wall), walk-in closet (a small inner rectangle), no window (a crossed wall segment), noisy wall (a zigzag wall segment), each with a text key in the legend and `aria-label`. Dragging a room's side handle changes its area input (keyboard: the handle is a spinbutton with the same input as the ledger; the plan is an enhancement, the ledger is the full control, so a screen reader works through form fields and a live total `aria-live=polite`). The arithmetic lines ("Points: 150 area x 1.2 private bath = 180.0 / Shared part ... / Private part ...") are kept verbatim and shown under each ledger row, and the rounding note stays ("Amounts are rounded to whole cents so the rooms add up to exactly $2,400.00"). Share link copies the URL with `?rent=&shared=&rooms=` as now. Built with: SVG, a pure `layoutRooms(points[], size)` function, no library; unit-testable.

**Instances.** The URL state is the instance: two rooms or six changes the plan's partition (the treemap's layout is deterministic, so a shared link shows the same plan); 1 room shows the whole square with an "add a room" dashed outline; the total's rounding remainder cents are marked with a small red tick on the room that received them.

**Motion + still path.** Rooms interpolate their rectangles over 240ms with `cubic-bezier(.2,0,0,1)` (animated through CSS `transition` on `x, y, width, height` presentation properties in Chrome and Safari, fallback to jump elsewhere); numbers change with no counting animation. Still path: rectangles jump to the new layout.

**Assets.** Josefin Sans (OFL-1.1, `OFL.txt`, about 24 KB WOFF2 Latin variable). Plan symbols, hatch and dimension lines own SVG. No texture file (the grid is CSS). Row: `own work`; the treemap algorithm cites Bruls et al. 2000 in a code comment.

**Keeps.** Total rent, shared percentage slider, rooms (name, area, five features, add/remove), per-room pay and arithmetic, cent-exact rounding note, copy share link (and its confirmation toast), URL state round trip, parse of existing URLs, the page intro sentence ("Rent = a shared part split evenly + a private part split by room points (area x feature multipliers). Change anything; the link updates so you can send it to your roommates."), and nothing stored.

## 4. Contact-sheet test (thumbnail)

At thumbnail size, left to right: index = beige paper with a teal-and-ink map and a rail of numbered rows; listing = a dusk-purple page with a long film strip across it; compare = cool-white sheet with magenta-marked bars; submit = a full signal-red page with a cream sign; manage = a walnut cabinet with manila tabs; rent split = pale-green grid with a floor plan. No two share a ground, and each stays recognisable with the nav hidden by its signature (map and ruler, strip, bars, sign, tabs, plan).

## 5. Implementation order

1. **Chunk 1: foundation, index, listing, compare, rent split.**
   - Foundation: move `app/routes/_site/homes/*` to `app/routes/homes/*` and add `homes.tsx` (layout, `head()` defaults, `notFoundComponent`, `errorComponent`); chrome (nav, overlay, footer, lot-line wipe, mark, wordmark); `.hm-chrome` and the six `.hm-p-*` groups plus `PAGE_BG` in `lib/homes/pages.ts`; fonts in `app/fonts/homes/` (Familjen Grotesk, Sofia Sans Extra Condensed, Brygada 1918, Spline Sans, Spline Sans Mono) with `CREDITS.md` and `OFL.txt`; `public/homes/CREDITS.md` for the two textures; rewrite `homes-layout.test.ts`; update `docs/design-language.md` and the `design-sources.md` shelf only if a new source is added (none here).
   - Index (3.1), Listing (3.2), Compare (3.3), Rent split (3.6).
2. **Chunk 2: submit and manage.** Submit (3.4) with Bowlby One and the sign; Manage (3.5) with Hepta Slab and the Cardboard001 texture. Then the contact-sheet self-check, `audit_url` and `analyze_accessibility` on the local pages, and a measured frame time and long-task note for the index map with 40 pins.

## 6. Risks

- **Moving out of `_site`.** Anything that assumes the shell on `/homes/*` breaks: `lib/sitemap.ts` (URLs unchanged, so fine), the shell's section highlight, `NoMargin` imports, `PageLayout` back links in `submit.tsx` and `compare.tsx`, `components/market/MarketColumn.tsx` (links to homes only), tests pinning the `_site` frame. `routeTree.gen.ts` regenerates locally. Sign-in `callbackURL`s stay valid because paths do not change. Deep links into `?tab=` and `?edit=` keep working because search validation is moved intact.
- **OpenStreetMap tiles.** The shelf lists OSM as `ask` ("no free tiles", credit owed, ODbL). The map already uses `tile.openstreetmap.org` in `ListingsMap` and `RideMap`; this design changes only the paint, not the source, and adds a visible credit in the footer and the attribution control. If the owner declines the existing use, the fallback is the Natural Earth/`world-atlas` vector outline (`ship`) for zoom 3 to 6 and a lot-bin-only view below that; the pins and bins work without tiles.
- **Budgets.** The index chunk gains: Sofia Sans Extra Condensed about 28 KB, paper grain 24 KB, map style JS 2 KB, ruler and pins about 9 KB gzip. Listing: Brygada 36 KB; compare: two Spline faces about 56 KB; submit: Bowlby One 19 KB; manage: Hepta Slab 34 KB and the cardboard 28 KB; rent split: Josefin 24 KB. Each is route-scoped and preloaded only on its route, so no page loads another's face. MapLibre stays in the index/listing chunk (already so). The `scripts/check-bundle-budget.ts` entry budget does not change; each new route chunk is checked.
- **Performance.** Pins as DOM markers: cap at 200 visible with greedy collision (above that bins only); the lot-bin pass is O(n) on result updates, debounced 120ms on map move; the filmstrip's `IntersectionObserver` is one observer for all frames; the treemap recomputes on input (under 1 ms for 12 rooms). No continuous loops, so nothing to stop off screen; the one `ResizeObserver` (sign) disconnects on unmount. Low-end devices (`lib/low-end.ts`): skip the brightness dimming and the stagger, keep the map.
- **Accessibility.** The map has a list equivalent next to it always (the legend sheet rows); every pin has a name; the ruler is two `role="slider"` handles with `aria-valuetext`; the filmstrip frames carry real alt text and an explicit "no description" state; compare keeps a real `<table>` (with `scope`, the bars are `aria-hidden` and the number is in text); the sign is `aria-hidden` with a status summary; the plan has a form-field equivalent. Colour never alone: Sanborn codes are colour + letter + glyph; best-in-row is symbol + hidden text; tabs carry counts as text. Contrast of every pair is computed above; the red page avoids muted text and uses yellow only on dark panels. The cookie bar is checked on all six grounds. Check Day and Night preference does not change these scoped grounds (they are not theme-bound by design; the chrome follows nothing) and that this is acceptable for the owner (a decision to confirm: the reader's theme choice does not reach `/homes`, the same trade as Rebar).
- **i18n.** About 90 new keys (legend, ruler, tape rows' definitions "lower is better", sign lines, tab labels, symbols' names, 404 copy), all through `t()` with literal `defaultValue`; changed wording (for instance "Back to browse") is a new key; register `homes` namespace in `lib/i18n/config.ts`; `pnpm i18n:extract`. Arabic: the legend sheet and plan mirror; the sign's text lines are bidi-isolated; prices and figures stay Latin tabular. The submit route has no `useTranslation` today (pre-existing debt noted in its comments): adding it lands new keys in all catalogues, which is the cost of this redesign and should be sized in chunk 2.
- **Shared registry files.** `lib/i18n/config.ts`, `lib/sitemap.ts` (no change expected), `eslint-local-rules/design-scope.js` `PALETTE_BASELINE` (the listing-instance accent file and the Sanborn fills file), `lib/__tests__/design-sources.test.ts` (needs the `public/homes/CREDITS.md` file in the same commit), `lib/__tests__/tsconfig-projects.test.ts` if `lib/homes/pages.ts` adds a module, and `tsconfig.strict.json` for any new top-level module. Merge conflicts are likely only in the i18n catalogues, shared with every sibling site.
- **Content.** The listing page promises no invented numbers: demo or empty-state pages must not show fabricated listings or prices. The index with 0 listings shows the plat sheet empty with its ruler flat ("No homes posted in this area yet") and the Post action; screenshots in review use seeded real-looking data only locally.
- **Two things to put to the owner.** (1) The theme decision above (scoped grounds that ignore Day/Night). (2) The OSM tile source.

## 7. Programme decisions folded in (program.md, faces.md, 2026-12-07)

- **One display face per page, none shared across the programme.** Index Sofia Sans Extra Condensed (lot numbers, never above 40px: the
  page is a tool). Listing Gelasio roman and italic (lining price, title). Compare Spline Sans Mono and Spline Sans. Rent split Kumbh
  Sans. Chrome and 404 Familjen Grotesk (the wordmark only, never a page's display face). Submit (Bowlby One) and manage (Hepta Slab)
  are chunk 2. DM Sans and DM Mono stay the UI text faces. Each is self-hosted, route-scoped, `font-display: optional`, with the
  roman Latin file preloaded by its route; the OFL text sits beside the files (`app/fonts/vendor/@fontsource-variable/*`).
- **Metaphors.** Index: the county plat sheet (Sanborn lot codes: fill, letter and word). Listing: a film roll (contact strip) on a plum
  ground. Compare: the adding-machine tape. Rent split: a floor plan drawn as a squarified treemap. Manage: a key cabinet (program.md,
  replaces the card-catalogue drawer). Submit: a painted yard sign.
- **Ownership.** `/homes` left `_site`: `app/routes/homes.tsx` is the layout (graphite bar with the roof-and-lot-line mark, a menu that
  is a swatch per page, a land-registry footer, the lot-line wipe between pages). Every page paints its own ground; the reader's
  Day/Night preference does not reach these grounds (same trade as Rebar; to confirm with the owner).
- **Registry.** `homes` joins `FULLSCREEN_TIER_DIRS` (design-scope), the site tier skips `components/homes`, `lib/homes` and the
  routes (`site-tier.css`), and the catalog entry keeps `usesSiteTheme` so shared controls resolve tokens.

## 8. References actually used (SR1, measured and never copied)

Gallery looks and non-web sources are in section 2. For the build, the Awwwards MCP server did not connect in the session
(`CONNECT_TIMEOUT`), so its CLI client (`awwwards-mcp`, the same tools) was used for the runtime audits only:

- `audit_url` on `/homes` and `/homes/listing/seed-hm-01` against the local dev server, four seconds each. Index: 92 frames, 24 fps,
  worst frame 294 ms, five long tasks (max 272 ms), no layout thrash. Listing: no frames produced in the window (static page), four long tasks
  (max 1341 ms) during first compile. Both are the unbundled Vite dev server on a cold cache, not production numbers; the production
  figure to watch is the bundle budget, recorded in the commit.
- `analyze_accessibility` could not run (it needs a Playwright layout of its own). The substitute is a Playwright probe of focus,
  names, targets and console in reduced motion (see section 9).
- Awwwards references read through `search_sites` and `get_site_details` (palette and description only, no code):
  [Real Estate 3D Interactive Map](https://interactive-map-3d.vercel.app/) (Honorable Mention, Nov 2023) and
  [Ouwens Casserly Real Estate](https://ocre.com.au) (Nominee, 2021). From the first: a map-led property site makes the map the page and
  puts the choice in the scene, which the plat sheet does; its stylised 3D was left (cost and no text equivalent). From the second:
  the conventional listing page (hero photo, a card grid) as the thing the film roll and the ledger replace.
- Ideas taken, with measures: the survey grid at 96px with margin references (a plat sheet), the film strip's frame proportion 3:2 with 14px
  sprocket band and a 0.62 resting opacity for the unlit frames, the treemap packing (Bruls, Huizing and van Wijk 2000, our own
  implementation in `lib/homes/treemap.ts`), the tape's dashed rule and uppercase mono row labels. No code or assets from any site.

## 9. Build record, chunk 1

- Built: `/homes`, `/homes/listing/$id`, `/homes/compare`, `/homes/rent-split`; submit and manage render in a working frame.
- Assets: `public/homes/paper-grain.jpg` (see `public/homes/CREDITS.md`) and the six Fontsource families (OFL), recorded in
  `components/homes/CREDITS.md`.
- Checked in a browser: 1280 and 390, Arabic at 390 (index, listing, rent split), reduced motion and keyboard focus (focus ring visible
  on the film strip and the bar), no horizontal overflow, no console errors. Compare was checked signed out only (its table needs a
  session); its styles are scoped CSS over the existing `CompareTable` and are not yet browser-verified signed in.
- Left for chunk 2: submit (yard sign), manage (key cabinet), a bespoke compare table (bars per row), the listing's `RoommateMatch`.

## 10. Build record, chunk 2 (submit, manage, compare, rent split, listing fixes)

References (SR1, measured and never copied). The Awwwards MCP failed to connect in this session (`CONNECT_TIMEOUT`), so
no `search_sites` query was run for this chunk; the references are non-web, plus the Awwwards galleries named in section 2.
- Hand-painted real-estate yard signs and sign painters' lettering: a 400 by 640 board on a stake, a red band over a cream
  field, price as the largest line, the phone number's place taken by the poster's name. Taken: the proportions and the
  rule that every line shrinks to fit the board rather than the board growing.
- Key boards and tagged key racks (locksmith and hotel front desks): a hook bar, a brass key on a string, a manila tag
  with a typed line. Taken: three rows of hooks (listings, saved, alerts), the tag's clipped corners and punched hole.
- Neufert's architects' handbook and building-plan drawing conventions (wall weights, door swings, dimension lines).
  Taken: 6px outer and 3px partition walls, hatched shared core, area and "$ / month" as dimension lines.
- Bruls, Huizing and van Wijk (2000), squarified treemaps: the plan's rooms (`lib/homes/plan.ts`, `lib/homes/treemap.ts`).

Decisions changed since section 3:
- Submit is the painted yard sign with a four-step back room (what, where, photos, review); a phone gets a sign strip and a
  dialog. Faces: Bowlby One (OFL), self-hosted Latin subset, route-scoped. Page ground `#b3211a`.
- Manage is the key cabinet (Hepta Slab, ground `#3a2a24`, cardboard grain under a 90% wash); `?tab=` lights a row; each
  key opens a card in a native dialog. Compare "clip" ticks (max 4) keep the compare link.
- Compare is a spec sheet: per-row bars normalised across homes, the best value in magenta with a glyph and hidden text,
  "lower/higher is better" notes, a winners headline, and a "Row by row" transposed layout that a phone opens first.
- Rent split is a floor plan whose core is the shared share; the ledger shows each room's arithmetic verbatim.
- Listing photos that fail (error or `complete && naturalWidth === 0`) swap to the drawn elevation, keeping the caption.

Removed as dead: `PriceHistory`, `PageFrame`, `LegacyFrame`, `SavedShelf`, `WatchManager`, `PlanMap`, the `.hm-legacy*`,
`.pf-*` and old paper-palette CSS. Local verification used a mocked session and API in the browser (no seed data committed).
