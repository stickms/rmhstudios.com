import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { createChart } from 'lightweight-charts';
import type { Candle, Trade } from '@features/rmexchange/engine/types';
import { ChartEngine } from '../chart-engine';
import { DEFAULT_INDICATORS } from '../chart/storage';

/** A stand-in chart that records what the engine asks of each series, with panes and a linear time scale. */
function fakeChart() {
  type S = { calls: [string, unknown][]; pane: P; removed: boolean; primitive?: { attached(p: unknown): void } };
  type P = { series: S[]; stretch: number };
  const series: S[] = [];
  const panes: P[] = [{ series: [], stretch: 1 }];
  const scrolls = { n: 0 };
  let options: Record<string, unknown> = {};
  const chart = {
    addSeries: (_def: unknown, _opts: unknown, paneIndex = 0) => {
      while (panes.length <= paneIndex) panes.push({ series: [], stretch: 1 });
      const s: S = { calls: [], pane: panes[paneIndex], removed: false };
      s.pane.series.push(s);
      series.push(s);
      const api = {
        _s: s,
        setData: (d: unknown) => s.calls.push(['setData', d]),
        update: (d: unknown) => s.calls.push(['update', d]),
        applyOptions: () => {},
        priceScale: () => ({ applyOptions: () => {} }),
        createPriceLine: () => ({}),
        getPane: () => paneApi(s.pane),
        // Price 0 at y=500, 1 px per price unit.
        priceToCoordinate: (p: number) => 500 - p,
        coordinateToPrice: (y: number) => 500 - y,
        attachPrimitive: (prim: { attached(p: unknown): void }) => {
          s.primitive = prim;
          prim.attached({ chart, series: api, requestUpdate: () => {} });
        },
      };
      return api;
    },
    removeSeries: (api: { _s: S }) => {
      api._s.removed = true;
      api._s.pane.series = api._s.pane.series.filter((x) => x !== api._s);
    },
    panes: () => panes.map(paneApi),
    removePane: (i: number) => void panes.splice(i, 1),
    applyOptions: (o: Record<string, unknown>) => {
      options = o;
    },
    // Logical index l sits at x = 10 l.
    timeScale: () => ({
      scrollToRealTime: () => scrolls.n++,
      logicalToCoordinate: (l: number) => l * 10,
      coordinateToLogical: (x: number) => x / 10,
      width: () => 1000,
    }),
    remove: () => {},
  };
  const paneCache = new Map<P, object>();
  function paneApi(p: P) {
    if (!paneCache.has(p))
      paneCache.set(p, { getSeries: () => p.series, setStretchFactor: (n: number) => (p.stretch = n), getHeight: () => 400 });
    return paneCache.get(p) as { getSeries(): S[] };
  }
  const create = (() => chart) as unknown as typeof createChart;
  // ChartEngine adds the candle and tick series first; indicators add theirs after.
  const named = () => ({ candle: series[0], tick: series[1] });
  return { create, named, series, panes, scrolls, options: () => options };
}

