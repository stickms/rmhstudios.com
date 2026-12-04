import { describe, expect, it } from 'vitest';
import { shortPreview } from '../margin';

const account = { equity: '1000.00', shortValue: '0.00', available: '1000.00', cash: '1000.00', reserved: '0.00' };

describe('short preview', () => {
  it('is no short while the sell fits the long', () => {
    const p = shortPreview({ qtyUnits: 5, priceCents: 10_000, heldUnits: 5, qtyDecimals: 0, account });
    expect(p).toMatchObject({ shortUnits: 0, required: 0, locked: 0, buyInPx: null, enough: true });
  });

  it('needs 50% of the short value in free cash and locks 150%', () => {
    // Sell 8 holding 3: closes the 3, shorts 5 at 100.00.
    const p = shortPreview({ qtyUnits: 8, priceCents: 10_000, heldUnits: 3, qtyDecimals: 0, account });
    expect(p.shortUnits).toBe(5);
    expect(p.required).toBe(25_000);
    expect(p.locked).toBe(75_000);
    expect(p.enough).toBe(true);
    expect(shortPreview({ qtyUnits: 30, priceCents: 10_000, heldUnits: 0, qtyDecimals: 0, account }).enough).toBe(false);
  });

  it('estimates the buy-in price where equity meets 30% of the short value', () => {
    // 1,000.00 equity, short 10 at 100.00: 1,000 - 10 (P - 100) = 0.3 x 10 P -> P = 153.84.
    const p = shortPreview({ qtyUnits: 10, priceCents: 10_000, heldUnits: 0, qtyDecimals: 0, account });
    expect(p.buyInPx).toBe(15_384);
    // Crypto quantities scale by 10^4 units.
    const c = shortPreview({ qtyUnits: 10_0000, priceCents: 10_000, heldUnits: 0, qtyDecimals: 4, account });
    expect(c.buyInPx).toBe(15_384);
  });

  it('counts an existing short in the same symbol', () => {
    const shorted = { ...account, shortValue: '500.00', available: '750.00' };
    // Already short 5 at 100.00; selling 5 more: Q = 10.
    const p = shortPreview({ qtyUnits: 5, priceCents: 10_000, heldUnits: -5, qtyDecimals: 0, account: shorted });
    expect(p.shortUnits).toBe(5);
    expect(p.buyInPx).toBe(15_384);
  });
});
