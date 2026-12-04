/**
 * The chart's indicators: MA, EMA, VWAP, Bollinger Bands and volume on the price pane; RSI and MACD each in a pane
 * of their own. A series exists only while its indicator is on (an RSI or MACD pane is removed with it). Values are
 * computed from the loaded candles; a live update of the newest bar becomes one `update()` per series.
 */
import {
  HistogramSeries,
  LineSeries,
  type IChartApi,
  type ISeriesApi,
  type SeriesType,
  type UTCTimestamp,
} from 'lightweight-charts';
import { bollinger, ema, macd, rsi, sma, vwap } from '@features/rmexchange/engine/indicators';
import type { Candle } from '@features/rmexchange/engine/types';
import type { IndicatorPrefs } from './storage';

export interface IndicatorColors {
  ink: string;
  muted: string;
  border: string;
  up: string;
  down: string;
}

const ts = (t: number) => Math.floor(t / 1000) as UTCTimestamp;
const QUIET = { lineWidth: 1, priceLineVisible: false, lastValueVisible: false } as const;

type Line = ISeriesApi<'Line'>;
type Hist = ISeriesApi<'Histogram'>;

interface Parts {
  ma?: Line;
  ema?: Line;
  vwap?: Line;
  bb?: { upper: Line; middle: Line; lower: Line };
  volume?: Hist;
  rsi?: Line;
  macd?: { macd: Line; signal: Line; hist: Hist };
}

export class IndicatorSet {
  private p: Parts = {};
  private prefs: IndicatorPrefs | null = null;
  private enabled = true;
  private colors: IndicatorColors = { ink: '#111', muted: '#666', border: '#ddd', up: '#0a0', down: '#a00' };

  constructor(private readonly chart: IChartApi) {}

  /** Off in tick mode: every indicator series and pane goes. */
  setEnabled(on: boolean, candles: Candle[]) {
    this.enabled = on;
    this.sync(candles);
  }

  setPrefs(prefs: IndicatorPrefs, candles: Candle[]) {
    this.prefs = prefs;
    this.sync(candles);
  }

  style(c: IndicatorColors) {
    this.colors = c;
    const p = this.p;
    p.ma?.applyOptions({ color: c.ink });
    p.ema?.applyOptions({ color: c.ink });
    p.vwap?.applyOptions({ color: c.muted });
    for (const s of p.bb ? [p.bb.upper, p.bb.middle, p.bb.lower] : []) s.applyOptions({ color: c.muted });
    p.volume?.applyOptions({ color: c.border });
    p.rsi?.applyOptions({ color: c.ink });
    p.macd?.macd.applyOptions({ color: c.ink });
    p.macd?.signal.applyOptions({ color: c.muted });
  }

  /** Feeds every live indicator; `incremental` (the newest bar changed or was appended) updates only the last point. */
  draw(candles: Candle[], incremental: boolean) {
    const p = this.p;
    const pr = this.prefs;
    if (!pr) return;
    const put = (s: Line | Hist | undefined, pts: { t: number; value: number; color?: string }[]) => {
      if (!s) return;
      const last = pts[pts.length - 1];
      if (incremental && last) s.update({ time: ts(last.t), value: last.value, ...(last.color ? { color: last.color } : {}) });
      else s.setData(pts.map((q) => ({ time: ts(q.t), value: q.value, ...(q.color ? { color: q.color } : {}) })));
    };
    put(p.ma, sma(candles, pr.ma.period));
    put(p.ema, ema(candles, pr.ema.period));
    put(p.vwap, vwap(candles));
    if (p.bb) {
      const b = bollinger(candles);
      put(p.bb.upper, b.map((x) => ({ t: x.t, value: x.upper })));
      put(p.bb.middle, b.map((x) => ({ t: x.t, value: x.middle })));
      put(p.bb.lower, b.map((x) => ({ t: x.t, value: x.lower })));
    }
    put(p.volume, candles.map((c) => ({ t: c.t, value: +c.v })));
    put(p.rsi, rsi(candles));
    if (p.macd) {
      const m = macd(candles);
      put(p.macd.macd, m.map((x) => ({ t: x.t, value: x.macd })));
      put(p.macd.signal, m.map((x) => ({ t: x.t, value: x.signal })));
      put(
        p.macd.hist,
        m.map((x) => ({ t: x.t, value: x.hist, color: x.hist >= 0 ? this.colors.up : this.colors.down })),
      );
    }
  }

