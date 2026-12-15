/**
 * One player's dossier: a stack member's stored record, or any account read live from the community API. Window
 * figures, ranked record, single-game bests, rank over time, when they play, heroes, the people they queue with and
 * the full match history.
 */
import { useMemo, useState } from 'react';
import { useQuery, useQueryClient } from '@tanstack/react-query';
import { Link } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { api } from '@/lib/contract/client';
import { toast } from '@/lib/shared/app-toast';
import { useRefusalText } from '@/components/errors/useRefusalText';
import {
  deadlockAddMemberApi,
  deadlockPlayerMatchesApi,
  type MatchFilterParam,
} from '@features/deadlock/engine/deadlock.contract';
import type { Best, HeroLine, MatchLine, PlayerReport, WindowKey } from '@features/deadlock/engine/types';
import { Avatar, HeroIcon, RankBadge, useHeroName } from './assets';
import { ActivityCalendar, HourOfWeek, RankChart } from './charts';
import { useDlFormat } from './format';
import { ErrorPanel, Figures, FormStrip, Loading, WindowTabs, useWindowLabels } from './parts';
import { playerQuery } from './queries';
import { useIsAdmin, useModeLabel } from './StackPage';

export function PlayerPage({ accountId }: { accountId: string }) {
  const { t } = useTranslation('deadlock');
  const q = useQuery(playerQuery(accountId));
  if (q.isPending)
    return <Loading rows={4} label={t('player-loading', { defaultValue: 'Reading the service record' })} />;
  if (q.isError) return <ErrorPanel error={q.error} onRetry={() => void q.refetch()} />;
  return <Dossier report={q.data} />;
}

