/**
 * Words for the maximalist reservations page (docs/superpowers/specs/2026-12-17-rebar-rutabaga-maximalist-design.md,
 * "Reservations") that are looked up by an id: the Moon's eight phases, the English name of every crop in Arla's
 * Swedish calendar, the house's reason for each of the five rules, and the captions of the pictures that carry one.
 * Every string is a literal `t()` key with its literal default, in `c-rebar-rutabaga`. Sources:
 * `sources/reservations.md`.
 */
import type { TFunction } from 'i18next';
import type { MoonPhase } from '@/lib/rebar-rutabaga/home-almanac';
import type { ProduceId } from '@/lib/rebar-rutabaga/reservations-almanac';

export function moonName(p: MoonPhase, t: TFunction): string {
  switch (p) {
    case 'new':
      return t('c-rebar-rutabaga:reservations.max.moonNew', { defaultValue: 'New moon' });
    case 'waxing-crescent':
      return t('c-rebar-rutabaga:reservations.max.moonWaxCres', { defaultValue: 'Waxing crescent' });
    case 'first-quarter':
      return t('c-rebar-rutabaga:reservations.max.moonFirst', { defaultValue: 'First quarter' });
    case 'waxing-gibbous':
      return t('c-rebar-rutabaga:reservations.max.moonWaxGib', { defaultValue: 'Waxing gibbous' });
    case 'full':
      return t('c-rebar-rutabaga:reservations.max.moonFull', { defaultValue: 'Full moon' });
    case 'waning-gibbous':
      return t('c-rebar-rutabaga:reservations.max.moonWanGib', { defaultValue: 'Waning gibbous' });
    case 'last-quarter':
      return t('c-rebar-rutabaga:reservations.max.moonLast', { defaultValue: 'Last quarter' });
    case 'waning-crescent':
      return t('c-rebar-rutabaga:reservations.max.moonWanCres', { defaultValue: 'Waning crescent' });
  }
}

