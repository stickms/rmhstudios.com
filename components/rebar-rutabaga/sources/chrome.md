# Chrome (nav, menu overlay, footer, page wipe): where the new lines come from

The chrome gained a ticker, a teaser per page in the menu overlay, and footer stamps for tonight, the closures, the
weight of the nine spheres, a weather proverb and the picture credits. The words are in
`components/rebar-rutabaga/Chrome.tsx` (`chrome.max.*`), the numbers in `lib/rebar-rutabaga/chrome-facts.ts` and
`lib/rebar-rutabaga/hours.ts`. Outside-world facts carry their source and the date they were read (2026-12-17).
House facts, internal to the fictional restaurant, are marked **house** and follow `lib/rebar-rutabaga/*` and
`copy.ts`.

## Outside world

- "Regn på sjusovaredagen betyder regn i sju veckor framåt." / "Rain on Seven Sleepers' Day, 27 July, means rain for
  seven weeks.": Swedish weather lore for Sjusovaredagen, 27 July. https://sv.wikipedia.org/wiki/Sjusovaredagen,
  read 2026-12-17. The footer links the same page.

## Computed

- "90.1 g", "The rutabaga alone is 28.7 g; a birch sap pearl is 0.004 g": each course's sphere at the diameter
  `menu.ts` serves it (2 to 38 mm), weighed as if it were water: volume of a sphere, π/6 · d³, times 1 g/cm³.
  `sphereGrams`, `menuSphereGrams` and `sphereGramRange` in `lib/rebar-rutabaga/chrome-facts.ts`, tested in
  `__tests__/chrome.max.test.tsx`. Water's density is about 1 g/cm³ (0.99997 g/cm³ at 4 °C):
  https://en.wikipedia.org/wiki/Properties_of_water, read 2026-12-17.
- "Tonight" stamp: `statusAt(now)` from `lib/rebar-rutabaga/hours.ts` (Stockholm time), rendered for the render date
  on the server and refreshed on the client on mount and when the tab becomes visible again. The day is named with
  `Intl.DateTimeFormat`.

## House

- **house** Doors 17:15, seatings 17:30 and 20:45, Wednesday to Saturday; Tuesdays private dining; shut all of July,
  the week of midsummer and 22 December to 7 January (`hours.ts`, `copy.ts`).
- **house** Verkstadsgatan 4, Göteborg; "Nine courses, every one a sphere"; "Two stars" (the ticker repeats lines the
  footer and `copy.ts` already carry).
- **house** "The house is shut all July, so it never finds out." (the joke after the proverb).
- **house** "Nine rooms, one pearl" and the nine teasers in the menu overlay, each describing what its own page
  shows.

## Pictures

Every cut-out in the chrome is listed with its source, licence and treatment in
`public/rebar-rutabaga/collage/chrome/CREDITS.md` (written by `pnpm shelf:build` from `images.recipes.json`). The
footer links that file and the current page's own `CREDITS.md`.
