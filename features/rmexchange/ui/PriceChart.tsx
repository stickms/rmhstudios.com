/**
 * The chart: TradingView's open-source lightweight-charts (Apache-2.0). Its attribution logo stays on
 * (`attributionLogo`), as its licence's NOTICE asks. Colours come from the `--site-*` tokens of the current
 * edition, so Day and Night both read. The chart redraws only when a candle message arrives.
 */
import { useEffect, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';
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
import { Button } from '@/components/ui/button';
import { currentDocumentLocale, formatDate, formatDateTime, formatTime } from '@/lib/core/format';
import { ema, sma, vwap, type Point } from '@features/rmexchange/engine/indicators';
import { CANDLE_INTERVALS, type Candle, type CandleInterval } from '@features/rmexchange/engine/types';
import { useExchange, useExchangeStore } from './context';

type Overlay = 'sma' | 'ema' | 'vwap';
const PERIOD = 20;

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

const ts = (t: number) => Math.floor(t / 1000) as UTCTimestamp;
const bar = (c: Candle) => ({ time: ts(c.t), open: +c.o, high: +c.h, low: +c.l, close: +c.c });
const line = (p: Point) => ({ time: ts(p.t), value: p.value });

/** Axis labels in the reader's local time (the library's default is UTC). */
function localTick(time: UTCTimestamp): string {
  const d = new Date(time * 1000);
  return d.getHours() === 0 && d.getMinutes() === 0
    ? formatDate(d, currentDocumentLocale(), { month: 'short', day: 'numeric' })
    : formatTime(d, currentDocumentLocale(), { hour: '2-digit', minute: '2-digit', hour12: false });
}

function intervalLabel(iv: CandleInterval) {
  return iv === '1d' ? '1D' : iv;
}

export function PriceChart() {
  const { t } = useTranslation('rmexchange');
  const ex = useExchangeStore();
  const interval = useExchange((s) => s.interval);
  const candles = useExchange((s) => s.candles);
  const symbol = useExchange((s) => s.symbol);
  const [overlays, setOverlays] = useState<Record<Overlay, boolean>>({ sma: false, ema: false, vwap: false });
  const box = useRef<HTMLDivElement>(null);
  const chart = useRef<IChartApi | null>(null);
  const series = useRef<{
    candle: ISeriesApi<'Candlestick'>;
    volume: ISeriesApi<'Histogram'>;
    sma: ISeriesApi<'Line'>;
    ema: ISeriesApi<'Line'>;
    vwap: ISeriesApi<'Line'>;
  } | null>(null);
  const shown = useRef<{ first: number; len: number }>({ first: 0, len: 0 });

  // Create once; restyle when the edition changes (the html class flips between Day and Night).
  useEffect(() => {
    const el = box.current!;
    const c = createChart(el, { autoSize: true });
    const s = {
      candle: c.addSeries(CandlestickSeries, { borderVisible: false }),
      volume: c.addSeries(HistogramSeries, { priceFormat: { type: 'volume' }, priceScaleId: '' }),
      sma: c.addSeries(LineSeries, { lineWidth: 1, priceLineVisible: false, lastValueVisible: false }),
      ema: c.addSeries(LineSeries, { lineWidth: 1, lineStyle: 2, priceLineVisible: false, lastValueVisible: false }),
      vwap: c.addSeries(LineSeries, { lineWidth: 1, lineStyle: 1, priceLineVisible: false, lastValueVisible: false }),
    };
    s.volume.priceScale().applyOptions({ scaleMargins: { top: 0.82, bottom: 0 } });
    const style = () => {
      const k = tokens(el);
      c.applyOptions({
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
          secondsVisible: false,
          tickMarkFormatter: (time: Time) => localTick(time as UTCTimestamp),
        },
        localization: { timeFormatter: (time: Time) => formatDateTime((time as number) * 1000, currentDocumentLocale()) },
        crosshair: { vertLine: { color: k.text }, horzLine: { color: k.text } },
      });
      s.candle.applyOptions({ upColor: k.up, downColor: k.down, wickUpColor: k.up, wickDownColor: k.down });
      s.volume.applyOptions({ color: k.border });
      s.sma.applyOptions({ color: k.ink });
      s.ema.applyOptions({ color: k.ink });
      s.vwap.applyOptions({ color: k.text });
    };
    style();
    const mo = new MutationObserver(style);
    mo.observe(document.documentElement, { attributes: true, attributeFilter: ['class'] });
    chart.current = c;
    series.current = s;
    return () => {
      mo.disconnect();
      c.remove();
      chart.current = null;
      series.current = null;
    };
  }, []);

  useEffect(() => {
    const s = series.current;
    if (!s) return;
    const first = candles[0]?.t ?? 0;
    const prev = shown.current;
    const incremental = prev.len > 0 && first === prev.first && candles.length - prev.len <= 1 && candles.length >= prev.len;
    const last = candles[candles.length - 1];
    if (incremental && last) {
      s.candle.update(bar(last));
      s.volume.update({ time: ts(last.t), value: +last.v });
    } else {
      s.candle.setData(candles.map(bar));
      s.volume.setData(candles.map((c) => ({ time: ts(c.t), value: +c.v })));
      if (candles.length) chart.current?.timeScale().scrollToRealTime();
    }
    shown.current = { first, len: candles.length };
    s.sma.setData(overlays.sma ? sma(candles, PERIOD).map(line) : []);
    s.ema.setData(overlays.ema ? ema(candles, PERIOD).map(line) : []);
    s.vwap.setData(overlays.vwap ? vwap(candles).map(line) : []);
  }, [candles, overlays]);

  const toggle = (o: Overlay) => setOverlays((v) => ({ ...v, [o]: !v[o] }));

  return (
    <section aria-label={t('chart.title', { defaultValue: '{{symbol}} chart', symbol })} className="flex min-h-0 flex-1 flex-col">
      <div className="flex flex-wrap items-center gap-x-4 gap-y-1 px-3 py-1.5">
        <div role="group" aria-label={t('chart.interval', { defaultValue: 'Interval' })} className="flex gap-1">
          {CANDLE_INTERVALS.map((iv) => (
            <Button
              key={iv}
              size="xs"
              variant="ghost"
              data-affordance="none"
              aria-pressed={interval === iv}
              onClick={() => ex.setInterval(iv)}
              className={`px-2 no-underline ${interval === iv ? 'font-semibold text-site-text' : 'text-site-text-muted'}`}
            >
              {intervalLabel(iv)}
            </Button>
          ))}
        </div>
        <div role="group" aria-label={t('chart.overlays', { defaultValue: 'Overlays' })} className="flex gap-1">
          {(['sma', 'ema', 'vwap'] as const).map((o) => (
            <Button
              key={o}
              size="xs"
              variant="ghost"
              data-affordance="none"
              aria-pressed={overlays[o]}
              onClick={() => toggle(o)}
              className={`px-2 no-underline ${overlays[o] ? 'font-semibold text-site-text' : 'text-site-text-muted'}`}
            >
              {o === 'sma'
                ? t('chart.sma', { defaultValue: 'SMA 20' })
                : o === 'ema'
                  ? t('chart.ema', { defaultValue: 'EMA 20' })
                  : t('chart.vwap', { defaultValue: 'VWAP' })}
            </Button>
          ))}
        </div>
      </div>
      <div ref={box} className="min-h-64 flex-1" />
    </section>
  );
}
