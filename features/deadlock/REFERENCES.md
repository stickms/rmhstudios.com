# RMH Deadlock references

The tracker is dressed in the game's own colours and art: a near-black green ground, brass and parchment text, the amber
and sapphire team colours, win green and loss red for results, the painted hero cards and the torn-paper hero collages.
It sets heavy condensed figures and headings in sentence case, and keeps a carved-capital face for the RMHLOCK wordmark
only. These are the references it was measured against. Ideas and measurements only (SR2): no markup, styles, script or
copy came from any of the websites. The hero, rank and item pictures are Valve's, committed under
`public/sprites/deadlock/` at the owner's direction (`CREDITS.md`).

- [Deadlock API asset tables](https://api.deadlock-api.com/v1/assets/colors): took the palette. The game's own UI
  colours are listed there by name, and the tracker uses them as given: base text `#ffefd7`, golden light `#c6a269` and
  golden dark `#92703c` (the brass), gold `#ffed79` (the lead figure), brand green `#5fe69e` (wins), soul colour
  `#70f8c1` (souls), warning red `#ee5945` (losses), enemy `#ff410d` (the kicker), and team one `#d4860b` / `#fbdca0`
  and team two `#4d75c3` / `#bdcbff` for the Hidden King and the Archmother. Each was measured on our panel, and the
  ones under 4.5:1 are used only for rules and fills, never for text (`ui/deadlock.css` header). The same service's
  `/v1/assets/fonts` lists the game's faces (Radiance, Reaver, Retail). Those are not shipped; since 2026-12-15 the
  tracker is set in Valve's VALVE Oracle and VALVE Pulp, whose licence field allows fan art (`app/fonts/CREDITS.md`).
- [Statlocker](https://statlocker.gg/): took the condensed figure face. Its stats are set in narrow faces (Saira
  Condensed, Rajdhani) so that a row of seven or eight numbers fits a phone without shrinking. That is the reason for
  Sofia Sans Extra Condensed on every figure, label and table cell here, with tabular numerals so columns align. Its
  stated aim, going past a match list and a KDA to what a player did well, is behind the commendations and the
  single-game bests.
- [Deadlock Tracker](https://deadlocktracker.gg/): took the entry points and the teammate view. Its front page leads
  with "find a match by id" and "view your profile", which became the one lookup box in our header that takes a Steam
  link, an id or a name. Its profile shows hero win rates and teammate stats, taken for the hero table and the
  squadmates table on the player page.
- [Deadlock's hero art, through the same API](https://api.deadlock-api.com/v1/assets/heroes?only_active=true): took the
  art direction. Each hero's background is a collage of torn paper, halftone dots, subway-map lettering and one hot
  colour, open on its left; its card is a painted portrait; its name is drawn lettering. The stack page puts the leading
  hero's collage behind the lead sentence, cuts each card on a slight slant as the game's hero select does, and sets the
  leader's hero in the game's own lettering. These are the game's files, used as they are.
- [RankedSoft](https://rankedsoft.com/): took the ranked bars. One metric at a time, chosen from a row of chips, every
  player a bar on one shared scale with the leader marked. Left its gradient-on-black styling and its scoring.
- [SC Cambuur](https://www.cambuur.nl/): took the team sheet. A club's page opens on the result and the squad, set large
  and in sentence case, then the fixtures as plain rows with the score in front. That is the order of the stack page
  (lead, roster, bars, honours, latest games). Left its club colours and its photography.
- [Jaguar TCS Racing](https://www.jaguarracing.com/): took the race-weekend ledger. Results stated as one sentence with
  one number marked, then a short row of figures under it, instead of a grid of equal tiles. Left its motion and its
  video.

## The game-wide pages (heroes, items, builds, leaderboard, patches), 2026-12-15

- [Statlocker, ranked win rates](https://statlocker.gg/heroes/ranked-winrates): took the hero table. One row per hero,
  win rate first and pick rate beside it, sorted by win rate, scoped to the current patch with the sample stated in a
  line above. That is `/deadlock/heroes`, with the window defaulting to "since the patch" and the count of matches over
  the table. Left its separate page per mode: here the rank and window are chips on one page.
- [Deadlock Tracker, heroes](https://deadlocktracker.gg/heroes): took the rank bracket filter. A row of rank tiles from
  "every rank" to the top brackets, which became the four bracket chips (every rank, Emissary, Oracle and Ascendant and
  up) shared by the hero, hero detail and item pages.
- [OP.GG, champions](https://op.gg/lol/champions): took the shape of a hero's page. Filter chips over the table, a
  "total analysed samples" line, and on a champion's page the three counters, the item build and the skill order as a
  grid of points. Our hero page follows that order (figures, matchups, ability order, items, builds) and draws the skill
  order as a row per ability and a column per point. Left its ads, tier letters and colour-only tiers: every rate here
  is a number first, its bar only repeating it.
