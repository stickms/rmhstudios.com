/**
 * The rooms page's new words (the maximalist redesign, "Rooms"), as literal `t()` calls so the extractor sees them:
 * each room's constellation and why, its acoustics, its seats, its light at seven in the evening and a line of its
 * history, and the sky band's words. Acoustics, light through the room's openings and the history lines are house facts
 * (invented, internal to the restaurant, consistent with copy.ts, plan.ts and dining.ts); the constellations, their
 * stars and the sun are outside facts, sourced in `sources/rooms.md`.
 */
import type { TFunction } from 'i18next';
import type { RoomId } from '@/lib/rebar-rutabaga/plan';
import type { Light } from '@/lib/rebar-rutabaga/rooms-sky';

export interface RoomNotes {
  /** Why this constellation (real: what it depicts; house: why it fits the room). */
  why: string;
  acoustics: string;
  /** The light through the room's own openings, with the sun up or down at 19:00. */
  lightUp: string;
  lightDown: string;
  history: string;
}

export function roomNotes(id: RoomId, t: TFunction): RoomNotes {
  switch (id) {
    case 'weighbridge':
      return {
        why: t('c-rebar-rutabaga:rooms.max.whyBridge', {
          defaultValue: 'Libra, the scales. Every lorry of bar crossed this platform twice, once full and once empty, and was weighed both times.',
        }),
        acoustics: t('c-rebar-rutabaga:rooms.max.acousticsBridge', {
          defaultValue: 'Hard and bright. Concrete, steel and the lorry door, so a voice carries the length of the lobby. It is where we say good evening.',
        }),
        lightUp: t('c-rebar-rutabaga:rooms.max.lightUpBridge', {
          defaultValue: 'Daylight through the glass in the lorry door, low and level across the scale.',
        }),
        lightDown: t('c-rebar-rutabaga:rooms.max.lightDownBridge', {
          defaultValue: 'The street lamps through the glass in the lorry door, and one lamp over the scale.',
        }),
        history: t('c-rebar-rutabaga:rooms.max.historyBridge', {
          defaultValue: 'Set into the slab in 1963 with the hall. It still reads to ten kilograms; since 2021 the display has been covered.',
        }),
      };
    case 'hall':
      return {
        why: t('c-rebar-rutabaga:rooms.max.whyHall', {
          defaultValue: 'Fornax, the furnace. Lacaille first called it the chemical furnace; this was the foundry, and its kitchen is a chemist’s.',
        }),
        acoustics: t('c-rebar-rutabaga:rooms.max.acousticsHall', {
          defaultValue: 'Quiet for its size. Wool felt hangs in the roof trusses, so the sound of a table stays at that table.',
        }),
        lightUp: t('c-rebar-rutabaga:rooms.max.lightUpHall', {
          defaultValue: 'Daylight still in the roof glass above the crane rail, under twenty-four bulbs at nine per cent.',
        }),
        lightDown: t('c-rebar-rutabaga:rooms.max.lightDownHall', {
          defaultValue: 'The roof glass is black. Twenty-four bulbs at nine per cent and one candle on each table.',
        }),
        history: t('c-rebar-rutabaga:rooms.max.historyHall', {
          defaultValue: 'Cages were bent here from 1963 to 1998, two shifts and sixty men in 1971. On opening night in 2021 it seated twenty-two.',
        }),
      };
    case 'bath':
      return {
        why: t('c-rebar-rutabaga:rooms.max.whyBath', {
          defaultValue: 'Aquarius, the water-carrier, pouring from a jar. Every course is lowered into this water before it is anything else.',
        }),
        acoustics: t('c-rebar-rutabaga:rooms.max.acousticsBath', {
          defaultValue: 'Sealed behind glass. From the hall it is silent; standing beside it you hear only the circulator turning the water over.',
        }),
        lightUp: t('c-rebar-rutabaga:rooms.max.lightUpBath', {
          defaultValue: 'Lit from under the water, the same at noon as at midnight. The bath keeps no time of day.',
        }),
        lightDown: t('c-rebar-rutabaga:rooms.max.lightDownBath', {
          defaultValue: 'Lit from under the water, the same at noon as at midnight. The bath keeps no time of day.',
        }),
        history: t('c-rebar-rutabaga:rooms.max.historyBath', {
          defaultValue: 'It opened out of sight in 2021. Guests kept getting up to watch, so it moved to the north wall, behind glass.',
        }),
      };
    case 'patterns':
      return {
        why: t('c-rebar-rutabaga:rooms.max.whyPatterns', {
          defaultValue: 'Norma, the set square and rule, one of Lacaille’s draughtsman’s tools. This room kept the patterns every bar was bent to.',
        }),
        acoustics: t('c-rebar-rutabaga:rooms.max.acousticsPatterns', {
          defaultValue: 'Dry and close. Two hundred and twelve plywood templates break up every echo, so ten voices at one table stay ten voices.',
        }),
        lightUp: t('c-rebar-rutabaga:rooms.max.lightUpPatterns', {
          defaultValue: 'Daylight from one high window over the templates, and the table’s own candles.',
        }),
        lightDown: t('c-rebar-rutabaga:rooms.max.lightDownPatterns', {
          defaultValue: 'The table’s own candles, one between every two guests, and the templates’ shadows on the walls.',
        }),
        history: t('c-rebar-rutabaga:rooms.max.historyPatterns', {
          defaultValue: 'The foundry’s template room from 1963. When the last cage left in 1998 the templates stayed, in the order they were last used.',
        }),
      };
  }
}

/** The twilight band, as words. */
export function lightName(l: Light, t: TFunction): string {
  switch (l) {
    case 'day':
      return t('c-rebar-rutabaga:rooms.max.bandDay', { defaultValue: 'daylight' });
    case 'low':
      return t('c-rebar-rutabaga:rooms.max.bandLow', { defaultValue: 'a low sun' });
    case 'civil':
      return t('c-rebar-rutabaga:rooms.max.bandCivil', { defaultValue: 'civil twilight' });
    case 'nautical':
      return t('c-rebar-rutabaga:rooms.max.bandNautical', { defaultValue: 'nautical twilight' });
    case 'astronomical':
      return t('c-rebar-rutabaga:rooms.max.bandAstro', { defaultValue: 'astronomical twilight' });
    default:
      return t('c-rebar-rutabaga:rooms.max.bandNight', { defaultValue: 'full night' });
  }
}

/** Captions of the pictures (outside facts: what each one is). */
export function roomsCaptions(t: TFunction) {
  return {
    libra: t('c-rebar-rutabaga:rooms.max.capLibra', { defaultValue: 'Libra, from Urania’s Mirror, engraved by Sidney Hall, London, 1824' }),
    fornax: t('c-rebar-rutabaga:rooms.max.capFornax', { defaultValue: 'Fornax Chemica, the chemical furnace, from Urania’s Mirror, 1824' }),
    aquarius: t('c-rebar-rutabaga:rooms.max.capAquarius', { defaultValue: 'Aquarius, from Urania’s Mirror, 1824' }),
    patternshop: t('c-rebar-rutabaga:rooms.max.capPatternshop', {
      defaultValue: 'A pattern shop’s north elevation, Lutzenberger Foundry, New Iberia, Louisiana. Historic American Buildings Survey. Not our building.',
    }),
  };
}
