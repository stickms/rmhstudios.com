/**
 * `/deadlock/leaderboard`: a region's ranked leaderboard, for every hero or one, with any entry that may be a stack
 * member marked (Valve's board names players, and the community API can only narrow each to a few possible accounts),
 * and how the game's players spread across the ranks.
 */
import { useMemo, useState } from 'react';
import { Link } from '@tanstack/react-router';
import { useQuery } from '@tanstack/react-query';
import { useTranslation } from 'react-i18next';
import { LEADERBOARD_REGIONS, type LeaderboardRegion, type RankShare } from '@features/deadlock/engine/meta';
import { leaderboardQuery } from './queries';
import { useDlFormat } from './format';
import { HeroIcon, useAssets, useHeroName } from './assets';
import { ErrorPanel, Loading } from './parts';
import { HeroSelect, searchNumber, useMetaSearch, useSetSearch } from './meta-parts';

const STEP = 100;

export function LeaderboardPage() {
  const { t } = useTranslation('deadlock');
  const search = useMetaSearch();
  const set = useSetSearch();
  const heroName = useHeroName();
  const f = useDlFormat();
  const region: LeaderboardRegion = (LEADERBOARD_REGIONS as readonly string[]).includes(search.region ?? '')
    ? (search.region as LeaderboardRegion)
    : 'NAmerica';
  const hero = searchNumber(search.hero);
  const q = useQuery(leaderboardQuery(region, hero));
  const [count, setCount] = useState(STEP);
  const regions: Record<LeaderboardRegion, string> = {
    NAmerica: t('region-na', { defaultValue: 'North America' }),
    Europe: t('region-eu', { defaultValue: 'Europe' }),
    Asia: t('region-asia', { defaultValue: 'Asia' }),
    SAmerica: t('region-sa', { defaultValue: 'South America' }),
    Oceania: t('region-oce', { defaultValue: 'Oceania' }),
  };
  const entries = q.data?.entries ?? [];
  const onStack = entries.filter((e) => e.stackName);

  return (
    <>
      <h1 className="dl-title">{t('leaderboard-page-title', { defaultValue: 'Leaderboard' })}</h1>
      <p className="dl-lede">
        {t('leaderboard-page-lede', {
          defaultValue:
            'Valve’s ranked leaderboard for each region, overall or for one hero. A brass rail marks a player who may be on the stack.',
        })}
      </p>
      <div className="dl-meta-filters">
        <div className="dl-chips" role="group" aria-label={t('region-label', { defaultValue: 'Region' })}>
          {LEADERBOARD_REGIONS.map((r) => (
            <button
              key={r}
              type="button"
              className="dl-chip"
              aria-pressed={region === r}
              onClick={() => {
                setCount(STEP);
                set({ region: r === 'NAmerica' ? undefined : r });
              }}
            >
              {regions[r]}
            </button>
          ))}
        </div>
        <div className="dl-form-row">
          <HeroSelect
            id="dl-lb-hero"
            label={t('leaderboard-hero', { defaultValue: 'Hero' })}
            value={hero}
            onChange={(h) => {
              setCount(STEP);
              set({ hero: h ? String(h) : undefined });
            }}
            allLabel={t('leaderboard-hero-all', { defaultValue: 'Every hero' })}
          />
        </div>
      </div>

      {q.isPending && <Loading rows={2} />}
      {q.isError && <ErrorPanel error={q.error} onRetry={() => void q.refetch()} />}
      {q.data && (
        <>
          <p className="dl-scope">
            {onStack.length > 0
              ? t('leaderboard-stack', {
                  defaultValue: 'From the stack, {{names}} may be on this board.',
                  names: onStack.map((e) => `${e.stackName} (${f.int(e.rank)})`).join(', '),
                })
              : t('leaderboard-no-stack', { defaultValue: 'No one on the stack is on this board yet.' })}
          </p>
          {q.data.ranks.length > 0 && <RankSpread shares={q.data.ranks} />}
          <h2 className="dl-h2 dl-section" id="dl-board">
            {t('leaderboard-board', { defaultValue: 'The board' })}
            <small>{regions[region]}</small>
          </h2>
          {entries.length === 0 ? (
            <div className="dl-panel dl-empty">
              <h2>{t('leaderboard-empty', { defaultValue: 'This board is empty' })}</h2>
            </div>
          ) : (
            <div className="dl-table-wrap">
              <table className="dl-table dl-table--meta">
                <caption className="dl-visually-hidden">
                  {t('leaderboard-caption', {
                    defaultValue: '{{region}} leaderboard, {{scope}}, best first.',
                    region: regions[region],
                    scope: hero ? heroName(hero) : t('leaderboard-every', { defaultValue: 'every hero' }),
                  })}
                </caption>
                <thead>
                  <tr>
                    <th scope="col">{t('col-rank-pos', { defaultValue: 'Place' })}</th>
                    <th scope="col" className="dl-start">
                      {t('col-player', { defaultValue: 'Player' })}
                    </th>
                    <th scope="col" className="dl-start">
                      {t('col-top-heroes', { defaultValue: 'Top heroes' })}
                    </th>
                  </tr>
                </thead>
                <tbody>
                  {entries.slice(0, count).map((e) => (
                    <tr key={e.rank} className={e.stackAccountId ? 'dl-row--stack' : undefined}>
                      <td className="dl-num">{f.int(e.rank)}</td>
                      <td className="dl-start">
                        {e.stackAccountId ? (
                          <Link
                            className="dl-who"
                            to="/deadlock/player/$accountId"
                            params={{ accountId: String(e.stackAccountId) }}
                          >
                            {e.name}
                            <span className="dl-tag dl-tag--brass">
                              {e.stackName?.toLowerCase() === e.name.toLowerCase()
                                ? t('tag-stack', { defaultValue: 'RMH Stack' })
                                : t('leaderboard-maybe', { defaultValue: 'Maybe {{name}}', name: e.stackName })}
                            </span>
                          </Link>
                        ) : (
                          <span className="dl-who">{e.name}</span>
                        )}
                      </td>
                      <td className="dl-start">
                        <span className="dl-heroes-inline">
                          {e.topHeroes.map((id) => (
                            <HeroIcon key={id} heroId={id} size="sm" />
                          ))}
                        </span>
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          )}
          {entries.length > count && (
            <button type="button" className="dl-btn dl-btn--quiet dl-more" onClick={() => setCount((c) => c + STEP)}>
              {t('leaderboard-more', {
                defaultValue: 'Show {{n}} more of {{total}}',
                n: Math.min(STEP, entries.length - count),
                total: f.int(entries.length),
              })}
            </button>
          )}
        </>
      )}
    </>
  );
}

/** Players per rank over the last 30 days, a bar per rank, Initiate up. */
function RankSpread({ shares }: { shares: RankShare[] }) {
  const { t } = useTranslation('deadlock');
  const f = useDlFormat();
  const assets = useAssets();
  const tiers = useMemo(() => {
    const by = new Map<number, number>();
    for (const s of shares) by.set(Math.floor(s.badge / 10), (by.get(Math.floor(s.badge / 10)) ?? 0) + s.players);
    return [...by.entries()].sort((a, b) => a[0] - b[0]);
  }, [shares]);
  const total = tiers.reduce((s, [, n]) => s + n, 0);
  const max = Math.max(1, ...tiers.map(([, n]) => n));
  return (
    <section className="dl-section" aria-labelledby="dl-rank-spread">
      <h2 className="dl-h2" id="dl-rank-spread">
        {t('spread-title', { defaultValue: 'Where players stand' })}
        <small>{t('spread-sub', { defaultValue: 'Players by rank, last 30 days' })}</small>
      </h2>
      <figure className="dl-bars">
        <figcaption className="dl-visually-hidden">
          {t('spread-caption', { defaultValue: 'Share of {{n}} ranked players at each rank.', n: f.int(total) })}
        </figcaption>
        <ol>
          {tiers.map(([tier, n]) => {
            const rank = assets.ranks.find((r) => r.tier === tier);
            return (
              <li key={tier} className="dl-bars__row">
                <span className="dl-bars__name dl-spread__name">
                  {(rank?.images[0] ?? rank?.images[1]) && (
                    <img src={(rank.images[0] ?? rank.images[1])!} alt="" loading="lazy" decoding="async" />
                  )}
                  {rank?.name ?? t('rank-tier', { defaultValue: 'Rank {{n}}', n: tier })}
                </span>
                <span className="dl-bars__track" aria-hidden="true">
                  <i style={{ inlineSize: `${(n / max) * 100}%` }} />
                </span>
                <span className="dl-bars__value">{f.pct(n / total, 1)}</span>
              </li>
            );
          })}
        </ol>
      </figure>
    </section>
  );
}
