import { describe, expect, it } from 'vitest';
import { checkPrice, checkQty, formatDec, fromUnits, toUnits } from '../decimal';
import { estimateFee, tierForVolume } from '../fees';

describe('decimal strings', () => {
  it('parses into integer units without floats', () => {
    expect(toUnits('182.44', 2)).toBe(18244);
    expect(toUnits('0.1', 4)).toBe(1000);
    expect(toUnits('3', 4)).toBe(30000);
    expect(toUnits('1.50', 0)).toBeNull();
    expect(toUnits('1.00', 0)).toBe(1);
    expect(toUnits('0.12345', 4)).toBeNull();
    expect(toUnits('1e3', 2)).toBeNull();
    expect(toUnits('-2.5', 2)).toBe(-250);
  });

  it('formats back with exact places and grouping', () => {
    expect(fromUnits(18244, 2)).toBe('182.44');
    expect(fromUnits(5, 4)).toBe('0.0005');
    expect(fromUnits(-7, 2)).toBe('-0.07');
    expect(formatDec('104220.18', 2)).toBe('104,220.18');
    expect(formatDec('1234567', 0)).toBe('1,234,567');
    expect(formatDec('2.5', 4)).toBe('2.5000');
    expect(formatDec('117', 2, { signed: true })).toBe('+117.00');
    expect(formatDec('-0.5', 2, { signed: true })).toBe('−0.50');
    expect(formatDec('9999999999.995', 2)).toBe('10,000,000,000.00');
    expect(formatDec(null, 2)).toBe('–');
  });
});

describe('ticket validation', () => {
  it('holds a price to the tick size', () => {
    expect(checkPrice('182.44', '0.01')).toEqual({ ok: true, units: 18244 });
    expect(checkPrice('182.445', '0.01').ok).toBe(false);
    expect(checkPrice('182.45', '0.05')).toEqual({ ok: true, units: 18245 });
    expect(checkPrice('182.46', '0.05').ok).toBe(false);
    expect(checkPrice('0', '0.01').ok).toBe(false);
    expect(checkPrice('abc', '0.01').ok).toBe(false);
  });

  it('holds a quantity to qtyDecimals', () => {
    expect(checkQty('50', 0)).toEqual({ ok: true, units: 50 });
    expect(checkQty('50.5', 0).ok).toBe(false);
    expect(checkQty('1.2345', 4)).toEqual({ ok: true, units: 12345 });
    expect(checkQty('1.23456', 4).ok).toBe(false);
    expect(checkQty('0', 4).ok).toBe(false);
  });
});

describe('fee estimate (spec tier table)', () => {
  it('charges stocks per share, rounded up to a cent', () => {
    // Tier 0 taker $0.0040/share: 50 shares = $0.20
    expect(estimateFee({ kind: 'stock', tier: 0, liquidity: 'taker', price: '182.44', qty: '50', qtyDecimals: 0 })).toBe('0.20');
    // Tier 0 maker $0.0010/share: 5 shares = $0.005 -> 1 cent
    expect(estimateFee({ kind: 'stock', tier: 0, liquidity: 'maker', price: '182.44', qty: '5', qtyDecimals: 0 })).toBe('0.01');
    // Tier 2 maker is free; taker $0.0020: 1,000 shares = $2.00
    expect(estimateFee({ kind: 'stock', tier: 2, liquidity: 'maker', price: '182.44', qty: '1000', qtyDecimals: 0 })).toBe('0.00');
    expect(estimateFee({ kind: 'stock', tier: 2, liquidity: 'taker', price: '182.44', qty: '1000', qtyDecimals: 0 })).toBe('2.00');
  });

  it('charges crypto a share of notional, rounded up to a cent', () => {
    // 1,000 RMHC @ 3.21 = 3,210.00; tier 0 taker 0.15% = 4.815 -> 4.82
    expect(estimateFee({ kind: 'crypto', tier: 0, liquidity: 'taker', price: '3.21', qty: '1000', qtyDecimals: 4 })).toBe('4.82');
    // tier 0 maker 0.05% = 1.605 -> 1.61
    expect(estimateFee({ kind: 'crypto', tier: 0, liquidity: 'maker', price: '3.21', qty: '1000', qtyDecimals: 4 })).toBe('1.61');
    // tier 3: maker 0, taker 0.05% = 1.605 -> 1.61
    expect(estimateFee({ kind: 'crypto', tier: 3, liquidity: 'maker', price: '3.21', qty: '1000', qtyDecimals: 4 })).toBe('0.00');
    expect(estimateFee({ kind: 'crypto', tier: 3, liquidity: 'taker', price: '3.21', qty: '1000', qtyDecimals: 4 })).toBe('1.61');
    // fractional qty: 0.0001 HODL @ 87.50 = 0.00875 notional -> rounds up to 0.01; fee 1 cent minimum when non-zero
    expect(estimateFee({ kind: 'crypto', tier: 1, liquidity: 'taker', price: '87.50', qty: '0.0001', qtyDecimals: 4 })).toBe('0.01');
  });

  it('refuses to estimate an unparseable ticket', () => {
    expect(estimateFee({ kind: 'stock', tier: 0, liquidity: 'taker', price: '', qty: '5', qtyDecimals: 0 })).toBeNull();
    expect(estimateFee({ kind: 'stock', tier: 0, liquidity: 'taker', price: '10', qty: '0.5', qtyDecimals: 0 })).toBeNull();
  });

  it('maps 30-day volume to the tier', () => {
    expect(tierForVolume(999_999)).toBe(0);
    expect(tierForVolume(1_000_000)).toBe(1);
    expect(tierForVolume(10_000_000)).toBe(2);
    expect(tierForVolume(50_000_000)).toBe(3);
  });
});