/** The English name of a crop in the Swedish calendar. */
export function produceGloss(id: ProduceId, t: TFunction): string {
  switch (id) {
    case 'brysselkal':
      return t('c-rebar-rutabaga:reservations.max.p.brysselkal', { defaultValue: 'Brussels sprouts' });
    case 'champinjon':
      return t('c-rebar-rutabaga:reservations.max.p.champinjon', { defaultValue: 'button mushrooms' });
    case 'gronkal':
      return t('c-rebar-rutabaga:reservations.max.p.gronkal', { defaultValue: 'kale' });
    case 'jordartskocka':
      return t('c-rebar-rutabaga:reservations.max.p.jordartskocka', { defaultValue: 'Jerusalem artichoke' });
    case 'kalrot':
      return t('c-rebar-rutabaga:reservations.max.p.kalrot', { defaultValue: 'rutabaga' });
    case 'lok':
      return t('c-rebar-rutabaga:reservations.max.p.lok', { defaultValue: 'onions' });
    case 'morot':
      return t('c-rebar-rutabaga:reservations.max.p.morot', { defaultValue: 'carrots' });
    case 'vitkal':
      return t('c-rebar-rutabaga:reservations.max.p.vitkal', { defaultValue: 'white cabbage' });
    case 'palsternacka':
      return t('c-rebar-rutabaga:reservations.max.p.palsternacka', { defaultValue: 'parsnip' });
    case 'potatis':
      return t('c-rebar-rutabaga:reservations.max.p.potatis', { defaultValue: 'potatoes' });
    case 'rotselleri':
      return t('c-rebar-rutabaga:reservations.max.p.rotselleri', { defaultValue: 'celeriac' });
    case 'rattika':
      return t('c-rebar-rutabaga:reservations.max.p.rattika', { defaultValue: 'black radish' });
    case 'rodbeta':
      return t('c-rebar-rutabaga:reservations.max.p.rodbeta', { defaultValue: 'beetroot' });
    case 'pepparrot':
      return t('c-rebar-rutabaga:reservations.max.p.pepparrot', { defaultValue: 'horseradish' });
    case 'polkabeta':
      return t('c-rebar-rutabaga:reservations.max.p.polkabeta', { defaultValue: 'Chioggia beet' });
    case 'rodkal':
      return t('c-rebar-rutabaga:reservations.max.p.rodkal', { defaultValue: 'red cabbage' });
    case 'gulbeta':
      return t('c-rebar-rutabaga:reservations.max.p.gulbeta', { defaultValue: 'golden beet' });
    case 'persiljerot':
      return t('c-rebar-rutabaga:reservations.max.p.persiljerot', { defaultValue: 'parsley root' });
    case 'gurka':
      return t('c-rebar-rutabaga:reservations.max.p.gurka', { defaultValue: 'cucumber' });
    case 'aubergine':
      return t('c-rebar-rutabaga:reservations.max.p.aubergine', { defaultValue: 'aubergine' });
    case 'nasslor':
      return t('c-rebar-rutabaga:reservations.max.p.nasslor', { defaultValue: 'nettles' });
    case 'persilja':
      return t('c-rebar-rutabaga:reservations.max.p.persilja', { defaultValue: 'parsley' });
    case 'purjolok':
      return t('c-rebar-rutabaga:reservations.max.p.purjolok', { defaultValue: 'leeks' });
    case 'rabarber':
      return t('c-rebar-rutabaga:reservations.max.p.rabarber', { defaultValue: 'rhubarb' });
    case 'ramslok':
      return t('c-rebar-rutabaga:reservations.max.p.ramslok', { defaultValue: 'wild garlic' });
    case 'sparris':
      return t('c-rebar-rutabaga:reservations.max.p.sparris', { defaultValue: 'asparagus' });
    case 'tomat':
      return t('c-rebar-rutabaga:reservations.max.p.tomat', { defaultValue: 'tomatoes' });
    case 'apple':
      return t('c-rebar-rutabaga:reservations.max.p.apple', { defaultValue: 'apples' });
    case 'farskpotatis':
      return t('c-rebar-rutabaga:reservations.max.p.farskpotatis', { defaultValue: 'new potatoes' });
    case 'graslok':
      return t('c-rebar-rutabaga:reservations.max.p.graslok', { defaultValue: 'chives' });
    case 'ruccola':
      return t('c-rebar-rutabaga:reservations.max.p.ruccola', { defaultValue: 'rocket' });
    case 'radisor':
      return t('c-rebar-rutabaga:reservations.max.p.radisor', { defaultValue: 'radishes' });
    case 'spenat':
      return t('c-rebar-rutabaga:reservations.max.p.spenat', { defaultValue: 'spinach' });
    case 'spetskal':
      return t('c-rebar-rutabaga:reservations.max.p.spetskal', { defaultValue: 'pointed cabbage' });
    case 'blomkal':
      return t('c-rebar-rutabaga:reservations.max.p.blomkal', { defaultValue: 'cauliflower' });
    case 'broccoli':
      return t('c-rebar-rutabaga:reservations.max.p.broccoli', { defaultValue: 'broccoli' });
    case 'chili':
      return t('c-rebar-rutabaga:reservations.max.p.chili', { defaultValue: 'chillies' });
    case 'dill':
      return t('c-rebar-rutabaga:reservations.max.p.dill', { defaultValue: 'dill' });
    case 'flader':
      return t('c-rebar-rutabaga:reservations.max.p.flader', { defaultValue: 'elderflower' });
    case 'fankal':
      return t('c-rebar-rutabaga:reservations.max.p.fankal', { defaultValue: 'fennel' });
    case 'jordgubbar':
      return t('c-rebar-rutabaga:reservations.max.p.jordgubbar', { defaultValue: 'strawberries' });
    case 'selleri':
      return t('c-rebar-rutabaga:reservations.max.p.selleri', { defaultValue: 'celery' });
    case 'arter':
      return t('c-rebar-rutabaga:reservations.max.p.arter', { defaultValue: 'peas' });
    case 'bigarraer':
      return t('c-rebar-rutabaga:reservations.max.p.bigarraer', { defaultValue: 'sweet cherries' });
    case 'blabar':
      return t('c-rebar-rutabaga:reservations.max.p.blabar', { defaultValue: 'bilberries' });
    case 'bondbona':
      return t('c-rebar-rutabaga:reservations.max.p.bondbona', { defaultValue: 'broad beans' });
    case 'brytbona':
      return t('c-rebar-rutabaga:reservations.max.p.brytbona', { defaultValue: 'green beans' });
    case 'fikon':
      return t('c-rebar-rutabaga:reservations.max.p.fikon', { defaultValue: 'figs' });
    case 'hallon':
      return t('c-rebar-rutabaga:reservations.max.p.hallon', { defaultValue: 'raspberries' });
    case 'kantareller':
      return t('c-rebar-rutabaga:reservations.max.p.kantareller', { defaultValue: 'chanterelles' });
    case 'kronartskocka':
      return t('c-rebar-rutabaga:reservations.max.p.kronartskocka', { defaultValue: 'globe artichoke' });
    case 'korsbar':
      return t('c-rebar-rutabaga:reservations.max.p.korsbar', { defaultValue: 'cherries' });
    case 'savoykal':
      return t('c-rebar-rutabaga:reservations.max.p.savoykal', { defaultValue: 'savoy cabbage' });
    case 'sockerarta':
      return t('c-rebar-rutabaga:reservations.max.p.sockerarta', { defaultValue: 'sugar snap peas' });
    case 'zucchini':
      return t('c-rebar-rutabaga:reservations.max.p.zucchini', { defaultValue: 'courgettes' });
    case 'havtorn':
      return t('c-rebar-rutabaga:reservations.max.p.havtorn', { defaultValue: 'sea buckthorn' });
    case 'karljohan':
      return t('c-rebar-rutabaga:reservations.max.p.karljohan', { defaultValue: 'porcini' });
    case 'krondill':
      return t('c-rebar-rutabaga:reservations.max.p.krondill', { defaultValue: 'crown dill' });
    case 'lingon':
      return t('c-rebar-rutabaga:reservations.max.p.lingon', { defaultValue: 'lingonberries' });
    case 'majrova':
      return t('c-rebar-rutabaga:reservations.max.p.majrova', { defaultValue: 'May turnips' });
    case 'majs':
      return t('c-rebar-rutabaga:reservations.max.p.majs', { defaultValue: 'sweetcorn' });
    case 'plommon':
      return t('c-rebar-rutabaga:reservations.max.p.plommon', { defaultValue: 'plums' });
    case 'squash':
      return t('c-rebar-rutabaga:reservations.max.p.squash', { defaultValue: 'squash' });
    case 'kalrabbi':
      return t('c-rebar-rutabaga:reservations.max.p.kalrabbi', { defaultValue: 'kohlrabi' });
    case 'pumpa':
      return t('c-rebar-rutabaga:reservations.max.p.pumpa', { defaultValue: 'pumpkin' });
    case 'kastanjer':
      return t('c-rebar-rutabaga:reservations.max.p.kastanjer', { defaultValue: 'chestnuts' });
    case 'nypon':
      return t('c-rebar-rutabaga:reservations.max.p.nypon', { defaultValue: 'rose hips' });
    case 'paron':
      return t('c-rebar-rutabaga:reservations.max.p.paron', { defaultValue: 'pears' });
    case 'sallat':
      return t('c-rebar-rutabaga:reservations.max.p.sallat', { defaultValue: 'lettuce' });
    case 'stjalkselleri':
      return t('c-rebar-rutabaga:reservations.max.p.stjalkselleri', { defaultValue: 'celery stalks' });
    case 'gullok':
      return t('c-rebar-rutabaga:reservations.max.p.gullok', { defaultValue: 'yellow onions' });
    case 'rodlok':
      return t('c-rebar-rutabaga:reservations.max.p.rodlok', { defaultValue: 'red onions' });
    case 'svartrot':
      return t('c-rebar-rutabaga:reservations.max.p.svartrot', { defaultValue: 'black salsify' });
    case 'endive':
      return t('c-rebar-rutabaga:reservations.max.p.endive', { defaultValue: 'endive' });
  }
}

