/**
 * Private dining, the maximalist redesign: the words the banquet page adds. Captions of its twenty-three pictures (each
 * from its museum or library record), the Swedish table customs and the Göteborg lines (real, sourced in
 * `sources/private.md`), and the house's own toasts and deposit lines (invented, internal to the restaurant, and
 * consistent with `lib/rebar-rutabaga/dining.ts` and the four steps).
 *
 * Every string goes through `t()` with a literal key and default, in the `c-rebar-rutabaga` namespace.
 */
import type { TFunction } from 'i18next';
import type { Occasion } from '@/lib/rebar-rutabaga/private-table';

export type PrivatePic =
  | 'grapes'
  | 'ladle'
  | 'key'
  | 'coin'
  | 'purse'
  | 'hals'
  | 'deheem'
  | 'flegel'
  | 'meissonnier'
  | 'auguste'
  | 'boyvin'
  | 'strada'
  | 'gumley'
  | 'brass'
  | 'festoon'
  | 'eagle'
  | 'peacock'
  | 'pineapple'
  | 'horn'
  | 'lute'
  | 'flame'
  | 'harbour'
  | 'toast'
  | 'lobster'
  | 'tulips'
  | 'fireworks'
  | 'rose'
  | 'candlesticks'
  | 'snyders'
  | 'diningroom'
  | 'garthwaite'
  | 'linen'
  | 'bnapkin'
  | 'orion'
  | 'napkin'
  | 'senses'
  | 'oudry'
  | 'moillon'
  | 'partridge'
  | 'centerpiece'
  | 'export'
  | 'siren'
  | 'boulton'
  | 'schongauer'
  | 'parrot'
  | 'hurdygurdy'
  | 'dusart'
  | 'goblet'
  | 'dice'
  | 'nautilus'
  | 'shell'
  | 'pheasant'
  | 'verdure'
  | 'fishmarket'
  | 'square'
  | 'market'
  | 'crayfish'
  | 'punch'
  | 'dietzsch'
  | 'bosschaert'
  | 'peeters'
  | 'tulipvase'
  | 'luster'
  | 'salt'
  | 'orionflame'
  | 'moreau'
  | 'hiroshige';

