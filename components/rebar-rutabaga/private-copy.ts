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
    hals: t('private.max.capHals', { defaultValue: 'Dirck Hals, A Banquet, 1628.' }),
    deheem: t('private.max.capDeheem', { defaultValue: 'Jan Davidsz de Heem, Still Life, a Banqueting Scene, about 1640.' }),
    flegel: t('private.max.capFlegel', { defaultValue: 'Georg Flegel, Still Life, about 1625 to 1630.' }),
    meissonnier: t('private.max.capMeissonnier', { defaultValue: 'Juste-Aurèle Meissonnier, a centrepiece and tureen, engraved 1746.' }),
    auguste: t('private.max.capAuguste', { defaultValue: 'Henri Auguste, design for a covered tureen, about 1770 to 1800.' }),
    boyvin: t('private.max.capBoyvin', { defaultValue: 'René Boyvin, a salt cellar with Neptune, engraving.' }),
    strada: t('private.max.capStrada', { defaultValue: 'Ottavio Strada, design for a salt cellar and a tazza.' }),
    gumley: t('private.max.capGumley', { defaultValue: 'John Gumley, gilt chandelier, about 1710 to 1715.' }),
    brass: t('private.max.capBrass', { defaultValue: 'A Netherlandish brass chandelier, second half of the 1600s.' }),
    festoon: t('private.max.capFestoon', { defaultValue: 'René Boyvin, a festoon of flowers.' }),
    eagle: t('private.max.capEagle', { defaultValue: 'An eagle on a festoon of flowers, printed sheet, about 1800.' }),
    peacock: t('private.max.capPeacock', { defaultValue: 'Meissen porcelain peacock, 1741.' }),
    pineapple: t('private.max.capPineapple', { defaultValue: 'Caspar Beutmüller the Younger, pineapple cup, 1600s.' }),
    horn: t('private.max.capHorn', { defaultValue: 'A Danish drinking horn, 1800s, after one of the 1400s.' }),
    flame: t('private.max.capFlame', {
      defaultValue: 'A candle flame in normal gravity, and one in microgravity burning as a dim blue dome. NASA Glenn.',
    }),
    harbour: t('private.max.capHarbour', { defaultValue: 'Harbour of Göteborg from Hinriksberg, stereograph, 1905.' }),
    toast: t('private.max.capToast', { defaultValue: '“A health to the traveller”, Hinriksberg over Göteborg harbour, stereograph, 1905.' }),
    lobster: t('private.max.capLobster', { defaultValue: 'Bronze lobster, Padua, about 1500 to 1550.' }),
    tulips: t('private.max.capTulips', { defaultValue: 'Jacob Marrel, four tulips, about 1635 to 1645.' }),
    fireworks: t('private.max.capFireworks', { defaultValue: 'Fireworks over Nuremberg, 1659, engraving.' }),
    rose: t('private.max.capRose', { defaultValue: 'Pierre-Joseph Redouté, the Frankfurt rose, from Les Roses, 1817 to 1824.' }),
    candlesticks: t('private.max.capCandlesticks', { defaultValue: 'Juste-Aurèle Meissonnier, a pair of candlesticks, about 1740.' }),
    snyders: t('private.max.capSnyders', { defaultValue: 'Frans Snyders, still life with game, fruit and vegetables in a market, 1614.' }),
    diningroom: t('private.max.capDiningroom', { defaultValue: 'A Thorne miniature room, an English dining room of 1770 to 1790, built about 1937.' }),
    oudry: t('private.max.capOudry', { defaultValue: 'Jean-Baptiste Oudry, still life with a monkey, fruit and flowers, 1724.' }),
    moillon: t('private.max.capMoillon', { defaultValue: 'Louise Moillon, a basket of fruit and a bunch of asparagus, 1630.' }),
    partridge: t('private.max.capPartridge', { defaultValue: 'Meissen partridge tureen, about 1748.' }),
    centerpiece: t('private.max.capCenterpiece', { defaultValue: 'John Bridge, a silver centrepiece, 1824 to 1825.' }),
    export: t('private.max.capExport', { defaultValue: 'A covered tureen made in China for the American market, about 1787 to 1790.' }),
    siren: t('private.max.capSiren', { defaultValue: 'Workshop of Severo da Ravenna, a candelabrum shaped as a siren, about 1520.' }),
    boulton: t('private.max.capBoulton', { defaultValue: 'Matthew Boulton, candelabrum, about 1770.' }),
    schongauer: t('private.max.capSchongauer', { defaultValue: 'Martin Schongauer, a vine ornament with parrots, before 1474.' }),
    parrot: t('private.max.capParrot', { defaultValue: 'Wilhelm Schimmel, a carved parrot, 1870 to 1890.' }),
    hurdygurdy: t('private.max.capHurdygurdy', { defaultValue: 'Cornelis Visscher, The Hurdy-Gurdy Player, 1648 to 1658.' }),
    dusart: t('private.max.capDusart', { defaultValue: 'Cornelis Dusart, a violin player seated in the inn, 1685.' }),
    goblet: t('private.max.capGoblet', { defaultValue: 'A glass goblet, probably Venice, 1550 to 1600.' }),
    dice: t('private.max.capDice', { defaultValue: 'A gaming goblet with glass dice, Bohemia, late 1600s.' }),
    shell: t('private.max.capShell', { defaultValue: 'Rembrandt, The Shell, 1650.' }),
    pheasant: t('private.max.capPheasant', { defaultValue: 'Hiroshige, a golden pheasant in snow, about 1840.' }),
    fishmarket: t('private.max.capFishmarket', { defaultValue: 'The fish market, Göteborg, stereograph, 1901.' }),
    square: t('private.max.capSquare', { defaultValue: 'Gustav Adolfs torg, Göteborg, stereograph, 1901.' }),
    market: t('private.max.capMarket', { defaultValue: 'The central market at Göteborg, stereograph, 1906.' }),
    crayfish: t('private.max.capCrayfish', { defaultValue: 'A Moche crayfish ornament, 500s to 600s.' }),
    punch: t('private.max.capPunch', { defaultValue: 'Adrian Bancker, punch bowl, about 1750.' }),
    dietzsch: t('private.max.capDietzsch', { defaultValue: 'Barbara Regina Dietzsch, a tulip, a tiger moth and a beetle, about 1750.' }),
    bosschaert: t('private.max.capBosschaert', { defaultValue: 'Ambrosius Bosschaert the Elder, flowers in a roemer, about 1620.' }),
    peeters: t('private.max.capPeeters', { defaultValue: 'Clara Peeters, a bouquet of flowers, about 1612.' }),
    luster: t('private.max.capLuster', { defaultValue: 'A Lüsterweibchen, the figure from a horn chandelier, 1500s.' }),
    orion: t('private.max.capOrion', { defaultValue: 'Hubble, a bow shock round a young star in the Orion Nebula, 1999.' }),
    orionflame: t('private.max.capOrionflame', { defaultValue: 'WISE, the Flame Nebula in Orion’s belt, 2010.' }),
    moreau: t('private.max.capMoreau', { defaultValue: 'Jean-Michel Moreau, fireworks of 21 January 1782.' }),
    hiroshige: t('private.max.capHiroshige', { defaultValue: 'Hiroshige, fireworks at Ryōgoku, 1858.' }),
    verdure: t('private.max.capVerdure', { defaultValue: 'Jean Démosthène Dugourc, The Pheasants, about 1799.' }),
  };
}

