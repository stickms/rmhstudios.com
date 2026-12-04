/**
 * The chart: TradingView's open-source lightweight-charts (Apache-2.0). Its attribution logo stays on
 * (`attributionLogo`), as its licence's NOTICE asks. `ChartEngine` owns the chart, its series, the indicators and
 * the drawings; this component picks the interval and holds the settings, and `ChartFeed` hands it data (so a
 * candle re-renders that leaf, not the toolbar). Candles arrive at most
 * every 250 ms per channel; each trade for the tick line is a `series.update()`, which lightweight-charts paints
 * once per frame however many arrive.
 *
 * Drawings are saved per symbol and the indicator settings once, both in this device's storage (chart/storage.ts).
 */
import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { useArrival } from '@/components/ui/arrive';
import { Button } from '@/components/ui/button';
import { Skeleton } from '@/components/ui/skeleton';
import {
  CHART_INTERVALS,
  SHORT_HISTORY_INTERVALS,
  TICK_INTERVALS,
  type CandleInterval,
  type ChartInterval,
  type Trade,
} from '@features/rmexchange/engine/types';
import { ChartEngine } from './chart-engine';
import { DrawMenu, DrawRail, DrawStatus, IndicatorsMenu, type DrawActions } from './ChartTools';
import type { DrawingState } from './chart/drawing-controller';
import { loadDrawings, loadIndicators, saveDrawings, saveIndicators, type IndicatorPrefs } from './chart/storage';
import { useExchange, useExchangeLive, useExchangeStore } from './context';

const NO_TICKS: Trade[] = [];
const STEP_MS: Record<CandleInterval, number> = {
  '1s': 1_000,
  '5s': 5_000,
  '15s': 15_000,
  '1m': 60_000,
  '5m': 300_000,
  '15m': 900_000,
  '1h': 3_600_000,
  '1d': 86_400_000,
};
const IDLE: DrawingState = { tool: 'select', magnet: false, selected: null, count: 0, placed: 0 };

function intervalLabel(iv: ChartInterval, tick: string) {
  return iv === 'tick' ? tick : iv === '1d' ? '1D' : iv;
}

/** Del / Backspace deletes the selected drawing and Esc drops the tool, unless the reader is typing. */
function typing(e: KeyboardEvent) {
  const el = e.target as HTMLElement | null;
  return !!el && (el.isContentEditable || /^(INPUT|TEXTAREA|SELECT)$/.test(el.tagName));
}

/**
 * The live data, read here and nowhere else: each candle or trade re-renders this leaf (which draws nothing) and
 * not the toolbar around the chart. The mode is set before the data, in one component, so a remount onto a store
 * that already holds candles (back from another page) draws them in the right mode at once.
 */
function ChartFeed({ engine }: { engine: ChartEngine }) {
  const interval = useExchange((s) => s.interval);
  const candles = useExchange((s) => s.candles);
  // Only the tick chart reads every trade.
  const ticks = useExchange((s) => (s.interval === 'tick' ? s.ticks : NO_TICKS));
  const tick = interval === 'tick';

  useEffect(() => {
    const bars = (TICK_INTERVALS as readonly string[]).includes(interval);
    const mode = tick ? 'tick' : bars ? 'tickbars' : SHORT_HISTORY_INTERVALS.includes(interval as CandleInterval) ? 'seconds' : 'candles';
    engine.setMode(mode, tick || bars ? 1_000 : STEP_MS[interval as CandleInterval]);
  }, [engine, interval, tick]);

  useEffect(() => {
    engine.setCandles(candles);
  }, [engine, candles]);

  useEffect(() => {
    if (tick) engine.setTicks(ticks);
  }, [engine, ticks, tick]);

  return null;
}

