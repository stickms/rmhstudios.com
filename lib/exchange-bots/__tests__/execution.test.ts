import { describe, expect, it } from 'vitest';
import { RateWindow, nextLookDelaySec, planOrders, tierStrategy, toQty, toTick, type PlanInput } from '../execution';
import type { SymbolView } from '../evaluate';
import { parseStrategy, type Strategy } from '../strategy';

const PEAR = { tickSize: '0.01', qtyDecimals: 0 };
const RMHC = { tickSize: '0.01', qtyDecimals: 4 };

function strat(extra: object = {}): Strategy {
  const r = parseStrategy({
    ...('kind' in extra ? {} : { kind: 'vibes', tradeProb: 0 }),
    symbols: ['PEAR'],
    orderPctEquity: 5,
    maxPositionPct: 20,
    holdingMinutes: 60,
    stopLossPct: 4,
    takeProfitPct: 6,
    actEverySec: 60,
    orderStyle: 'marketable',
    ...extra,
  });
  if (!r.ok) throw new Error(r.error);
  return r.strategy;
}

const v: SymbolView = { symbol: 'PEAR', candles: [], bid: 99.99, ask: 100.01, last: 100 };

function input(over: Partial<PlanInput> = {}): PlanInput {
  return {
    intents: [{ kind: 'enter', symbol: 'PEAR', side: 'buy', reason: 't' }],
    strategy: strat(),
    tier: 'average',
    equity: 100_000,
    freeCash: 100_000,
    direction: 'long_only',
    views: new Map([['PEAR', v]]),
    specs: new Map([['PEAR', PEAR]]),
    positions: new Map(),
    openOrders: [],
    caps: { maxOpenOrders: 6, maxPositionPct: 25 },
    rnd: () => 0.99,
    ...over,
  };
}

describe('rounding', () => {
  it('rounds bids down and asks up to the tick, and floors quantities', () => {
    expect(toTick(100.017, PEAR, 'down')).toBe('100.01');
    expect(toTick(100.011, PEAR, 'up')).toBe('100.02');
    expect(toTick(0, PEAR, 'up')).toBeNull();
    expect(toQty(12.9, PEAR)).toBe('12');
    expect(toQty(0.00009, RMHC)).toBeNull();
    expect(toQty(1.23456, RMHC)).toBe('1.2345');
  });
});

