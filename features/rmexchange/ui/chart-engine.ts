/**
 * The one owner of the price chart: it creates the lightweight-charts chart and every series, feeds them, restyles
 * them and tears them down. React (`PriceChart.tsx`) only hands it data. Later layers (drawings, indicator panes)
 * attach here, through `chart` and `series`, not in the component.
 *
 * Live data never goes through `setData` per message: a candle message that changes the newest bar or adds the
 * next one is one `series.update()`, and so is each new trade in tick mode. `setData` is for a new symbol, a new
 * interval or a gap. lightweight-charts scrolls with new bars only while the right edge is in view
 * (`shiftVisibleRangeOnNewBar`), so a reader who scrolled back stays where they are.
 *
 * Tick mode: the horizontal scale needs strictly rising times and trades share seconds, so each trade gets the
 * next integer as its time and the formatters map it back to the trade's clock time.
 */
import {
  CandlestickSeries,
  ColorType,
  HistogramSeries,
  LineSeries,
  createChart,
  type IChartApi,
  type ISeriesApi,
  type Time,
  type UTCTimestamp,
} from 'lightweight-charts';
import { currentDocumentLocale, formatDate, formatDateTime, formatTime } from '@/lib/core/format';
import { ema, sma, vwap, type Point } from '@features/rmexchange/engine/indicators';
import type { Candle, Trade } from '@features/rmexchange/engine/types';

export type Overlay = 'sma' | 'ema' | 'vwap';
export type Overlays = Record<Overlay, boolean>;
/** `seconds`: sub-minute candles, whose axis shows seconds. */
export type ChartMode = 'candles' | 'seconds' | 'tick';

const PERIOD = 20;
/** Tick mode re-bases (one setData) once this many points have been appended, so the series stays bounded. */
const TICK_REBASE = 4_000;

const ts = (t: number) => Math.floor(t / 1000) as UTCTimestamp;
const bar = (c: Candle) => ({ time: ts(c.t), open: +c.o, high: +c.h, low: +c.l, close: +c.c });
const vol = (c: Candle) => ({ time: ts(c.t), value: +c.v });
const line = (p: Point) => ({ time: ts(p.t), value: p.value });

function tokens(el: HTMLElement) {
  const cs = getComputedStyle(el);
  const v = (n: string) => cs.getPropertyValue(n).trim();
  return {
    bg: v('--site-bg'),
    text: v('--site-text-muted'),
    border: v('--site-border'),
    ink: v('--site-text'),
    up: v('--site-success'),
    down: v('--site-danger'),
    font: v('--site-font-body'),
  };
}

export class ChartEngine {
  readonly chart: IChartApi;
  readonly series: {
    candle: ISeriesApi<'Candlestick'>;
    volume: ISeriesApi<'Histogram'>;
    tick: ISeriesApi<'Line'>;
    sma: ISeriesApi<'Line'>;
    ema: ISeriesApi<'Line'>;
    vwap: ISeriesApi<'Line'>;
  };
  private mode: ChartMode = 'candles';
  private overlays: Overlays = { sma: false, ema: false, vwap: false };
  private candles: Candle[] = [];
  private shown = { first: 0, len: 0 };
  /** Tick mode: integer time -> trade time (ms), the id of the newest point drawn, and the next integer time. */
  private tickTimes = new Map<number, number>();
  private lastTickId: string | null = null;
  private nextTick = 1;
  private observer: MutationObserver | null = null;

  constructor(
    private readonly el: HTMLElement,
    create: typeof createChart = createChart,
  ) {
    const c = create(el, { autoSize: true });
    this.chart = c;
    this.series = {
      candle: c.addSeries(CandlestickSeries, { borderVisible: false }),
      volume: c.addSeries(HistogramSeries, { priceFormat: { type: 'volume' }, priceScaleId: '' }),
      tick: c.addSeries(LineSeries, { lineWidth: 2, priceLineVisible: true, lastValueVisible: true, visible: false }),
      sma: c.addSeries(LineSeries, { lineWidth: 1, priceLineVisible: false, lastValueVisible: false }),
      ema: c.addSeries(LineSeries, { lineWidth: 1, lineStyle: 2, priceLineVisible: false, lastValueVisible: false }),
      vwap: c.addSeries(LineSeries, { lineWidth: 1, lineStyle: 1, priceLineVisible: false, lastValueVisible: false }),
    };
    this.series.volume.priceScale().applyOptions({ scaleMargins: { top: 0.82, bottom: 0 } });
    this.style();
    // Restyle when the edition flips between Day and Night (a class on <html>).
    if (typeof MutationObserver !== 'undefined') {
      this.observer = new MutationObserver(() => this.style());
      this.observer.observe(document.documentElement, { attributes: true, attributeFilter: ['class'] });
    }
  }

  destroy() {
    this.observer?.disconnect();
    this.chart.remove();
  }

  /** Switches between candles and the tick line; clears what the old mode drew. */
  setMode(mode: ChartMode) {
    if (mode === this.mode) return;
    const wasTick = this.mode === 'tick';
    this.mode = mode;
    const tick = mode === 'tick';
    this.series.candle.applyOptions({ visible: !tick });
    this.series.volume.applyOptions({ visible: !tick });
    this.series.tick.applyOptions({ visible: tick });
    if (tick !== wasTick) {
      this.series.candle.setData([]);
      this.series.volume.setData([]);
      this.series.tick.setData([]);
      this.candles = [];
      this.shown = { first: 0, len: 0 };
      this.resetTicks();
      this.drawOverlays(false);
    }
    this.style();
  }

