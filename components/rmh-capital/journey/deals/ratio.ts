/**
 * Comparing two transactions: how many times one amount is the other, in plain words. Pure, so it is tested without a
 * page. The words reuse the axis's own unit words (thousand, million, billion, trillion) through `t()`.
 */
import { formatNumber } from '@/lib/core/format';
import { usdParts } from '../../content/amounts';
import type { CapT } from '../../content/t';

/** Closer than this, two amounts are the same size for the sentence's sake. */
export const SAME_WITHIN = 1.05;

export interface Ratio {
  /** `1` when `a` is the larger, `-1` when `b` is, `0` when they are about equal. */
  larger: 1 | -1 | 0;
  /** The larger amount over the smaller: 1 or more. */
  ratio: number;
}

/** How many times the larger of two amounts is the smaller. Throws on an amount that is not above zero. */
export function ratioOf(a: number, b: number): Ratio {
  if (!(a > 0) || !(b > 0) || !Number.isFinite(a) || !Number.isFinite(b)) throw new RangeError('amounts must be above zero');
  const ratio = Math.max(a, b) / Math.min(a, b);
  return { larger: ratio < SAME_WITHIN ? 0 : a > b ? 1 : -1, ratio };
}

/** A ratio in words, in `locale`: "6.4", "2.5 thousand", "19 billion". */
export function ratioWords(t: CapT, ratio: number, locale: string): string {
  const { n, scale } = usdParts(ratio);
  const amount = formatNumber(n, locale || 'en', { maximumFractionDigits: 1 });
  const units = [
    '',
    t('ax-deals-unit-thousand', { ns: 'c-rmh-capital', defaultValue: 'thousand' }),
    t('tomb-unit-million', { ns: 'c-rmh-capital', defaultValue: 'million' }),
    t('tomb-unit-billion', { ns: 'c-rmh-capital', defaultValue: 'billion' }),
    t('amount-unit-trillion', { ns: 'c-rmh-capital', defaultValue: 'trillion' }),
  ];
  const unit = units[scale];
  return unit ? t('ax-deals-ratio-unit', { ns: 'c-rmh-capital', defaultValue: '{{amount}} {{unit}}', amount, unit }) : amount;
}
