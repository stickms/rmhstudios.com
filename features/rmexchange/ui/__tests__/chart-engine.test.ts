import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { createChart } from 'lightweight-charts';
import type { Candle, Trade } from '@features/rmexchange/engine/types';
import { ChartEngine } from '../chart-engine';

/** A stand-in chart that records what the engine asks of each series. */
function fakeChart() {
  const series: { calls: [string, unknown][] }[] = [];
  const scrolls = { n: 0 };
  let options: Record<string, unknown> = {};
  const chart = {
    addSeries: () => {
      const s = { calls: [] as [string, unknown][] };
      series.push(s);
      return {
        setData: (d: unknown) => s.calls.push(['setData', d]),
        update: (d: unknown) => s.calls.push(['update', d]),
        applyOptions: () => {},
        priceScale: () => ({ applyOptions: () => {} }),
      };
    },
    applyOptions: (o: Record<string, unknown>) => {
      options = o;
    },
    timeScale: () => ({ scrollToRealTime: () => scrolls.n++ }),
    remove: () => {},
  };
  const create = (() => chart) as unknown as typeof createChart;
  // Order of addSeries in ChartEngine: candle, volume, tick, sma, ema, vwap.
  const named = () => ({ candle: series[0], volume: series[1], tick: series[2], sma: series[3] });
  return { create, named, scrolls, options: () => options };
}

const c = (t: number, close: number): Candle => ({ t, o: '1', h: '2', l: '0.5', c: String(close), v: '10' });
const tr = (id: number, ts: number, px: number): Trade => ({
  id: String(id),
  px: String(px),
  qty: '1',
  aggressor: 'buy',
  ts,
});
const ops = (s: { calls: [string, unknown][] }) => s.calls.map(([op]) => op);

beforeEach(() => {
  vi.stubGlobal('getComputedStyle', () => ({ getPropertyValue: () => '' }));
});

describe('ChartEngine candles', () => {
  it('draws a new list once, then applies a changed or appended newest bar as one update', () => {
    const f = fakeChart();
    const e = new ChartEngine({} as HTMLElement, f.create);
    const { candle, volume } = f.named();
    e.setCandles([c(0, 1), c(1000, 2)]);
    expect(ops(candle)).toEqual(['setData']);
    expect(f.scrolls.n).toBe(1);
    // The forming bar changes: an update, no redraw.
    e.setCandles([c(0, 1), c(1000, 3)]);
    // The next bar opens: still an update.
    e.setCandles([c(0, 1), c(1000, 3), c(2000, 4)]);
    expect(ops(candle)).toEqual(['setData', 'update', 'update']);
    expect(candle.calls[2][1]).toEqual({ time: 2, open: 1, high: 2, low: 0.5, close: 4 });
    expect(ops(volume)).toEqual(['setData', 'update', 'update']);
    expect(f.scrolls.n).toBe(1);
  });

  it('redraws for a new history (another symbol or interval) or a gap of more than one bar', () => {
    const f = fakeChart();
    const e = new ChartEngine({} as HTMLElement, f.create);
    const { candle } = f.named();
    e.setCandles([c(0, 1), c(1000, 2)]);
    e.setCandles([c(5000, 1)]);
    e.setCandles([c(5000, 1), c(6000, 1), c(7000, 1)]);
    expect(ops(candle)).toEqual(['setData', 'setData', 'setData']);
  });

  it('updates an enabled overlay with its newest point instead of redrawing it', () => {
    const f = fakeChart();
    const e = new ChartEngine({} as HTMLElement, f.create);
    const { sma } = f.named();
    const bars = Array.from({ length: 25 }, (_, i) => c(i * 1000, i));
    e.setOverlays({ sma: true, ema: false, vwap: false });
    e.setCandles(bars);
    e.setCandles([...bars, c(25_000, 30)]);
    expect(ops(sma).slice(-2)).toEqual(['setData', 'update']);
  });

  it('shows seconds on the axis for sub-minute candles', () => {
    const f = fakeChart();
    const e = new ChartEngine({} as HTMLElement, f.create);
    expect((f.options().timeScale as { secondsVisible: boolean }).secondsVisible).toBe(false);
    e.setMode('seconds');
    expect((f.options().timeScale as { secondsVisible: boolean }).secondsVisible).toBe(true);
  });
});

describe('ChartEngine tick mode', () => {
  it('backfills, then appends each new trade as an update on rising integer times', () => {
    const f = fakeChart();
    const e = new ChartEngine({} as HTMLElement, f.create);
    const { tick, candle } = f.named();
    e.setMode('tick');
    // Candles are ignored in tick mode.
    e.setCandles([c(0, 1)]);
    expect(ops(candle)).toEqual(['setData']); // the clear on entering tick mode
    // Two trades in the same second still get distinct times.
    const backfill = [tr(1, 1_000, 10), tr(2, 1_000, 11)];
    e.setTicks(backfill);
    expect(tick.calls.at(-1)).toEqual([
      'setData',
      [
        { time: 1, value: 10 },
        { time: 2, value: 11 },
      ],
    ]);
    e.setTicks([...backfill, tr(3, 1_200, 12), tr(4, 1_300, 13)]);
    expect(tick.calls.slice(-2)).toEqual([
      ['update', { time: 3, value: 12 }],
      ['update', { time: 4, value: 13 }],
    ]);
    // The kept list slides (oldest dropped): still only the new trade is drawn.
    e.setTicks([tr(2, 1_000, 11), tr(3, 1_200, 12), tr(4, 1_300, 13), tr(5, 61_000, 14)]);
    expect(tick.calls.at(-1)).toEqual(['update', { time: 5, value: 14 }]);
    // The axis maps the integer times back to the trades' clock.
    const fmt = (f.options().localization as { timeFormatter: (t: number) => string }).timeFormatter;
    // Trade 5 is a minute after trade 1.
    expect(fmt(5)).not.toBe(fmt(1));
    expect(fmt(2)).toBe(fmt(1));
  });

  it('redraws when the newest drawn trade is gone (a new symbol)', () => {
    const f = fakeChart();
    const e = new ChartEngine({} as HTMLElement, f.create);
    const { tick } = f.named();
    e.setMode('tick');
    e.setTicks([tr(1, 1_000, 10)]);
    e.setTicks([tr(90, 2_000, 50)]);
    expect(tick.calls.at(-1)).toEqual(['setData', [{ time: 1, value: 50 }]]);
  });

  it('clears the tick line when going back to candles', () => {
    const f = fakeChart();
    const e = new ChartEngine({} as HTMLElement, f.create);
    const { tick } = f.named();
    e.setMode('tick');
    e.setTicks([tr(1, 1_000, 10)]);
    e.setMode('candles');
    expect(tick.calls.at(-1)).toEqual(['setData', []]);
  });
});
