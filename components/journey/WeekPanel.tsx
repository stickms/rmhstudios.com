import { useEffect, useRef, useState } from 'react';
import { useQuery } from '@tanstack/react-query';
import { Play, Square } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import { useRtl } from '@/components/today/use-day';
import { useArrival } from '@/components/ui/arrive';
import { Button } from '@/components/ui/button';
import { EmptyState } from '@/components/ui/empty-state';
import { useLocaleFormat } from '@/hooks/useLocaleFormat';
import type { WeeklyRecap } from '@/lib/ai/recap.server';
import { motionStill } from '@/lib/appearance/prefs';
import { api } from '@/lib/contract/client';
import { DAY_MS, SLOTS_A_DAY, totalOf, WEEK_DAYS } from '@/lib/wrapped/marks';
import { getRecapApi } from '@/lib/wrapped/wrapped.contract';
import { playStrip } from './music-box';
import { BACK, depth, holesOf, LANES, LEAD, onDay, passes, RUN, SLOTS } from './strip';
import { TopPost } from './TopPost';
import { useKindNames } from './use-kind-names';
import '@/components/today/today.css';
import './journey.css';

/** The Week tab: seven days as the paper strip of a music box, and the button that plays it. */
export function WeekPanel({ initialData }: { initialData?: WeeklyRecap | null }) {
  const { t } = useTranslation('f-discovery');
  const query = useQuery({
    queryKey: ['progress', 'week'] as const,
    queryFn: () => api(getRecapApi),
    staleTime: 60_000,
    ...(initialData ? { initialData } : {}),
  });
  const arrival = useArrival(!query.isPending);
  if (query.isPending) return <div className="td-today jy-week--pending" aria-busy="true" />;
  if (!query.data) {
    return (
      <EmptyState
        className={arrival}
        description={t('week-load-failed', { defaultValue: 'Your week did not load. Reload the page to try again.' })}
      />
    );
  }
  const week = query.data;
  return (
    <div className={arrival}>
      <div className="td-today">
        <Strip week={week} />
        {week.topPost && week.topPost.likeCount > 0 && <TopPost post={week.topPost} />}
      </div>
    </div>
  );
}