/** The house's toast for each occasion. House words, not a custom. */
export function houseToast(o: Occasion, t: TFunction): { name: string; toast: string; who: string } {
  switch (o) {
    case 'birthday':
      return {
        name: t('private.max.occBirthday', { defaultValue: 'A birthday' }),
        toast: t('private.max.toastBirthday', { defaultValue: 'To one more year at the table, and to a cook who will never ask your age. Skål.' }),
        who: t('private.max.whoBirthday', { defaultValue: 'The pastry cook writes the name on the gravel course in burnt sugar.' }),
      };
    case 'wedding':
      return {
        name: t('private.max.occWedding', { defaultValue: 'A wedding' }),
        toast: t('private.max.toastWedding', { defaultValue: 'To the two of you, and to every dinner after this one. Skål.' }),
        who: t('private.max.whoWedding', { defaultValue: 'The pair sit at the middle of the long side, under the brightest candle.' }),
      };
    case 'company':
      return {
        name: t('private.max.occCompany', { defaultValue: 'A company dinner' }),
        toast: t('private.max.toastCompany', { defaultValue: 'To the work that brought us here, and to leaving it at the door tonight. Skål.' }),
        who: t('private.max.whoCompany', { defaultValue: 'No slides and no screen. The room has no socket on the table side.' }),
      };
    case 'farewell':
      return {
        name: t('private.max.occFarewell', { defaultValue: 'A farewell' }),
        toast: t('private.max.toastFarewell', { defaultValue: 'To the one who is leaving, and to the chair we keep for the return. Skål.' }),
        who: t('private.max.whoFarewell', { defaultValue: 'The guest of honour leaves with the menu card, signed by the brigade.' }),
      };
  }
}

