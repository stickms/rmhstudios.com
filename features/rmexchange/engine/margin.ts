/**
 * Short-sale margin, as the engine applies it (spec "Shorting and margin"), for the ticket's preview.
 * Integer cents and quantity units throughout; the engine stays the authority.
 */
import { PRICE_DECIMALS, toUnits } from './decimal';
import type { Account, Dec } from './types';

/** Initial margin on a short, % of its value; the proceeds are 100 of it. */
export const INITIAL_MARGIN_PCT = 150;
/** Equity must stay at or above this % of the shorts' market value. */
export const MAINTENANCE_PCT = 30;

const cents = (d: Dec | null | undefined) => (d ? (toUnits(d, PRICE_DECIMALS) ?? 0) : 0);

export interface ShortPreview {
  /** Quantity (units) of the sell that opens a short; 0 when the sell is covered by the long. */
  shortUnits: number;
  /** Free cash the short needs: 50% of its value at the price (cents). */
  required: number;
  /** Free cash now (cents). */
  available: number;
  /** Collateral the short will lock: its proceeds plus `required` (cents). */
  locked: number;
  /** Estimated buy-in price for the whole short in this symbol after the order, others held still (cents). */
  buyInPx: number | null;
  enough: boolean;
}

/**
 * What a sell of `qtyUnits` at `priceCents` would do to margin. `heldUnits` is the member's position in the
 * symbol (negative when short).
 */
export function shortPreview(args: {
  qtyUnits: number;
  priceCents: number;
  heldUnits: number;
  qtyDecimals: number;
  account: Pick<Account, 'equity' | 'shortValue' | 'available' | 'cash' | 'reserved'> | null;
}): ShortPreview {
  const { qtyUnits, priceCents, heldUnits, qtyDecimals, account } = args;
  const scale = 10 ** qtyDecimals;
  const shortUnits = Math.max(0, qtyUnits - Math.max(0, heldUnits));
  const value = Math.ceil((priceCents * shortUnits) / scale);
  const required = Math.ceil((value * (INITIAL_MARGIN_PCT - 100)) / 100);
  const available = account ? (account.available !== undefined ? cents(account.available) : cents(account.cash) - cents(account.reserved)) : 0;
  let buyInPx: number | null = null;
  if (account && shortUnits > 0) {
    // After the order the symbol's short is Q (units); other shorts are held at their value. The buy-in
    // price P solves E - Q(P - px)/s = 0.3 (SV_other + Q P / s).
    const q = shortUnits + Math.max(0, -heldUnits);
    const equity = cents(account.equity);
    const otherShorts = Math.max(0, cents(account.shortValue) - Math.ceil((priceCents * Math.max(0, -heldUnits)) / scale));
    const num = (equity + (priceCents * q) / scale - (MAINTENANCE_PCT / 100) * otherShorts) * scale;
    buyInPx = Math.floor(num / (((100 + MAINTENANCE_PCT) / 100) * q));
  }
  return { shortUnits, required, available, locked: value + required, buyInPx, enough: required <= available };
}
