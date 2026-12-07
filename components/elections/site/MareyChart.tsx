/**
 * The Marey closing chart: the timetable of election night, drawn the way Marey drew trains. Time runs left to right
 * (Eastern, 24-hour), one line per state in the order its polls close, a dot at the close. The red "train" joins the
 * dots, so the wave of closings crossing the country is one diagonal. A vertical NOW line follows the store's clock.
 * Called states are a filled dot with the winner's letter; uncalled are hollow. Each line is a roving-tabindex stop
 * (arrows move, Enter opens the state). The hour-by-hour table under the chart is its text alternative.
 */
import { useEffect, useMemo, useRef, useState } from 'react';
import type { KeyboardEvent } from 'react';
import { useTranslation } from 'react-i18next';
import { currentDocumentLocale, formatTime } from '@/lib/core/format';
import type { ElectionSnapshot, Office, Party, PollClosing, Race } from '@/lib/elections/types';
import { PARTY_NAME } from '@/lib/elections/types';
import { stateName } from '@/lib/elections/states';

const OFFICE_WEIGHT: Record<Office, number> = { president: 0, senate: 1, governor: 2, house: 3 };
const ROW = 14;
const TOP = 34;
const LEFT = 40;
const RIGHT = 64;

/** "7 p.m." / "7:30 p.m." (Eastern, as the feed prints it) to minutes after midnight. */
export function minutesOfET(display: string): number | null {
  const m = /(\d{1,2})(?::(\d{2}))?\s*([ap])\.?m/i.exec(display);
  if (!m) return null;
  let h = Number(m[1]) % 12;
  if (m[3].toLowerCase() === 'p') h += 12;
  return h * 60 + Number(m[2] ?? 0);
}
export const clock24 = (mins: number) =>
  `${String(Math.floor(mins / 60) % 24).padStart(2, '0')}:${String(mins % 60).padStart(2, '0')}`;

interface Row {
  postal: string;
  t: number;
  display: string;
  hhmm: string;
  called: boolean;
  party: 'D' | 'R' | 'I' | null;
}

function rowsOf(closings: Record<string, PollClosing>, races: Race[]): Row[] {
  const best = new Map<string, Race>();
  for (const r of races) {
    const cur = best.get(r.state);
    if (!cur || OFFICE_WEIGHT[r.office] < OFFICE_WEIGHT[cur.office]) best.set(r.state, r);
  }
  return Object.entries(closings)
    .map(([postal, c]) => {
      const race = best.get(postal);
      const called = race?.status === 'called';
      const p: Party | null = called ? (race?.winnerParty ?? null) : null;
      const mins = minutesOfET(c.displayET);
      return {
        postal,
        t: new Date(c.iso).getTime(),
        display: c.displayET,
        hhmm: mins == null ? c.displayET : clock24(mins),
        called,
        party: (p === 'DEM' ? 'D' : p === 'GOP' ? 'R' : p ? 'I' : null) as Row['party'],
      };
    })
    .sort((a, b) => a.t - b.t || a.postal.localeCompare(b.postal));
}

function useWidth(min: number) {
  const ref = useRef<HTMLDivElement>(null);
  const [w, setW] = useState(1000);
  useEffect(() => {
    const el = ref.current;
    if (!el || typeof ResizeObserver === 'undefined') return;
    const ro = new ResizeObserver(() => setW(Math.max(min, Math.floor(el.clientWidth))));
    ro.observe(el);
    setW(Math.max(min, Math.floor(el.clientWidth)));
    return () => ro.disconnect();
  }, [min]);
  return { ref, w };
}

const etClock = (d: Date) =>
  formatTime(d, currentDocumentLocale(), {
    timeZone: 'America/New_York',
    hour: '2-digit',
    minute: '2-digit',
    hourCycle: 'h23',
  });

