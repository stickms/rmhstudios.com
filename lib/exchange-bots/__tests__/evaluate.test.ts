import { describe, expect, it } from 'vitest';
import { evaluate, type Candle, type EvalContext, type PositionView, type SymbolView } from '../evaluate';
import { parseStrategy, type Strategy } from '../strategy';

const NOW = Date.UTC(2026, 11, 4, 15, 0);
const MIN = 60_000;

/** One-minute candles ending at NOW, from a list of closes. */
function candles(closes: number[]): Candle[] {
  return closes.map((c, i) => ({ t: NOW - (closes.length - i) * MIN, o: c, h: c * 1.001, l: c * 0.999, c }));
}
const flat = (n: number, px = 100) => Array.from({ length: n }, (_, i) => px + (i % 2 ? 0.1 : -0.1));

function view(closes: number[], spread = 0.02): SymbolView {
  const last = closes[closes.length - 1]!;
  return { symbol: 'PEAR', candles: candles(closes), bid: last - spread / 2, ask: last + spread / 2, last };
}

function strat(extra: object): Strategy {
  const r = parseStrategy({
    symbols: ['PEAR'],
    orderPctEquity: 2,
    maxPositionPct: 10,
    holdingMinutes: 600,
    stopLossPct: 5,
    takeProfitPct: 8,
    actEverySec: 60,
    orderStyle: 'resting_limit',
    ...extra,
  });
  if (!r.ok) throw new Error(r.error);
  return r.strategy;
}

function ctx(v: SymbolView, over: Partial<EvalContext> = {}, pos?: PositionView): EvalContext {
  return {
    now: NOW,
    equity: 100_000,
    direction: 'long_only',
    views: new Map([['PEAR', v]]),
    positions: new Map(pos ? [['PEAR', pos]] : []),
    news: [],
    seenNews: new Set(),
    rnd: () => 0.5,
    ...over,
  };
}

