# Reservations (`/rebar-rutabaga/reservations`): where the new lines come from

The reservations page gained a moon and a Swedish name day on every night of the book, a typed card for today, an
almanac of the open month (its ISO weeks, each night's moon and name day, the season's produce week by week with the
kitchen's pick, and what arrives and leaves at the turn of the month), the house's reason beside each of the five
rules, and sixteen captioned pictures. The words are in `components/rebar-rutabaga/ReservationsPage.tsx`,
`components/rebar-rutabaga/BookingLedger.tsx` and `components/rebar-rutabaga/reservations-copy.ts`
(`reservations.max.*`); the data and arithmetic are in `lib/rebar-rutabaga/reservations-namnsdag.ts` and
`lib/rebar-rutabaga/reservations-almanac.ts` (tested in `lib/rebar-rutabaga/__tests__/reservations-almanac.test.ts`).
Outside-world facts carry their source and the date they were read (2026-12-17). House facts, internal to the
fictional restaurant, are marked **house**.

## Computed

- Each night's moon (`nightMoon`): `moonAt` in `home-almanac.ts` (mean synodic month of 29.530588853 days from the
  new moon of 6 January 2000, 18:14 UTC), read at 17:30 UTC on the service date, which is the first seating in
  winter (18:30 in Göteborg) and within an hour of it all year. The phase is named in eighths; waxing is a mean age
  under half a month. Checked against the full moon of 20 February 2027 (23:23 UTC) and the new moon of 6 February
  2027 (15:56 UTC): https://www.moongiant.com/calendar/february/2027/, read 2026-12-17. The mean age can be a few
  hours off the true phase, so a night next to a change may show the neighbouring eighth.
- The drawn moon (`moonShape`): the lit share `(1 − cos(2π·age/29.53)) / 2` laid on a lumpy disc, the terminator as
  an ellipse's half-width `r(1 − 2k)`, all in straight steps.
- Today's card: today's date in Europe/Stockholm at render time, its name day, and the moon at 17:30 UTC that day.
- ISO 8601 weeks (`isoWeek`, `weeksOf`): the week containing the year's first Thursday is week 1, weeks start on
  Monday. A week reads the produce list of the month its Thursday falls in.
- The open month is `bookableMonth` in `booking.ts` (two months on, in Göteborg time), the same rule the book uses.

## Outside world

- Swedish name days (`nameDay`, `DAYS`, `FEASTS`): Svenska Akademien's almanac name list ("Namnlängden"),
  https://www.svenskaakademien.se/svenska-akademien/almanackan/akademialmanackan/namnlista, read 2026-12-17. The table
  was generated from the list behind that page (the Academy's data service,
  https://sa-admin-live.lb.se/items/names?fields=title,date,namnlangd&limit=-1&sort=date, read 2026-12-17), keeping the
  names marked as in the name-day list; days that carry a feast instead of names (Nyårsdagen, Kyndelsmässodagen,
  Marie Bebådelsedag, Johannes Döparens dag, Allhelgonadagen, Juldagen and the others in `FEASTS`) show the feast.
- The six names added from 2027 (Eira 24 January, Mio 5 June, Vilgot 30 July, Cassandra 20 October, Flora 29 October,
  Zackarias 19 December; `FROM_2027`): TV4, "Här är de sex nya namnen i almanackan",
  https://www.tv4.se/artikel/1zI6WFFtWB3DubYoPvJU4p/haer-aer-de-sex-nya-namnen-i-almanackan-se-hela-listan, read
  2026-12-17.
- "In Sweden a name has its own day in the almanac, and the people who carry it are congratulated"
  (`reservations.max.almLede2`): the custom as the Academy's almanac page above describes it, read 2026-12-17.
- The season's produce (`PRODUCE_BY_MONTH`, `produceIn`): Arla, "Mat i säsong", the month-by-month calendar of Swedish
  vegetables, fruit and mushrooms, https://www.arla.se/recept/inspiration/mat-i-sasong/, read 2026-12-17. The Swedish
  names are the calendar's; the English glosses (`produceGloss`) are ordinary translations.
- What arrives and leaves at the turn of the month: the difference between two months' lists above.

## House

- **house**: the kitchen's pick of each week (`weekProduce().pick`, one crop from the month's list chosen by the week
  number).
- **house**: the reason beside each rule (`reservations.max.why.*`): the bath made at three, the 2 h 50 min clock and
  the 20:45 second seating (both also in `booking.ts` and `copy.ts`), a roof that carries a voice to all twenty-two
  chairs, spheres that hold for about four minutes in a dim room, and course nine rolled to match the floor.

## Pictures

Sixty-one pictures from sixty-one sources (sixty-five files with the four paper scans), all CC0 or without known
restrictions, listed with their source, author, licence, link and the treatment applied in
`public/rebar-rutabaga/collage/reservations/CREDITS.md`, built from `images.recipes.json` there by `pnpm shelf:build`.
The captions on the page give maker, title and date as the holding collection gives them (Met, Cleveland, Art
Institute of Chicago, Library of Congress, NASA), read 2026-12-17:

- Paul Klee, Carnival in the Snow, 1923 (Cleveland 1969.46).
- King of Horns, the Cloisters playing cards, about 1475 (Met 475526).
- Forepaugh & Sells Brothers, performing sea lions, 1900 (LOC 2002719126).
- Conrad Baumann, specimens of penmanship, about 1620 (Met 345657).
- Book of Palmistry, a tobacco card, 1896 (Met 712552, W. Duke, Sons & Co.).
- Music, from the Tarocchi, before 1467 (Cleveland 1924.432.26), captioned "1460s".
- After Chardin, The House of Cards, about 1737 (Cleveland 1995.265, engraved by Pierre Filloeuil).
- Nasta’liq calligraphy, Sayyid Amir ’Ali, mid-17th century (Met 453983).
- The Ant Nebula, Hubble Space Telescope (NASA PIA04216).
- Flights over elephants, a Forepaugh & Sells circus poster, about 1899 (LOC 2019636335).
- Teapot in the form of a cabbage, about 1760 (Met 197582).
- A ticket to Lunardi’s balloon ascension, 1784 (LOC 2002717338).
- The central market at Gothenburg, a Keystone stereograph, 1906 (LOC 2006683822).
- Toulouse-Lautrec, At the Circus: Equestrienne, 1899 (AIC 41315).
- The Comet of 1811, published by T. Moon (AIC 89985).
- Andries Stock, Fortune-Teller, about 1608 (AIC 40598).

The Hix Bros. circus poster (LOC 2019634240) is dated 1970–80 by the Library; it is listed there with no known
restrictions, which is the licence recorded in CREDITS.md.