export function MareyChart({
  snapshot,
  now,
  onSelectState,
}: {
  snapshot: ElectionSnapshot;
  now: Date | null;
  onSelectState: (postal: string) => void;
}) {
  const { t } = useTranslation('c-elections');
  const rows = useMemo(() => rowsOf(snapshot.pollClosings, snapshot.races), [snapshot]);
  const { ref, w } = useWidth(720);
  const [active, setActive] = useState(0);
  const [hover, setHover] = useState<string | null>(null);
  const refs = useRef<(SVGGElement | null)[]>([]);
  if (!rows.length) return null;

  const t0 = rows[0].t;
  const t1 = rows[rows.length - 1].t;
  const span = Math.max(t1 - t0, 30 * 60_000);
  const lo = t0 - span * 0.04;
  const hi = t0 + span * 1.04;
  const inner = w - LEFT - RIGHT;
  const x = (tt: number) => LEFT + ((tt - lo) / (hi - lo)) * inner;
  const H = TOP + rows.length * ROW + 10;
  const ticks = [...new Map(rows.map((r) => [r.t, r] as const)).values()];
  const nowT = now ? Math.floor(now.getTime() / 60_000) * 60_000 : null;
  const showNow = nowT != null && nowT >= lo && nowT <= hi;
  const train = rows
    .map((r, i) => `${i ? 'L' : 'M'}${x(r.t).toFixed(1)} ${(TOP + i * ROW + ROW / 2).toFixed(1)}`)
    .join(' ');
  const focusRow = (i: number) => {
    const n = Math.max(0, Math.min(rows.length - 1, i));
    setActive(n);
    refs.current[n]?.focus();
  };
  const onKey = (e: KeyboardEvent, i: number) => {
    if (e.key === 'ArrowDown') focusRow(i + 1);
    else if (e.key === 'ArrowUp') focusRow(i - 1);
    else if (e.key === 'Home') focusRow(0);
    else if (e.key === 'End') focusRow(rows.length - 1);
    else if (e.key === 'Enter' || e.key === ' ') onSelectState(rows[i].postal);
    else return;
    e.preventDefault();
  };
  const cap = hover ? rows.find((r) => r.postal === hover) : null;
  const word = (r: Row) =>
    r.called && r.party
      ? t('marey.called', {
          defaultValue: 'called, {{p}}',
          p: PARTY_NAME[r.party === 'D' ? 'DEM' : r.party === 'R' ? 'GOP' : 'OTH'],
        })
      : t('marey.open', { defaultValue: 'not called' });

  return (
    <figure className="cl-marey">
      <div
        className="cl-marey__scroll"
        ref={ref}
        tabIndex={0}
        role="region"
        aria-label={t('marey.region', { defaultValue: 'Poll closing chart, scrolls sideways on a small screen' })}
      >
        <svg
          width={w}
          height={H}
          viewBox={`0 0 ${w} ${H}`}
          role="group"
          aria-label={t('marey.aria', { defaultValue: 'When each state’s last polls close, Eastern time' })}
        >
          {ticks.map((r) => (
            <g key={r.t} className="cl-tick">
              <line x1={x(r.t)} x2={x(r.t)} y1={TOP - 8} y2={H - 6} />
              <text x={x(r.t)} y={TOP - 14} textAnchor="middle">
                {r.hhmm}
              </text>
            </g>
          ))}
          {rows.map((r, i) => {
            const y = TOP + i * ROW + ROW / 2;
            return (
              <g
                key={r.postal}
                ref={(el) => {
                  refs.current[i] = el;
                }}
                className="cl-line"
                data-hot={hover === r.postal || undefined}
                data-called={r.called || undefined}
                role="button"
                tabIndex={i === active ? 0 : -1}
                aria-label={t('marey.row', {
                  defaultValue: '{{state}}: polls close {{time}} ET, {{word}}',
                  state: stateName(r.postal),
                  time: r.display,
                  word: word(r),
                })}
                onFocus={() => {
                  setActive(i);
                  setHover(r.postal);
                }}
                onBlur={() => setHover(null)}
                onMouseEnter={() => setHover(r.postal)}
                onMouseLeave={() => setHover(null)}
                onClick={() => onSelectState(r.postal)}
                onKeyDown={(e) => onKey(e, i)}
              >
                <rect className="cl-hit" x={0} y={y - ROW / 2} width={w} height={ROW} />
                <line className="cl-rule" x1={LEFT - 4} x2={w - RIGHT + 12} y1={y} y2={y} />
                <text className="cl-code" x={LEFT - 8} y={y + 3.5} textAnchor="end">
                  {r.postal}
                </text>
                <circle className="cl-dot" cx={x(r.t)} cy={y} r={3.6} />
                {r.called && r.party ? (
                  <text className="cl-letter" x={x(r.t) + 8} y={y + 3.5} data-p={r.party}>
                    {r.party}
                  </text>
                ) : null}
              </g>
            );
          })}
          <path className="cl-train" d={train} pathLength={1} fill="none" />
          {showNow && nowT != null ? (
            <g className="cl-now" aria-hidden>
              <line x1={x(nowT)} x2={x(nowT)} y1={TOP - 8} y2={H - 6} />
              <text x={x(nowT) + 5} y={H - 12}>
                {t('marey.now', { defaultValue: 'NOW {{time}}', time: etClock(new Date(nowT)) })}
              </text>
            </g>
          ) : null}
        </svg>
      </div>
      <figcaption className="cl-marey__cap" aria-live="off">
        {cap
          ? t('marey.cap', {
              defaultValue: '{{state}}: polls close {{time}} ET ({{local}}), {{word}}',
              state: stateName(cap.postal),
              time: cap.hhmm,
              local: cap.display,
              word: word(cap),
            })
          : t('marey.hint', {
              defaultValue:
                'Each line is a state, each dot its last poll closing. Point at a line, or tab to it, for the state; Enter opens it.',
            })}
      </figcaption>
    </figure>
  );
}