describe('evaluate: one fixture per kind', () => {
  it('momentum buys after a rise past the threshold, and stays out on flat tape', () => {
    const s = strat({ kind: 'momentum', lookbackMin: 10, thresholdPct: 1 });
    const up = [...flat(20), ...Array.from({ length: 11 }, (_, i) => 100 + i * 0.3)];
    expect(evaluate(s, ctx(view(up)))).toEqual([
      { kind: 'enter', symbol: 'PEAR', side: 'buy', reason: 'momentum_up', newsId: undefined },
    ]);
    expect(evaluate(s, ctx(view(flat(30))))).toEqual([]);
  });

  it('momentum down closes a long and opens no short while long-only', () => {
    const s = strat({ kind: 'momentum', lookbackMin: 10, thresholdPct: 1 });
    const down = Array.from({ length: 11 }, (_, i) => 100 - i * 0.3);
    expect(evaluate(s, ctx(view(down)))).toEqual([]);
    const held = evaluate(s, ctx(view(down), {}, { qty: 10, avgPx: 98, openedAt: NOW }));
    expect(held).toEqual([{ kind: 'exit', symbol: 'PEAR', reason: 'momentum_down' }]);
    const short = evaluate(s, ctx(view(down), { direction: 'long_short' }));
    expect(short[0]).toMatchObject({ kind: 'enter', side: 'sell' });
  });

  it('mean reversion buys a price stretched below its mean', () => {
    const s = strat({ kind: 'mean_reversion', lookbackMin: 30, zEntry: 2 });
    expect(evaluate(s, ctx(view([...flat(29), 98])))[0]).toMatchObject({
      kind: 'enter',
      side: 'buy',
      reason: 'stretched_down',
    });
    expect(evaluate(s, ctx(view(flat(30))))).toEqual([]);
  });

  it('breakout buys above the lookback high plus the buffer', () => {
    const s = strat({ kind: 'breakout', lookbackMin: 20, bufferPct: 0.2 });
    expect(evaluate(s, ctx(view([...flat(20), 101])))[0]).toMatchObject({ side: 'buy', reason: 'breakout_up' });
    expect(evaluate(s, ctx(view([...flat(20), 100.15])))).toEqual([]);
  });

  it('dip buyer buys a drop from the recent high', () => {
    const s = strat({ kind: 'dip_buyer', lookbackMin: 30, dropPct: 2 });
    expect(evaluate(s, ctx(view([...flat(29), 97])))[0]).toMatchObject({ side: 'buy', reason: 'dip' });
    expect(evaluate(s, ctx(view([...flat(29), 99.5])))).toEqual([]);
  });

  it('news reactive fades an overreaction once, and only inside its window', () => {
    const s = strat({ kind: 'news_reactive', reactWithinMin: 10, fade: true, minMovePct: 1 });
    // Headline 3 minutes ago at 100, price now 103: fading sells, which long-only cannot; a follower buys.
    const closes = [...flat(27), 100, 101.5, 103];
    const news = [{ id: '7', ts: NOW - 3 * MIN, symbols: ['PEAR'] }];
    expect(evaluate(s, ctx(view(closes), { news }))).toEqual([]);
    const crash = [...flat(27), 100, 98.5, 97];
    expect(evaluate(s, ctx(view(crash), { news }))[0]).toMatchObject({ side: 'buy', reason: 'news_fade', newsId: '7' });
    expect(evaluate(s, ctx(view(crash), { news, seenNews: new Set(['7']) }))).toEqual([]);
    const old = [{ id: '8', ts: NOW - 30 * MIN, symbols: ['PEAR'] }];
    expect(evaluate(s, ctx(view(crash), { news: old }))).toEqual([]);
    const follow = strat({ kind: 'news_reactive', reactWithinMin: 10, fade: false, minMovePct: 1 });
    expect(evaluate(follow, ctx(view(closes), { news }))[0]).toMatchObject({ side: 'buy', reason: 'news_follow' });
  });

  it('rebalancer targets its weight of equity and holds inside the band', () => {
    const s = strat({ kind: 'rebalancer', weights: { PEAR: 0.1 }, bandPct: 5 });
    const r = evaluate(s, ctx(view(flat(5, 100))));
    expect(r[0]).toMatchObject({ kind: 'target', symbol: 'PEAR' });
    expect((r[0] as { qty: number }).qty).toBeCloseTo(100, 0);
    expect(evaluate(s, ctx(view(flat(5, 100)), {}, { qty: 100, avgPx: 100, openedAt: NOW }))).toEqual([]);
  });

  it('passive LP quotes both sides around the mid and stops buying at its inventory limit', () => {
    const s = strat({ kind: 'passive_lp', halfSpreadBps: 20, levels: 2, inventoryLimitPct: 10 });
    const flatHeld = { qty: 5, avgPx: 100, openedAt: NOW };
    const q = evaluate(s, ctx(view(flat(5, 100), 0), {}, flatHeld))[0] as { bids: number[]; asks: number[] };
    expect(q.bids).toHaveLength(2);
    expect(q.asks).toHaveLength(2);
    expect(q.bids[0]!).toBeLessThan(100);
    expect(q.asks[0]!).toBeGreaterThan(100);
    // Flat and long-only: nothing to sell, so no ask.
    expect((evaluate(s, ctx(view(flat(5, 100), 0)))[0] as { asks: number[] }).asks).toEqual([]);
    const full = evaluate(s, ctx(view(flat(5, 100), 0), {}, { qty: 200, avgPx: 100, openedAt: NOW }))[0] as {
      bids: number[];
    };
    expect(full.bids).toEqual([]);
  });

  it('vibes trades on its coin flip', () => {
    const s = strat({ kind: 'vibes', tradeProb: 0.3 });
    expect(evaluate(s, ctx(view(flat(5)), { rnd: () => 0.1 }))[0]).toMatchObject({ kind: 'enter', side: 'buy' });
    expect(evaluate(s, ctx(view(flat(5)), { rnd: () => 0.9 }))).toEqual([]);
  });

  it('stops, takes profit and ends the holding period before any signal', () => {
    const s = strat({ kind: 'vibes', tradeProb: 1 });
    const v = view(flat(5, 100));
    expect(evaluate(s, ctx(v, {}, { qty: 10, avgPx: 110, openedAt: NOW }))[0]).toMatchObject({
      kind: 'exit',
      reason: 'stop_loss',
    });
    expect(evaluate(s, ctx(v, {}, { qty: 10, avgPx: 90, openedAt: NOW }))[0]).toMatchObject({
      kind: 'exit',
      reason: 'take_profit',
    });
    expect(evaluate(s, ctx(v, {}, { qty: 10, avgPx: 100, openedAt: NOW - 601 * MIN }))[0]).toMatchObject({
      kind: 'exit',
      reason: 'holding_period',
    });
  });

  it('has no view of a symbol without data (a closed market)', () => {
    const s = strat({ kind: 'vibes', tradeProb: 1 });
    expect(evaluate(s, ctx(view(flat(5)), { views: new Map() }))).toEqual([]);
  });
});
