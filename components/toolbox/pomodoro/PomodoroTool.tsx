import { useEffect, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { Button } from '@/components/ui/button';
import { NumberField } from '@/components/toolbox/fields';
import { beep } from '@/components/toolbox/beep';
import { ToolFrame, ToolSection } from '@/components/toolbox/ToolFrame';
import { useTicker } from '@/components/toolbox/useTicker';
import { formatClock } from '@/lib/toolbox/countdown';
import { DEFAULT_POMODORO, START_STATE, nextState, phaseMs, type Phase, type PomodoroSettings } from '@/lib/toolbox/pomodoro';

export function PomodoroTool() {
  const { t } = useTranslation('toolbox');
  const [settings, setSettings] = useState<PomodoroSettings>(DEFAULT_POMODORO);
  const [state, setState] = useState(START_STATE);
  const [endAt, setEndAt] = useState<number | null>(null);
  const [pausedLeft, setPausedLeft] = useState<number | null>(null);
  const now = useTicker(250, endAt !== null);
  const length = phaseMs(state.phase, settings);
  const left = endAt !== null && now !== null ? Math.max(0, endAt - now) : (pausedLeft ?? length);
  const running = endAt !== null;
  const handled = useRef<number | null>(null);

  const phaseName = (p: Phase): string => {
    switch (p) {
      case 'focus':
        return t('pomo-focus', { defaultValue: 'Focus' });
      case 'short':
        return t('pomo-short', { defaultValue: 'Short break' });
      case 'long':
        return t('pomo-long', { defaultValue: 'Long break' });
    }
  };

  // When a phase runs out, sound the bell and roll straight into the next one.
  useEffect(() => {
    if (endAt === null || now === null || now < endAt || handled.current === endAt) return;
    handled.current = endAt;
    beep();
    const next = nextState(state, settings);
    setState(next);
    setEndAt(Date.now() + phaseMs(next.phase, settings));
  }, [now, endAt, state, settings]);

  // The countdown in the tab title, so it can be read from another tab.
  useEffect(() => {
    if (!running) return;
    const original = document.title;
    document.title = `${formatClock(left)} · ${phaseName(state.phase)}`;
    return () => {
      document.title = original;
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [running, formatClock(left), state.phase]);

  const start = () => {
    setEndAt(Date.now() + (pausedLeft ?? length));
    setPausedLeft(null);
  };
  const pause = () => {
    if (endAt === null) return;
    setPausedLeft(Math.max(0, endAt - Date.now()));
    setEndAt(null);
  };
  const setNum = (key: keyof PomodoroSettings) => (v: string) => {
    const n = Math.max(1, Math.min(180, Math.floor(Number(v) || 1)));
    setSettings((s) => ({ ...s, [key]: n }));
    setPausedLeft(null);
    if (!running) setEndAt(null);
  };

  return (
    <ToolFrame slug="pomodoro">
      <ToolSection title={phaseName(state.phase)}>
        <p className="t-title font-mono" dir="ltr" aria-live="off">
          {formatClock(left)}
        </p>
        <p className="t-meta" aria-live="polite">
          {t('pomo-progress', { defaultValue: 'Focus block {{n}} of {{rounds}}. {{done}} finished this session.', n: Math.min(state.completed + 1, settings.rounds), rounds: settings.rounds, done: state.total })}
        </p>
        <div className="flex flex-wrap gap-2">
          {running ? (
            <Button variant="default" onClick={pause}>
              {t('pomo-pause', { defaultValue: 'Pause' })}
            </Button>
          ) : (
            <Button variant="primary" onClick={start}>
              {pausedLeft !== null ? t('pomo-resume', { defaultValue: 'Resume' }) : t('pomo-start', { defaultValue: 'Start' })}
            </Button>
          )}
          <Button
            variant="default"
            onClick={() => {
              const next = nextState(state, settings);
              setState(next);
              setPausedLeft(null);
              setEndAt(running ? Date.now() + phaseMs(next.phase, settings) : null);
            }}
          >
            {t('pomo-skip', { defaultValue: 'Skip to the next' })}
          </Button>
          <Button
            variant="default"
            onClick={() => {
              setState(START_STATE);
              setEndAt(null);
              setPausedLeft(null);
            }}
          >
            {t('pomo-reset', { defaultValue: 'Start over' })}
          </Button>
        </div>
      </ToolSection>
      <ToolSection title={t('pomo-settings', { defaultValue: 'Lengths' })}>
        <div className="grid gap-4 sm:grid-cols-2">
          <NumberField label={t('pomo-focus-min', { defaultValue: 'Focus (minutes)' })} value={String(settings.focusMinutes)} onChange={setNum('focusMinutes')} min={1} max={180} step="1" />
          <NumberField label={t('pomo-short-min', { defaultValue: 'Short break (minutes)' })} value={String(settings.shortMinutes)} onChange={setNum('shortMinutes')} min={1} max={180} step="1" />
          <NumberField label={t('pomo-long-min', { defaultValue: 'Long break (minutes)' })} value={String(settings.longMinutes)} onChange={setNum('longMinutes')} min={1} max={180} step="1" />
          <NumberField label={t('pomo-rounds', { defaultValue: 'Focus blocks before a long break' })} value={String(settings.rounds)} onChange={setNum('rounds')} min={1} max={12} step="1" />
        </div>
        <p className="t-meta">{t('pomo-note', { defaultValue: 'Keep this tab open. A sound plays when a block ends.' })}</p>
      </ToolSection>
    </ToolFrame>
  );
}
