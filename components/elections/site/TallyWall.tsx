/**
 * The tally wall: every contest on the ballot as one square, grouped by office. A called race is filled in the party
 * code (D solid, R diagonal hatch, I dots), a race being counted is an outlined box with a dot, a race not started is
 * an empty box. 214 filled of 470 reads at a glance, and the squares are the counter.
 *
 * One inline SVG per office, `React.memo` per group so one call re-renders one group, one `<rect>` per race. Each group
 * is a roving-tabindex set (arrow keys move, Enter opens the state on the map); the caption under the wall names the
 * square under the pointer or focus. Before the first count the wall is the empty boxes at their nominal size.
 */
import { memo, useCallback, useEffect, useMemo, useRef, useState } from 'react';
import type { KeyboardEvent } from 'react';
import { useTranslation } from 'react-i18next';
import type { Office, Party, Race } from '@/lib/elections/types';
import { OFFICE_NAME, PARTY_NAME } from '@/lib/elections/types';
import { fmtMargin, signedMargin } from '@/lib/elections/swing';

/** Seats on the ballot in a full general election, and the columns each group is laid out in. */
const NOMINAL: Record<Office, number> = { president: 1, senate: 35, governor: 36, house: 435 };
const COLS: Record<Office, number> = { president: 1, senate: 7, governor: 6, house: 36 };
const ORDER: Office[] = ['president', 'senate', 'governor', 'house'];
const PITCH = 20;
const SIZE = 16;

type Sq = 'D' | 'R' | 'I' | 'C' | 'U';
const squareOf = (r: Race): Sq =>
  r.status === 'called'
    ? r.winnerParty === 'DEM'
      ? 'D'
      : r.winnerParty === 'GOP'
        ? 'R'
        : 'I'
    : r.status === 'counting'
      ? 'C'
      : 'U';
const RANK: Record<Sq, number> = { D: 0, R: 1, I: 2, C: 3, U: 4 };

interface Group {
  office: Office;
  races: Race[];
  total: number;
}

export function useGroups(races: Race[], offices: Office[]): Group[] {
  return useMemo(
    () =>
      ORDER.filter((o) => offices.includes(o)).map((office) => {
        const rs = races
          .filter((r) => r.office === office)
          .sort(
            (a, b) => RANK[squareOf(a)] - RANK[squareOf(b)] || a.label.localeCompare(b.label, 'en', { numeric: true }),
          );
        return { office, races: rs, total: rs.length || NOMINAL[office] };
      }),
    [races, offices],
  );
}

/** Race name, who leads and how far, for the caption and a square's accessible name. */
function useDescribe() {
  const { t } = useTranslation('c-elections');
  return useCallback(
    (r: Race) => {
      const lead = r.candidates.find((c) => c.won) ?? r.candidates.find((c) => c.leader);
      const m = signedMargin(r);
      if (r.status === 'called')
        return t('wall.called', {
          defaultValue: '{{label}}: called, {{party}}{{flip}}',
          label: r.label,
          party: r.winnerParty ? PARTY_NAME[r.winnerParty as Party] : '',
          flip: r.flipped ? t('wall.flip', { defaultValue: ', flipped' }) : '',
        });
      if (r.status === 'counting')
        return t('wall.counting', {
          defaultValue: '{{label}}: counting, {{lead}} {{m}}, {{pct}}% in',
          label: r.label,
          lead: lead?.lastName ?? '',
          m: m != null ? fmtMargin(m) : '',
          pct: Math.round(r.pctReporting ?? 0),
        });
      return t('wall.notStarted', { defaultValue: '{{label}}: not started', label: r.label });
    },
    [t],
  );
}