/**
 * The chart before there is data: the same axes and the 6 p.m. to 1 a.m. Eastern time grid, six empty state lines and a
 * dashed train. Labelled as a specimen and hidden from assistive technology, because it states no fact.
 */
export function MareyGhost() {
  const { t } = useTranslation('c-elections');
  const { ref, w } = useWidth(720);
  const hours = [18, 19, 20, 21, 22, 23, 24, 25];
  const lines = 6;
  const lo = 17.7 * 60;
  const hi = 25.3 * 60;
  const inner = w - LEFT - RIGHT;
  const x = (mins: number) => LEFT + ((mins - lo) / (hi - lo)) * inner;
  const H = TOP + lines * ROW * 2 + 10;
  const train = Array.from({ length: lines }, (_, i) => {
    const mins = (18 + (i * 7) / (lines - 1)) * 60;
    return `${i ? 'L' : 'M'}${x(mins).toFixed(1)} ${(TOP + i * ROW * 2 + ROW).toFixed(1)}`;
  }).join(' ');
  return (
    <figure className="cl-marey cl-marey--ghost">
      <p className="cl-ghostlab">{t('marey.ghost', { defaultValue: 'How the closing chart will print' })}</p>
      <div className="cl-marey__scroll" ref={ref} aria-hidden>
        <svg width={w} height={H} viewBox={`0 0 ${w} ${H}`}>
          {hours.map((h) => (
            <g key={h} className="cl-tick">
              <line x1={x(h * 60)} x2={x(h * 60)} y1={TOP - 8} y2={H - 6} />
              <text x={x(h * 60)} y={TOP - 14} textAnchor="middle">
                {clock24(h * 60)}
              </text>
            </g>
          ))}
          {Array.from({ length: lines }, (_, i) => {
            const y = TOP + i * ROW * 2 + ROW;
            return (
              <g key={i} className="cl-line">
                <line className="cl-rule" x1={LEFT - 4} x2={w - RIGHT + 12} y1={y} y2={y} />
                <text className="cl-code" x={LEFT - 8} y={y + 4} textAnchor="end">
                  --
                </text>
                <circle className="cl-dot" cx={x((18 + (i * 7) / (lines - 1)) * 60)} cy={y} r={3.6} />
              </g>
            );
          })}
          <path className="cl-train" d={train} fill="none" />
        </svg>
      </div>
    </figure>
  );
}