/** What each captioned picture is, as its record says. Background papers and some cut-outs go uncaptioned (CREDITS.md). */
export function privateCaptions(t: TFunction): Partial<Record<PrivatePic, string>> {
  return {
    hals: t('private.max.capHals', { ns: 'c-rebar-rutabaga', defaultValue: 'Dirck Hals, A Banquet, 1628.' }),
    deheem: t('private.max.capDeheem', { ns: 'c-rebar-rutabaga', defaultValue: 'Jan Davidsz de Heem, Still Life, a Banqueting Scene, about 1640.' }),
    flegel: t('private.max.capFlegel', { ns: 'c-rebar-rutabaga', defaultValue: 'Georg Flegel, Still Life, about 1625 to 1630.' }),
    meissonnier: t('private.max.capMeissonnier', { ns: 'c-rebar-rutabaga', defaultValue: 'Juste-Aurèle Meissonnier, a centrepiece and tureen, engraved 1746.' }),
    auguste: t('private.max.capAuguste', { ns: 'c-rebar-rutabaga', defaultValue: 'Henri Auguste, design for a covered tureen, about 1770 to 1800.' }),
    boyvin: t('private.max.capBoyvin', { ns: 'c-rebar-rutabaga', defaultValue: 'René Boyvin, a salt cellar with Neptune, engraving.' }),
    strada: t('private.max.capStrada', { ns: 'c-rebar-rutabaga', defaultValue: 'Ottavio Strada, design for a salt cellar and a tazza.' }),
    gumley: t('private.max.capGumley', { ns: 'c-rebar-rutabaga', defaultValue: 'John Gumley, gilt chandelier, about 1710 to 1715.' }),
    brass: t('private.max.capBrass', { ns: 'c-rebar-rutabaga', defaultValue: 'A Netherlandish brass chandelier, second half of the 1600s.' }),
    festoon: t('private.max.capFestoon', { ns: 'c-rebar-rutabaga', defaultValue: 'René Boyvin, a festoon of flowers.' }),
    eagle: t('private.max.capEagle', { ns: 'c-rebar-rutabaga', defaultValue: 'An eagle on a festoon of flowers, printed sheet, about 1800.' }),
    peacock: t('private.max.capPeacock', { ns: 'c-rebar-rutabaga', defaultValue: 'Meissen porcelain peacock, 1741.' }),
    pineapple: t('private.max.capPineapple', { ns: 'c-rebar-rutabaga', defaultValue: 'Caspar Beutmüller the Younger, pineapple cup, 1600s.' }),
    horn: t('private.max.capHorn', { ns: 'c-rebar-rutabaga', defaultValue: 'A Danish drinking horn, 1800s, after one of the 1400s.' }),
    flame: t('private.max.capFlame', { ns: 'c-rebar-rutabaga',
      defaultValue: 'A candle flame in normal gravity, and one in microgravity burning as a dim blue dome. NASA Glenn.',
    }),
    harbour: t('private.max.capHarbour', { ns: 'c-rebar-rutabaga', defaultValue: 'Harbour of Göteborg from Hinriksberg, stereograph, 1905.' }),
    toast: t('private.max.capToast', { ns: 'c-rebar-rutabaga', defaultValue: '“A health to the traveller”, Hinriksberg over Göteborg harbour, stereograph, 1905.' }),
    lobster: t('private.max.capLobster', { ns: 'c-rebar-rutabaga', defaultValue: 'Bronze lobster, Padua, about 1500 to 1550.' }),
    tulips: t('private.max.capTulips', { ns: 'c-rebar-rutabaga', defaultValue: 'Jacob Marrel, four tulips, about 1635 to 1645.' }),
    fireworks: t('private.max.capFireworks', { ns: 'c-rebar-rutabaga', defaultValue: 'Fireworks over Nuremberg, 1659, engraving.' }),
    rose: t('private.max.capRose', { ns: 'c-rebar-rutabaga', defaultValue: 'Pierre-Joseph Redouté, the Frankfurt rose, from Les Roses, 1817 to 1824.' }),
    candlesticks: t('private.max.capCandlesticks', { ns: 'c-rebar-rutabaga', defaultValue: 'Juste-Aurèle Meissonnier, a pair of candlesticks, about 1740.' }),
    snyders: t('private.max.capSnyders', { ns: 'c-rebar-rutabaga', defaultValue: 'Frans Snyders, still life with game, fruit and vegetables in a market, 1614.' }),
    diningroom: t('private.max.capDiningroom', { ns: 'c-rebar-rutabaga', defaultValue: 'A Thorne miniature room, an English dining room of 1770 to 1790, built about 1937.' }),
    oudry: t('private.max.capOudry', { ns: 'c-rebar-rutabaga', defaultValue: 'Jean-Baptiste Oudry, still life with a monkey, fruit and flowers, 1724.' }),
    moillon: t('private.max.capMoillon', { ns: 'c-rebar-rutabaga', defaultValue: 'Louise Moillon, a basket of fruit and a bunch of asparagus, 1630.' }),
    partridge: t('private.max.capPartridge', { ns: 'c-rebar-rutabaga', defaultValue: 'Meissen partridge tureen, about 1748.' }),
    centerpiece: t('private.max.capCenterpiece', { ns: 'c-rebar-rutabaga', defaultValue: 'John Bridge, a silver centrepiece, 1824 to 1825.' }),
    export: t('private.max.capExport', { ns: 'c-rebar-rutabaga', defaultValue: 'A covered tureen made in China for the American market, about 1787 to 1790.' }),
    siren: t('private.max.capSiren', { ns: 'c-rebar-rutabaga', defaultValue: 'Workshop of Severo da Ravenna, a candelabrum shaped as a siren, about 1520.' }),
    boulton: t('private.max.capBoulton', { ns: 'c-rebar-rutabaga', defaultValue: 'Matthew Boulton, candelabrum, about 1770.' }),
    schongauer: t('private.max.capSchongauer', { ns: 'c-rebar-rutabaga', defaultValue: 'Martin Schongauer, a vine ornament with parrots, before 1474.' }),
    parrot: t('private.max.capParrot', { ns: 'c-rebar-rutabaga', defaultValue: 'Wilhelm Schimmel, a carved parrot, 1870 to 1890.' }),
    hurdygurdy: t('private.max.capHurdygurdy', { ns: 'c-rebar-rutabaga', defaultValue: 'Cornelis Visscher, The Hurdy-Gurdy Player, 1648 to 1658.' }),
    dusart: t('private.max.capDusart', { ns: 'c-rebar-rutabaga', defaultValue: 'Cornelis Dusart, a violin player seated in the inn, 1685.' }),
    goblet: t('private.max.capGoblet', { ns: 'c-rebar-rutabaga', defaultValue: 'A glass goblet, probably Venice, 1550 to 1600.' }),
    dice: t('private.max.capDice', { ns: 'c-rebar-rutabaga', defaultValue: 'A gaming goblet with glass dice, Bohemia, late 1600s.' }),
    shell: t('private.max.capShell', { ns: 'c-rebar-rutabaga', defaultValue: 'Rembrandt, The Shell, 1650.' }),
    pheasant: t('private.max.capPheasant', { ns: 'c-rebar-rutabaga', defaultValue: 'Hiroshige, a golden pheasant in snow, about 1840.' }),
    fishmarket: t('private.max.capFishmarket', { ns: 'c-rebar-rutabaga', defaultValue: 'The fish market, Göteborg, stereograph, 1901.' }),
    square: t('private.max.capSquare', { ns: 'c-rebar-rutabaga', defaultValue: 'Gustav Adolfs torg, Göteborg, stereograph, 1901.' }),
    market: t('private.max.capMarket', { ns: 'c-rebar-rutabaga', defaultValue: 'The central market at Göteborg, stereograph, 1906.' }),
    crayfish: t('private.max.capCrayfish', { ns: 'c-rebar-rutabaga', defaultValue: 'A Moche crayfish ornament, 500s to 600s.' }),
    punch: t('private.max.capPunch', { ns: 'c-rebar-rutabaga', defaultValue: 'Adrian Bancker, punch bowl, about 1750.' }),
    dietzsch: t('private.max.capDietzsch', { ns: 'c-rebar-rutabaga', defaultValue: 'Barbara Regina Dietzsch, a tulip, a tiger moth and a beetle, about 1750.' }),
    bosschaert: t('private.max.capBosschaert', { ns: 'c-rebar-rutabaga', defaultValue: 'Ambrosius Bosschaert the Elder, flowers in a roemer, about 1620.' }),
    peeters: t('private.max.capPeeters', { ns: 'c-rebar-rutabaga', defaultValue: 'Clara Peeters, a bouquet of flowers, about 1612.' }),
    luster: t('private.max.capLuster', { ns: 'c-rebar-rutabaga', defaultValue: 'A Lüsterweibchen, the figure from a horn chandelier, 1500s.' }),
    orion: t('private.max.capOrion', { ns: 'c-rebar-rutabaga', defaultValue: 'Hubble, a bow shock round a young star in the Orion Nebula, 1999.' }),
    orionflame: t('private.max.capOrionflame', { ns: 'c-rebar-rutabaga', defaultValue: 'WISE, the Flame Nebula in Orion’s belt, 2010.' }),
    moreau: t('private.max.capMoreau', { ns: 'c-rebar-rutabaga', defaultValue: 'Jean-Michel Moreau, fireworks of 21 January 1782.' }),
    hiroshige: t('private.max.capHiroshige', { ns: 'c-rebar-rutabaga', defaultValue: 'Hiroshige, fireworks at Ryōgoku, 1858.' }),
    verdure: t('private.max.capVerdure', { ns: 'c-rebar-rutabaga', defaultValue: 'Jean Démosthène Dugourc, The Pheasants, about 1799.' }),
  };
}