const OfficeGroup = memo(function OfficeGroup({
  group,
  intro,
  onPick,
  onHover,
}: {
  group: Group;
  intro: boolean;
  onPick: (postal: string) => void;
  onHover: (r: Race | null) => void;
}) {
  const { t } = useTranslation('c-elections');
  const describe = useDescribe();
  const { office, races, total } = group;
  const cols = COLS[office];
  const rows = Math.ceil(total / cols);
  const refs = useRef<(SVGRectElement | null)[]>([]);
  const [active, setActive] = useState(0);
  const prev = useRef<Map<string, Sq> | null>(null);
  const [flash, setFlash] = useState<Set<string>>(() => new Set());
  // The highlighter band marks the count that ticked in the last poll, and nothing else.
  const prevCalled = useRef<number | null>(null);
  const [ticked, setTicked] = useState(false);
  useEffect(() => {
    const n = races.filter((r) => r.status === 'called').length;
    setTicked(prevCalled.current !== null && n !== prevCalled.current);
    prevCalled.current = n;
  }, [races]);

  // A race whose square changed since the last poll flips with a four-step change, once.
  useEffect(() => {
    const next = new Map(races.map((r) => [r.id, squareOf(r)] as const));
    const before = prev.current;
    prev.current = next;
    if (!before) return;
    const changed = races.filter((r) => before.has(r.id) && before.get(r.id) !== next.get(r.id)).map((r) => r.id);
    if (!changed.length) return;
    setFlash(new Set(changed));
    const id = window.setTimeout(() => setFlash(new Set()), 400);
    return () => window.clearTimeout(id);
  }, [races]);

  const called = races.filter((r) => r.status === 'called');
  const d = called.filter((r) => r.winnerParty === 'DEM').length;
  const g = called.filter((r) => r.winnerParty === 'GOP').length;

  const move = (i: number) => {
    const n = Math.max(0, Math.min(races.length - 1, i));
    setActive(n);
    refs.current[n]?.focus();
  };
  const onKey = (e: KeyboardEvent<SVGRectElement>, i: number) => {
    const k = e.key;
    if (k === 'ArrowRight') move(i + 1);
    else if (k === 'ArrowLeft') move(i - 1);
    else if (k === 'ArrowDown') move(i + cols);
    else if (k === 'ArrowUp') move(i - cols);
    else if (k === 'Home') move(0);
    else if (k === 'End') move(races.length - 1);
    else if (k === 'Enter' || k === ' ') onPick(races[i].state);
    else return;
    e.preventDefault();
  };

  const cells = Array.from({ length: total }, (_, i) => i);
  return (
    <section className="ov-grp" style={{ ['--cols' as string]: cols }} data-office={office}>
      <header>
        <h3>{OFFICE_NAME[office]}</h3>
        <p className="ov-grp__n">
          <b className={ticked ? 'ov-hl' : undefined}>{called.length}</b>
          <span>/{total}</span>
        </p>
        <p className="ov-grp__split" aria-hidden={called.length === 0}>
          <span data-p="D">D {d}</span> <span data-p="R">R {g}</span>
        </p>
      </header>
      <svg
        viewBox={`0 0 ${cols * PITCH} ${rows * PITCH}`}
        role="group"
        aria-label={t('wall.group', {
          defaultValue: '{{office}}: {{called}} of {{total}} called',
          office: OFFICE_NAME[office],
          called: called.length,
          total,
        })}
        shapeRendering="crispEdges"
      >
        {cells.map((i) => {
          const r = races[i];
          const x = (i % cols) * PITCH + 1;
          const y = Math.floor(i / cols) * PITCH + 1;
          if (!r) return <rect key={`e${i}`} className="ov-sq" data-s="U" x={x} y={y} width={SIZE} height={SIZE} />;
          const s = squareOf(r);
          return (
            <rect
              key={r.id}
              ref={(el) => {
                refs.current[i] = el;
              }}
              className="ov-sq"
              data-s={s}
              data-flash={flash.has(r.id) || undefined}
              data-intro={intro || undefined}
              style={intro ? { ['--i' as string]: i } : undefined}
              x={x}
              y={y}
              width={SIZE}
              height={SIZE}
              role="button"
              tabIndex={i === active ? 0 : -1}
              aria-label={describe(r)}
              onFocus={() => {
                setActive(i);
                onHover(r);
              }}
              onBlur={() => onHover(null)}
              onMouseEnter={() => onHover(r)}
              onMouseLeave={() => onHover(null)}
              onClick={() => onPick(r.state)}
              onKeyDown={(e) => onKey(e, i)}
            />
          );
        })}
      </svg>
    </section>
  );
});

export function TallyWall({
  races,
  offices,
  onPick,
}: {
  races: Race[];
  offices: Office[];
  onPick: (postal: string) => void;
}) {
  const { t } = useTranslation('c-elections');
  const describe = useDescribe();
  const groups = useGroups(races, offices);
  const [hover, setHover] = useState<Race | null>(null);
  const [intro, setIntro] = useState(races.length > 0);
  // The wall fills once on arrival (about two seconds), then stays still.
  useEffect(() => {
    if (!intro) return;
    const id = window.setTimeout(() => setIntro(false), 2600);
    return () => window.clearTimeout(id);
  }, [intro]);
  const onHover = useCallback((r: Race | null) => setHover(r), []);
  return (
    <div className="ov-wall">
      <svg className="ov-defs" width="0" height="0" aria-hidden focusable="false">
        <defs>
          <pattern id="ov-hatch" width="5" height="5" patternUnits="userSpaceOnUse" patternTransform="rotate(45)">
            <rect width="5" height="5" className="ov-hatch__bg" />
            <rect width="2.4" height="5" className="ov-hatch__ln" />
          </pattern>
          <pattern id="ov-dots" width="5" height="5" patternUnits="userSpaceOnUse">
            <rect width="5" height="5" className="ov-hatch__bg" />
            <circle cx="2.5" cy="2.5" r="1.3" className="ov-dots__c" />
          </pattern>
        </defs>
      </svg>
      <div className="ov-wall__groups">
        {groups.map((g) => (
          <OfficeGroup key={g.office} group={g} intro={intro} onPick={onPick} onHover={onHover} />
        ))}
      </div>
      <p className="ov-cap" aria-hidden>
        {hover
          ? describe(hover)
          : t('wall.hint', { defaultValue: 'Point at a square, or tab to it, for the race. Enter opens the state.' })}
      </p>
      <ul className="ov-key" aria-hidden>
        <li>
          <i data-s="D" /> {t('wall.kD', { defaultValue: 'D called' })}
        </li>
        <li>
          <i data-s="R" /> {t('wall.kR', { defaultValue: 'R called' })}
        </li>
        <li>
          <i data-s="I" /> {t('wall.kI', { defaultValue: 'Independent called' })}
        </li>
        <li>
          <i data-s="C" /> {t('wall.kC', { defaultValue: 'Counting' })}
        </li>
        <li>
          <i data-s="U" /> {t('wall.kU', { defaultValue: 'Not started' })}
        </li>
      </ul>
    </div>
  );
}