/** The house's reason for each rule, written in the margin beside it. House facts, not outside ones. */
export function ruleNote(id: string, t: TFunction): string {
  switch (id) {
    case 'allergies':
      return t('c-rebar-rutabaga:reservations.max.why.allergies', {
        defaultValue: 'The bath is made at three. A note on the booking reaches it in time; a word at the table arrives two hours late.',
      });
    case 'lateness':
      return t('c-rebar-rutabaga:reservations.max.why.lateness', {
        defaultValue: 'Nine courses run to the minute for two hours and fifty minutes, and the second seating sits down at 20:45.',
      });
    case 'children':
      return t('c-rebar-rutabaga:reservations.max.why.children', {
        defaultValue: 'The hall was built to roll steel, under a roof that sends a voice to all twenty-two chairs.',
      });
    case 'photographs':
      return t('c-rebar-rutabaga:reservations.max.why.photographs', {
        defaultValue: 'A sphere holds for about four minutes. Warm light shortens that, so the room stays dim.',
      });
    default:
      return t('c-rebar-rutabaga:reservations.max.why.floor', {
        defaultValue: 'Course nine is rolled to match the aggregate underfoot. That was the idea. Eating the floor was not.',
      });
  }
}

export type CaptionedPic =
  | 'carnivalsnow'
  | 'kinghorns'
  | 'sealions'
  | 'penmanship'
  | 'palmistry'
  | 'tarocchi'
  | 'houseofcards'
  | 'nastaliq'
  | 'antnebula'
  | 'flights'
  | 'cabbagepot'
  | 'lunardi'
  | 'market'
  | 'equestrienne'
  | 'comet1811'
  | 'fortune1608';