export function PriceChart() {
  const { t } = useTranslation('rmexchange');
  const ex = useExchangeStore();
  const interval = useExchange((s) => s.interval);
  const symbol = useExchange((s) => s.symbol);
  const [indicators, setIndicators] = useState<IndicatorPrefs>(loadIndicators);
  const [draw, setDraw] = useState<DrawingState>(IDLE);
  const box = useRef<HTMLDivElement>(null);
  // State, not only a ref: <ChartFeed> mounts once the engine exists.
  const [chart, setChart] = useState<ChartEngine | null>(null);
  const engine = useRef<ChartEngine | null>(null);
  const symbolRef = useRef(symbol);
  symbolRef.current = symbol;
  const tick = interval === 'tick';
  // The tick chart draws the trades channel; the others wait for their candles' first snapshot.
  const loaded = useExchange((s) => (s.interval === 'tick' ? s.loaded.trades : s.loaded.candles));
  // The server-drawn frame (a store that never starts) has no chart: only its loading block.
  const live = useExchangeLive();
  const arrive = useArrival(loaded);

  useEffect(() => {
    if (!live) return;
    const e = new ChartEngine(box.current!, {
      onDrawingState: setDraw,
      onDrawingsChanged: (d) => saveDrawings(symbolRef.current, d),
    });
    engine.current = e;
    setChart(e);
    return () => {
      e.destroy();
      engine.current = null;
      setChart(null);
    };
  }, [live]);

  useEffect(() => {
    chart?.drawing.setDrawings(loadDrawings(symbol));
  }, [chart, symbol]);

  useEffect(() => {
    chart?.setIndicators(indicators);
    saveIndicators(indicators);
  }, [chart, indicators]);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      const d = engine.current?.drawing;
      if (!d || typing(e)) return;
      if ((e.key === 'Delete' || e.key === 'Backspace') && d.state().selected) {
        e.preventDefault();
        d.deleteSelected();
      } else if (e.key === 'Escape' && d.tool !== 'select') {
        d.setTool('select');
      }
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, []);

  const actions = useMemo<DrawActions>(
    () => ({
      setTool: (tool) => engine.current?.drawing.setTool(tool),
      setMagnet: (on) => engine.current?.drawing.setMagnet(on),
      deleteSelected: () => engine.current?.drawing.deleteSelected(),
      clearAll: () => engine.current?.drawing.clearAll(),
    }),
    [],
  );

  const onText = useCallback((id: string, text: string) => engine.current?.drawing.setText(id, text), []);

  const note = tick
    ? t('chart.historyTick', { defaultValue: 'Live trades: the last 1,000' })
    : (TICK_INTERVALS as readonly string[]).includes(interval)
      ? t('chart.historyTickBars', { defaultValue: '{{n}} trades per bar, from recent trade history', n: Number.parseInt(interval, 10) })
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
        {/* On a phone the chips scroll sideways inside their row; the page itself never does. A scroller clips what
            overhangs it, so on touch it is padded top and bottom (and pulled back by as much) to hold each chip's 44px
            target. */}
        <div
          role="group"
          aria-label={t('chart.interval', { defaultValue: 'Interval' })}
          className="-mx-1 flex max-w-full min-w-0 gap-1 overflow-x-auto px-1 [scrollbar-width:none] pointer-coarse:-my-3.5 pointer-coarse:gap-0 pointer-coarse:py-3.5 [&::-webkit-scrollbar]:hidden"
        >
          {CHART_INTERVALS.map((iv) => (
            // A ghost chip's box is just its label; its 44px touch target is centred on it. A 44px slot per chip keeps
            // neighbouring targets from overlapping on touch.
            <span key={iv} className="flex shrink-0 justify-center pointer-coarse:w-11">
              <Button
                size="xs"
                variant="ghost"
                data-affordance="none"
                aria-pressed={interval === iv}
                onClick={() => ex.setInterval(iv)}
                className={`shrink-0 px-2 no-underline ${interval === iv ? 'font-semibold text-site-text' : 'text-site-text-muted'}`}
              >
                {intervalLabel(iv, t('chart.tick', { defaultValue: 'Tick' }))}
              </Button>
            </span>
          ))}
        </div>
        <div className="flex items-center gap-2">
          <DrawMenu state={draw} actions={actions} disabled={tick} />
          <IndicatorsMenu prefs={indicators} onChange={setIndicators} disabled={tick} />
        </div>
        {note && <p className="text-xs text-site-text-muted">{note}</p>}
      </div>
      {chart && <ChartFeed engine={chart} />}
      <DrawStatus state={draw} actions={actions} onText={onText} />
      <div className="flex min-h-64 min-w-0 flex-1">
        <DrawRail state={draw} actions={actions} disabled={tick} />
        <div className="relative flex min-w-0 flex-1">
          <div ref={box} className={`min-w-0 flex-1 ${arrive ?? ''}`} />
          {/* Until the first candles (or trades, on the tick chart) land, a still block where the bars will be. Above the
              chart's canvases, which stack with z-index. */}
          {!loaded && (
            <div role="status" aria-busy="true" className="absolute inset-0 z-10 bg-site-bg px-3 pb-3">
              <span className="sr-only">{t('chart.loading', { defaultValue: 'Loading the chart…' })}</span>
              <Skeleton aria-hidden className="size-full" />
            </div>
          )}
        </div>
      </div>
    </section>
  );
}
