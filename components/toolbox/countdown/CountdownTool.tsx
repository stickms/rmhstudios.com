import { useEffect, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { Button } from '@/components/ui/button';
import { Tabs } from '@/components/ui/tabs';
import { LabeledInput, NumberField } from '@/components/toolbox/fields';
import { beep } from '@/components/toolbox/beep';
import { ResultRow, ToolFrame, ToolSection } from '@/components/toolbox/ToolFrame';
import { useTicker } from '@/components/toolbox/useTicker';
import { extremeLaps, formatClock, formatStopwatch, lapsFrom, remaining, toMs } from '@/lib/toolbox/countdown';

type Mode = 'date' | 'timer' | 'stopwatch';

const pad = (n: number) => String(n).padStart(2, '0');
const localInput = (d: Date) => `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}T${pad(d.getHours())}:${pad(d.getMinutes())}`;

function UntilDate() {
  const { t } = useTranslation('toolbox');
  const now = useTicker(1000);
  const [value, setValue] = useState('');
  // A sensible default (next New Year) is only known in the browser, where the clock and zone are.
  useEffect(() => {
    const d = new Date();
    setValue(localInput(new Date(d.getFullYear() + 1, 0, 1, 0, 0)));
  }, []);
  const target = value ? new Date(value).getTime() : Number.NaN;
  const r = now !== null && Number.isFinite(target) ? remaining(target, now) : null;

  return (
    <>
      <LabeledInput label={t('cd-target', { defaultValue: 'Date and time' })} value={value} onChange={setValue} type="datetime-local" />
      {r && (
        <ToolSection title={r.done ? t('cd-passed', { defaultValue: 'This moment passed' }) : t('cd-left', { defaultValue: 'Time left' })}>
          <p className="t-title font-mono" dir="ltr" aria-live="off">
            {r.days > 0 ? `${r.days}d ` : ''}
            {pad(r.hours)}:{pad(r.minutes)}:{pad(r.seconds)}
          </p>
          {r.done && <p className="t-meta">{t('cd-ago', { defaultValue: 'That was this long ago.' })}</p>}
        </ToolSection>
      )}
    </>
  );
}

function CountdownTimer() {
  const { t } = useTranslation('toolbox');
  const [h, setH] = useState('0');
  const [m, setM] = useState('5');
  const [s, setS] = useState('0');
  const [endAt, setEndAt] = useState<number | null>(null);
  const [pausedLeft, setPausedLeft] = useState<number | null>(null);
  const [finished, setFinished] = useState(false);
  const now = useTicker(200, endAt !== null);
  const chosen = toMs(Number(h) || 0, Number(m) || 0, Number(s) || 0);
  const left = endAt !== null && now !== null ? Math.max(0, endAt - now) : (pausedLeft ?? chosen);
  const rang = useRef(false);

  useEffect(() => {
    if (endAt !== null && now !== null && now >= endAt && !rang.current) {
      rang.current = true;
      setEndAt(null);
      setPausedLeft(null);
      setFinished(true);
      beep();
    }
  }, [now, endAt]);

  const start = () => {
    rang.current = false;
    setFinished(false);
    setEndAt(Date.now() + (pausedLeft ?? chosen));
    setPausedLeft(null);
  };
  const pause = () => {
    if (endAt === null) return;
    setPausedLeft(Math.max(0, endAt - Date.now()));
    setEndAt(null);
  };
  const reset = () => {
    setEndAt(null);
    setPausedLeft(null);
    setFinished(false);
  };
  const running = endAt !== null;

  return (
    <>
      <div className="grid grid-cols-3 gap-4">
        <NumberField label={t('cd-hours', { defaultValue: 'Hours' })} value={h} onChange={setH} min={0} step="1" />
        <NumberField label={t('cd-minutes', { defaultValue: 'Minutes' })} value={m} onChange={setM} min={0} step="1" />
        <NumberField label={t('cd-seconds', { defaultValue: 'Seconds' })} value={s} onChange={setS} min={0} step="1" />
      </div>
      <p className="t-title font-mono" dir="ltr" aria-live="off">
        {formatClock(left)}
      </p>
      {finished && (
        <p className="t-body" role="status">
          {t('cd-done', { defaultValue: 'Time is up.' })}
        </p>
      )}
      <div className="flex flex-wrap gap-2">
        {running ? (
          <Button variant="default" onClick={pause}>
            {t('cd-pause', { defaultValue: 'Pause' })}
          </Button>
        ) : (
          <Button variant="primary" onClick={start} disabled={(pausedLeft ?? chosen) <= 0}>
            {pausedLeft !== null ? t('cd-resume', { defaultValue: 'Resume' }) : t('cd-start', { defaultValue: 'Start' })}
          </Button>
        )}
        <Button variant="default" onClick={reset}>
          {t('cd-reset', { defaultValue: 'Reset' })}
        </Button>
      </div>
      <p className="t-meta">{t('cd-note', { defaultValue: 'Keep this tab open. A sound plays when the time is up.' })}</p>
    </>
  );
}

function Stopwatch() {
  const { t } = useTranslation('toolbox');
  const [startedAt, setStartedAt] = useState<number | null>(null);
  const [banked, setBanked] = useState(0);
  const [readings, setReadings] = useState<number[]>([]);
  const now = useTicker(50, startedAt !== null);
  const elapsed = banked + (startedAt !== null && now !== null ? Math.max(0, now - startedAt) : 0);
  const laps = lapsFrom(readings);
  const extremes = extremeLaps(laps);

  return (
    <>
      <p className="t-title font-mono" dir="ltr" aria-live="off">
        {formatStopwatch(elapsed)}
      </p>
      <div className="flex flex-wrap gap-2">
        {startedAt === null ? (
          <Button variant="primary" onClick={() => setStartedAt(Date.now())}>
            {banked > 0 ? t('sw-resume', { defaultValue: 'Resume' }) : t('sw-start', { defaultValue: 'Start' })}
          </Button>
        ) : (
          <Button
            variant="default"
            onClick={() => {
              setBanked(banked + Date.now() - startedAt);
              setStartedAt(null);
            }}
          >
            {t('sw-stop', { defaultValue: 'Stop' })}
          </Button>
        )}
        <Button variant="default" onClick={() => setReadings([...readings, elapsed])} disabled={startedAt === null}>
          {t('sw-lap', { defaultValue: 'Lap' })}
        </Button>
        <Button
          variant="default"
          onClick={() => {
            setStartedAt(null);
            setBanked(0);
            setReadings([]);
          }}
        >
          {t('sw-reset', { defaultValue: 'Reset' })}
        </Button>
      </div>
      {laps.length > 0 && (
        <ToolSection title={t('sw-laps', { defaultValue: 'Laps' })}>
          <ol className="flex flex-col-reverse">
            {laps.map((lap, i) => (
              <ResultRow
                as="li"
                key={lap.number}
                label={
                  <>
                    {t('sw-lap-n', { defaultValue: 'Lap {{n}}', n: lap.number })}
                    {extremes?.fastest === i && ` · ${t('sw-fastest', { defaultValue: 'fastest' })}`}
                    {extremes?.slowest === i && ` · ${t('sw-slowest', { defaultValue: 'slowest' })}`}
                  </>
                }
                value={`${formatStopwatch(lap.split)}  (${formatStopwatch(lap.total)})`}
              />
            ))}
          </ol>
        </ToolSection>
      )}
    </>
  );
}

export function CountdownTool() {
  const { t } = useTranslation('toolbox');
  const [mode, setMode] = useState<Mode>('date');
  return (
    <ToolFrame slug="countdown">
      <Tabs
        value={mode}
        onChange={(id) => setMode(id as Mode)}
        aria-label={t('cd-mode', { defaultValue: 'Kind of clock' })}
        tabs={[
          { id: 'date', label: t('cd-tab-date', { defaultValue: 'Until a date' }) },
          { id: 'timer', label: t('cd-tab-timer', { defaultValue: 'Timer' }) },
          { id: 'stopwatch', label: t('cd-tab-stopwatch', { defaultValue: 'Stopwatch' }) },
        ]}
      />
      {mode === 'date' ? <UntilDate /> : mode === 'timer' ? <CountdownTimer /> : <Stopwatch />}
    </ToolFrame>
  );
}