function Dossier({ report }: { report: PlayerReport }) {
  const { t } = useTranslation('deadlock');
  const [win, setWin] = useState<WindowKey>('all');
  const labels = useWindowLabels();
  const s = report.windows[win];
  const f = useDlFormat();

  return (
    <>
      <ProfileHeader report={report} />

      <section className="dl-section" aria-labelledby="dl-record">
        <div className="dl-toolbar">
          <h2 className="dl-h2" id="dl-record" style={{ margin: 0 }}>
            {t('record-title', { defaultValue: 'Service record' })}
            <small>{t('record-sub', { defaultValue: 'Matchmade games' })}</small>
          </h2>
          <WindowTabs value={win} onChange={setWin} />
        </div>
        <div className="dl-swap" key={win}>
          <Figures
            label={t('record-label', { defaultValue: 'Record, {{window}}', window: labels[win] })}
            items={[
              {
                label: t('fig-matches', { defaultValue: 'Games' }),
                value: f.int(s.matches),
                sub: t('fig-hours', { defaultValue: '{{h}} hours', h: f.hours(s.timePlayedS) }),
              },
              {
                label: t('fig-winrate', { defaultValue: 'Win rate' }),
                value: s.matches ? f.pct(s.winRate, 1) : '-',
                tone: 'lead',
                sub: t('fig-wl', { defaultValue: '{{w}} W, {{l}} L', w: f.int(s.wins), l: f.int(s.losses) }),
              },
              {
                label: t('fig-kda', { defaultValue: 'KDA' }),
                value: s.matches ? f.dec(s.kda, 2) : '-',
                sub: `${f.dec(s.avgKills)} / ${f.dec(s.avgDeaths)} / ${f.dec(s.avgAssists)}`,
              },
              {
                label: t('fig-kills', { defaultValue: 'Kills' }),
                value: f.int(s.kills),
                sub: t('fig-per-game', { defaultValue: '{{n}} a game', n: f.dec(s.avgKills) }),
              },
              {
                label: t('fig-deaths', { defaultValue: 'Deaths' }),
                value: f.int(s.deaths),
                sub: t('fig-per-game', { defaultValue: '{{n}} a game', n: f.dec(s.avgDeaths) }),
              },
              {
                label: t('fig-assists', { defaultValue: 'Assists' }),
                value: f.int(s.assists),
                sub: t('fig-per-game', { defaultValue: '{{n}} a game', n: f.dec(s.avgAssists) }),
              },
              {
                label: t('fig-souls', { defaultValue: 'Souls a minute' }),
                value: s.matches ? f.int(s.soulsPerMin) : '-',
                tone: 'souls',
                sub: t('fig-souls-sub', { defaultValue: '{{n}} a game', n: f.compact(s.avgNetWorth) }),
              },
              {
                label: t('fig-lh', { defaultValue: 'Last hits a minute' }),
                value: s.matches ? f.dec(s.lastHitsPerMin, 2) : '-',
                sub: t('fig-denies', { defaultValue: '{{n}} denies a game', n: f.dec(s.avgDenies) }),
              },
              {
                label: t('fig-length', { defaultValue: 'Average game' }),
                value: s.matches ? f.clock(s.avgDurationS) : '-',
                sub: t('fig-level', { defaultValue: 'level {{n}} at the end', n: f.dec(s.avgLevel) }),
              },
              {
                label: t('fig-dmg', { defaultValue: 'Damage a minute' }),
                value: s.detailMatches ? f.int(s.damagePerMin) : '-',
                sub: s.detailMatches
                  ? t('fig-detail', { defaultValue: 'over {{n}} detailed games', n: f.int(s.detailMatches) })
                  : t('fig-detail-none', { defaultValue: 'no detailed games yet' }),
              },
              {
                label: t('fig-taken', { defaultValue: 'Taken a minute' }),
                value: s.detailMatches ? f.int(s.damageTakenPerMin) : '-',
                sub: t('fig-heal', {
                  defaultValue: '{{n}} healing',
                  n: s.detailMatches ? f.int(s.healingPerMin) : '-',
                }),
              },
              {
                label: t('fig-obj', { defaultValue: 'Objective damage' }),
                value: s.detailMatches ? f.int(s.objDamagePerMin) : '-',
                sub: t('fig-per-min', { defaultValue: 'a minute' }),
              },
              {
                label: t('fig-acc', { defaultValue: 'Accuracy' }),
                value: s.detailMatches ? f.pct(s.accuracy, 1) : '-',
                sub: t('fig-crit', {
                  defaultValue: '{{pct}} crits',
                  pct: s.detailMatches ? f.pct(s.critRate, 1) : '-',
                }),
              },
              {
                label: t('fig-mvp', { defaultValue: 'MVPs' }),
                value: f.int(s.mvps),
                sub: t('fig-mvp-sub', { defaultValue: 'top of the scoreboard' }),
              },
              {
                label: t('fig-streak', { defaultValue: 'Current run' }),
                value: s.current
                  ? s.current.won
                    ? t('streak-w', { defaultValue: '{{n}} W', n: s.current.count })
                    : t('streak-l', { defaultValue: '{{n}} L', n: s.current.count })
                  : '-',
                sub: t('fig-streak-sub', {
                  defaultValue: 'best {{w}} W, worst {{l}} L',
                  w: s.longestWinStreak,
                  l: s.longestLossStreak,
                }),
              },
              {
                label: t('fig-abandons', { defaultValue: 'Abandons' }),
                value: f.int(s.abandons),
                sub: t('fig-abandons-sub', { defaultValue: 'left before the end' }),
              },
            ]}
          />
        </div>
      </section>

      <div className="dl-grid dl-grid--two dl-section">
        <RankedPanel report={report} />
        <Records report={report} win={win} />
      </div>

      <section className="dl-section dl-panel" aria-labelledby="dl-rank-chart" style={{ padding: 16 }}>
        <h2 className="dl-h2" id="dl-rank-chart">
          {t('rank-chart-title', { defaultValue: 'Rank over time' })}
        </h2>
        {report.rankHistory.length > 1 ? (
          <RankChart points={report.rankHistory} />
        ) : (
          <p className="dl-muted">
            {t('rank-chart-empty-2', { defaultValue: 'Not enough ranked games to draw a line.' })}
          </p>
        )}
      </section>

      <div className="dl-grid dl-grid--two dl-section">
        <section className="dl-panel" aria-labelledby="dl-activity" style={{ padding: 16 }}>
          <h2 className="dl-h2" id="dl-activity">
            {t('activity-title', { defaultValue: 'Deployments' })}
            <small>{t('activity-sub', { defaultValue: 'Last 26 weeks' })}</small>
          </h2>
          <ActivityCalendar days={report.activity} />
        </section>
        <section className="dl-panel" aria-labelledby="dl-hours" style={{ padding: 16 }}>
          <h2 className="dl-h2" id="dl-hours">
            {t('hours-title', { defaultValue: 'When they play' })}
            <small>{t('hours-sub', { defaultValue: 'Your time' })}</small>
          </h2>
          <HourOfWeek utc={report.hourOfWeek} />
        </section>
      </div>

      <HeroTable heroes={report.heroes} />
      {report.mates.length > 0 && <Mates report={report} />}
      <MatchHistory report={report} />
    </>
  );
}

