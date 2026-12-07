import { useEffect, useState } from 'react';
import { Link } from '@tanstack/react-router';
import { useQuery, useQueryClient } from '@tanstack/react-query';
import { useTranslation } from 'react-i18next';
import { Check, Copy, LogOut } from 'lucide-react';
import { useSession } from '@/components/Providers';
import { PAINTABLE, decodePicks, raceKey, type Call, type Picks } from '@/lib/elections/predict';
import { stateName } from '@/lib/elections/states';
import { OFFICE_NAME, type Race } from '@/lib/elections/types';
import { isLeagueCode, type LeagueListItem, type LeagueView } from '@/lib/elections/leagues';
import { SITE_URL } from '@/lib/seo';
import { useArrival } from '@/components/ui/arrive';
import { cn } from '@/lib/utils';

const pickKey = (year: number) => `rmh-elections-picks:${year}`;

/** The picks painted in the Predict map on this device (the painter keeps them in localStorage). */
export function readMyMap(year: number): Picks {
  try {
    return decodePicks(localStorage.getItem(pickKey(year)));
  } catch {
    return {};
  }
}

async function api<T>(url: string, init?: RequestInit): Promise<T> {
  const r = await fetch(url, {
    ...init,
    headers: { 'content-type': 'application/json', ...(init?.headers ?? {}) },
  });
  const body = await r.json().catch(() => ({}));
  if (!r.ok) throw new Error((body as { error?: string }).error ?? `HTTP ${r.status}`);
  return body as T;
}

/**
 * Friends leagues: make a league, share its code, everyone submits their painted map, and the board ranks
 * who called the most races right as they are called. No coins, no wagering — just bragging rights. A
 * member's map freezes when the first polls close.
 */