function Strip({ week }: { week: WeeklyRecap }) {
  const { t } = useTranslation('f-discovery');
  const fmt = useLocaleFormat();
  const names = useKindNames();
  const rtl = useRtl();
  const [day, setDay] = useState<number | null>(null);
  const [playing, setPlaying] = useState(false);
  const paper = useRef<HTMLDivElement>(null);
  const comb = useRef<HTMLDivElement>(null);
  const hush = useRef<() => void>(() => undefined);
  const start = Date.parse(week.rangeStart);
  const holes = holesOf(week.marks);
  const dateOf = (d: number) => start + d * DAY_MS;

  useEffect(() => () => hush.current(), []);

  const play = () => {
    if (playing) {
      hush.current();
      return;
    }
    setDay(null);
    setPlaying(true);
    const quiet = playStrip(holes);
    const still = motionStill();
    const timers: number[] = [];
    const moving: Animation[] = [];
    const total = (LEAD + RUN + BACK) * 1000;
    if (still) {
      // Nothing moves: the day being played is marked instead.
      for (let d = 0; d < WEEK_DAYS; d++) timers.push(window.setTimeout(() => setDay(d), passes(d * SLOTS_A_DAY) * 1000));
    } else if (paper.current && comb.current) {
      const toward = rtl ? -1 : 1;
      moving.push(
        paper.current.animate(
          [
            { transform: 'translateX(0)', easing: 'cubic-bezier(0.5, 0, 0.2, 1)' },
            { transform: `translateX(${50 * toward}%)`, offset: (LEAD * 1000) / total },
            { transform: `translateX(${-50 * toward}%)`, offset: ((LEAD + RUN) * 1000) / total, easing: 'cubic-bezier(0.3, 0, 0.1, 1)' },
            { transform: 'translateX(0)' },
          ],
          { duration: total },
        ),
        comb.current.animate(
          [
            { opacity: 0, offset: 0 },
            { opacity: 1, offset: (LEAD * 600) / total },
            { opacity: 1, offset: ((LEAD + RUN) * 1000 + 200) / total },
            { opacity: 0, offset: 1 },
          ],
          { duration: total },
        ),
      );
      comb.current.querySelectorAll<HTMLElement>('.jy-tine').forEach((tine, lane) => {
        const frames: Keyframe[] = [{ transform: 'none', offset: 0 }];
        let last = 0;
        for (const hole of holes) {
          if (hole.lane !== lane) continue;
          // Lifted by the edge of the hole, let go at its middle, still again before the next.
          for (const [ms, transform] of [[-70, 'none'], [0, `rotate(${-9 * toward}deg)`], [36, `rotate(${5 * toward}deg)`], [120, 'none']] as const) {
            const offset = (passes(hole.slot) * 1000 + ms) / total;
            if (offset <= last) continue;
            frames.push({ transform, offset });
            last = offset;
          }
        }
        frames.push({ transform: 'none', offset: 1 });
        moving.push(tine.animate(frames, { duration: total }));
      });
    }
    const end = () => {
      timers.forEach((id) => window.clearTimeout(id));
      moving.forEach((a) => a.cancel());
      quiet();
      hush.current = () => undefined;
      if (still) setDay(null);
      setPlaying(false);
    };
    hush.current = end;
    timers.push(window.setTimeout(end, total));
  };

  const shown = (d: number) => fmt.date(dateOf(d), { weekday: 'long', day: 'numeric', month: 'long', timeZone: 'UTC' });
  const weekday = (d: number, style: 'short' | 'narrow') => fmt.date(dateOf(d), { weekday: style, timeZone: 'UTC' });
  // Some languages have no short name for a day: a phone's column takes one letter then.
  const long = Array.from({ length: WEEK_DAYS }, (_, d) => weekday(d, 'short')).some((name) => name.length > 4);
  const edge = (d: number) => fmt.date(dateOf(d), { day: 'numeric', month: 'short', timeZone: 'UTC' });
  const range = `${edge(0)} – ${edge(WEEK_DAYS - 1)}`;

  return (
    <section className="jy-week" aria-labelledby="jy-week-title">
      <div className="jy-week__head">
        <h2 className="jy-week__title" id="jy-week-title" aria-live="polite">
          {day === null ? range : shown(day)}
        </h2>
        <Button variant="primary" disabled={holes.length === 0} onClick={play}>
          {playing ? <Square className="size-3.5" aria-hidden /> : <Play className="size-3.5 rtl:-scale-x-100" aria-hidden />}
          {playing ? t('week-stop', { defaultValue: 'Stop' }) : t('week-play', { defaultValue: 'Play the week' })}
        </Button>
      </div>
      <div className="jy-box" style={{ '--lanes': LANES.length } as React.CSSProperties}>
        <dl className="jy-lanes">
          {LANES.map((kind) => (
            <div key={kind}>
              <dt>{names[kind]}</dt>
              <dd>
                {fmt.number(day === null ? totalOf(week.marks, kind) : onDay(week.marks, kind, day))}
                {day === null && (
                  <span className="jy-lanes__was">
                    {t('week-before', { defaultValue: 'was {{formatted}}', formatted: fmt.number(week.before[kind]) })}
                  </span>
                )}
              </dd>
            </div>
          ))}
        </dl>
        <div className="jy-feed" data-playing={playing || undefined}>
          <div className="jy-paper" ref={paper}>
            <svg
              className="jy-paper__holes"
              viewBox={`0 0 ${SLOTS} ${LANES.length}`}
              preserveAspectRatio="none"
              aria-hidden="true"
              focusable="false"
            >
              {holes.map((h) => {
                const tall = depth(h.count);
                return (
                  <rect
                    key={`${h.kind}-${h.slot}`}
                    x={h.slot + 0.1}
                    y={h.lane + (1 - tall) / 2}
                    width={0.8}
                    height={tall}
                  />
                );
              })}
            </svg>
            <ol className="jy-days">
              {Array.from({ length: WEEK_DAYS }, (_, d) => (
                <li key={d}>
                  {/* ui-handrolled-ok: a whole day of the strip is the target, drawn as part of the paper */}
                  <button
                    type="button"
                    className="jy-day"
                    aria-pressed={day === d}
                    aria-label={shown(d)}
                    disabled={playing}
                    onClick={() => setDay((was) => (was === d ? null : d))}
                  >
                    <span aria-hidden="true" data-long={long || undefined}>
                      {weekday(d, 'short')}
                    </span>
                    {long && (
                      <span aria-hidden="true" data-letter="">
                        {weekday(d, 'narrow')}
                      </span>
                    )}
                  </button>
                </li>
              ))}
            </ol>
          </div>
          <div className="jy-comb" ref={comb} aria-hidden="true">
            {LANES.map((kind) => (
              <span key={kind} className="jy-tine" />
            ))}
          </div>
        </div>
      </div>
      {holes.length === 0 && (
        <p className="t-body text-site-text-muted">
          {t('week-blank', { defaultValue: 'A blank strip so far. A check-in, a post or a like punches the first hole.' })}
        </p>
      )}
      {week.blurbSource === 'ai' && <p className="jy-blurb">{week.blurb}</p>}
    </section>
  );
}
