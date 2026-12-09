/**
 * LiveMark: the run chip, and the run's one spoken status (spec docs/superpowers/specs/2026-12-09-rmhcalculator-
 * redesign.md sections 3.4, 5.5 and 5.6).
 *
 * A run is `idle` (nothing shown), `working` (sent, nothing back yet: three dots), `live` (the model is writing: the
 * live dot), `done` (an ink outline and a check) or `stopped` (an edge outline and a square). The chip never says its
 * state by colour alone: each state has its own glyph and word. Working and Live are the signal chip, the one place the
 * signal colour marks state.
 *
 * The whole chip is `aria-hidden`: its word repeats the panel's `RunStatus`, and its seconds and dots tick, which a
 * screen reader would read out ten times a second. `RunStatus` says "Working" when a run starts and "Done" or "Stopped"
 * when it ends, once, and never the seconds.
 *
 * Cost: while a run is going the seconds re-render the running chips alone, 10 times a second (once a second under
 * Still), from one shared timer, so two chips on screen read the same tenth. The timer stops while the document is
 * hidden, while every chip is held (its panel hidden) and when no run is going. Nothing paints per frame.
 */
import { useCallback, useEffect, useRef, useState, useSyncExternalStore } from 'react';
import { useTranslation } from 'react-i18next';
import { Check, Square } from 'lucide-react';
import { cn } from '@/lib/utils';
import { useCalcStill } from '@/components/rmhcalculator/motion';
import { useOnScreen } from '@/components/rmhcalculator/useOnScreen';

export type RunState = 'idle' | 'working' | 'live' | 'done' | 'stopped';

/** A run's state from the two props every caller has: sent and not finished, and whether anything came back. */
export function deriveRunState(text: string, active: boolean): RunState {
  if (active) return text ? 'live' : 'working';
  return text ? 'done' : 'idle';
}

/**
 * The page's one run clock: a `performance.now()` reading every chip that is counting reads, refreshed on one interval
 * while at least one chip is subscribed and the document is visible. Hidden, the interval is cleared (not left to wake
 * and do nothing); visible again, it reads the time at once and starts over, and the chips work their seconds out from
 * their own start, so nothing is lost.
 */
const clock = {
  now: 0,
  period: 100,
  timer: null as number | null,
  listeners: new Set<() => void>(),
};

function clockTick() {
  clock.now = performance.now();
  for (const listener of clock.listeners) listener();
}

function clockStart() {
  if (clock.timer !== null || clock.listeners.size === 0 || document.visibilityState !== 'visible') return;
  clockTick();
  clock.timer = window.setInterval(clockTick, clock.period);
}

function clockStop() {
  if (clock.timer === null) return;
  window.clearInterval(clock.timer);
  clock.timer = null;
}

function clockOnVisibility() {
  if (document.visibilityState === 'visible') clockStart();
  else clockStop();
}

function subscribeClock(listener: () => void, period: number): () => void {
  if (clock.listeners.size === 0) document.addEventListener('visibilitychange', clockOnVisibility);
  clock.listeners.add(listener);
  if (period !== clock.period) {
    clock.period = period;
    clockStop();
  }
  clockStart();
  return () => {
    clock.listeners.delete(listener);
    if (clock.listeners.size > 0) return;
    clockStop();
    document.removeEventListener('visibilitychange', clockOnVisibility);
  };
}

const readClock = () => clock.now;
const readClockOnServer = () => 0;
const holdClock = () => () => {};

/**
 * When each run ended, by its start: recorded the first time any chip sees the run stopped, so every chip shows the
 * same time and a tab change after a run does not change it. The last few runs only.
 */
const runEnds = new Map<number, number>();
function runEnd(start: number): number {
  let end = runEnds.get(start);
  if (end === undefined) {
    end = performance.now();
    runEnds.set(start, end);
    if (runEnds.size > 8) {
      const oldest = runEnds.keys().next().value;
      if (oldest !== undefined) runEnds.delete(oldest);
    }
  }
  return end;
}