/** What a captioned picture is: maker, title, date, as the holding collection gives them. */
export function reservationsCaptions(t: TFunction): Record<CaptionedPic, string> {
  return {
    carnivalsnow: t('c-rebar-rutabaga:reservations.max.cap.carnivalsnow', { defaultValue: 'Paul Klee, Carnival in the Snow, 1923' }),
    kinghorns: t('c-rebar-rutabaga:reservations.max.cap.kinghorns', { defaultValue: 'King of Horns, the Cloisters playing cards, about 1475' }),
    sealions: t('c-rebar-rutabaga:reservations.max.cap.sealions', { defaultValue: 'Forepaugh & Sells Brothers, performing sea lions, 1900' }),
    penmanship: t('c-rebar-rutabaga:reservations.max.cap.penmanship', { defaultValue: 'Conrad Baumann, specimens of penmanship, about 1620' }),
    palmistry: t('c-rebar-rutabaga:reservations.max.cap.palmistry', { defaultValue: 'Book of Palmistry, a tobacco card, 1896' }),
    tarocchi: t('c-rebar-rutabaga:reservations.max.cap.tarocchi', { defaultValue: 'Music, from the Tarocchi, 1460s' }),
    houseofcards: t('c-rebar-rutabaga:reservations.max.cap.houseofcards', { defaultValue: 'After Chardin, The House of Cards, about 1737' }),
    nastaliq: t('c-rebar-rutabaga:reservations.max.cap.nastaliq', { defaultValue: 'Nasta’liq calligraphy, Sayyid Amir ’Ali, mid-1600s' }),
    antnebula: t('c-rebar-rutabaga:reservations.max.cap.antnebula', { defaultValue: 'The Ant Nebula, Hubble Space Telescope' }),
    flights: t('c-rebar-rutabaga:reservations.max.cap.flights', { defaultValue: 'Flights over elephants, a circus poster, 1899' }),
    cabbagepot: t('c-rebar-rutabaga:reservations.max.cap.cabbagepot', { defaultValue: 'Teapot in the form of a cabbage, about 1760' }),
    lunardi: t('c-rebar-rutabaga:reservations.max.cap.lunardi', { defaultValue: 'A ticket to Lunardi’s balloon ascension, 1784' }),
    market: t('c-rebar-rutabaga:reservations.max.cap.market', { defaultValue: 'Göteborg’s central market, a stereograph, 1906' }),
    equestrienne: t('c-rebar-rutabaga:reservations.max.cap.equestrienne', { defaultValue: 'Toulouse-Lautrec, At the Circus, 1899' }),
    comet1811: t('c-rebar-rutabaga:reservations.max.cap.comet1811', { defaultValue: 'The Comet of 1811, published by T. Moon' }),
    fortune1608: t('c-rebar-rutabaga:reservations.max.cap.fortune1608', { defaultValue: 'Andries Stock, The Fortune-Teller, about 1608' }),
  };
}