function ProfileHeader({ report }: { report: PlayerReport }) {
  const { t } = useTranslation('deadlock');
  const f = useDlFormat();
  const isAdmin = useIsAdmin();
  const refusal = useRefusalText();
  const qc = useQueryClient();
  const [busy, setBusy] = useState(false);
  const id = report.identity;

  async function addToStack() {
    setBusy(true);
    try {
      const res = await api(deadlockAddMemberApi, { body: { account: String(id.accountId) }, timeoutMs: 120_000 });
      toast.success(t('admin-added', { defaultValue: 'Added to the stack with {{n}} games.', n: res.added }));
      await qc.invalidateQueries({ queryKey: ['deadlock'] });
    } catch (err) {
      toast.error(refusal(err));
    } finally {
      setBusy(false);
    }
  }

  return (
    <section className="dl-hero dl-rise dl-profile" aria-labelledby="dl-player-name">
      <Avatar src={id.avatar} name={id.name} size="lg" />
      <div style={{ minWidth: 0 }}>
        <p className="dl-kicker">
          {id.isStack
            ? t('player-kicker-stack', { defaultValue: 'RMH Stack member' })
            : t('player-kicker-live', { defaultValue: 'Player lookup' })}
        </p>
        <h1 className="dl-profile__name" id="dl-player-name">
          {id.name}
        </h1>
        {id.nickname && <p className="dl-roster__callsign">{id.nickname}</p>}
        {id.bio && <p className="dl-profile__bio">{id.bio}</p>}
        <div className="dl-profile__meta">
          <RankBadge badge={id.rankBadge} />
          {id.personaName && id.personaName !== id.name && (
            <span>{t('player-steam-name', { defaultValue: 'Steam name {{name}}', name: id.personaName })}</span>
          )}
          {id.countryCode && <span>{id.countryCode}</span>}
          <FormStrip form={report.form} />
          <span>
            {report.live
              ? t('player-live', {
                  defaultValue: 'Read live {{when}}',
                  when: f.relative(Math.floor(report.generatedAt / 1000)),
                })
              : id.lastSyncedAt
                ? t('player-synced', { defaultValue: 'Synced {{when}}', when: f.relative(id.lastSyncedAt) })
                : t('admin-sync-never', { defaultValue: 'Not synced yet' })}
          </span>
        </div>
      </div>
      <div className="dl-profile__actions">
        {id.profileUrl && (
          <a className="dl-btn dl-btn--quiet" href={id.profileUrl} target="_blank" rel="noopener noreferrer">
            {t('player-steam', { defaultValue: 'Steam profile' })}
            <span className="dl-visually-hidden">{t('opens-new-tab', { defaultValue: '(opens in a new tab)' })}</span>
          </a>
        )}
        {isAdmin && id.isStack && (
          <Link className="dl-btn dl-btn--quiet" to="/deadlock/stack" hash={`member-${id.accountId}`}>
            {t('player-edit', { defaultValue: 'Edit profile' })}
          </Link>
        )}
        {isAdmin && !id.isStack && (
          <button type="button" className="dl-btn dl-btn--brass" onClick={addToStack} disabled={busy}>
            {busy
              ? t('admin-adding', { defaultValue: 'Reading history' })
              : t('admin-add', { defaultValue: 'Add to stack' })}
          </button>
        )}
      </div>
    </section>
  );
}