/** The element the engine mounts on: pointer listeners only. */
const el = () => ({ addEventListener: () => {}, removeEventListener: () => {} }) as unknown as HTMLElement;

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
    const e = new ChartEngine(el(), {}, f.create);
    const { candle } = f.named();
    e.setIndicators(DEFAULT_INDICATORS); // volume is on by default
    const volume = f.series[2];
    e.setCandles([c(0, 1), c(1000, 2)]);
    expect(ops(candle)).toEqual(['setData']);
    expect(f.scrolls.n).toBe(1);
    // The forming bar changes: an update, no redraw.
    e.setCandles([c(0, 1), c(1000, 3)]);
    // The next bar opens: still an update.
    e.setCandles([c(0, 1), c(1000, 3), c(2000, 4)]);
    expect(ops(candle)).toEqual(['setData', 'update', 'update']);
    expect(candle.calls[2][1]).toEqual({ time: 2, open: 1, high: 2, low: 0.5, close: 4 });
    expect(ops(volume)).toEqual(['setData', 'setData', 'update', 'update']); // created empty, then fed
    expect(f.scrolls.n).toBe(1);
  });

  it('redraws for a new history (another symbol or interval) or a gap of more than one bar', () => {
    const f = fakeChart();
    const e = new ChartEngine(el(), {}, f.create);
    const { candle } = f.named();
    e.setCandles([c(0, 1), c(1000, 2)]);
    e.setCandles([c(5000, 1)]);
    e.setCandles([c(5000, 1), c(6000, 1), c(7000, 1)]);
    expect(ops(candle)).toEqual(['setData', 'setData', 'setData']);
  });

  it('updates an enabled indicator with its newest point instead of redrawing it', () => {
    const f = fakeChart();
    const e = new ChartEngine(el(), {}, f.create);
    const bars = Array.from({ length: 25 }, (_, i) => c(i * 1000, i));
    e.setCandles(bars);
    e.setIndicators({ ...DEFAULT_INDICATORS, volume: { on: false }, ma: { on: true, period: 20 } });
    const ma = f.series[2];
    e.setCandles([...bars, c(25_000, 30)]);
    expect(ops(ma)).toEqual(['setData', 'update']);
  });

  it('gives RSI and MACD panes of their own and removes each pane with its indicator', () => {
    const f = fakeChart();
    const e = new ChartEngine(el(), {}, f.create);
    const bars = Array.from({ length: 40 }, (_, i) => c(i * 1000, 10 + (i % 5)));
    e.setCandles(bars);
    e.setIndicators({ ...DEFAULT_INDICATORS, rsi: { on: true }, macd: { on: true } });
    expect(f.panes).toHaveLength(3);
    expect(f.panes.map((p) => p.stretch)).toEqual([3, 1, 1]);
    expect(f.panes[1].series).toHaveLength(1); // RSI
    expect(f.panes[2].series).toHaveLength(3); // MACD, signal, histogram
    e.setIndicators({ ...DEFAULT_INDICATORS, rsi: { on: false }, macd: { on: true } });
    expect(f.panes).toHaveLength(2);
    expect(f.panes[1].series).toHaveLength(3);
    // Tick mode turns every indicator off, panes included; candles bring them back.
    e.setMode('tick');
    expect(f.panes).toHaveLength(1);
    expect(f.panes[0].series.filter((s) => !s.removed)).toHaveLength(2); // candle + tick
    e.setMode('candles');
    expect(f.panes).toHaveLength(2);
  });

  it('shows seconds on the axis for sub-minute candles', () => {
    const f = fakeChart();
    const e = new ChartEngine(el(), {}, f.create);
    expect((f.options().timeScale as { secondsVisible: boolean }).secondsVisible).toBe(false);
    e.setMode('seconds');
    expect((f.options().timeScale as { secondsVisible: boolean }).secondsVisible).toBe(true);
  });
});

describe('ChartEngine tick-count candles', () => {
  it('draws the bars on rising index times, labels them with their own clock time, and maps drawings by timestamp', () => {
    const f = fakeChart();
    const e = new ChartEngine(el(), {}, f.create);
    const { candle } = f.named();
    e.setMode('tickbars');
    // Two bars open in the same second, the third a minute later.
    const bars = [c(1_000, 1), c(1_400, 2), c(61_000, 3)];
    e.setCandles(bars);
    expect(candle.calls.at(-1)).toEqual([
      'setData',
      [1, 2, 3].map((time, i) => ({ time, open: 1, high: 2, low: 0.5, close: i + 1 })),
    ]);
    // The open bar takes a trade: one update at its index time.
    e.setCandles([...bars.slice(0, 2), c(61_000, 4)]);
    expect(candle.calls.at(-1)).toEqual(['update', { time: 3, open: 1, high: 2, low: 0.5, close: 4 }]);
    const fmt = (f.options().localization as { timeFormatter: (t: number) => string }).timeFormatter;
    expect(fmt(2)).toBe(fmt(1));
    expect(fmt(3)).not.toBe(fmt(1));
    // A drawing anchored at a clock time lands between the bars around it: 31 s is halfway from bar 1 to bar 2.
    expect(e.layer.logical(1_400)).toBe(1);
    expect(e.layer.logical(31_200)).toBeCloseTo(1.5);
  });
});

