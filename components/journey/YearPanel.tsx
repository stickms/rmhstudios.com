import { useState } from 'react';
import { useQuery } from '@tanstack/react-query';
import { Link } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { Numeral } from '@/components/today/Numeral';
import { useRtl } from '@/components/today/use-day';
import { useArrival } from '@/components/ui/arrive';
import { EmptyState } from '@/components/ui/empty-state';
import { useLocaleFormat } from '@/hooks/useLocaleFormat';
import { api } from '@/lib/contract/client';
import { MARK_KINDS, totalOf } from '@/lib/wrapped/marks';
import { getWrappedApi } from '@/lib/wrapped/wrapped.contract';
import type { YearlyWrapped } from '@/lib/wrapped/wrapped.server';
import { busiest, dayAt, DEEP, monthsOf, ridge, RISE, WIDTH } from './ridges';
import { TopPost } from './TopPost';
import { useKindNames } from './use-kind-names';
import '@/components/today/today.css';
import './journey.css';

/** The Year tab: twelve sheets of cut paper, January the furthest away. */
export function YearPanel({ initialData }: { initialData?: YearlyWrapped | null }) {
  const { t } = useTranslation('f-discovery');
  const query = useQuery({
    queryKey: ['progress', 'year'] as const,
    queryFn: () => api(getWrappedApi),
    staleTime: 60_000,
    ...(initialData ? { initialData } : {}),
  });
  const arrival = useArrival(!query.isPending);
  if (query.isPending) return <div className="td-today jy-year--pending" aria-busy="true" />;
  if (!query.data) {
    return (
      <EmptyState
        className={arrival}
        description={t('year-load-failed', { defaultValue: 'Your year did not load. Reload the page to try again.' })}
      />
    );
  }
  const year = query.data;
  return (
    <div className={arrival}>
      <div className="td-today">
        <Paper year={year} />
        {year.play && year.play.top.length > 0 && <Played play={year.play} />}
        {year.topPost && year.topPost.likeCount > 0 && <TopPost post={year.topPost} />}
      </div>
    </div>
  );
}

