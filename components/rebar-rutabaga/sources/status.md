# Error and not-found pages: where the notes come from

The status page (the shell route's `errorComponent` and `notFoundComponent`) gained a pinball playfield, a list of
every page, notes and captions. The words are in `components/rebar-rutabaga/StatusPage.tsx` (`status.max.*`).
Outside-world facts carry their source and the date they were read (2026-12-17). House facts, internal to the
fictional restaurant, are marked **house**.

## Outside world

- "New York City banned pinball from the early 1940s until 1976.": https://en.wikipedia.org/wiki/Pinball (history,
  the bans of the 1940s to 1970s), read 2026-12-17.
- "Comet Hale–Bopp stayed visible to the naked eye for a record eighteen months.":
  https://en.wikipedia.org/wiki/Comet_Hale–Bopp (visible to the naked eye for a record 18 months), read 2026-12-17.
- "Comet Hale–Bopp photographed from the orbiter Columbia, 1997": NASA image sts083-410-009, taken on STS-83
  (Columbia, April 1997). https://images.nasa.gov/details/sts083-410-009, read 2026-12-17.
- "Comet Hale–Bopp seen by the Hubble Space Telescope, 1995 to 1996": NASA/JPL/STScI PIA01289, Hubble images of
  the comet's nucleus taken between its discovery (July 1995) and 1996. https://images.nasa.gov/details/PIA01289,
  read 2026-12-17.
- Every other caption (museum object, maker, date; photographer) is taken from the record the picture came from;
  the records are linked row by row in `public/rebar-rutabaga/collage/status/CREDITS.md`, read 2026-12-17.

## House

- **house** "The pearl on the bar outside is the house's mark. It has never rolled off before." (the mark is the
  pearl on the bar drawn in `Chrome.tsx`'s `Mark`).
- **house** "Every room in the house", "Nine doors, all of them open. Pick one and the pearl follows.", and each
  door's line and teaser, which repeat what `Chrome.tsx`'s page list says about its own page.
- **house** The score and the TILT · LOST BALL · EXTRA PEARL crawl are play, not facts.

## Pictures

Every picture is listed with its source, licence and treatment in
`public/rebar-rutabaga/collage/status/CREDITS.md` (written by `pnpm shelf:build` from `images.recipes.json`).