/** The house's toast for each occasion. House words, not a custom. */
export function houseToast(o: Occasion, t: TFunction): { name: string; toast: string; who: string } {
  switch (o) {
    case 'birthday':
      return {
        name: t('private.max.occBirthday', { ns: 'c-rebar-rutabaga', defaultValue: 'A birthday' }),
        toast: t('private.max.toastBirthday', { ns: 'c-rebar-rutabaga', defaultValue: 'To one more year at the table, and to a cook who will never ask your age. Skål.' }),
        who: t('private.max.whoBirthday', { ns: 'c-rebar-rutabaga', defaultValue: 'The pastry cook writes the name on the gravel course in burnt sugar.' }),
      };
    case 'wedding':
      return {
        name: t('private.max.occWedding', { ns: 'c-rebar-rutabaga', defaultValue: 'A wedding' }),
        toast: t('private.max.toastWedding', { ns: 'c-rebar-rutabaga', defaultValue: 'To the two of you, and to every dinner after this one. Skål.' }),
        who: t('private.max.whoWedding', { ns: 'c-rebar-rutabaga', defaultValue: 'The pair sit at the middle of the long side, under the brightest candle.' }),
      };
    case 'company':
      return {
        name: t('private.max.occCompany', { ns: 'c-rebar-rutabaga', defaultValue: 'A company dinner' }),
        toast: t('private.max.toastCompany', { ns: 'c-rebar-rutabaga', defaultValue: 'To the work that brought us here, and to leaving it at the door tonight. Skål.' }),
        who: t('private.max.whoCompany', { ns: 'c-rebar-rutabaga', defaultValue: 'No slides and no screen. The room has no socket on the table side.' }),
      };
    case 'farewell':
      return {
        name: t('private.max.occFarewell', { ns: 'c-rebar-rutabaga', defaultValue: 'A farewell' }),
        toast: t('private.max.toastFarewell', { ns: 'c-rebar-rutabaga', defaultValue: 'To the one who is leaving, and to the chair we keep for the return. Skål.' }),
        who: t('private.max.whoFarewell', { ns: 'c-rebar-rutabaga', defaultValue: 'The guest of honour leaves with the menu card, signed by the brigade.' }),
      };
  }
}

