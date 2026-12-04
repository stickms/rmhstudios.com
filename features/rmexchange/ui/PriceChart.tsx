/**
 * The chart: TradingView's open-source lightweight-charts (Apache-2.0). Its attribution logo stays on
 * (`attributionLogo`), as its licence's NOTICE asks. `ChartEngine` owns the chart and its series; this component
 * only picks the interval and hands it data. Candles arrive at most every 250 ms per channel; each trade for the tick
 * line is a `series.update()`, which lightweight-charts paints once per frame however many arrive.
 */
import { useEffect, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { Button } from '@/components/ui/button';
import {
  CHART_INTERVALS,
  SHORT_HISTORY_INTERVALS,
  type ChartInterval,
  type Trade,
} from '@features/rmexchange/engine/types';
import { ChartEngine, type Overlay, type Overlays } from './chart-engine';
import { useExchange, useExchangeStore } from './context';

const NO_TICKS: Trade[] = [];

function intervalLabel(iv: ChartInterval, tick: string) {
  return iv === 'tick' ? tick : iv === '1d' ? '1D' : iv;
}

export function PriceChart() {
  const { t } = useTranslation('rmexchange');
  const ex = useExchangeStore();
  const interval = useExchange((s) => s.interval);
  const candles = useExchange((s) => s.candles);
  // Only the tick chart re-renders on every trade.
  const ticks = useExchange((s) => (s.interval === 'tick' ? s.ticks : NO_TICKS));
  const symbol = useExchange((s) => s.symbol);
  const [overlays, setOverlays] = useState<Overlays>({ sma: false, ema: false, vwap: false });
  const box = useRef<HTMLDivElement>(null);
  const engine = useRef<ChartEngine | null>(null);

  useEffect(() => {
    const e = new ChartEngine(box.current!);
    engine.current = e;
    return () => {
      e.destroy();
      engine.current = null;
    };
  }, []);

  useEffect(() => {
    engine.current?.setMode(interval === 'tick' ? 'tick' : SHORT_HISTORY_INTERVALS.includes(interval) ? 'seconds' : 'candles');
  }, [interval]);

  useEffect(() => {
    engine.current?.setCandles(candles);
  }, [candles]);

  useEffect(() => {
    engine.current?.setOverlays(overlays);
  }, [overlays]);

  useEffect(() => {
    if (interval === 'tick') engine.current?.setTicks(ticks);
  }, [ticks, interval]);

  const toggle = (o: Overlay) => setOverlays((v) => ({ ...v, [o]: !v[o] }));
  const note =
    interval === 'tick'
      ? t('chart.historyTick', { defaultValue: 'Live trades: the last 1,000' })
      : interval === '1s'
        ? t('chart.history1s', { defaultValue: '1s history: last 2 hours' })
        : interval === '5s'
          ? t('chart.history5s', { defaultValue: '5s history: last 6 hours' })
          : interval === '15s'
            ? t('chart.history15s', { defaultValue: '15s history: last 12 hours' })
            : null;

  return (
    <section aria-label={t('chart.title', { defaultValue: '{{symbol}} chart', symbol })} className="flex min-h-0 min-w-0 flex-1 flex-col">
      {/* On touch each chip's 44px target overhangs its 16px label, so wrapped rows sit 16px apart: closer, the next
          row's targets cover this row's labels. */}
      <div className="flex min-w-0 flex-wrap items-center gap-x-4 gap-y-1 px-3 py-1.5 pointer-coarse:gap-y-4 pointer-coarse:py-3">
        {/* On a phone the chips scroll sideways inside their row; the page itself never does. */}
        <div
          role="group"
          aria-label={t('chart.interval', { defaultValue: 'Interval' })}
          className="-mx-1 flex max-w-full min-w-0 gap-1 overflow-x-auto px-1 [scrollbar-width:none] [&::-webkit-scrollbar]:hidden"
        >
          {CHART_INTERVALS.map((iv) => (
            <Button
              key={iv}
              size="xs"
              variant="ghost"
              data-affordance="none"
              aria-pressed={interval === iv}
              onClick={() => ex.setInterval(iv)}
              className={`shrink-0 px-2 no-underline ${interval === iv ? 'font-semibold text-site-text' : 'text-site-text-muted'}`}
            >
              {intervalLabel(iv, t('chart.tick', { defaultValue: 'Tick' }))}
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
              disabled={interval === 'tick'}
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
        {note && <p className="text-xs text-site-text-muted">{note}</p>}
      </div>
      <div ref={box} className="min-h-64 flex-1" />
    </section>
  );
}
