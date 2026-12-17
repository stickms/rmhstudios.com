# Private dining (`/rebar-rutabaga/private-dining`): where the new lines come from

The private dining page gained a menu card printed for the party's size, a note on how the table is seated, what the
deposit covers, a toast for the occasion, seven table customs and two lines of Göteborg history, and a caption on 53 of
its 67 pictures. The words are in `components/rebar-rutabaga/PrivateDiningPage.tsx` and
`components/rebar-rutabaga/private-copy.ts` (`private.max.*`). The numbers are in `lib/rebar-rutabaga/private-table.ts`,
tested in `lib/rebar-rutabaga/__tests__/private-table.test.ts` and
`components/rebar-rutabaga/__tests__/private.max.test.tsx`. Outside-world facts carry their source and the date they
were read (2026-12-17). House facts belong to the fictional restaurant. They are marked **house** and follow
`lib/rebar-rutabaga/*` and `copy.ts`.

## Computed

- The menu card (`menuCard`, `private.max.card*`): nine courses times the number of guests for the plates, eight pours
  a guest for the pairing glasses (the cellar page pours eight times for nine courses), and the trips per course as
  the guests over four. The money lines are `totalSek` from `dining.ts`, plus `WINE_PAIRING_SEK` and
  `JUICE_PAIRING_SEK` from `prices.ts`.
- The seating note (`seatingPlan`, `private.max.seatShop`, `private.max.seatHall`) repeats `placesFor`'s round robin in
  words. The shop table splits its guests between the bath side and the template wall, with `shopCandles` candles.
  The hall fills its tables in `HALL_SEATS` order, with the empty chairs counted against 22.
- The deposit's share (`depositShare`, `private.max.depShare`): `DEPOSIT_SEK` (500) over a guest's price (1,450),
  rounded to 34 per cent.

## Outside world

- "Skål" means bowl, after the drinking vessels it was once said over (`private.max.custSkal`):
  https://en.wikipedia.org/wiki/Toast_(honor), read 2026-12-17.
- A speech starts with the speaker tapping a spoon or a knife on a glass for silence, and ends in a skål. The host
  gives the welcome speech (välkomsttal) once the guests are seated and the glasses filled. At a formal dinner the
  thank-you speech (tacktal) is given by the man seated to the hostess's left (`private.max.custTap`,
  `custWelcome`, `custThanks`): The Local Sweden, "When and how should you give a speech or toast in Sweden",
  https://www.thelocal.se/20211119/when-and-how-should-you-give-a-speech-or-toast-in-sweden, read 2026-12-17.
- Helan går is a snapsvisa, a drinking song, sung for the first glass of spirits at a seated dinner. Helan, the whole,
  is the first glass and halvan, the half, the second. An early mention is in an operetta of 1843
  (`private.max.custHelan`): https://en.wikipedia.org/wiki/Helan_g%C3%A5r, read 2026-12-17.
- King Gustavus Adolphus founded Göteborg by royal charter in 1621, as a fortified trading town
  (`private.max.custCharter`): https://en.wikipedia.org/wiki/Gothenburg, read 2026-12-17.
- For its three hundredth year the city held the Jubilee Exhibition, from 8 May to 30 September 1923
  (`private.max.custJubilee`): https://en.wikipedia.org/wiki/Gothenburg_Exhibition_(1923), read 2026-12-17. Liseberg
  opened with it and drew over 800,000 visitors in just over a month, so it stayed:
  https://en.wikipedia.org/wiki/Liseberg, read 2026-12-17.

## Pictures

Every picture comes from a licence-checked source on the shelf (`docs/design-sources.md`), through a recipe in
`public/rebar-rutabaga/collage/private/images.recipes.json`. Each has a row in
`public/rebar-rutabaga/collage/private/CREDITS.md` with its source, maker, licence, page URL, date read (2026-12-17)
and treatment. Each caption (`private.max.cap*`) gives the title, maker and date as that record has them. A few
captions add a fact from the record's own page:

- The candle flame in normal gravity beside one in microgravity, NASA Glenn, GRC-1998-C-00485 ("Comparison of a
  Candle Flame burning in normal gravity or 1-G (left) and a flame burning in Microgravity").
- The Orion bow shock, PIA04227, 1999, and the Flame Nebula in Orion's belt seen by WISE, PIA13448, 2010 (NASA/JPL).
- The Göteborg stereographs, Library of Congress: the harbour and the toast at Hinriksberg (2022643604, 2022643611),
  1905. The fish market and the square (2022643605, 2022643609), 1901. The central market (2006683822), Keystone,
  about 1906.
- The bronze lobster, Padua, about 1500 to 1550, and Meissonnier's candlesticks, about 1740: Cleveland Museum of Art.

Pictures without a caption: the napkin and senses papers and the linen and damask grounds behind the words, the
Garthwaite silk strip, the grapes scroll, the Dan feast ladle, the key, the punch-marked coin and the purse. The last
five sit in the margins of the menu card and the deposit. The partridge dish, the maiolica salt cellar (Art Institute
of Chicago, 20474), the nautilus cup and the lute stand beside words with no caption, so no caption lies over them.
CREDITS.md records each.

## House

- **house**: the four toasts and their table notes (`private.max.toast*`, `private.max.who*`). The page says so
  (`private.max.toastNote`).
- **house**: the four deposit lines (`private.max.dep*`). They follow the existing step 3 (500 kronor a guest,
  refundable up to fourteen days before) and step 4 (the kitchen plans from the final number).
- **house**: two carry from the pass, two plates a hand (`CARRIERS`, `PLATES_A_HAND`). The host sits at the end nearest
  the bath door, a candle stands on every hall table, laid or not, and the room has no socket on the table side.