/** How Sweden raises a glass, and Göteborg at table. Real; sources in `sources/private.md`. */
export function tableCustoms(t: TFunction): { id: string; head: string; body: string }[] {
  return [
    {
      id: 'skal',
      head: t('private.max.custSkalHead', { ns: 'c-rebar-rutabaga', defaultValue: 'Skål' }),
      body: t('private.max.custSkal', { ns: 'c-rebar-rutabaga', defaultValue: 'The Swedish toast means bowl, after the drinking vessels it was once said over.' }),
    },
    {
      id: 'tap',
      head: t('private.max.custTapHead', { ns: 'c-rebar-rutabaga', defaultValue: 'The spoon on the glass' }),
      body: t('private.max.custTap', { ns: 'c-rebar-rutabaga', defaultValue: 'A speech starts with the speaker tapping a spoon or a knife on a glass for silence, and ends in a skål.' }),
    },
    {
      id: 'welcome',
      head: t('private.max.custWelcomeHead', { ns: 'c-rebar-rutabaga', defaultValue: 'Välkomsttal' }),
      body: t('private.max.custWelcome', { ns: 'c-rebar-rutabaga', defaultValue: 'The host gives the welcome speech once the guests are seated and their glasses filled.' }),
    },
    {
      id: 'thanks',
      head: t('private.max.custThanksHead', { ns: 'c-rebar-rutabaga', defaultValue: 'Tacktal' }),
      body: t('private.max.custThanks', { ns: 'c-rebar-rutabaga', defaultValue: 'At a formal dinner the thank-you speech is given by the man seated to the hostess’s left.' }),
    },
    {
      id: 'helan',
      head: t('private.max.custHelanHead', { ns: 'c-rebar-rutabaga', defaultValue: 'Helan går' }),
      body: t('private.max.custHelan', { ns: 'c-rebar-rutabaga',
        defaultValue:
          'A snapsvisa, a drinking song, sung for the first glass of spirits at a seated dinner. Helan, the whole, is the first glass and halvan, the half, the second. One early mention is in an operetta of 1843.',
      }),
    },
    {
      id: 'charter',
      head: t('private.max.custCharterHead', { ns: 'c-rebar-rutabaga', defaultValue: 'Göteborg, 1621' }),
      body: t('private.max.custCharter', { ns: 'c-rebar-rutabaga', defaultValue: 'King Gustavus Adolphus founded the city by royal charter in 1621, as a fortified trading town.' }),
    },
    {
      id: 'jubilee',
      head: t('private.max.custJubileeHead', { ns: 'c-rebar-rutabaga', defaultValue: 'The jubilee, 1923' }),
      body: t('private.max.custJubilee', { ns: 'c-rebar-rutabaga',
        defaultValue:
          'For its three hundredth year the city held the Jubilee Exhibition, from 8 May to 30 September 1923. Liseberg opened with it and drew over 800,000 visitors in just over a month, so it stayed.',
      }),
    },
  ];
}

/** What the deposit covers. House lines; the refund rule is the third step's. */
export function depositLines(t: TFunction, dep: string, price: string): { id: string; head: string; body: string }[] {
  return [
    {
      id: 'room',
      head: t('private.max.depRoomHead', { ns: 'c-rebar-rutabaga', defaultValue: 'The room' }),
      body: t('private.max.depRoom', { ns: 'c-rebar-rutabaga', defaultValue: 'Held for you alone that night. Nobody else is booked into it, and the door stays closed.' }),
    },
    {
      id: 'produce',
      head: t('private.max.depProduceHead', { ns: 'c-rebar-rutabaga', defaultValue: 'The shopping' }),
      body: t('private.max.depProduce', { ns: 'c-rebar-rutabaga', defaultValue: 'Ten days before, the kitchen orders for your final number, and plans the bath from your list of allergies.' }),
    },
    {
      id: 'bill',
      head: t('private.max.depBillHead', { ns: 'c-rebar-rutabaga', defaultValue: 'The bill' }),
      body: t('private.max.depBill', { ns: 'c-rebar-rutabaga', defaultValue: 'On the night it comes off the bill, so {{dep}} of every {{price}} is already paid.', dep, price }),
    },
    {
      id: 'refund',
      head: t('private.max.depRefundHead', { ns: 'c-rebar-rutabaga', defaultValue: 'The way back' }),
      body: t('private.max.depRefund', { ns: 'c-rebar-rutabaga', defaultValue: 'Refundable in full up to fourteen days before. After that it pays for what was bought.' }),
    },
  ];
}
