// @vitest-environment node
import { afterEach, describe, expect, it, vi } from 'vitest';
import { createExchangeStore } from '../store';
import type { ExchangeSource, StreamHandler } from '../source';
import { savedInterval, saveInterval } from '../saved-interval';
import { BACKFILL_PAGE, EMPTY_TICK_BARS, backfillTrades, foldTrades, idAfter, loadTickHistory } from '../tick-bars';
import type { Trade } from '../types';

const tr = (id: number, px: string, ts = id * 10, qty = '1'): Trade => ({ id: String(id), px, qty, aggressor: 'buy', ts });
/** Trades `from`..`to` at price = id. */
const run = (from: number, to: number) => Array.from({ length: to - from + 1 }, (_, i) => tr(from + i, `${from + i}.00`));

describe('tick-count bars', () => {
  it('cuts N trades to a bar: open, high, low, close, volume and the first trade’s time', () => {
    const trades = [tr(1, '10.00'), tr(2, '12.50'), tr(3, '9.00', 30, '2.5'), tr(4, '11.00'), tr(5, '11.00')];
    const { bars, inLast, lastId } = foldTrades(EMPTY_TICK_BARS, trades, 3);
    expect(bars).toEqual([
      { t: 10, o: '10.00', h: '12.50', l: '9.00', c: '9.00', v: '4.5' },
      { t: 40, o: '11.00', h: '11.00', l: '11.00', c: '11.00', v: '2' },
    ]);
    expect(inLast).toBe(2);
    expect(lastId).toBe('5');
  });

  it('rolls to a new bar on the Nth + 1 live trade, updating the open bar until then', () => {
    let s = foldTrades(EMPTY_TICK_BARS, run(1, 9), 10);
    expect(s.bars).toHaveLength(1);
    s = foldTrades(s, [tr(10, '20.00')], 10);
    expect(s.bars).toHaveLength(1);
    expect(s.bars[0]).toMatchObject({ c: '20.00', h: '20.00', v: '10' });
    s = foldTrades(s, [tr(11, '5.00')], 10);
    expect(s.bars).toHaveLength(2);
    expect(s.bars[1]).toEqual({ t: 110, o: '5.00', h: '5.00', l: '5.00', c: '5.00', v: '1' });
  });

  it('counts each trade once and returns the same state when nothing is new', () => {
    const s = foldTrades(EMPTY_TICK_BARS, run(1, 5), 10);
    expect(foldTrades(s, run(3, 5), 10)).toBe(s);
    expect(foldTrades(s, run(4, 6), 10).bars[0].v).toBe('6');
  });

  it('compares trade ids as integers, past 2^53 too', () => {
    expect(idAfter('10', '9')).toBe(true);
    expect(idAfter('9', '10')).toBe(false);
    expect(idAfter('90071992547409930', '90071992547409929')).toBe(true);
    expect(idAfter('1', null)).toBe(true);
  });

  it('pages the history back with `before` until it has enough or it runs out', async () => {
    const all = run(1, 2_500).reverse(); // newest first
    const asked: (string | undefined)[] = [];
    const page = async (before: string | undefined) => {
      asked.push(before);
      const from = before ? all.findIndex((t) => t.id === String(Number(before) - 1)) : 0;
      return from < 0 ? [] : all.slice(from, from + BACKFILL_PAGE);
    };
    const hist = await loadTickHistory(page, 2_000);
    expect(asked).toEqual([undefined, '1501']);
    expect(hist.map((t) => +t.id)).toEqual(Array.from({ length: 2_000 }, (_, i) => 501 + i));
    // A short page is the end of the history.
    expect((await loadTickHistory(page, 99_999)).length).toBe(2_500);
    expect(backfillTrades('10T')).toBe(2_000);
    expect(backfillTrades('1000T')).toBe(30_000);
  });
});

describe('tick-count bars in the store', () => {
  afterEach(() => vi.unstubAllGlobals());

  it('builds from the history plus live trades, with no double counting of the overlap', async () => {
    vi.stubGlobal('localStorage', { getItem: () => null, setItem: () => undefined });
    const subs: { channels: string[]; h: StreamHandler }[] = [];
    let release: (rows: Trade[]) => void = () => {};
    const source = {
      markets: async () => [],
      subscribe: (channels: string[], h: StreamHandler) => {
        subs.push({ channels, h });
        return () => undefined;
      },
      trades: vi.fn(() => new Promise<Trade[]>((r) => (release = r))),
    } as unknown as ExchangeSource;
    const ex = createExchangeStore(source, 'PEAR');
    await ex.start();
    const live = (items: Trade[]) => {
      for (const s of subs) if (s.channels.includes('trades:PEAR')) s.h({ ch: 'trades:PEAR', type: 'update', seq: 1, data: [...items].reverse() });
    };
    ex.setInterval('10T');
    expect(source.trades).toHaveBeenCalledWith('PEAR', BACKFILL_PAGE, undefined);
    // Trades 13..16 stream in while the history (1..14, newest first) is loading; 13 and 14 are in both.
    live(run(13, 16));
    expect(ex.store.getState().candles).toEqual([]);
    // Still loading (the chart draws its loading block) until the history lands.
    expect(ex.store.getState().loaded.candles).toBe(false);
    release(run(1, 14).reverse());
    await Promise.resolve();
    await Promise.resolve();
    expect(ex.store.getState().loaded.candles).toBe(true);
    const bars = ex.store.getState().candles;
    expect(bars.map((b) => [b.o, b.c, b.v])).toEqual([
      ['1.00', '10.00', '10'],
      ['11.00', '16.00', '6'],
    ]);
    // Live: the 20th trade fills the second bar, the 21st opens the third.
    live(run(17, 20));
    expect(ex.store.getState().candles).toHaveLength(2);
    live([tr(20, '20.00'), tr(21, '21.00')]);
    expect(ex.store.getState().candles.map((b) => b.v)).toEqual(['10', '10', '1']);
    // Back to time candles: the bars go and the trades no longer feed them.
    ex.setInterval('1m');
    live([tr(22, '22.00')]);
    expect(ex.store.getState().candles).toEqual([]);
    ex.stop();
  });

  it('remembers a tick-count interval on this device', () => {
    const m = new Map<string, string>();
    vi.stubGlobal('localStorage', { getItem: (k: string) => m.get(k) ?? null, setItem: (k: string, v: string) => void m.set(k, v) });
    saveInterval('100T');
    expect(savedInterval()).toBe('100T');
  });
});
