/**
 * Each transaction's announced amount as a number of US dollars, for placing it on a log axis and setting its
 * figure's width. The text a reader sees is always the deal record's own (`deal.tomb.amount`); these are the same
 * amounts, already published there.
 *
 * `usdInWords` prints any dollar value the way the Deals axis reads it ("$50", "$3.2 thousand", "$955 billion"), in
 * the reader's language: the number through `Intl.NumberFormat` for the page's locale (pass `i18n.language`, which
 * the server and the client agree on, so hydration prints the same text), the dollar sign and the unit word through
 * `t()`.
 */
import type { DealId } from '@/lib/rmh-capital/ids';
import { formatNumber } from '@/lib/core/format';
import type { CapT } from './t';

export const DEAL_AMOUNT_USD: Record<DealId, number> = {
  'rmh-pmc': 300e6,
  'rmh-studios': 50,
  nvidiamd: 955e9,
  'tibetan-buddhism': 35e6,
  'university-of-minnesota': 225e6,
};

/**
 * A dollar value split into a short number and a power of a thousand: one decimal under ten, whole numbers above
 * (`3.2` thousand, `955` billion), carried into the next unit when rounding reaches a thousand. `scale` is 0
 * (dollars) to 4 (trillions).
 */
export function usdParts(v: number): { n: number; scale: 0 | 1 | 2 | 3 | 4 } {
  let i = v >= 1e12 ? 4 : v >= 1e9 ? 3 : v >= 1e6 ? 2 : v >= 1e3 ? 1 : 0;
  const n = v / 10 ** (3 * i);
  let s = n < 9.95 ? Math.round(n * 10) / 10 : Math.round(n);
  if (s >= 1000 && i < 4) {
    i += 1;
    s = 1;
  }
  return { n: s, scale: i as 0 | 1 | 2 | 3 | 4 };
}

/** A dollar value in words, in `locale`: "$50", "$3.2 thousand", "$955 billion". */
export function usdInWords(t: CapT, v: number, locale: string): string {
  const { n, scale } = usdParts(v);
  const amount = formatNumber(n, locale || 'en', { maximumFractionDigits: 1 });
  const units = [
    '',
    t('ax-deals-unit-thousand', { ns: 'c-rmh-capital', defaultValue: 'thousand' }),
    t('tomb-unit-million', { ns: 'c-rmh-capital', defaultValue: 'million' }),
    t('tomb-unit-billion', { ns: 'c-rmh-capital', defaultValue: 'billion' }),
    t('amount-unit-trillion', { ns: 'c-rmh-capital', defaultValue: 'trillion' }),
  ];
  const unit = units[scale];
  return unit
    ? t('ax-chrome-usd-unit', { ns: 'c-rmh-capital', defaultValue: '${{amount}} {{unit}}', amount, unit })
    : t('ax-chrome-usd', { ns: 'c-rmh-capital', defaultValue: '${{amount}}', amount });
}