  setOverlays(o: Overlays) {
    this.overlays = o;
    this.drawOverlays(false);
  }

  /** The candles of the current symbol and interval, oldest first. Appends and last-bar changes are updates. */
  setCandles(candles: Candle[]) {
    if (this.mode === 'tick') return;
    const s = this.series;
    const first = candles[0]?.t ?? 0;
    const prev = this.shown;
    const last = candles[candles.length - 1];
    const incremental =
      prev.len > 0 && first === prev.first && candles.length >= prev.len && candles.length - prev.len <= 1;
    this.candles = candles;
    if (incremental && last) {
      s.candle.update(bar(last));
      s.volume.update(vol(last));
    } else {
      s.candle.setData(candles.map(bar));
      s.volume.setData(candles.map(vol));
      if (candles.length) this.chart.timeScale().scrollToRealTime();
    }
    this.shown = { first, len: candles.length };
    this.drawOverlays(incremental);
  }

  /** The current symbol's trades, oldest first. New trades after the last one drawn are updates. */
  setTicks(ticks: Trade[]) {
    if (this.mode !== 'tick') return;
    const at = this.lastTickId === null ? -1 : ticks.findIndex((t) => t.id === this.lastTickId);
    const fresh = at >= 0 ? ticks.slice(at + 1) : null;
    if (fresh && this.nextTick + fresh.length <= TICK_REBASE) {
      for (const t of fresh) this.series.tick.update(this.tickPoint(t));
    } else {
      this.resetTicks();
      this.series.tick.setData(ticks.map((t) => this.tickPoint(t)));
      if (ticks.length) this.chart.timeScale().scrollToRealTime();
    }
    this.lastTickId = ticks[ticks.length - 1]?.id ?? null;
  }

  private tickPoint(t: Trade) {
    const time = this.nextTick++;
    this.tickTimes.set(time, t.ts);
    return { time: time as UTCTimestamp, value: +t.px };
  }

  private resetTicks() {
    this.tickTimes.clear();
    this.lastTickId = null;
    this.nextTick = 1;
  }

  private drawOverlays(incremental: boolean) {
    const on = this.mode !== 'tick';
    const c = this.candles;
    const sets: [ISeriesApi<'Line'>, boolean, () => Point[]][] = [
      [this.series.sma, this.overlays.sma, () => sma(c, PERIOD)],
      [this.series.ema, this.overlays.ema, () => ema(c, PERIOD)],
      [this.series.vwap, this.overlays.vwap, () => vwap(c)],
    ];
    for (const [series, enabled, compute] of sets) {
      if (!on || !enabled) {
        if (!incremental) series.setData([]);
        continue;
      }
      const pts = compute();
      const last = pts[pts.length - 1];
      if (incremental && last) series.update(line(last));
      else series.setData(pts.map(line));
    }
  }

  /** Clock time (ms) of a horizontal-scale time in the current mode. */
  private clock(time: Time): number {
    const n = time as number;
    return this.mode === 'tick' ? (this.tickTimes.get(n) ?? 0) : n * 1000;
  }

  private style() {
    const k = tokens(this.el);
    const seconds = this.mode !== 'candles';
    const locale = currentDocumentLocale();
    this.chart.applyOptions({
      layout: {
        background: { type: ColorType.Solid, color: k.bg },
        textColor: k.text,
        fontFamily: k.font || undefined,
        attributionLogo: true,
      },
      grid: { vertLines: { color: k.border }, horzLines: { color: k.border } },
      rightPriceScale: { borderColor: k.border },
      timeScale: {
        borderColor: k.border,
        timeVisible: true,
        secondsVisible: seconds,
        // Axis labels in the reader's local time (the library's default is UTC).
        tickMarkFormatter: (time: Time) => {
          const d = new Date(this.clock(time));
          if (seconds)
            return formatTime(d, locale, { hour: '2-digit', minute: '2-digit', second: '2-digit', hour12: false });
          return d.getHours() === 0 && d.getMinutes() === 0
            ? formatDate(d, locale, { month: 'short', day: 'numeric' })
            : formatTime(d, locale, { hour: '2-digit', minute: '2-digit', hour12: false });
        },
      },
      localization: {
        timeFormatter: (time: Time) =>
          formatDateTime(this.clock(time), locale, seconds ? { dateStyle: 'medium', timeStyle: 'medium' } : undefined),
      },
      crosshair: { vertLine: { color: k.text }, horzLine: { color: k.text } },
    });
    const s = this.series;
    s.candle.applyOptions({ upColor: k.up, downColor: k.down, wickUpColor: k.up, wickDownColor: k.down });
    s.volume.applyOptions({ color: k.border });
    s.tick.applyOptions({ color: k.ink });
    s.sma.applyOptions({ color: k.ink });
    s.ema.applyOptions({ color: k.ink });
    s.vwap.applyOptions({ color: k.text });
  }
}
