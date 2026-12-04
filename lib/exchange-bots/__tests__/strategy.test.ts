import { describe, expect, it } from 'vitest';
import {
  STRATEGY_KINDS,
  effectiveDirection,
  fallbackStrategy,
  parseStrategy,
  restsLiquidity,
  shortingAvailable,
} from '../strategy';

const risk = {
  symbols: ['PEAR', 'RMHC'],
  orderPctEquity: 2,
  maxPositionPct: 10,
  holdingMinutes: 60,
  stopLossPct: 3,
  takeProfitPct: 5,
  actEverySec: 60,
  orderStyle: 'resting_limit',
};

const VALID: Record<string, object> = {
  momentum: { kind: 'momentum', ...risk, lookbackMin: 15, thresholdPct: 0.5 },
  mean_reversion: { kind: 'mean_reversion', ...risk, lookbackMin: 30, zEntry: 2 },
  breakout: { kind: 'breakout', ...risk, lookbackMin: 30, bufferPct: 0.1 },
  news_reactive: { kind: 'news_reactive', ...risk, reactWithinMin: 10, fade: true, minMovePct: 0.5 },
  dip_buyer: { kind: 'dip_buyer', ...risk, lookbackMin: 60, dropPct: 2 },
  rebalancer: { kind: 'rebalancer', ...risk, weights: { PEAR: 0.3, RMHC: 0.2 }, bandPct: 5 },
  passive_lp: { kind: 'passive_lp', ...risk, halfSpreadBps: 20, levels: 2, inventoryLimitPct: 10 },
  vibes: { kind: 'vibes', ...risk, tradeProb: 0.2 },
};

describe('parseStrategy', () => {
  it.each(STRATEGY_KINDS)('accepts a valid %s config and defaults the direction to long-only', (kind) => {
    const r = parseStrategy(VALID[kind]);
    expect(r.ok).toBe(true);
    if (r.ok) {
      expect(r.strategy.kind).toBe(kind);
      expect(r.strategy.direction).toBe('long_only');
    }
  });

  it('reads JSON out of a fenced model reply', () => {
    const r = parseStrategy('Sure! ```json\n' + JSON.stringify(VALID.momentum) + '\n``` hope that helps');
    expect(r.ok).toBe(true);
  });

  it.each([
    ['prose', 'I would buy PEAR because it looks good'],
    ['broken JSON', '{"kind": "momentum", '],
    ['an unknown kind', { ...VALID.momentum, kind: 'martingale' }],
    ['code smuggled in an extra key', { ...VALID.momentum, code: 'process.exit()' }],
    ['an unknown symbol', { ...VALID.momentum, symbols: ['GME'] }],
    ['a symbol that is the non-tradable index', { ...VALID.momentum, symbols: ['RMH20'] }],
    ['too many symbols', { ...VALID.momentum, symbols: ['PEAR', 'MHRD', 'ABIT', 'AMZM', 'NVY', 'BETA'] }],
    ['duplicate symbols', { ...VALID.momentum, symbols: ['PEAR', 'PEAR'] }],
    ['an order size past the cap', { ...VALID.momentum, orderPctEquity: 80 }],
    ['a negative stop', { ...VALID.momentum, stopLossPct: -1 }],
    ['a non-integer cadence', { ...VALID.momentum, actEverySec: 30.5 }],
    ['a cadence faster than the runner', { ...VALID.momentum, actEverySec: 1 }],
    ['NaN', { ...VALID.momentum, thresholdPct: Number.NaN }],
    ['a missing kind field', { ...VALID.momentum, lookbackMin: undefined }],
    ['weights past 1', { ...VALID.rebalancer, weights: { PEAR: 0.8, RMHC: 0.5 } }],
    ['a weight outside its symbols', { ...VALID.rebalancer, weights: { MHRD: 0.2 } }],
    ['a liquidity provider that crosses the spread', { ...VALID.passive_lp, orderStyle: 'marketable' }],
    ['an array', [VALID.momentum]],
    ['null', null],
    ['an overlong note', { ...VALID.momentum, note: 'x'.repeat(201) }],
  ])('rejects %s', (_label, input) => {
    expect(parseStrategy(input).ok).toBe(false);
  });
});

describe('shorting feature detection', () => {
  it('runs long-only until the account reports margin fields', () => {
    const r = parseStrategy({ ...VALID.momentum, direction: 'long_short' });
    expect(r.ok).toBe(true);
    if (!r.ok) return;
    const plain = { cash: '1', equity: '1', positions: [] };
    expect(shortingAvailable(plain)).toBe(false);
    expect(effectiveDirection(r.strategy, shortingAvailable(plain))).toBe('long_only');
    const margin = { ...plain, marginUsed: '0.00', marginStatus: 'none' };
    expect(shortingAvailable(margin)).toBe(true);
    expect(effectiveDirection(r.strategy, shortingAvailable(margin))).toBe('long_short');
  });
});

describe('fallback and liquidity', () => {
  it('gives a liquidity bot a resting LP fallback and validates both fallbacks', () => {
    const lp = fallbackStrategy(['RMHC', 'PEAR', 'HODL'], true);
    expect(lp.kind).toBe('passive_lp');
    expect(restsLiquidity(lp)).toBe(true);
    expect(parseStrategy(lp).ok).toBe(true);
    expect(parseStrategy(fallbackStrategy(['RMHC'], false)).ok).toBe(true);
  });
});