function Paper({ year }: { year: YearlyWrapped }) {
  const { t } = useTranslation('f-discovery');
  const fmt = useLocaleFormat();
  const names = useKindNames();
  const rtl = useRtl();
  const [picked, setPicked] = useState<number | null>(null);
  const [under, setUnder] = useState<{ month: number; day: number } | null>(null);
  const [now] = useState(() => Date.now());
  const months = monthsOf(year.year, year.marks);
  const most = Math.max(0, ...months.flatMap((m) => m.days));
  const top = busiest(months);
  const lit = picked ?? top;
  const monthName = (m: number, style: 'long' | 'short') => fmt.date(Date.UTC(year.year, m, 1), { month: style, timeZone: 'UTC' });

  const line = () => {
    if (under) {
      const count = months[under.month]!.days[under.day]!;
      return t('year-day', {
        defaultValue: '{{day}}: {{formatted}}',
        day: fmt.date(Date.UTC(year.year, under.month, under.day + 1), { day: 'numeric', month: 'long', timeZone: 'UTC' }),
        formatted: fmt.number(count),
      });
    }
    if (picked !== null) return null;
    return top === null
      ? t('year-flat', { defaultValue: 'Nothing has bent the paper yet.' })
      : t('year-top', { defaultValue: '{{month}} was your busiest month', month: monthName(top, 'long') });
  };

  const facts: Array<{ id: string; label: string; value: string }> = MARK_KINDS.map((kind) => ({
    id: kind,
    label: names[kind],
    value: fmt.number(picked === null ? totalOf(year.marks, kind) : months[picked]!.kinds[kind]),
  }));
  if (picked === null) {
    facts.push(
      { id: 'streak', label: t('year-streak', { defaultValue: 'Days, longest run' }), value: fmt.number(year.longestStreak) },
      { id: 'coins', label: t('year-coins', { defaultValue: 'Coins earned' }), value: fmt.number(year.coinsEarned) },
    );
    if (year.play) {
      facts.push(
        { id: 'hours', label: t('year-hours', { defaultValue: 'Hours played' }), value: fmt.number(Math.round(year.play.seconds / 3600)) },
        // Two corners of the site many people never go to: a nought there says nothing.
        ...(year.play.cardDrops > 0 ? [{ id: 'cards', label: t('year-cards', { defaultValue: 'Cards dropped' }), value: fmt.number(year.play.cardDrops) }] : []),
        ...(year.play.badges > 0 ? [{ id: 'badges', label: t('year-badges', { defaultValue: 'Badges crafted' }), value: fmt.number(year.play.badges) }] : []),
      );
    }
  }

  return (
    <section className="jy-year" aria-labelledby="jy-year-title">
      <div className="jy-year__head">
        <h2 className="jy-year__title" id="jy-year-title">
          <Numeral text={String(year.year)} />
        </h2>
        <p className="t-body jy-year__line text-site-text-muted">{line()}</p>
      </div>
      <ol className="jy-land" onPointerLeave={() => setUnder(null)}>
        {months.map((m) => {
          const ahead = Date.UTC(year.year, m.month, 1) > now;
          const path = ridge(m.days, most);
          return (
            <li
              key={m.month}
              className="jy-month"
              data-ahead={ahead || undefined}
              data-lit={(!ahead && m.month === lit) || undefined}
              style={{ '--i': m.month } as React.CSSProperties}
            >
              <svg
                className="jy-month__paper"
                viewBox={`0 0 ${WIDTH} ${RISE + DEEP}`}
                preserveAspectRatio="none"
                aria-hidden="true"
                focusable="false"
              >
                <path className="jy-month__shade" d={`${path}V${RISE + DEEP}H0Z`} transform="translate(0 -4)" />
                <path className="jy-month__sheet" d={`${path}V${RISE + DEEP}H0Z`} />
                <path className="jy-month__edge" d={path} />
              </svg>
              {/* ui-handrolled-ok: a whole sheet of the drawing is the target, its month name the label */}
              <button
                type="button"
                className="jy-month__pick"
                aria-pressed={picked === m.month}
                aria-label={`${monthName(m.month, 'long')}: ${fmt.number(m.total)}`}
                disabled={ahead}
                onClick={() => {
                  setUnder(null);
                  setPicked((was) => (was === m.month ? null : m.month));
                }}
                onPointerMove={(e) => {
                  if (e.pointerType !== 'mouse') return;
                  const box = e.currentTarget.getBoundingClientRect();
                  const across = (e.clientX - box.left) / box.width;
                  setUnder({ month: m.month, day: dayAt(rtl ? 1 - across : across, m.days.length) });
                }}
              >
                <span aria-hidden="true">{monthName(m.month, 'short')}</span>
              </button>
            </li>
          );
        })}
      </ol>
      {picked !== null && (
        <h3 className="jy-year__month" aria-live="polite">
          {monthName(picked, 'long')}
        </h3>
      )}
      <dl className="jy-facts">
        {facts.map((f) => (
          <div key={f.id}>
            <dt className="t-meta">{f.label}</dt>
            <dd>
              <Numeral text={f.value} />
            </dd>
          </div>
        ))}
      </dl>
      {year.blurbSource === 'ai' && <p className="jy-blurb">{year.blurb}</p>}
    </section>
  );
}

/** The games of the year, each as long as it was played against the first. */
function Played({ play }: { play: NonNullable<YearlyWrapped['play']> }) {
  const { t } = useTranslation('f-discovery');
  const fmt = useLocaleFormat();
  const most = play.top[0]?.seconds ?? 1;
  return (
    <section aria-labelledby="jy-played-title">
      <h2 className="t-heading" id="jy-played-title">
        {t('year-played', { defaultValue: 'Most played' })}
      </h2>
      <ol className="td-quests">
        {play.top.map((g) => (
          <li key={g.gameId} className="td-quest">
            <Link to="/games/$gameId" params={{ gameId: g.gameId }} className="td-quest__name">
              {g.title}
            </Link>
            <span className="td-quest__end">
              {g.seconds < 3600
                ? fmt.number(Math.max(1, Math.round(g.seconds / 60)), { style: 'unit', unit: 'minute' })
                : fmt.number(g.seconds / 3600, { style: 'unit', unit: 'hour', maximumFractionDigits: 1 })}
            </span>
            <span className="td-quest__rule" style={{ '--done': g.seconds / most } as React.CSSProperties} aria-hidden="true" />
          </li>
        ))}
      </ol>
    </section>
  );
}