/**
 * Seconds since `startedAt` (a `performance.now()` reading), to be shown to one decimal. It ticks every 100ms while
 * `running` (every 1000ms under Still), holds while `paused` or while the document is hidden, and freezes at the
 * moment `running` turns false.
 */
export function useElapsed(
  startedAt: number | null | undefined,
  { running, paused = false }: { running: boolean; paused?: boolean },
): number | null {
  const still = useCalcStill();
  const counting = startedAt != null && running && !paused;
  const period = still ? 1000 : 100;
  const subscribe = useCallback(
    (onTick: () => void) => (counting ? subscribeClock(onTick, period) : holdClock()),
    [counting, period],
  );
  const now = useSyncExternalStore(subscribe, readClock, readClockOnServer);
  const [end, setEnd] = useState<{ start: number; at: number } | null>(null);
  useEffect(() => {
    if (startedAt != null && !running) setEnd({ start: startedAt, at: runEnd(startedAt) });
  }, [startedAt, running]);

  if (startedAt == null) return null;
  const at = !running && end?.start === startedAt ? end.at : now;
  return Math.max(0, (at - startedAt) / 1000);
}

export function LiveMark({
  state,
  startedAt,
  paused,
  className,
}: {
  state: RunState;
  /** `performance.now()` when the run was sent; no seconds are shown without it. */
  startedAt?: number | null;
  /** True while the chip's panel is hidden: the clock holds. */
  paused?: boolean;
  className?: string;
}) {
  const { t } = useTranslation('c-rmhcalculator');
  const ref = useRef<HTMLSpanElement>(null);
  const running = state === 'working' || state === 'live';
  const seconds = useElapsed(state === 'idle' ? null : startedAt, { running, paused });
  // The dots and the live dot loop: they pause while the chip is scrolled out of view (spec 6.8).
  const onScreen = useOnScreen(ref, running);

  if (state === 'idle') return null;

  const word =
    state === 'working'
      ? t('run-working', { defaultValue: 'Working' })
      : state === 'live'
        ? t('run-live', { defaultValue: 'Live' })
        : state === 'done'
          ? t('run-done', { defaultValue: 'Done' })
          : t('run-stopped', { defaultValue: 'Stopped' });

  return (
    <span
      ref={ref}
      className={cn('rmhcalc-live rmhcalc-t-label', className)}
      data-state={state}
      data-offscreen={running && !onScreen ? '' : undefined}
      aria-hidden="true"
    >
      <span className="rmhcalc-live__glyph">
        {state === 'working' ? (
          <span className="rmhcalc-live__dots">
            <span />
            <span />
            <span />
          </span>
        ) : state === 'live' ? (
          <span className="rmhcalc-live__dot" />
        ) : state === 'done' ? (
          <Check strokeWidth={2.5} />
        ) : (
          <Square strokeWidth={2.5} />
        )}
      </span>
      <span>{word}</span>
      {seconds !== null ? (
        // Isolated, so the seconds and their unit stay one phrase beside a word in the other direction.
        <bdi className="rmhcalc-live__secs">
          {t('run-elapsed', { defaultValue: '{{seconds}} s', seconds: seconds.toFixed(1) })}
        </bdi>
      ) : null}
    </span>
  );
}

/**
 * The panel's one spoken status, visually hidden: "Working" while a run goes (live included), then "Done" or
 * "Stopped". Empty while idle, so it says nothing on load.
 */
export function RunStatus({ state }: { state: RunState }) {
  const { t } = useTranslation('c-rmhcalculator');
  const text =
    state === 'working' || state === 'live'
      ? t('run-working', { defaultValue: 'Working' })
      : state === 'done'
        ? t('run-done', { defaultValue: 'Done' })
        : state === 'stopped'
          ? t('run-stopped', { defaultValue: 'Stopped' })
          : '';
  return (
    <p role="status" className="rmhcalc-status">
      {text}
    </p>
  );
}
