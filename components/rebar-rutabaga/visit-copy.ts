/**
 * The Visit page's new words (the maximalist redesign, "Visit"), as literal `t()` calls so the extractor sees them:
 * the stops, the landmarks, the parking and toll note, the sunset and a note for each season, and the caption of each
 * captioned picture. Outside facts are sourced in `sources/visit.md`; house facts (marked there) follow `copy.ts` and
 * `lib/rebar-rutabaga/hours.ts`.
 */
import type { TFunction } from 'i18next';
import type { LandmarkId, Mode } from '@/lib/rebar-rutabaga/visit-way';
import type { Season } from '@/lib/rebar-rutabaga/home-almanac';

export function modeName(mode: Mode, t: TFunction): string {
  switch (mode) {
    case 'tram':
      return t('c-rebar-rutabaga:visit.max.modeTram', { defaultValue: 'Tram' });
    case 'bus':
      return t('c-rebar-rutabaga:visit.max.modeBus', { defaultValue: 'Bus' });
    case 'boat':
      return t('c-rebar-rutabaga:visit.max.modeBoat', { defaultValue: 'Ferry' });
  }
}

/** A landmark's name and its one line. */
export function landmarkText(id: LandmarkId, t: TFunction): { name: string; line: string } {
  switch (id) {
    case 'stenpiren':
      return {
        name: t('c-rebar-rutabaga:visit.max.lmStenpirenName', { defaultValue: 'Stenpiren' }),
        line: t('c-rebar-rutabaga:visit.max.lmStenpiren', {
          defaultValue: 'The stone pier, built in 1844 and 1845. Every archipelago boat once left from here; the river ferries still do.',
        }),
      };
    case 'feskekorka':
      return {
        name: t('c-rebar-rutabaga:visit.max.lmFeskeName', { defaultValue: 'Feskekôrka' }),
        line: t('c-rebar-rutabaga:visit.max.lmFeske', { defaultValue: 'The fish market hall, shaped like a church. Opened on 1 November 1874.' }),
      };
    case 'stadsmuseum':
      return {
        name: t('c-rebar-rutabaga:visit.max.lmMuseumName', { defaultValue: 'Göteborgs stadsmuseum' }),
        line: t('c-rebar-rutabaga:visit.max.lmMuseum', {
          defaultValue: 'The city museum, in the East India House, built from 1747 to 1762 for the Swedish East India Company.',
        }),
      };
    case 'domkyrkan':
      return {
        name: t('c-rebar-rutabaga:visit.max.lmDomName', { defaultValue: 'Gustavi domkyrka' }),
        line: t('c-rebar-rutabaga:visit.max.lmDom', { defaultValue: 'The cathedral, by Carl Wilhelm Carlberg, consecrated on 21 May 1815.' }),
      };
    case 'viking':
      return {
        name: t('c-rebar-rutabaga:visit.max.lmVikingName', { defaultValue: 'Barken Viking' }),
        line: t('c-rebar-rutabaga:visit.max.lmViking', {
          defaultValue: 'A four-masted steel barque, built in Copenhagen in 1906, moored in Göteborg since 1950 and now a hotel.',
        }),
      };
    case 'lappstiftet':
      return {
        name: t('c-rebar-rutabaga:visit.max.lmLipName', { defaultValue: 'Lilla Bommen, “the Lipstick”' }),
        line: t('c-rebar-rutabaga:visit.max.lmLip', { defaultValue: 'Ralph Erskine’s red and white tower, 86 metres to the spire, finished in 1989.' }),
      };
  }
}

export function seasonName(s: Season, t: TFunction): string {
  switch (s) {
    case 'spring':
      return t('c-rebar-rutabaga:visit.max.spring', { defaultValue: 'Spring' });
    case 'summer':
      return t('c-rebar-rutabaga:visit.max.summer', { defaultValue: 'Summer' });
    case 'autumn':
      return t('c-rebar-rutabaga:visit.max.autumn', { defaultValue: 'Autumn' });
    case 'winter':
      return t('c-rebar-rutabaga:visit.max.winter', { defaultValue: 'Winter' });
  }
}

/** The house's note for a season (house facts from copy.ts and hours.ts). */
export function seasonNote(s: Season, t: TFunction): string {
  switch (s) {
    case 'spring':
      return t('c-rebar-rutabaga:visit.max.springNote', {
        defaultValue: 'The birch sap runs in April, eleven days of it. Come early and walk the quay in the light.',
      });
    case 'summer':
      return t('c-rebar-rutabaga:visit.max.summerNote', {
        defaultValue: 'We are shut all of July and the week of midsummer. In June the second seating leaves in daylight.',
      });
    case 'autumn':
      return t('c-rebar-rutabaga:visit.max.autumnNote', {
        defaultValue: 'Oysters come back in October. The wind comes up the river from the sea; bring a coat for the quay.',
      });
    case 'winter':
      return t('c-rebar-rutabaga:visit.max.winterNote', {
        defaultValue: 'Closed from 22 December to 7 January. The doors open in the dark, and the river ferries run all winter.',
      });
  }
}