function RankedPanel({ report }: { report: PlayerReport }) {
  const { t } = useTranslation('deadlock');
  const f = useDlFormat();
  const r = report.ranked;
  return (
    <section className="dl-panel" aria-labelledby="dl-ranked" style={{ padding: 16 }}>
      <h2 className="dl-h2" id="dl-ranked">
        {t('ranked-title', { defaultValue: 'Ranked record' })}
        <small>{t('window-all', { defaultValue: 'All time' })}</small>
      </h2>
      {r.matches === 0 ? (
        <p className="dl-muted">{t('ranked-empty', { defaultValue: 'No ranked games on record.' })}</p>
      ) : (
        <dl className="dl-figures" style={{ gridTemplateColumns: 'repeat(auto-fill, minmax(min(100%, 120px), 1fr))' }}>
          <Mini label={t('fig-matches', { defaultValue: 'Games' })} value={f.int(r.matches)} />
          <Mini label={t('fig-winrate', { defaultValue: 'Win rate' })} value={f.pct(r.winRate, 1)} />
          <Mini label={t('fig-kda', { defaultValue: 'KDA' })} value={f.dec(r.kda, 2)} />
          <Mini label={t('fig-souls', { defaultValue: 'Souls a minute' })} value={f.int(r.soulsPerMin)} />
          <Mini
            label={t('fig-rank-points', { defaultValue: 'Net rank points' })}
            value={r.rankDelta > 0 ? `+${f.int(r.rankDelta)}` : f.int(r.rankDelta)}
          />
        </dl>
      )}
    </section>
  );
}

function Mini({ label, value }: { label: string; value: string }) {
  return (
    <div className="dl-figure">
      <dt className="dl-label">{label}</dt>
      <dd className="dl-figure__value" style={{ fontSize: 28 }}>
        {value}
      </dd>
    </div>
  );
}

function Records({ report, win }: { report: PlayerReport; win: WindowKey }) {
  const { t } = useTranslation('deadlock');
  const f = useDlFormat();
  const heroName = useHeroName();
  const s = report.windows[win];
  const rows: { label: string; best: Best | null; fmt: (n: number) => string }[] = [
    { label: t('best-kills', { defaultValue: 'Most kills' }), best: s.bestKills, fmt: f.int },
    { label: t('best-assists', { defaultValue: 'Most assists' }), best: s.bestAssists, fmt: f.int },
    { label: t('best-kda', { defaultValue: 'Best KDA' }), best: s.bestKda, fmt: (n) => f.dec(n, 1) },
    { label: t('best-souls', { defaultValue: 'Most souls' }), best: s.bestNetWorth, fmt: f.compact },
    { label: t('best-damage', { defaultValue: 'Most damage' }), best: s.bestDamage, fmt: f.compact },
  ];
  return (
    <section className="dl-panel" aria-labelledby="dl-bests" style={{ padding: 16 }}>
      <h2 className="dl-h2" id="dl-bests">
        {t('bests-title', { defaultValue: 'Single-game bests' })}
      </h2>
      <div className="dl-records">
        {rows.map((r) =>
          r.best ? (
            <Link
              key={r.label}
              className="dl-record"
              to="/deadlock/match/$matchId"
              params={{ matchId: String(r.best.matchId) }}
              aria-label={t('best-open', {
                defaultValue: '{{label}}, {{value}} on {{hero}}. Open the match.',
                label: r.label,
                value: r.fmt(r.best.value),
                hero: heroName(r.best.heroId),
              })}
            >
              <HeroIcon heroId={r.best.heroId} size="sm" />
              <span>
                <span className="dl-label" style={{ display: 'block' }}>
                  {r.label}
                </span>
                <b>{r.fmt(r.best.value)}</b>
              </span>
            </Link>
          ) : (
            <div key={r.label} className="dl-record">
              <span>
                <span className="dl-label" style={{ display: 'block' }}>
                  {r.label}
                </span>
                <b className="dl-muted">-</b>
              </span>
            </div>
          ),
        )}
      </div>
    </section>
  );
}

type HeroSort = 'matches' | 'winRate' | 'kda' | 'soulsPerMin' | 'damagePerMin' | 'lastPlayed';