describe('planOrders', () => {
  it('sizes an entry at orderPctEquity and crosses with a marketable IOC limit', () => {
    const p = planOrders(input());
    expect(p.orders).toEqual([{ symbol: 'PEAR', side: 'buy', qty: '50', type: 'limit', price: '100.22', tif: 'ioc' }]);
  });

  it('caps the position at the admin max position % of equity', () => {
    const p = planOrders(
      input({
        strategy: strat({ orderPctEquity: 20, maxPositionPct: 60 }),
        positions: new Map([['PEAR', { qty: 240, avgPx: 100, openedAt: 0 }]]),
        caps: { maxOpenOrders: 6, maxPositionPct: 25 },
      }),
    );
    // 25% of 100,000 at a 100.00 mid is 250 shares; 240 are held, so 10 more at most.
    expect(p.orders[0]!.qty).toBe('10');
    const full = planOrders(input({ positions: new Map([['PEAR', { qty: 250, avgPx: 100, openedAt: 0 }]]) }));
    expect(full.orders).toEqual([]);
  });

  it('never buys past free cash', () => {
    expect(planOrders(input({ freeCash: 100 })).orders).toEqual([]);
  });

  it('holds resting orders to the open-order cap', () => {
    const lp = strat({
      kind: 'passive_lp',
      halfSpreadBps: 20,
      levels: 3,
      inventoryLimitPct: 20,
      orderStyle: 'resting_limit',
    });
    const p = planOrders(
      input({
        strategy: lp,
        intents: [{ kind: 'quote', symbol: 'PEAR', bids: [99.8, 99.7, 99.6], asks: [100.2, 100.3, 100.4] }],
        positions: new Map([['PEAR', { qty: 100, avgPx: 100, openedAt: 0 }]]),
        caps: { maxOpenOrders: 4, maxPositionPct: 25 },
      }),
    );
    expect(p.orders).toHaveLength(4);
    expect(p.orders.every((o) => o.postOnly && o.tif === 'gtc')).toBe(true);
  });

  it('keeps a quote already resting on a wanted price and cancels a stale one', () => {
    const lp = strat({
      kind: 'passive_lp',
      halfSpreadBps: 20,
      levels: 1,
      inventoryLimitPct: 20,
      orderStyle: 'resting_limit',
    });
    const p = planOrders(
      input({
        strategy: lp,
        intents: [{ kind: 'quote', symbol: 'PEAR', bids: [99.8], asks: [] }],
        openOrders: [
          { id: '1', symbol: 'PEAR', side: 'buy', price: 99.8, qty: 10 },
          { id: '2', symbol: 'PEAR', side: 'buy', price: 99.1, qty: 10 },
        ],
      }),
    );
    expect(p.cancels).toEqual(['2']);
    expect(p.orders).toEqual([]);
  });

  it('sells only what it holds while long-only', () => {
    const p = planOrders(
      input({
        intents: [{ kind: 'target', symbol: 'PEAR', qty: -50 }],
        positions: new Map([['PEAR', { qty: 20, avgPx: 100, openedAt: 0 }]]),
      }),
    );
    expect(p.orders[0]).toMatchObject({ side: 'sell', qty: '20' });
  });

  it('a skilled LP never quotes inside the touch', () => {
    const lp = strat({
      kind: 'passive_lp',
      halfSpreadBps: 1,
      levels: 1,
      inventoryLimitPct: 20,
      orderStyle: 'resting_limit',
    });
    const wide: SymbolView = { ...v, bid: 99.5, ask: 100.5 };
    const p = planOrders(
      input({
        strategy: lp,
        tier: 'skilled',
        views: new Map([['PEAR', wide]]),
        intents: [{ kind: 'quote', symbol: 'PEAR', bids: [99.99], asks: [] }],
      }),
    );
    expect(p.orders).toEqual([]);
  });
});

describe('tiers', () => {
  it('a sloppy bot oversizes, panics early and crosses with market orders; a skilled one rests', () => {
    const s = strat({ orderStyle: 'resting_limit' });
    const sloppy = tierStrategy(s, 'sloppy', false);
    expect(sloppy.orderPctEquity).toBe(10);
    expect(sloppy.stopLossPct).toBe(2);
    expect(sloppy.orderStyle).toBe('marketable');
    const p = planOrders(input({ tier: 'sloppy', strategy: sloppy }));
    expect(p.orders[0]).toMatchObject({ type: 'market', tif: 'ioc' });
    expect(tierStrategy(strat(), 'skilled', false).orderStyle).toBe('resting_limit');
    // The liquidity role overrides a sloppy bot's urge to cross.
    expect(tierStrategy(s, 'sloppy', true).orderStyle).toBe('resting_limit');
  });

  it('a sloppy bot looks later and less evenly than a skilled one', () => {
    const s = strat();
    expect(nextLookDelaySec(s, 'sloppy', () => 0)).toBe(60);
    expect(nextLookDelaySec(s, 'sloppy', () => 1)).toBe(180);
    expect(nextLookDelaySec(s, 'skilled', () => 1)).toBeCloseTo(66);
  });
});

describe('RateWindow', () => {
  it('allows N per sliding minute', () => {
    const w = new RateWindow(() => 2);
    expect(w.take(0)).toBe(true);
    expect(w.take(1000)).toBe(true);
    expect(w.take(2000)).toBe(false);
    expect(w.take(60_001)).toBe(true);
  });
});
