/**
 * `/deadlock/heroes`: every hero's win rate, pick rate and averages over the matchmade games the community API has
 * parsed, by rank bracket and window, as one sortable table. Each hero links to its own page.
 */
import { useMemo, useState } from 'react';
import { Link } from '@tanstack/react-router';
import { useQuery } from '@tanstack/react-query';
import { useTranslation } from 'react-i18next';
import type { HeroMetaRow } from '@features/deadlock/engine/meta';
import { heroesQuery } from './queries';
import { useDlFormat } from './format';
import { HeroIcon, useHeroName } from './assets';
import { ErrorPanel, Loading } from './parts';
import { MetaFilterBar, ScopeLine, WinRate, useMetaFilters, useMetaSearch } from './meta-parts';

type Sort = 'winRate' | 'pickRate' | 'kda' | 'souls' | 'damage' | 'games';

export function HeroesPage() {
  const { t } = useTranslation('deadlock');
  const filters = useMetaFilters();
  const q = useQuery(heroesQuery(filters));
  return (
    <>
      <h1 className="dl-title">{t('heroes-page-title', { defaultValue: 'Heroes' })}</h1>
      <p className="dl-lede">
        {t('heroes-page-lede', {
          defaultValue:
            'How every hero is doing across Deadlock, not just on the stack. Pick a rank and a window, sort by any column, and open a hero for its matchups, items and builds.',
        })}
      </p>
      <MetaFilterBar />
      {q.isPending && <Loading rows={2} />}
      {q.isError && <ErrorPanel error={q.error} onRetry={() => void q.refetch()} />}
      {q.data && (
        <>
          <ScopeLine scope={q.data} />
          <HeroTable heroes={q.data.heroes} />
        </>
      )}
    </>
  );
}

function HeroTable({ heroes }: { heroes: HeroMetaRow[] }) {
  const { t } = useTranslation('deadlock');
  const f = useDlFormat();
  const heroName = useHeroName();
  const search = useMetaSearch();
  const [sort, setSort] = useState<Sort>('winRate');
  const rows = useMemo(() => [...heroes].sort((a, b) => b[sort] - a[sort]), [heroes, sort]);
  const cols: { key: Sort; label: string }[] = [
    { key: 'winRate', label: t('col-winrate', { defaultValue: 'Win %' }) },
    { key: 'pickRate', label: t('col-pickrate', { defaultValue: 'Pick %' }) },
    { key: 'kda', label: t('col-kda', { defaultValue: 'KDA' }) },
    { key: 'souls', label: t('col-souls-game', { defaultValue: 'Souls' }) },
    { key: 'damage', label: t('col-dmg-game', { defaultValue: 'Damage' }) },
    { key: 'games', label: t('col-games', { defaultValue: 'Games' }) },
  ];
  return (
    <div className="dl-table-wrap">
      <table className="dl-table dl-table--meta">
        <caption className="dl-visually-hidden">
          {t('heroes-meta-caption', {
            defaultValue: 'Every hero, sorted by the chosen column. Souls and damage are per game.',
          })}
        </caption>
        <thead>
          <tr>
            <th scope="col">{t('col-hero', { defaultValue: 'Hero' })}</th>
            {cols.map((c) => (
              <th key={c.key} scope="col" aria-sort={sort === c.key ? 'descending' : undefined}>
                <button type="button" className="dl-sort" aria-pressed={sort === c.key} onClick={() => setSort(c.key)}>
                  {c.label}
                </button>
              </th>
            ))}
            <th scope="col">{t('col-kda-avg', { defaultValue: 'K / D / A' })}</th>
          </tr>
        </thead>
        <tbody>
          {rows.map((h) => (
            <tr key={h.heroId}>
              <td>
                <Link
                  className="dl-who"
                  to="/deadlock/heroes/$heroId"
                  params={{ heroId: String(h.heroId) }}
                  search={{ rank: search.rank, window: search.window }}
                >
                  <HeroIcon heroId={h.heroId} size="sm" />
                  {heroName(h.heroId)}
                </Link>
              </td>
              <td className="dl-num">
                <WinRate rate={h.winRate} games={h.games} />
              </td>
              <td className="dl-num">{f.pct(h.pickRate, 1)}</td>
              <td className="dl-num">{f.dec(h.kda, 2)}</td>
              <td className="dl-num">{f.compact(h.souls)}</td>
              <td className="dl-num">{f.compact(h.damage)}</td>
              <td className="dl-num">{f.compact(h.games)}</td>
              <td className="dl-num dl-muted">
                {f.dec(h.kills)} / {f.dec(h.deaths)} / {f.dec(h.assists)}
              </td>
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}