export function LeaguePanel({ year, initialCode, races }: { year: number; initialCode?: string; races?: Race[] }) {
  const { t } = useTranslation('c-elections');
  const { data: session } = useSession();
  const qc = useQueryClient();
  const [code, setCode] = useState<string | null>(initialCode && isLeagueCode(initialCode.toUpperCase()) ? initialCode.toUpperCase() : null);
  const [name, setName] = useState('');
  const [joinCode, setJoinCode] = useState('');
  const [msg, setMsg] = useState<string | null>(null);
  const [copied, setCopied] = useState(false);
  const signedIn = !!session?.user;

  const list = useQuery({
    queryKey: ['elections-leagues'],
    enabled: signedIn,
    queryFn: () => api<{ leagues: LeagueListItem[] }>('/api/elections/leagues'),
  });
  const view = useQuery({
    queryKey: ['elections-league', code],
    enabled: !!code,
    queryFn: () => api<{ league: LeagueView }>(`/api/elections/leagues/${code}`),
    refetchInterval: 30_000,
    retry: false,
  });
  const league = view.data?.league;
  const listArrival = useArrival(!!list.data);
  const boardArrival = useArrival(!!league);

  // Open the first league automatically when there is only one and none was asked for.
  useEffect(() => {
    if (!code && list.data?.leagues.length === 1) setCode(list.data.leagues[0].code);
  }, [code, list.data]);

  const refresh = () => {
    void qc.invalidateQueries({ queryKey: ['elections-leagues'] });
    void qc.invalidateQueries({ queryKey: ['elections-league'] });
  };
  const run = async (fn: () => Promise<unknown>, ok?: string) => {
    setMsg(null);
    try {
      await fn();
      if (ok) setMsg(ok);
      refresh();
    } catch (e) {
      setMsg((e as Error).message);
    }
  };

  const create = (e: React.FormEvent) => {
    e.preventDefault();
    void run(async () => {
      const r = await api<{ code: string }>('/api/elections/leagues', { method: 'POST', body: JSON.stringify({ name, cycle: String(year) }) });
      setName('');
      setCode(r.code);
    });
  };
  const join = (e: React.FormEvent) => {
    e.preventDefault();
    const c = joinCode.trim().toUpperCase();
    if (!isLeagueCode(c)) return setMsg(t('league.badCode', { defaultValue: 'That is not a league code.' }));
    void run(async () => {
      await api(`/api/elections/leagues/${c}`, { method: 'POST' });
      setJoinCode('');
      setCode(c);
    });
  };
  const submitMap = () =>
    league &&
    void run(async () => {
      const picks = readMyMap(year);
      const r = await api<{ saved: number }>(`/api/elections/leagues/${league.code}/picks`, { method: 'PUT', body: JSON.stringify({ picks }) });
      setMsg(t('league.saved', { count: Number(r.saved), defaultValue_one: 'Saved — {{n}} call in your map.', defaultValue: 'Saved — {{n}} calls in your map.', n: r.saved }));
    });
  const leave = () =>
    league &&
    void run(async () => {
      await api(`/api/elections/leagues/${league.code}`, { method: 'DELETE' });
      setCode(null);
    });
  const invite = `${SITE_URL}/elections/leagues?cycle=${year}&league=${league?.code ?? ''}`;
  const copy = async () => {
    try {
      await navigator.clipboard.writeText(invite);
      setCopied(true);
      window.setTimeout(() => setCopied(false), 1500);
    } catch {
      /* clipboard blocked */
    }
  };

  const board = league?.joined ? league.standings : [];
  const myCoupon: Picks = (league?.joined && league.myPicks) || readMyMap(year);
  return (
    <section className="lg" aria-label={t('league.title', { defaultValue: 'Friends leagues' })}>
      <div className="lg-table-wrap">
        <header className="lg-sub">
          <h2>{league ? league.name : t('league.title', { defaultValue: 'Friends leagues' })}</h2>
          <p>
            {league
              ? `${t('league.members', { defaultValue: '{{n}} in the league', n: league.memberCount })} · ${
                  league.locked
                    ? t('league.locked', { defaultValue: 'Maps are locked' })
                    : league.lockAt
                      ? t('league.locksAt', {
                          defaultValue: 'Maps lock when polls close ({{time}})',
                          time: new Date(league.lockAt).toLocaleString([], { weekday: 'short', hour: 'numeric', minute: '2-digit' }),
                        })
                      : t('league.open', { defaultValue: 'Maps stay open' })
                }`
              : t('league.lede', {
                  defaultValue: 'Paint your map, share a code, and see who calls the most races right. No coins needed.',
                })}
          </p>
        </header>

        {msg ? (
          <p className="lg-msg" role="status">
            {msg}
          </p>
        ) : null}
        {code && view.isError ? (
          <p className="lg-msg" role="alert">
            {t('league.notFound', { defaultValue: 'League not found.' })}
          </p>
        ) : null}

        {league?.joined ? (
          <div className={cn(boardArrival)}>
            <table className="lg-table">
              <caption className="el-sr">{t('league.board', { defaultValue: 'Leaderboard' })}</caption>
              <thead>
                <tr>
                  <th scope="col" title={t('league.thPos', { defaultValue: 'Position' })}>
                    <abbr title={t('league.thPos', { defaultValue: 'Position' })}>{t('league.abPos', { defaultValue: 'Pos' })}</abbr>
                  </th>
                  <th scope="col">{t('league.thPlayer', { defaultValue: 'Player' })}</th>
                  <th scope="col">
                    <abbr title={t('league.thP', { defaultValue: 'Calls decided' })}>P</abbr>
                  </th>
                  <th scope="col">
                    <abbr title={t('league.thW', { defaultValue: 'Right calls' })}>W</abbr>
                  </th>
                  <th scope="col">
                    <abbr title={t('league.thL', { defaultValue: 'Wrong calls' })}>L</abbr>
                  </th>
                  <th scope="col">
                    <abbr title={t('league.thPts', { defaultValue: 'Points: one per right call' })}>Pts</abbr>
                  </th>
                  <th scope="col">{t('league.thForm', { defaultValue: 'Form' })}</th>
                </tr>
              </thead>
              <tbody>
                {board.map((s) => (
                  <tr key={s.userId} data-me={session?.user?.id === s.userId ? '' : undefined}>
                    <td className="lg-pos">{s.rank}</td>
                    <th scope="row" className="lg-who">
                      {s.name ?? s.handle ?? t('league.anon', { defaultValue: 'Player' })}
                      <small>{t('league.calls', { count: Number(s.calls), defaultValue_one: '{{n}} call', defaultValue: '{{n}} calls', n: s.calls })}</small>
                    </th>
                    <td>{s.score.correct + s.score.wrong}</td>
                    <td>{s.score.correct}</td>
                    <td>{s.score.wrong}</td>
                    <td className="lg-pts">{s.score.correct}</td>
                    <td>
                      <Form right={s.score.correct} wrong={s.score.wrong} open={s.score.pending} />
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
            <p className="lg-key">
              {t('league.key2', {
                defaultValue:
                  'P calls decided · W right · L wrong · Pts one for each right call. Form: R right, W wrong, a dash still to be called; five marks stand for the member’s calls. Toss-ups and blanks never count against you.',
              })}
            </p>
            <div className="lg-acts">
              <button type="button" className="lg-btn lg-btn--solid" onClick={submitMap} disabled={league.locked}>
                <Check size={16} aria-hidden />
                {t('league.submit', { defaultValue: 'Submit my map' })}
              </button>
              <button type="button" className="lg-btn" onClick={copy}>
                <Copy size={16} aria-hidden />
                {copied ? t('league.copied', { defaultValue: 'Copied' }) : t('league.invite', { defaultValue: 'Invite link' })}{' '}
                <span className="lg-code">{league.code}</span>
              </button>
              <button type="button" className="lg-btn lg-btn--quiet" onClick={leave}>
                <LogOut size={16} aria-hidden />
                {league.isOwner ? t('league.close', { defaultValue: 'Close league' }) : t('league.leave', { defaultValue: 'Leave' })}
              </button>
            </div>
          </div>
        ) : league && signedIn ? (
          <button type="button" className="lg-btn lg-btn--solid" onClick={() => run(() => api(`/api/elections/leagues/${league.code}`, { method: 'POST' }))}>
            {t('league.joinThis', { defaultValue: 'Join {{name}}', name: league.name })}
          </button>
        ) : (
          <Specimen />
        )}
      </div>

      <aside className="lg-enter" aria-label={t('league.enter', { defaultValue: 'Enter a league' })}>
        <h3>{t('league.enter', { defaultValue: 'Enter a league' })}</h3>
        {!signedIn ? (
          <p className="lg-gate">
            <Link
              to="/login"
              search={{ callbackURL: code ? `/elections/leagues?league=${code}` : '/elections/leagues' }}
              className="lg-btn lg-btn--solid"
            >
              {t('league.signin', { defaultValue: 'Sign in' })}
            </Link>
            <span>{t('league.signinRest', { defaultValue: 'to start or join a league.' })}</span>
          </p>
        ) : (
          <>
            {list.data?.leagues.length ? (
              <div className={cn('lg-mine', listArrival)} role="group" aria-label={t('league.mine', { defaultValue: 'My leagues' })}>
                {list.data.leagues.map((l) => (
                  <button key={l.code} type="button" aria-pressed={code === l.code} onClick={() => setCode(l.code)}>
                    {l.name} · {l.memberCount}
                  </button>
                ))}
              </div>
            ) : null}
            <form onSubmit={create} className="lg-field">
              <label htmlFor="el-league-name">{t('league.name', { defaultValue: 'League name' })}</label>
              <div>
                <input id="el-league-name" value={name} maxLength={60} placeholder={t('league.namePh', { defaultValue: 'Name your league' })} onChange={(e) => setName(e.target.value)} />
                <button type="submit" className="lg-btn lg-btn--solid" disabled={name.trim().length < 2}>
                  {t('league.create', { defaultValue: 'Start' })}
                </button>
              </div>
            </form>
            <form onSubmit={join} className="lg-field">
              <label htmlFor="el-league-code">{t('league.codeLabel', { defaultValue: 'League code' })}</label>
              <div>
                <input id="el-league-code" value={joinCode} maxLength={12} placeholder={t('league.codePh', { defaultValue: 'Join with a code' })} onChange={(e) => setJoinCode(e.target.value.toUpperCase())} />
                <button type="submit" className="lg-btn" disabled={!joinCode.trim()}>
                  {t('league.join', { defaultValue: 'Join' })}
                </button>
              </div>
            </form>
          </>
        )}
      </aside>

      {races?.length ? <Coupon races={races} picks={myCoupon} saved={!!(league?.joined && league.myPicks)} /> : null}
    </section>
  );
}

/**
 * Form: five letters standing for a member's calls, as a programme prints a run of results (R right, W wrong, a dash
 * still to be called). The store keeps counts, not the order the races were called in, so the five are the counts
 * scaled down, rights first; the key under the table says so.
 */
function Form({ right, wrong, open }: { right: number; wrong: number; open: number }) {
  const { t } = useTranslation('c-elections');
  const n = right + wrong + open;
  if (!n) return <span className="lg-form lg-form--none" aria-hidden>—</span>;
  const marks = formMarks(right, wrong, open, 5);
  const label = t('league.formLabel', {
    defaultValue: '{{r}} right, {{w}} wrong, {{o}} still to be called',
    r: right,
    w: wrong,
    o: open,
  });
  return (
    <span className="lg-form" role="img" aria-label={label} title={label}>
      {marks.map((m, i) => (
        <i key={i} data-m={m} aria-hidden>
          {m === 'r' ? 'R' : m === 'w' ? 'W' : '–'}
        </i>
      ))}
    </span>
  );
}

/** Scale three counts to `k` marks (largest remainder), rights first. */
export function formMarks(right: number, wrong: number, open: number, k: number): Array<'r' | 'w' | 'o'> {
  const n = right + wrong + open;
  if (!n) return [];
  const take = Math.min(n, k);
  const raw = [right, wrong, open].map((v) => (v / n) * take);
  const marks = raw.map(Math.floor);
  let left = take - marks.reduce((a, b) => a + b, 0);
  raw
    .map((v, i) => [v - Math.floor(v), i] as const)
    .sort((a, b) => b[0] - a[0])
    .forEach(([, i]) => {
      if (left > 0) {
        marks[i]++;
        left--;
      }
    });
  return [...Array(marks[0]).fill('r'), ...Array(marks[1]).fill('w'), ...Array(marks[2]).fill('o')] as Array<'r' | 'w' | 'o'>;
}

const SPECIMEN: Array<{ w: number; l: number; form: string }> = [
  { w: 6, l: 2, form: 'RRWRR' },
  { w: 5, l: 3, form: 'RWRRW' },
  { w: 5, l: 2, form: 'RRRW–' },
  { w: 4, l: 4, form: 'WRWRW' },
  { w: 2, l: 4, form: 'WWR–W' },
];

/**
 * The table before there is one: five placeholder rows in muted ink, labelled as a specimen, hidden from assistive tech
 * and summarised in a sentence. The names and scores are plainly placeholders, never presented as members.
 */
function Specimen() {
  const { t } = useTranslation('c-elections');
  const names = [
    t('league.sp1', { defaultValue: 'Your name' }),
    t('league.sp2', { defaultValue: 'A friend' }),
    t('league.sp3', { defaultValue: 'A colleague' }),
    t('league.sp4', { defaultValue: 'A cousin' }),
    t('league.sp5', { defaultValue: 'A rival' }),
  ];
  return (
    <figure className="lg-specimen">
      <figcaption>
        <span className="lg-stamp">{t('league.specimen', { defaultValue: 'Specimen' })}</span>
        {t('league.specimenCap', { defaultValue: 'How your table will look' })}
      </figcaption>
      <table className="lg-table lg-table--specimen" aria-hidden>
        <thead>
          <tr>
            <th>{t('league.abPos', { defaultValue: 'Pos' })}</th>
            <th>{t('league.thPlayer', { defaultValue: 'Player' })}</th>
            <th>P</th>
            <th>W</th>
            <th>L</th>
            <th>Pts</th>
            <th>{t('league.thForm', { defaultValue: 'Form' })}</th>
          </tr>
        </thead>
        <tbody>
          {SPECIMEN.map((r, i) => (
            <tr key={i}>
              <td className="lg-pos">{i + 1}</td>
              <th scope="row" className="lg-who">
                {names[i]}
              </th>
              <td>{r.w + r.l}</td>
              <td>{r.w}</td>
              <td>{r.l}</td>
              <td className="lg-pts">{r.w}</td>
              <td>
                <span className="lg-form">
                  {[...r.form].map((m, k) => (
                    <i key={k} data-m={m === 'R' ? 'r' : m === 'W' ? 'w' : 'o'}>
                      {m}
                    </i>
                  ))}
                </span>
              </td>
            </tr>
          ))}
        </tbody>
      </table>
      <p className="lg-specimen__sum">
        {t('league.specimenSum', {
          defaultValue:
            'No league yet. Once you start or join one, the table lists each member by position, calls decided, right, wrong, points and form. The rows above are placeholders.',
        })}
      </p>
    </figure>
  );
}

const BOX: Record<Call, '1' | 'X' | '2'> = { DEM: '1', TOSS: 'X', GOP: '2' };

/** The pools coupon: one line per race, three boxes (1 Democrat, X toss-up, 2 Republican), your call crossed. */
function Coupon({ races, picks, saved }: { races: Race[]; picks: Picks; saved: boolean }) {
  const { t } = useTranslation('c-elections');
  const groups = PAINTABLE.map((o) => ({
    o,
    rows: races.filter((r) => r.office === o).sort((a, b) => a.state.localeCompare(b.state)),
  })).filter((g) => g.rows.length);
  if (!groups.length) return null;
  let line = 0;
  const word: Record<Call, string> = {
    DEM: t('predict.callDem', { defaultValue: 'Dem' }),
    TOSS: t('predict.callToss', { defaultValue: 'Toss-up' }),
    GOP: t('predict.callGop', { defaultValue: 'GOP' }),
  };
  return (
    <section className="lg-coupon" aria-labelledby="lg-coupon-h">
      <header>
        <h2 id="lg-coupon-h">{t('league.coupon', { defaultValue: 'Your coupon' })}</h2>
        <p>
          {t('league.couponKey', { defaultValue: '1 Democrat · X toss-up · 2 Republican. A cross in a box is your call.' })}{' '}
          {saved
            ? t('league.couponSaved', { defaultValue: 'As entered in this league.' })
            : t('league.couponLocal', { defaultValue: 'From the map painted on this device.' })}
        </p>
      </header>
      <div className="lg-coupon__cols">
        {groups.map((g) => (
          <div key={g.o} className="lg-coupon__grp">
            <h3>{OFFICE_NAME[g.o]}</h3>
            <ol start={line + 1}>
              {g.rows.map((r) => {
                line++;
                const p = picks[raceKey(r)];
                return (
                  <li key={r.id}>
                    <span className="lg-coupon__no" aria-hidden>
                      {line}
                    </span>
                    <span className="lg-coupon__lab">
                      {stateName(r.state)}
                      <span className="el-sr">: {p ? word[p] : t('predict.unpicked', { defaultValue: 'unpicked' })}</span>
                    </span>
                    <span className="lg-coupon__boxes" aria-hidden>
                      {(['1', 'X', '2'] as const).map((b) => (
                        <i key={b} data-x={p && BOX[p] === b ? '' : undefined}>
                          {p && BOX[p] === b ? '×' : b}
                        </i>
                      ))}
                    </span>
                  </li>
                );
              })}
            </ol>
          </div>
        ))}
      </div>
    </section>
  );
}