function HeroTable({ heroes }: { heroes: HeroLine[] }) {
  const { t } = useTranslation('deadlock');
  const f = useDlFormat();
  const heroName = useHeroName();
  const [sort, setSort] = useState<HeroSort>('matches');
  const [all, setAll] = useState(false);
  const rows = useMemo(
    () => [...heroes].sort((a, b) => ((b[sort] as number | null) ?? -1) - ((a[sort] as number | null) ?? -1)),
    [heroes, sort],
  );
  const shown = all ? rows : rows.slice(0, 12);
  const cols: { key: HeroSort; label: string }[] = [
    { key: 'matches', label: t('col-games', { defaultValue: 'Games' }) },
    { key: 'winRate', label: t('col-winrate', { defaultValue: 'Win %' }) },
    { key: 'kda', label: t('col-kda', { defaultValue: 'KDA' }) },
    { key: 'soulsPerMin', label: t('col-souls', { defaultValue: 'Souls/m' }) },
    { key: 'damagePerMin', label: t('col-dmg', { defaultValue: 'Dmg/m' }) },
    { key: 'lastPlayed', label: t('col-last', { defaultValue: 'Last played' }) },
  ];
  if (heroes.length === 0) return null;
  return (
    <section className="dl-section" aria-labelledby="dl-heroes">
      <h2 className="dl-h2" id="dl-heroes">
        {t('heroes-title', { defaultValue: 'Heroes' })}
        <small>{t('heroes-sub', { defaultValue: '{{n}} played', n: heroes.length })}</small>
      </h2>
      <div className="dl-table-wrap">
        <table className="dl-table">
          <caption className="dl-visually-hidden">
            {t('heroes-caption', { defaultValue: 'Heroes played, sorted by the chosen column.' })}
          </caption>
          <thead>
            <tr>
              <th scope="col">{t('col-hero', { defaultValue: 'Hero' })}</th>
              {cols.map((c) => (
                <th key={c.key} scope="col" aria-sort={sort === c.key ? 'descending' : undefined}>
                  <button
                    type="button"
                    className="dl-sort"
                    aria-pressed={sort === c.key}
                    onClick={() => setSort(c.key)}
                  >
                    {c.label}
                  </button>
                </th>
              ))}
              <th scope="col">{t('col-kda-avg', { defaultValue: 'K / D / A' })}</th>
            </tr>
          </thead>
          <tbody>
            {shown.map((h) => (
              <tr key={h.heroId}>
                <td>
                  <span className="dl-who">
                    <HeroIcon heroId={h.heroId} size="sm" />
                    {heroName(h.heroId)}
                  </span>
                </td>
                <td className="dl-num">{f.int(h.matches)}</td>
                <td className="dl-num">
                  <span className={h.winRate >= 0.5 ? 'dl-win' : 'dl-loss'}>{f.pct(h.winRate, 1)}</span>
                </td>
                <td className="dl-num">{f.dec(h.kda, 2)}</td>
                <td className="dl-num">{f.int(h.soulsPerMin)}</td>
                <td className="dl-num">{h.damagePerMin === null ? '-' : f.int(h.damagePerMin)}</td>
                <td className="dl-num">{f.relative(h.lastPlayed)}</td>
                <td className="dl-num dl-muted">
                  {f.dec(h.avgKills)} / {f.dec(h.avgDeaths)} / {f.dec(h.avgAssists)}
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
      {rows.length > 12 && (
        <button
          type="button"
          className="dl-btn dl-btn--quiet"
          style={{ marginTop: 10 }}
          onClick={() => setAll((v) => !v)}
          aria-expanded={all}
        >
          {all
            ? t('heroes-fewer', { defaultValue: 'Show the top 12' })
            : t('heroes-all', { defaultValue: 'Show all {{n}} heroes', n: rows.length })}
        </button>
      )}
    </section>
  );
}

function Mates({ report }: { report: PlayerReport }) {
  const { t } = useTranslation('deadlock');
  const f = useDlFormat();
  return (
    <section className="dl-section" aria-labelledby="dl-mates">
      <h2 className="dl-h2" id="dl-mates">
        {t('mates-title', { defaultValue: 'Squadmates' })}
        <small>{t('mates-sub', { defaultValue: 'Queued together, same team' })}</small>
      </h2>
      <div className="dl-table-wrap">
        <table className="dl-table">
          <thead>
            <tr>
              <th scope="col">{t('col-player', { defaultValue: 'Player' })}</th>
              <th scope="col">{t('col-games', { defaultValue: 'Games' })}</th>
              <th scope="col">{t('col-winrate', { defaultValue: 'Win %' })}</th>
            </tr>
          </thead>
          <tbody>
            {report.mates.slice(0, 15).map((m) => (
              <tr key={m.accountId} className={m.isStack ? 'dl-row--stack' : undefined}>
                <td>
                  <Link className="dl-who" to="/deadlock/player/$accountId" params={{ accountId: String(m.accountId) }}>
                    <Avatar src={m.avatar} name={m.name ?? String(m.accountId)} size="sm" />
                    {m.name ?? t('player-unknown', { defaultValue: 'Account {{id}}', id: m.accountId })}
                    {m.isStack && (
                      <span className="dl-tag dl-tag--brass">{t('tag-stack-short', { defaultValue: 'Stack' })}</span>
                    )}
                  </Link>
                </td>
                <td className="dl-num">{f.int(m.matches)}</td>
                <td className="dl-num">{m.matches ? f.pct(m.wins / m.matches, 1) : '-'}</td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
    </section>
  );
}

function MatchHistory({ report }: { report: PlayerReport }) {
  const { t } = useTranslation('deadlock');
  const heroName = useHeroName();
  const refusal = useRefusalText();
  const [filter, setFilter] = useState<MatchFilterParam>('all');
  const [hero, setHero] = useState<number | 0>(0);
  const [extra, setExtra] = useState<MatchLine[] | null>(null);
  const [total, setTotal] = useState<number>(report.totalMatches);
  const [busy, setBusy] = useState(false);
  const accountId = String(report.identity.accountId);
  const filtered = filter !== 'all' || hero !== 0;
  const rows = extra ?? report.matches;

  async function load(next: { filter: MatchFilterParam; hero: number }, offset: number) {
    setBusy(true);
    try {
      const res = await api(deadlockPlayerMatchesApi, {
        params: { accountId },
        query: { offset, filter: next.filter, ...(next.hero ? { hero: next.hero } : {}) },
        timeoutMs: 60_000,
      });
      setExtra((prev) => (offset === 0 ? res.matches : [...(prev ?? report.matches), ...res.matches]));
      setTotal(res.total);
    } catch (err) {
      toast.error(refusal(err));
    } finally {
      setBusy(false);
    }
  }

  function change(nextFilter: MatchFilterParam, nextHero: number) {
    setFilter(nextFilter);
    setHero(nextHero);
    if (nextFilter === 'all' && nextHero === 0) {
      setExtra(null);
      setTotal(report.totalMatches);
    } else {
      void load({ filter: nextFilter, hero: nextHero }, 0);
    }
  }

  const heroOptions = useMemo(
    () => [...report.heroes].sort((a, b) => heroName(a.heroId).localeCompare(heroName(b.heroId))),
    [report.heroes, heroName],
  );

  return (
    <section className="dl-section" aria-labelledby="dl-history">
      <div className="dl-toolbar">
        <h2 className="dl-h2" id="dl-history" style={{ margin: 0 }}>
          {t('history-title', { defaultValue: 'Match history' })}
          <small>{t('history-sub', { defaultValue: '{{n}} games', n: total })}</small>
        </h2>
        <div style={{ display: 'flex', gap: 8, flexWrap: 'wrap' }}>
          <label className="dl-visually-hidden" htmlFor="dl-history-filter">
            {t('history-filter', { defaultValue: 'Game type' })}
          </label>
          <select
            id="dl-history-filter"
            className="dl-select"
            value={filter}
            onChange={(e) => change(e.target.value as MatchFilterParam, hero)}
          >
            <option value="all">{t('filter-all', { defaultValue: 'Every game' })}</option>
            <option value="matchmade">{t('filter-matchmade', { defaultValue: 'Matchmade' })}</option>
            <option value="ranked">{t('mode-ranked', { defaultValue: 'Ranked' })}</option>
            <option value="unranked">{t('mode-unranked', { defaultValue: 'Unranked' })}</option>
            <option value="private">{t('mode-private', { defaultValue: 'Private lobby' })}</option>
          </select>
          <label className="dl-visually-hidden" htmlFor="dl-history-hero">
            {t('col-hero', { defaultValue: 'Hero' })}
          </label>
          <select
            id="dl-history-hero"
            className="dl-select"
            value={hero}
            onChange={(e) => change(filter, Number(e.target.value))}
          >
            <option value={0}>{t('filter-heroes', { defaultValue: 'Every hero' })}</option>
            {heroOptions.map((h) => (
              <option key={h.heroId} value={h.heroId}>
                {heroName(h.heroId)}
              </option>
            ))}
          </select>
        </div>
      </div>
      {rows.length === 0 ? (
        <div className="dl-panel dl-empty">
          <p>
            {busy
              ? t('history-loading', { defaultValue: 'Loading games' })
              : filtered
                ? t('history-empty-filtered', { defaultValue: 'No games match these filters.' })
                : t('history-empty', { defaultValue: 'No games on record.' })}
          </p>
        </div>
      ) : (
        <MatchTable rows={rows} />
      )}
      {rows.length < total && (
        <button
          type="button"
          className="dl-btn"
          style={{ marginTop: 12 }}
          disabled={busy}
          onClick={() => void load({ filter, hero }, rows.length)}
        >
          {busy
            ? t('history-loading', { defaultValue: 'Loading games' })
            : t('history-more', { defaultValue: 'Load 30 more' })}
        </button>
      )}
    </section>
  );
}

function MatchTable({ rows }: { rows: MatchLine[] }) {
  const { t } = useTranslation('deadlock');
  const f = useDlFormat();
  const heroName = useHeroName();
  const modeLabel = useModeLabel();
  return (
    <div className="dl-table-wrap">
      <table className="dl-table">
        <caption className="dl-visually-hidden">
          {t('history-caption', { defaultValue: 'Games, newest first.' })}
        </caption>
        <thead>
          <tr>
            <th scope="col">{t('col-hero', { defaultValue: 'Hero' })}</th>
            <th scope="col">{t('col-result', { defaultValue: 'Result' })}</th>
            <th scope="col">{t('col-mode', { defaultValue: 'Mode' })}</th>
            <th scope="col">{t('col-kda-raw', { defaultValue: 'K / D / A' })}</th>
            <th scope="col">{t('col-souls-total', { defaultValue: 'Souls' })}</th>
            <th scope="col">{t('col-lh-dn', { defaultValue: 'LH / DN' })}</th>
            <th scope="col">{t('col-dmg-total', { defaultValue: 'Damage' })}</th>
            <th scope="col">{t('col-length', { defaultValue: 'Length' })}</th>
            <th scope="col">{t('col-when', { defaultValue: 'When' })}</th>
          </tr>
        </thead>
        <tbody>
          {rows.map((m) => (
            <tr key={m.matchId}>
              <td>
                <Link className="dl-who" to="/deadlock/match/$matchId" params={{ matchId: String(m.matchId) }}>
                  <HeroIcon heroId={m.heroId} size="sm" />
                  {heroName(m.heroId)}
                </Link>
              </td>
              <td>
                <span className={m.won ? 'dl-result dl-result--w' : 'dl-result dl-result--l'}>
                  {m.won ? t('result-win', { defaultValue: 'Victory' }) : t('result-loss', { defaultValue: 'Defeat' })}
                </span>
                {m.details?.mvpRank === 1 && (
                  <span className="dl-tag dl-tag--brass" style={{ marginInlineStart: 6 }}>
                    {t('tag-mvp', { defaultValue: 'MVP' })}
                  </span>
                )}
                {m.abandonedS !== null && (
                  <span className="dl-tag dl-tag--ember" style={{ marginInlineStart: 6 }}>
                    {t('tag-abandon', { defaultValue: 'Left' })}
                  </span>
                )}
              </td>
              <td className="dl-muted">{modeLabel(m.matchMode)}</td>
              <td className="dl-num">
                {m.kills} / {m.deaths} / {m.assists}
              </td>
              <td className="dl-num">{f.compact(m.netWorth)}</td>
              <td className="dl-num">
                {f.int(m.lastHits)} / {f.int(m.denies)}
              </td>
              <td className="dl-num">{m.details ? f.compact(m.details.playerDamage) : '-'}</td>
              <td className="dl-num">{f.clock(m.durationS)}</td>
              <td className="dl-num dl-muted" title={f.dateTime(m.startedAt)}>
                {f.relative(m.startedAt)}
              </td>
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}