  /** Creates the series of indicators that are on and removes those that are off, then redraws. */
  private sync(candles: Candle[]) {
    const pr = this.prefs;
    if (!pr) return;
    const on = (k: keyof IndicatorPrefs) => this.enabled && pr[k].on;
    const c = this.chart;
    const p = this.p;
    const line = (opts: object = {}, pane = 0) => c.addSeries(LineSeries, { ...QUIET, ...opts }, pane);

    if (on('ma') && !p.ma) p.ma = line();
    if (on('ema') && !p.ema) p.ema = line({ lineStyle: 2 });
    if (on('vwap') && !p.vwap) p.vwap = line({ lineStyle: 1 });
    if (on('bb') && !p.bb) p.bb = { upper: line({ lineStyle: 2 }), middle: line(), lower: line({ lineStyle: 2 }) };
    if (on('volume') && !p.volume) {
      p.volume = c.addSeries(HistogramSeries, { priceFormat: { type: 'volume' }, priceScaleId: '', lastValueVisible: false, priceLineVisible: false }, 0);
      p.volume.priceScale().applyOptions({ scaleMargins: { top: 0.82, bottom: 0 } });
    }
    if (on('rsi') && !p.rsi) {
      p.rsi = line({ lastValueVisible: true }, c.panes().length);
      for (const price of [70, 30]) p.rsi.createPriceLine({ price, color: this.colors.border, lineWidth: 1, lineStyle: 2, axisLabelVisible: false, title: '' });
      this.sizePanes();
    }
    if (on('macd') && !p.macd) {
      const pane = c.panes().length;
      p.macd = {
        hist: c.addSeries(HistogramSeries, { ...QUIET }, pane),
        macd: line({ lastValueVisible: true }, pane),
        signal: line({}, pane),
      };
      this.sizePanes();
    }

    const drop = (...series: (ISeriesApi<SeriesType> | undefined)[]) => {
      for (const s of series) if (s) c.removeSeries(s);
    };
    const dropPane = (...series: ISeriesApi<SeriesType>[]) => {
      const pane = series[0].getPane();
      drop(...series);
      // An emptied indicator pane goes too, so the price pane takes its room back.
      const i = c.panes().indexOf(pane);
      if (i > 0 && pane.getSeries().length === 0) c.removePane(i);
    };
    if (!on('ma') && p.ma) {
      drop(p.ma);
      p.ma = undefined;
    }
    if (!on('ema') && p.ema) {
      drop(p.ema);
      p.ema = undefined;
    }
    if (!on('vwap') && p.vwap) {
      drop(p.vwap);
      p.vwap = undefined;
    }
    if (!on('bb') && p.bb) {
      drop(p.bb.upper, p.bb.middle, p.bb.lower);
      p.bb = undefined;
    }
    if (!on('volume') && p.volume) {
      drop(p.volume);
      p.volume = undefined;
    }
    if (!on('rsi') && p.rsi) {
      dropPane(p.rsi);
      p.rsi = undefined;
    }
    if (!on('macd') && p.macd) {
      dropPane(p.macd.hist, p.macd.macd, p.macd.signal);
      p.macd = undefined;
    }

    this.style(this.colors);
    this.draw(candles, false);
  }

  /** The price pane keeps most of the height: 3 parts to each indicator pane's 1. */
  private sizePanes() {
    this.chart.panes().forEach((pane, i) => pane.setStretchFactor(i === 0 ? 3 : 1));
  }
}
