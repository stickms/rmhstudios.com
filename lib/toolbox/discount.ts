/** Sale price: up to two discounts taken one after the other, then sales tax on what is left. */

export interface SaleInput {
  original: number;
  discountPercent: number;
  /** A second discount, taken off the already reduced price (a coupon on a sale). */
  extraPercent?: number;
  taxPercent?: number;
}

export interface SaleResult {
  afterDiscount: number;
  /** What the discounts took off, before tax. */
  savings: number;
  /** All discounts together as a percentage of the original price. */
  savingsPercent: number;
  tax: number;
  total: number;
}

export function salePrice(input: SaleInput): SaleResult {
  const { original, discountPercent, extraPercent = 0, taxPercent = 0 } = input;
  const afterFirst = original * (1 - discountPercent / 100);
  const afterDiscount = afterFirst * (1 - extraPercent / 100);
  const tax = afterDiscount * (taxPercent / 100);
  return {
    afterDiscount,
    savings: original - afterDiscount,
    savingsPercent: original === 0 ? 0 : ((original - afterDiscount) / original) * 100,
    tax,
    total: afterDiscount + tax,
  };
}

export function validateSale(input: SaleInput): 'ok' | 'original' | 'discount' | 'extra' | 'tax' {
  const bad = (n: number | undefined, min: number, max: number) =>
    n !== undefined && (!Number.isFinite(n) || n < min || n > max);
  if (!Number.isFinite(input.original) || input.original < 0) return 'original';
  if (bad(input.discountPercent, 0, 100)) return 'discount';
  if (bad(input.extraPercent, 0, 100)) return 'extra';
  if (bad(input.taxPercent, 0, 100)) return 'tax';
  return 'ok';
}
