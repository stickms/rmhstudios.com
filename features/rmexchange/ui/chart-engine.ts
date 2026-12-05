/**
 * The one owner of the price chart: it creates the lightweight-charts chart and its series, feeds them, restyles
 * them and tears them down. React (`PriceChart.tsx`) only hands it data and settings. The indicators
 * (`chart/indicator-set.ts`) and the drawings (`chart/drawing-layer.ts`, driven by `chart/drawing-controller.ts`)
 * hang off it.
 *
 * Live data never goes through `setData` per message: a candle message that changes the newest bar or adds the
 * next one is one `series.update()` (indicators included), and so is each new trade in tick mode. `setData` is for
 * a new symbol, a new interval or a gap. lightweight-charts scrolls with new bars only while the right edge is in
 * view (`shiftVisibleRangeOnNewBar`), so a reader who scrolled back stays where they are.
 *
 * Tick mode: the horizontal scale needs strictly rising times and trades share seconds, so each trade gets the
 * next integer as its time and the formatters map it back to the trade's clock time. Indicators and drawings are
 * off there.
 *
 * Tick-count candles (`tickbars`, 10T/100T/1000T) are candles whose open times are irregular and can share a
 * second, so they take the same treatment: bar i is drawn at time i + 1 and the formatters map it back to the bar's
 * first trade. Indicators run on the bars in order; drawings keep clock-time anchors and the drawing layer maps them
 * onto the bars by timestamp, so a line drawn on 1m lands on the same moment here.
 */
import {
  CandlestickSeries,
  ColorType,
  LineSeries,
  createChart,
  type IChartApi,
  type ISeriesApi,
  type Time,
  type UTCTimestamp,
} from 'lightweight-charts';
import { currentDocumentLocale, formatDate, formatDateTime, formatTime } from '@/lib/core/format';
import type { Candle, Trade } from '@features/rmexchange/engine/types';
import { DrawingController, type DrawingState } from './chart/drawing-controller';
import { DrawingLayer } from './chart/drawing-layer';
import type { Drawing } from './chart/drawings';
import { IndicatorSet } from './chart/indicator-set';
import type { IndicatorPrefs } from './chart/storage';

/** `seconds`: sub-minute candles, whose axis shows seconds. `tickbars`: tick-count candles (10T/100T/1000T). */
export type ChartMode = 'candles' | 'seconds' | 'tickbars' | 'tick';

export interface ChartHooks {
  /** The drawing tool, magnet or selection changed. */
  onDrawingState?: (s: DrawingState) => void;
  /** The drawings changed and should be saved. */
  onDrawingsChanged?: (d: Drawing[]) => void;
}

/** Tick mode re-bases (one setData) once this many points have been appended, so the series stays bounded. */
const TICK_REBASE = 4_000;

const ts = (t: number) => Math.floor(t / 1000) as UTCTimestamp;
const bar = (c: Candle) => ({ time: ts(c.t), open: +c.o, high: +c.h, low: +c.l, close: +c.c });

function tokens(el: HTMLElement) {
  const cs = getComputedStyle(el);
  const v = (n: string) => cs.getPropertyValue(n).trim();
  return {
    bg: v('--site-bg'),
    text: v('--site-text-muted'),
    border: v('--site-border'),
    ink: v('--site-text'),
    accent: v('--site-accent'),
    up: v('--site-success'),
    down: v('--site-danger'),
    font: v('--site-font-body'),
  };
}

export class ChartEngine {
  readonly chart: IChartApi;
  readonly series: {
    candle: ISeriesApi<'Candlestick'>;
    tick: ISeriesApi<'Line'>;
  };
  readonly indicators: IndicatorSet;
  readonly layer = new DrawingLayer();
  readonly drawing: DrawingController;
  private mode: ChartMode = 'candles';
  private stepMs = 60_000;
  /** The candles as drawn (tick-count bars re-timed to their index). */
  private candles: Candle[] = [];
  /** Tick-count bars: each bar's clock time (ms), by index. */
  private barTimes: number[] = [];
  private shown = { first: 0, len: 0 };
  /** Tick mode: integer time -> trade time (ms), the id of the newest point drawn, and the next integer time. */
  private tickTimes = new Map<number, number>();
  private lastTickId: string | null = null;
  private nextTick = 1;
  private observer: MutationObserver | null = null;