describe('ChartEngine tick mode', () => {
  it('backfills, then appends each new trade as an update on rising integer times', () => {
    const f = fakeChart();
    const e = new ChartEngine(el(), {}, f.create);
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
    const e = new ChartEngine(el(), {}, f.create);
    const { tick } = f.named();
    e.setMode('tick');
    e.setTicks([tr(1, 1_000, 10)]);
    e.setTicks([tr(90, 2_000, 50)]);
    expect(tick.calls.at(-1)).toEqual(['setData', [{ time: 1, value: 50 }]]);
  });

  it('clears the tick line when going back to candles', () => {
    const f = fakeChart();
    const e = new ChartEngine(el(), {}, f.create);
    const { tick } = f.named();
    e.setMode('tick');
    e.setTicks([tr(1, 1_000, 10)]);
    e.setMode('candles');
    expect(tick.calls.at(-1)).toEqual(['setData', []]);
  });
});

describe('ChartEngine drawings', () => {
  const MIN = 60_000;
  it('keeps a drawing on the same instant and price when the interval changes', () => {
    const f = fakeChart();
    const e = new ChartEngine(el(), {}, f.create);
    const anchor = { t: 37 * MIN + 30_000, p: 120 };
    e.drawing.setDrawings([{ id: 'h', kind: 'trend', points: [anchor, { t: 50 * MIN, p: 130 }] }]);
    e.setMode('candles', MIN);
    e.setCandles(Array.from({ length: 120 }, (_, i) => c(i * MIN, 100)));
    const one = e.layer.toPoint(anchor)!;
    expect(one).toEqual({ x: 375, y: 380 }); // logical 37.5, price 120
    e.setMode('candles', 5 * MIN);
    e.setCandles(Array.from({ length: 24 }, (_, i) => c(i * 5 * MIN, 100)));
    const five = e.layer.toPoint(anchor)!;
    expect(five).toEqual({ x: 75, y: 380 }); // logical 7.5 on 5m bars
    // Reading the point back gives the same time and price on either interval.
    const back = e.layer.fromPoint(five.x, five.y)!;
    expect(e.layer.timeAt(back.logical)).toBe(anchor.t);
    expect(back.p).toBe(120);
  });

  it('places a two-point drawing with two taps and saves it, then returns to select', () => {
    const f = fakeChart();
    const saved: unknown[] = [];
    const e = new ChartEngine(el(), { onDrawingsChanged: (d) => saved.push(d) }, f.create);
    e.setCandles(Array.from({ length: 50 }, (_, i) => c(i * MIN, 100)));
    e.drawing.setTool('trend');
    e.drawing.place(100, 400); // logical 10, price 100
    expect(e.drawing.state().placed).toBe(1);
    expect(saved).toHaveLength(0);
    e.drawing.place(200, 350);
    const st = e.drawing.state();
    expect(st.tool).toBe('select');
    expect(st.count).toBe(1);
    expect(st.selected?.points).toEqual([
      { t: 10 * MIN, p: 100 },
      { t: 20 * MIN, p: 150 },
    ]);
    expect(saved).toHaveLength(1);
    e.drawing.deleteSelected();
    expect(e.drawing.state().count).toBe(0);
  });

  it('snaps to the bar and its nearest OHLC price with the magnet on', () => {
    const f = fakeChart();
    const e = new ChartEngine(el(), {}, f.create);
    e.setCandles(Array.from({ length: 50 }, (_, i) => c(i * MIN, 100)));
    e.drawing.setMagnet(true);
    e.drawing.setTool('hline');
    e.drawing.place(103, 498.2); // logical 10.3, price 1.8 -> bar 10, high 2
    expect(e.drawing.state().selected?.points).toEqual([{ t: 10 * MIN, p: 2 }]);
  });
});