/** How Sweden raises a glass, and Göteborg at table. Real; sources in `sources/private.md`. */
export function tableCustoms(t: TFunction): { id: string; head: string; body: string }[] {
  return [
    {
      id: 'skal',
      head: t('private.max.custSkalHead', { defaultValue: 'Skål' }),
      body: t('private.max.custSkal', { defaultValue: 'The Swedish toast means bowl, after the drinking vessels it was once said over.' }),
    },
    {
      id: 'tap',
      head: t('private.max.custTapHead', { defaultValue: 'The spoon on the glass' }),
      body: t('private.max.custTap', { defaultValue: 'A speech starts with the speaker tapping a spoon or a knife on a glass for silence, and ends in a skål.' }),
    },
    {
      id: 'welcome',
      head: t('private.max.custWelcomeHead', { defaultValue: 'Välkomsttal' }),
      body: t('private.max.custWelcome', { defaultValue: 'The host gives the welcome speech once the guests are seated and their glasses filled.' }),
    },
    {
      id: 'thanks',
      head: t('private.max.custThanksHead', { defaultValue: 'Tacktal' }),
      body: t('private.max.custThanks', { defaultValue: 'At a formal dinner the thank-you speech is given by the man seated to the hostess’s left.' }),
    },
    {
      id: 'helan',
      head: t('private.max.custHelanHead', { defaultValue: 'Helan går' }),
      body: t('private.max.custHelan', {
        defaultValue:
          'A snapsvisa, a drinking song, sung for the first glass of spirits at a seated dinner. Helan, the whole, is the first glass and halvan, the half, the second. One early mention is in an operetta of 1843.',
      }),
    },
    {
      id: 'charter',
      head: t('private.max.custCharterHead', { defaultValue: 'Göteborg, 1621' }),
      body: t('private.max.custCharter', { defaultValue: 'King Gustavus Adolphus founded the city by royal charter in 1621, as a fortified trading town.' }),
    },
    {
      id: 'jubilee',
      head: t('private.max.custJubileeHead', { defaultValue: 'The jubilee, 1923' }),
      body: t('private.max.custJubilee', {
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
      head: t('private.max.depRoomHead', { defaultValue: 'The room' }),
      body: t('private.max.depRoom', { defaultValue: 'Held for you alone that night. Nobody else is booked into it, and the door stays closed.' }),
    },
    {
      id: 'produce',
      head: t('private.max.depProduceHead', { defaultValue: 'The shopping' }),
      body: t('private.max.depProduce', { defaultValue: 'Ten days before, the kitchen orders for your final number, and plans the bath from your list of allergies.' }),
    },
    {
      id: 'bill',
      head: t('private.max.depBillHead', { defaultValue: 'The bill' }),
      body: t('private.max.depBill', { defaultValue: 'On the night it comes off the bill, so {{dep}} of every {{price}} is already paid.', dep, price }),
    },
    {
      id: 'refund',
      head: t('private.max.depRefundHead', { defaultValue: 'The way back' }),
      body: t('private.max.depRefund', { defaultValue: 'Refundable in full up to fourteen days before. After that it pays for what was bought.' }),
    },
  ];
}