/** The sunset on the day a season turns, as a line. */
export function seasonSunLine(s: Season, time: string, t: TFunction): string {
  switch (s) {
    case 'spring':
      return t('c-rebar-rutabaga:visit.max.springSun', { defaultValue: 'Sunset on the March equinox: {{time}}.', time });
    case 'summer':
      return t('c-rebar-rutabaga:visit.max.summerSun', { defaultValue: 'Sunset on the June solstice: {{time}}.', time });
    case 'autumn':
      return t('c-rebar-rutabaga:visit.max.autumnSun', { defaultValue: 'Sunset on the September equinox: {{time}}.', time });
    case 'winter':
      return t('c-rebar-rutabaga:visit.max.winterSun', { defaultValue: 'Sunset on the December solstice: {{time}}.', time });
  }
}

export type VisitPic =
  | 'packhus'
  | 'hamngatorne'
  | 'gustavadolf'
  | 'lindholmen'
  | 'calypso'
  | 'boattrain'
  | 'jamaica'
  | 'ticket'
  | 'map1755'
  | 'geese'
  | 'storacanal'
  | 'farewell'
  | 'poseidon'
  | 'mitsuke'
  | 'aurora'
  | 'timetable'
  | 'brewer'
  | 'gull';

/** Captions: what each captioned picture is, from its record (sources in the folder's CREDITS.md). */
export function visitCaptions(t: TFunction): Record<VisitPic, string> {
  return {
    packhus: t('c-rebar-rutabaga:visit.max.capPackhus', { defaultValue: 'Packhusplatsen, three hundred metres from the door, on an old postcard.' }),
    hamngatorne: t('c-rebar-rutabaga:visit.max.capHamngator', { defaultValue: 'Norra and Södra Hamngatan along the Great Harbour Canal, a photochrom by Photoglob.' }),
    gustavadolf: t('c-rebar-rutabaga:visit.max.capGustav', { defaultValue: 'Gustaf Adolfs torg on a colour postcard.' }),
    lindholmen: t('c-rebar-rutabaga:visit.max.capLindholmen', { defaultValue: 'The harbour seen from the Lindholmen shipyards, a stereograph.' }),
    calypso: t('c-rebar-rutabaga:visit.max.capCalypso', { defaultValue: 'Emigrants boarding the Wilson Line steamer Calypso at Göteborg, for England and America.' }),
    boattrain: t('c-rebar-rutabaga:visit.max.capBoattrain', { defaultValue: 'The Boat Train, a Boston and Maine Railroad poster by Charles W. Holmes.' }),
    jamaica: t('c-rebar-rutabaga:visit.max.capJamaica', { defaultValue: 'Jamaica, the gem of the tropics. A steamship lines’ poster.' }),
    ticket: t('c-rebar-rutabaga:visit.max.capTicket', {
      defaultValue: 'A 20 öre ticket of Göteborgs Spårvägar from the 1950s. Photograph by R. Henrik Nilsson, CC BY 4.0.',
    }),
    map1755: t('c-rebar-rutabaga:visit.max.capMap1755', { defaultValue: 'Staden Götheborg in 1755, inside its star-shaped walls. Göteborgs stadsmuseum.' }),
    geese: t('c-rebar-rutabaga:visit.max.capGeese', { defaultValue: 'Wild Geese, from a screen by Kano Sanraku (1559 to 1635).' }),
    storacanal: t('c-rebar-rutabaga:visit.max.capCanal', { defaultValue: 'Looking east along the Stora Hamnkanalen, a stereograph.' }),
    farewell: t('c-rebar-rutabaga:visit.max.capFarewell', { defaultValue: 'Farewell to home: emigrants on a steamer at Göteborg, bound for England and America.' }),
    poseidon: t('c-rebar-rutabaga:visit.max.capPoseidon', { defaultValue: 'Carl Milles’s Poseidon on Götaplatsen, on a colour postcard.' }),
    mitsuke: t('c-rebar-rutabaga:visit.max.capMitsuke', { defaultValue: 'Hiroshige, the ferry over the Tenryu at Mitsuke, from the Tokaido stations.' }),
    aurora: t('c-rebar-rutabaga:visit.max.capAurora', { defaultValue: 'The northern lights over the Earth, photographed from the International Space Station.' }),
    timetable: t('c-rebar-rutabaga:visit.max.capTimetable', { defaultValue: 'Consolidated railroad timetables, a broadsheet in the Library of Congress.' }),
    brewer: t('c-rebar-rutabaga:visit.max.capBrewer', { defaultValue: 'The ship John W. Brewer under full sail, about 1845.' }),
    gull: t('c-rebar-rutabaga:visit.max.capGull', { defaultValue: 'Audubon’s Black-backed Gull, from The Birds of America.' }),
  };
}
