import { useDeferredValue, useEffect, useMemo, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';
import type { Office, Party, Race, RaceStatus } from '@/lib/elections/types';
import { OFFICE_NAME } from '@/lib/elections/types';
import { fmtMargin, signedMargin } from '@/lib/elections/swing';
import { RaceCard } from './RaceCard';

type StatusFilter = 'all' | RaceStatus;
type Sort = 'close' | 'state' | 'rating';

const PAGE = 60;
/** The margin strip's domain: a 30-point lead fills its half. */
const DOMAIN = 30;

const RATING_RANK: Record<string, number> = {
  tossup: 0,
  'lean-dem': 1,
  'lean-rep': 1,
  'likely-dem': 2,
  'likely-rep': 2,
  'solid-dem': 3,
  'solid-rep': 3,
};

const CODE: Record<Party, 'D' | 'R' | 'I'> = { DEM: 'D', GOP: 'R', OTH: 'I' };

function sortRaces(rs: Race[], sort: Sort): Race[] {
  const out = [...rs];
  if (sort === 'state')
    return out.sort((a, b) =>
      a.label.localeCompare(b.label, 'en', {
        numeric: true,
      }),
    );
  if (sort === 'rating') {
    return out.sort(
      (a, b) =>
        (RATING_RANK[a.rating ?? ''] ?? 4) - (RATING_RANK[b.rating ?? ''] ?? 4) ||
        a.label.localeCompare(b.label, 'en', {
          numeric: true,
        }),
    );
  }
  // "close": counting races by margin, then uncalled-with-no-votes by rating, then called.
  const tier = (r: Race) => (r.status === 'counting' ? 0 : r.status === 'upcoming' ? 1 : 2);
  return out.sort(
    (a, b) =>
      tier(a) - tier(b) ||
      (a.margin ?? 99) - (b.margin ?? 99) ||
      (RATING_RANK[a.rating ?? ''] ?? 4) - (RATING_RANK[b.rating ?? ''] ?? 4) ||
      a.label.localeCompare(b.label, 'en', {
        numeric: true,
      }),
  );
}

const leaderOf = (r: Race) => r.candidates.find((c) => c.won) ?? r.candidates.find((c) => c.leader) ?? null;

/** The party code chip: a letter on a pattern, the same on every page of the microsite. */
export function PartyCode({ p }: { p: 'D' | 'R' | 'I' | 'T' }) {
  return (
    <span className="el-pc" data-p={p} aria-hidden>
      {p}
    </span>
  );
}

/** One ledger row: the contest, its leader, a margin strip centred on zero (D left, R right), and where the count stands. */
function RaceRow({ race, open, fresh, onToggle }: { race: Race; open: boolean; fresh: boolean; onToggle: () => void }) {
  const { t } = useTranslation('c-elections');
  const ratingWord: Record<string, string> = {
    'solid-dem': t('rows.rSolidD', { defaultValue: 'Solid D' }),
    'likely-dem': t('rows.rLikelyD', { defaultValue: 'Likely D' }),
    'lean-dem': t('rows.rLeanD', { defaultValue: 'Lean D' }),
    tossup: t('rows.rToss', { defaultValue: 'Toss-up' }),
    'lean-rep': t('rows.rLeanR', { defaultValue: 'Lean R' }),
    'likely-rep': t('rows.rLikelyR', { defaultValue: 'Likely R' }),
    'solid-rep': t('rows.rSolidR', { defaultValue: 'Solid R' }),
  };
  const lead = leaderOf(race);
  const code = lead && race.status !== 'upcoming' ? CODE[lead.party] : 'T';
  const m = signedMargin(race);
  const len = race.margin != null && race.status !== 'upcoming' ? Math.min(race.margin, DOMAIN) / DOMAIN : 0;
  const unseen =
    race.status === 'upcoming'
      ? 1
      : Math.max(0, 100 - (race.status === 'called' ? 100 : (race.pctReporting ?? 0))) / 100;
  const state =
    race.status === 'called'
      ? t('rows.called', { defaultValue: 'Called {{p}}', p: race.winnerParty ? CODE[race.winnerParty] : '' })
      : race.status === 'counting'
        ? t('rows.in', { defaultValue: '{{pct}}% in', pct: Math.round(race.pctReporting ?? 0) })
        : t('rows.notStarted', { defaultValue: 'Not started' });
  return (
    <li className="rc-row" data-open={open || undefined} data-lead={code} data-new={fresh || undefined}>
      <button type="button" className="rc-row__btn" aria-expanded={open} onClick={onToggle}>
        <span className="rc-row__main">
          <span className="rc-row__label">{race.label}</span>
          <span className="rc-row__sub">
            <PartyCode p={code} />
            {lead && race.status !== 'upcoming' ? (
              <>
                <span>{lead.lastName}</span>
                {m != null ? <span className="rc-num">{fmtMargin(m)}</span> : null}
              </>
            ) : (
              <span>{race.rating ? ratingWord[race.rating] : t('rows.unrated', { defaultValue: 'Unrated' })}</span>
            )}
            {race.flipped ? <b className="rc-flag">{t('rows.flip', { defaultValue: 'FLIP' })}</b> : null}
            {fresh ? <b className="rc-flag rc-flag--new">{t('rows.new', { defaultValue: 'NEW' })}</b> : null}
          </span>
        </span>
        <span
          className="rc-strip"
          aria-hidden
          data-lead={code}
          style={{ ['--len' as string]: len, ['--u' as string]: unseen }}
        />
        <span className="rc-row__st rc-num">{state}</span>
      </button>
      {open ? (
        <div className="rc-open">
          <RaceCard race={race} />
        </div>
      ) : null}
    </li>
  );
}

export function RaceExplorer({
  races,
  offices,
  focusRaceId,
}: {
  races: Race[];
  offices: Office[];
  focusRaceId?: string | null;
}) {
  const { t } = useTranslation('c-elections');
  const [office, setOffice] = useState<Office | 'all'>('all');
  const [status, setStatus] = useState<StatusFilter>('all');
  const [sort, setSort] = useState<Sort>('close');
  const [q, setQ] = useState('');
  const [shown, setShown] = useState(PAGE);
  const [opened, setOpened] = useState<Set<string>>(() => new Set(focusRaceId ? [focusRaceId] : []));
  const dq = useDeferredValue(q.trim().toLowerCase());

  const filtered = useMemo(() => {
    const rs = races.filter((r) => {
      if (office !== 'all' && r.office !== office) return false;
      if (status !== 'all' && r.status !== status) return false;
      if (dq) {
        const hay = `${r.label} ${r.stateName} ${r.candidates.map((c) => c.name).join(' ')}`.toLowerCase();
        if (!hay.includes(dq)) return false;
      }
      return true;
    });
    return sortRaces(rs, sort);
  }, [races, office, status, sort, dq]);

  // Calls that land while the page is open are marked NEW (and underlined) until the page is left.
  const seen = useRef<Map<string, RaceStatus> | null>(null);
  const [fresh, setFresh] = useState<Set<string>>(() => new Set());
  useEffect(() => {
    const prev = seen.current;
    const next = new Map(races.map((r) => [r.id, r.status] as const));
    seen.current = next;
    if (!prev) return;
    const add = races
      .filter((r) => r.status === 'called' && prev.has(r.id) && prev.get(r.id) !== 'called')
      .map((r) => r.id);
    if (add.length) setFresh((f) => new Set([...f, ...add]));
  }, [races]);

  // A deep link (?race=ID) opens that race and scrolls to it once.
  const focus = focusRaceId ? races.find((r) => r.id === focusRaceId) : undefined;
  useEffect(() => {
    if (!focus) return;
    setOpened((o) => (o.has(focus.id) ? o : new Set(o).add(focus.id)));
    const id = window.setTimeout(
      () => document.getElementById(`race-${focus.id}`)?.scrollIntoView({ block: 'center' }),
      60,
    );
    return () => window.clearTimeout(id);
  }, [focus]);

  useEffect(() => setShown(PAGE), [office, status, sort, dq]);

  const visible = filtered.slice(0, shown);
  const pinnedOutside = focus && !visible.some((r) => r.id === focus.id) ? focus : null;
  const toggle = (id: string) =>
    setOpened((o) => {
      const n = new Set(o);
      if (n.has(id)) n.delete(id);
      else n.add(id);
      return n;
    });

  // The filtered set as one strip: called seats by party, net.
  const agg = useMemo(() => {
    let d = 0;
    let r = 0;
    for (const x of filtered) {
      if (x.status !== 'called') continue;
      if (x.winnerParty === 'DEM') d++;
      else if (x.winnerParty === 'GOP') r++;
    }
    return { d, r, net: r - d };
  }, [filtered]);
  const netText =
    agg.net === 0 ? t('rows.even', { defaultValue: 'even' }) : `${agg.net > 0 ? 'R' : 'D'}+${Math.abs(agg.net)}`;

  const statuses: { id: StatusFilter; label: string }[] = [
    { id: 'all', label: t('races.all', { defaultValue: 'All' }) },
    { id: 'called', label: t('races.called', { defaultValue: 'Called' }) },
    { id: 'counting', label: t('races.counting', { defaultValue: 'Counting' }) },
    { id: 'upcoming', label: t('races.upcoming', { defaultValue: 'Not started' }) },
  ];
  const sorts: { id: Sort; label: string }[] = [
    { id: 'close', label: t('races.sortClose', { defaultValue: 'Closest first' }) },
    { id: 'rating', label: t('races.sortRating', { defaultValue: 'Toss-ups first' }) },
    { id: 'state', label: t('races.sortState', { defaultValue: 'A–Z' }) },
  ];

  return (
    <div className="rc">
      <div
        className="rc-gutter"
        role="group"
        aria-label={t('races.filters', {
          defaultValue: 'Filter races',
        })}
      >
        <label className="rc-search">
          <span className="rc-lab">{t('races.search', { defaultValue: 'Search races or candidates' })}</span>
          <input
            id="el-search"
            type="search"
            inputMode="search"
            placeholder={t('races.searchPh', { defaultValue: 'Search state or candidate…' })}
            value={q}
            onChange={(e) => setQ(e.target.value)}
          />
        </label>
        <div className="rc-set">
          <p className="rc-lab">{t('rows.office', { defaultValue: 'Office' })}</p>
          <button type="button" aria-pressed={office === 'all'} onClick={() => setOffice('all')}>
            {t('races.everything', { defaultValue: 'Every office' })}
          </button>
          {offices.map((o) => (
            <button key={o} type="button" aria-pressed={office === o} onClick={() => setOffice(o)}>
              {OFFICE_NAME[o]}
            </button>
          ))}
        </div>
        <div className="rc-set">
          <p className="rc-lab">{t('rows.status', { defaultValue: 'Status' })}</p>
          {statuses.map((s) => (
            <button key={s.id} type="button" aria-pressed={status === s.id} onClick={() => setStatus(s.id)}>
              {s.label}
            </button>
          ))}
        </div>
        <div className="rc-set" role="group" aria-label={t('races.sort', { defaultValue: 'Sort' })}>
          <p className="rc-lab">{t('races.sort', { defaultValue: 'Sort' })}</p>
          {sorts.map((s) => (
            <button key={s.id} type="button" aria-pressed={sort === s.id} onClick={() => setSort(s.id)}>
              {s.label}
            </button>
          ))}
        </div>
      </div>

      <div className="rc-body">
        <div className="rc-agg" aria-live="polite">
          <p>
            {t('rows.filtered', {
              defaultValue: 'Filtered: {{n}} races, net {{net}} seats called',
              n: filtered.length,
              net: netText,
            })}
          </p>
          <span
            className="rc-strip"
            aria-hidden
            data-lead={agg.net === 0 ? 'T' : agg.net > 0 ? 'R' : 'D'}
            style={{ ['--len' as string]: Math.min(Math.abs(agg.net), DOMAIN) / DOMAIN, ['--u' as string]: 0 }}
          />
        </div>

        {pinnedOutside ? (
          <ul className="rc-list rc-list--pinned">
            <RaceRow
              race={pinnedOutside}
              open={opened.has(pinnedOutside.id)}
              fresh={fresh.has(pinnedOutside.id)}
              onToggle={() => toggle(pinnedOutside.id)}
            />
          </ul>
        ) : null}

        <ul className="rc-list">
          {visible.map((r) => (
            <RaceRow
              key={r.id}
              race={r}
              open={opened.has(r.id)}
              fresh={fresh.has(r.id)}
              onToggle={() => toggle(r.id)}
            />
          ))}
        </ul>

        {filtered.length === 0 ? (
          <p className="rc-none">{t('races.none', { defaultValue: 'Nothing matches.' })}</p>
        ) : null}

        {shown < filtered.length ? (
          <p className="rc-more">
            <button type="button" onClick={() => setShown((n) => n + PAGE * 2)}>
              {t('races.more', { defaultValue: 'Show more' })}
            </button>
          </p>
        ) : null}
      </div>
    </div>
  );
}
