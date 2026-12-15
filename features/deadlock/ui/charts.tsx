/**
 * The tracker's charts. One hue (the brass ramp, --dl-heat-*) for magnitude; every chart has a sentence that says
 * what it shows for a screen reader, and hover detail on each mark.
 */
import { useEffect, useMemo, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';
import type { ActivityDay, RankPoint } from '@features/deadlock/engine/types';
import { useDlFormat } from './format';
import { useAssets, useRankName } from './assets';

function level(n: number, max: number): number {
  if (n <= 0 || max <= 0) return 0;
  return Math.min(4, Math.max(1, Math.ceil((n / max) * 4)));
}

function HeatLegend() {
  const { t } = useTranslation('deadlock');
  return (
    <div className="dl-legend" aria-hidden="true">
      <span>{t('legend-less', { defaultValue: 'Fewer' })}</span>
      {[0, 1, 2, 3, 4].map((l) => (
        <span key={l} className="dl-heat__cell" data-l={l} />
      ))}
      <span>{t('legend-more', { defaultValue: 'More' })}</span>
    </div>
  );
}

/** Games per day over the last 26 weeks: a column per week, a row per weekday. */
export function ActivityCalendar({ days }: { days: ActivityDay[] }) {
  const { t } = useTranslation('deadlock');
  const f = useDlFormat();
  const max = Math.max(0, ...days.map((d) => d.matches));
  const total = days.reduce((n, d) => n + d.matches, 0);
  const active = days.filter((d) => d.matches > 0).length;
  const busiest = days.reduce<ActivityDay | null>((b, d) => (!b || d.matches > b.matches ? d : b), null);
  const offset = days.length ? new Date(`${days[0]!.day}T12:00:00Z`).getUTCDay() : 0;
  return (
    <figure style={{ margin: 0 }}>
      <div
        className="dl-heat"
        style={{
          gridTemplateColumns: `repeat(${Math.max(1, Math.ceil((offset + days.length) / 7))}, minmax(10px, 1fr))`,
        }}
        role="img"
        aria-label={t('activity-summary', {
          defaultValue:
            '{{total}} games on {{active}} days in the last 26 weeks. Busiest day {{day}} with {{n}} games.',
          total,
          active,
          day: busiest && busiest.matches ? f.day(busiest.day) : '-',
          n: busiest?.matches ?? 0,
        })}
      >
        {Array.from({ length: offset }, (_, i) => (
          <span key={`pad-${i}`} />
        ))}
        {days.map((d) => (
          <span
            key={d.day}
            className="dl-heat__cell"
            data-l={level(d.matches, max)}
            title={t('activity-cell', {
              defaultValue: '{{day}}: {{n}} games, {{w}} won',
              day: f.day(d.day),
              n: d.matches,
              w: d.wins,
            })}
          />
        ))}
      </div>
      <HeatLegend />
    </figure>
  );
}

/** Games by weekday and hour, in the reader's own time. */
export function HourOfWeek({ utc }: { utc: number[] }) {
  const { t } = useTranslation('deadlock');
  const f = useDlFormat();
  // The reader's offset is only known in the browser; until then the chart shows UTC, and says so.
  const [shift, setShift] = useState<number | null>(null);
  useEffect(() => setShift(Math.round(-new Date().getTimezoneOffset() / 60)), []);
  const local = useMemo(() => {
    const s = shift ?? 0;
    return Array.from({ length: 168 }, (_, i) => utc[(i - s + 168 * 2) % 168] ?? 0);
  }, [utc, shift]);
  const max = Math.max(0, ...local);
  const weekday = (d: number) =>
    new Intl.DateTimeFormat(f.locale, { weekday: 'short', timeZone: 'UTC' }).format(new Date(Date.UTC(2024, 0, 7 + d)));
  const peak = local.indexOf(max);
  return (
    <figure style={{ margin: 0 }}>
      <div
        className="dl-week"
        role="img"
        aria-label={
          max
            ? t('week-summary', {
                defaultValue: 'Plays most on {{day}} around {{hour}}:00.',
                day: weekday(Math.floor(peak / 24)),
                hour: peak % 24,
              })
            : t('week-empty', { defaultValue: 'No games to chart yet.' })
        }
      >
        <span />
        {Array.from({ length: 24 }, (_, h) => (
          <span key={h} aria-hidden="true" style={{ textAlign: 'center' }}>
            {h % 6 === 0 ? h : ''}
          </span>
        ))}
        {Array.from({ length: 7 }, (_, d) => (
          <WeekRow key={d} label={weekday(d)} values={local.slice(d * 24, d * 24 + 24)} max={max} />
        ))}
      </div>
      <p className="dl-legend">
        {shift === null
          ? t('week-utc', { defaultValue: 'Hours in UTC.' })
          : t('week-local', { defaultValue: 'Hours in your time zone.' })}
      </p>
    </figure>
  );
}

function WeekRow({ label, values, max }: { label: string; values: number[]; max: number }) {
  const { t } = useTranslation('deadlock');
  return (
    <>
      <span aria-hidden="true">{label}</span>
      {values.map((n, h) => (
        <span
          key={h}
          className="dl-heat__cell"
          data-l={level(n, max)}
          title={t('week-cell', { defaultValue: '{{day}} {{hour}}:00, {{n}} games', day: label, hour: h, n })}
        />
      ))}
    </>
  );
}

const W = 720;
const H = 220;
const PAD = { top: 12, right: 12, bottom: 26, left: 92 };

/** Rank after each ranked game, oldest to newest, as one line with a crosshair. */
export function RankChart({ points }: { points: RankPoint[] }) {
  const { t } = useTranslation('deadlock');
  const f = useDlFormat();
  const assets = useAssets();
  const rankName = useRankName();
  const [hover, setHover] = useState<number | null>(null);
  const svg = useRef<SVGSVGElement>(null);
  if (points.length < 2) {
    return <p className="dl-muted">{t('rank-chart-empty', { defaultValue: 'Not enough ranked games to chart.' })}</p>;
  }
  // A badge is tier * 10 + subrank (1 to 6); the chart's scale counts subranks, so every step is the same height.
  const value = (badge: number) => Math.floor(badge / 10) * 6 + Math.max(0, (badge % 10) - 1);
  const values = points.map((p) => value(p.badge));
  const lo = Math.floor(Math.min(...values) / 6) * 6;
  const hi = Math.ceil((Math.max(...values) + 1) / 6) * 6;
  const t0 = points[0]!.t;
  const t1 = points[points.length - 1]!.t;
  const x = (tt: number) => PAD.left + ((tt - t0) / Math.max(1, t1 - t0)) * (W - PAD.left - PAD.right);
  const y = (v: number) => PAD.top + (1 - (v - lo) / Math.max(1, hi - lo)) * (H - PAD.top - PAD.bottom);
  const path = points.map((p, i) => `${i ? 'L' : 'M'}${x(p.t).toFixed(1)},${y(values[i]!).toFixed(1)}`).join('');
  const area = `${path}L${x(t1).toFixed(1)},${H - PAD.bottom}L${x(t0).toFixed(1)},${H - PAD.bottom}Z`;
  const tiers: number[] = [];
  for (let v = lo; v <= hi; v += 6) tiers.push(v);
  const first = points[0]!;
  const last = points[points.length - 1]!;
  const h = hover !== null ? points[hover] : null;

  function onMove(e: React.PointerEvent<SVGSVGElement>) {
    const rect = svg.current!.getBoundingClientRect();
    const px = ((e.clientX - rect.left) / rect.width) * W;
    let best = 0;
    for (let i = 1; i < points.length; i++) {
      if (Math.abs(x(points[i]!.t) - px) < Math.abs(x(points[best]!.t) - px)) best = i;
    }
    setHover(best);
  }

  return (
    <figure style={{ margin: 0, position: 'relative' }}>
      <svg
        ref={svg}
        className="dl-chart"
        viewBox={`0 0 ${W} ${H}`}
        role="img"
        aria-label={t('rank-chart-summary', {
          defaultValue: 'Rank over {{n}} ranked games, from {{from}} on {{fromDate}} to {{to}} on {{toDate}}.',
          n: points.length,
          from: rankName(first.badge) ?? '-',
          fromDate: f.date(first.t),
          to: rankName(last.badge) ?? '-',
          toDate: f.date(last.t),
        })}
        onPointerMove={onMove}
        onPointerLeave={() => setHover(null)}
      >
        {tiers.map((v) => (
          <g key={v}>
            <line className="dl-chart__grid" x1={PAD.left} x2={W - PAD.right} y1={y(v)} y2={y(v)} />
            {v < hi && (
              <text className="dl-chart__axis" x={PAD.left - 8} y={y(v + 3)} textAnchor="end" dominantBaseline="middle">
                {assets.ranks.find((r) => r.tier === v / 6)?.name ?? ''}
              </text>
            )}
          </g>
        ))}
        <path className="dl-chart__area" d={area} />
        <path className="dl-chart__line" d={path} />
        <text className="dl-chart__axis" x={PAD.left} y={H - 6}>
          {f.date(t0)}
        </text>
        <text className="dl-chart__axis" x={W - PAD.right} y={H - 6} textAnchor="end">
          {f.date(t1)}
        </text>
        {h && (
          <>
            <line className="dl-chart__cross" x1={x(h.t)} x2={x(h.t)} y1={PAD.top} y2={H - PAD.bottom} />
            <circle className="dl-chart__dot" cx={x(h.t)} cy={y(value(h.badge))} r={5} />
          </>
        )}
      </svg>
      {h && (
        <div
          className="dl-tip"
          style={{ left: `${(x(h.t) / W) * 100}%`, top: `${(y(value(h.badge)) / H) * 100}%` }}
          aria-hidden="true"
        >
          <strong>{rankName(h.badge)}</strong>
          <br />
          <span className="dl-muted">{f.dateTime(h.t)}</span>
        </div>
      )}
    </figure>
  );
}