  constructor(
    private readonly el: HTMLElement,
    hooks: ChartHooks = {},
    create: typeof createChart = createChart,
  ) {
    const c = create(el, { autoSize: true });
    this.chart = c;
    this.series = {
      candle: c.addSeries(CandlestickSeries, { borderVisible: false }),
      tick: c.addSeries(LineSeries, { lineWidth: 2, priceLineVisible: true, lastValueVisible: true, visible: false }),
    };
    this.indicators = new IndicatorSet(c);
    this.series.candle.attachPrimitive(this.layer);
    this.drawing = new DrawingController(
      el,
      c,
      this.layer,
      (st) => hooks.onDrawingState?.(st),
      (d) => hooks.onDrawingsChanged?.(d),
    );
    this.style();
    // Restyle when the edition flips between Day and Night (a class on <html>).
    if (typeof MutationObserver !== 'undefined') {
      this.observer = new MutationObserver(() => this.style());
      this.observer.observe(document.documentElement, { attributes: true, attributeFilter: ['class'] });
    }
  }

  destroy() {
    this.observer?.disconnect();
    this.drawing.destroy();
    this.chart.remove();
  }

  /** Switches between candle intervals and the tick line; `stepMs` is the bar length. */
  setMode(mode: ChartMode, stepMs = this.stepMs) {
    this.stepMs = stepMs;
    if (mode === this.mode) return;
    const wasTick = this.mode === 'tick';
    this.mode = mode;
    const tick = mode === 'tick';
    this.series.candle.applyOptions({ visible: !tick });
    this.series.tick.applyOptions({ visible: tick });
    if (tick !== wasTick) {
      this.series.candle.setData([]);
      this.series.tick.setData([]);
      this.candles = [];
      this.shown = { first: 0, len: 0 };
      this.resetTicks();
      this.indicators.setEnabled(!tick, []);
      this.layer.setBars([], stepMs);
      this.drawing.setEnabled(!tick);
    }
    this.style();
  }

  setIndicators(prefs: IndicatorPrefs) {
    this.indicators.setPrefs(prefs, this.candles);
  }

  /** The candles of the current symbol and interval, oldest first. Appends and last-bar changes are updates. */
  setCandles(candles: Candle[]) {
    if (this.mode === 'tick') return;
    const first = candles[0]?.t ?? 0;
    const prev = this.shown;
    const last = candles[candles.length - 1];
    const incremental =
      prev.len > 0 && first === prev.first && candles.length >= prev.len && candles.length - prev.len <= 1;
    const indexed = this.mode === 'tickbars';
    const drawn = indexed ? candles.map((c, i) => ({ ...c, t: (i + 1) * 1000 })) : candles;
    this.barTimes = indexed ? candles.map((c) => c.t) : [];
    this.candles = drawn;
    if (incremental && last) {
      this.series.candle.update(bar(drawn[drawn.length - 1]));
    } else {
      this.series.candle.setData(drawn.map(bar));
      if (candles.length) this.chart.timeScale().scrollToRealTime();
    }
    this.shown = { first, len: candles.length };
    this.indicators.draw(drawn, incremental);
    // Drawings anchor in clock time; past either end a tick bar counts as the average bar's length.
    const step = indexed && candles.length > 1 ? Math.max(1, (candles[candles.length - 1].t - first) / (candles.length - 1)) : this.stepMs;
    this.layer.setBars(candles, step);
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

  /** Clock time (ms) of a horizontal-scale time in the current mode. */
  private clock(time: Time): number {
    const n = time as number;
    if (this.mode === 'tick') return this.tickTimes.get(n) ?? 0;
    if (this.mode === 'tickbars') return this.barTimes[n - 1] ?? 0;
    return n * 1000;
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
    s.tick.applyOptions({ color: k.ink });
    this.indicators.style({ ink: k.ink, muted: k.text, border: k.border, up: k.up, down: k.down });
    this.layer.colors = { ink: k.ink, muted: k.text, accent: k.accent || k.ink, bg: k.bg, font: k.font || 'sans-serif' };
    this.layer.update();
  }
}
