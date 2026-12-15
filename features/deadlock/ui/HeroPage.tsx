/**
 * `/deadlock/heroes/$heroId`: one hero across the game. Its figures and place by win rate, the heroes it beats, loses
 * to and wins most beside, the usual ability order, its items against its own win rate, the most favourited builds,
 * its lines in recent patches and the stack's own record on it.
 */
import { useState } from 'react';
import { Link } from '@tanstack/react-router';
import { useQuery } from '@tanstack/react-query';
import { useTranslation } from 'react-i18next';
import type { AbilityInfo, AbilityPath, HeroDetail, Matchup } from '@features/deadlock/engine/meta';
import { buildLanguageFor } from '@features/deadlock/engine/meta';
import { buildsQuery, heroQuery } from './queries';
import { useDlFormat } from './format';
import { HeroIcon, useAssets, useHeroName } from './assets';
import { ErrorPanel, Figures, Loading } from './parts';
import { BuildCard } from './BuildCard';
import { ItemTable } from './ItemsPage';
import { MetaFilterBar, ScopeLine, WinRate, useMetaFilters, useMetaSearch } from './meta-parts';

export function HeroPage({ heroId }: { heroId: string }) {
  const { t } = useTranslation('deadlock');
  const filters = useMetaFilters();
  const assets = useAssets();
  const hero = assets.heroes[Number(heroId)];
  const q = useQuery(heroQuery(heroId, filters));
  return (
    <>
      <div className="dl-hero-head">
        {hero?.card && (
          <span className="dl-portrait dl-hero-head__art" aria-hidden="true">
            <img src={hero.card} alt="" width={120} height={194} decoding="async" />
          </span>
        )}
        <div>
          <h1 className="dl-title">{hero?.name ?? t('hero-page-unknown', { defaultValue: 'Hero' })}</h1>
          <p className="dl-lede">
            <Link to="/deadlock/heroes" search={{ rank: filters.rank === 'all' ? undefined : filters.rank }}>
              {t('hero-page-back', { defaultValue: 'Every hero' })}
            </Link>
          </p>
        </div>
      </div>
      <MetaFilterBar />
      {q.isPending && <Loading rows={3} />}
      {q.isError && <ErrorPanel error={q.error} onRetry={() => void q.refetch()} />}
      {q.data && <HeroBody detail={q.data} heroId={Number(heroId)} />}
    </>
  );
}

function HeroBody({ detail, heroId }: { detail: HeroDetail; heroId: number }) {
  const { t } = useTranslation('deadlock');
  const f = useDlFormat();
  const heroName = useHeroName();
  const h = detail.hero;
  return (
    <>
      <ScopeLine scope={detail} />
      {h ? (
        <Figures
          label={t('hero-figures', { defaultValue: 'Across the game' })}
          items={[
            {
              label: t('fig-winrate', { defaultValue: 'Win rate' }),
              value: f.pct(h.winRate, 1),
              sub: detail.winRank
                ? t('hero-rank-of', { defaultValue: '{{n}} of {{of}} heroes', n: detail.winRank, of: detail.heroCount })
                : undefined,
              tone: 'lead',
            },
            { label: t('fig-pickrate', { defaultValue: 'Pick rate' }), value: f.pct(h.pickRate, 1) },
            {
              label: t('fig-kda', { defaultValue: 'KDA' }),
              value: f.dec(h.kda, 2),
              sub: `${f.dec(h.kills)} / ${f.dec(h.deaths)} / ${f.dec(h.assists)}`,
            },
            { label: t('fig-souls-game', { defaultValue: 'Souls a game' }), value: f.compact(h.souls), tone: 'souls' },
            { label: t('fig-games', { defaultValue: 'Games' }), value: f.compact(h.games) },
          ]}
        />
      ) : (
        <p className="dl-panel dl-muted">
          {t('hero-no-games', { defaultValue: 'No games on this hero in this rank and window.' })}
        </p>
      )}

      <section className="dl-section" aria-labelledby="dl-matchups">
        <h2 className="dl-h2" id="dl-matchups">
          {t('matchups-title', { defaultValue: 'Matchups' })}
          <small>{t('matchups-sub', { defaultValue: 'Win rate in games with both heroes' })}</small>
        </h2>
        <div className="dl-grid dl-grid--three">
          <MatchupList
            title={t('matchups-good', { defaultValue: 'Beats' })}
            list={detail.goodAgainst}
            hint={t('matchups-good-hint', { defaultValue: 'Wins most often against' })}
          />
          <MatchupList
            title={t('matchups-bad', { defaultValue: 'Struggles against' })}
            list={detail.badAgainst}
            hint={t('matchups-bad-hint', { defaultValue: 'Wins least often against' })}
          />
          <MatchupList
            title={t('matchups-with', { defaultValue: 'Best with' })}
            list={detail.bestWith}
            hint={t('matchups-with-hint', { defaultValue: 'Wins most often beside' })}
          />
        </div>
      </section>

      {detail.abilityPaths.length > 0 && detail.abilities.length > 0 && (
        <AbilityOrder abilities={detail.abilities} paths={detail.abilityPaths} />
      )}

      {detail.items.length > 0 && (
        <section className="dl-section" aria-labelledby="dl-hero-items">
          <h2 className="dl-h2" id="dl-hero-items">
            {t('hero-items-title', { defaultValue: 'Items' })}
            <small>{t('hero-items-sub', { defaultValue: 'Win rates against the hero’s own' })}</small>
          </h2>
          <ItemTable items={detail.items} base={h?.winRate ?? 0.5} limit={12} />
        </section>
      )}

      <HeroBuilds heroId={heroId} />

      {detail.changes.length > 0 && (
        <section className="dl-section" aria-labelledby="dl-hero-changes">
          <h2 className="dl-h2" id="dl-hero-changes">
            {t('hero-changes-title', { defaultValue: 'Recent changes' })}
            <Link className="dl-h2__link" to="/deadlock/patches" search={{ q: heroName(heroId) }}>
              {t('hero-changes-all', { defaultValue: 'Patch notes' })}
            </Link>
          </h2>
          <ol className="dl-changes">
            {detail.changes.map((c) => (
              <li key={c.patchId} className="dl-panel">
                <h3 className="dl-changes__title">
                  {c.title} <span className="dl-muted">{f.date(c.date)}</span>
                </h3>
                <ul>
                  {c.lines.map((l, i) => (
                    <li key={i}>{l}</li>
                  ))}
                </ul>
              </li>
            ))}
          </ol>
        </section>
      )}

      {detail.stack.length > 0 && (
        <section className="dl-section" aria-labelledby="dl-hero-stack">
          <h2 className="dl-h2" id="dl-hero-stack">
            {t('hero-stack-title', { defaultValue: 'The stack on {{hero}}', hero: heroName(heroId) })}
            <small>{t('hero-stack-sub', { defaultValue: 'Matchmade games, all time' })}</small>
          </h2>
          <ul className="dl-matchups dl-matchups--stack">
            {detail.stack.map((m) => (
              <li key={m.accountId}>
                <Link className="dl-who" to="/deadlock/player/$accountId" params={{ accountId: String(m.accountId) }}>
                  {m.name}
                </Link>
                <span className="dl-num dl-muted">{t('n-games', { defaultValue: '{{n}} games', n: m.games })}</span>
                <span className="dl-num">
                  <span className={m.wins * 2 >= m.games ? 'dl-win' : 'dl-loss'}>
                    {f.pct(m.games ? m.wins / m.games : 0, 0)}
                  </span>
                </span>
              </li>
            ))}
          </ul>
        </section>
      )}
    </>
  );
}

/** This week's most favourited builds for the hero, in the reader's language, read apart from the figures. */
function HeroBuilds({ heroId }: { heroId: number }) {
  const { t } = useTranslation('deadlock');
  const heroName = useHeroName();
  const lang = buildLanguageFor(useDlFormat().locale);
  const q = useQuery(buildsQuery({ hero: heroId, sort: 'weekly', lang, q: '', start: 0 }));
  const builds = q.data?.builds.slice(0, 4) ?? [];
  if (!q.isPending && builds.length === 0) return null;
  return (
    <section className="dl-section" aria-labelledby="dl-hero-builds">
      <h2 className="dl-h2" id="dl-hero-builds">
        {t('hero-builds-title', { defaultValue: 'Popular builds' })}
        <Link className="dl-h2__link" to="/deadlock/builds" search={{ hero: String(heroId) }}>
          {t('hero-builds-all', { defaultValue: 'Every {{hero}} build', hero: heroName(heroId) })}
        </Link>
      </h2>
      {q.isPending ? (
        <Loading rows={1} />
      ) : (
        <div className="dl-builds dl-builds--two">
          {builds.map((b) => (
            <BuildCard key={b.buildId} build={b} showHero={false} />
          ))}
        </div>
      )}
    </section>
  );
}

function MatchupList({ title, hint, list }: { title: string; hint: string; list: Matchup[] }) {
  const { t } = useTranslation('deadlock');
  const heroName = useHeroName();
  const f = useDlFormat();
  const search = useMetaSearch();
  return (
    <div className="dl-panel">
      <h3 className="dl-matchups__title">{title}</h3>
      <p className="dl-visually-hidden">{hint}</p>
      {list.length === 0 ? (
        <p className="dl-muted">{t('matchups-none', { defaultValue: 'Too few games to say.' })}</p>
      ) : (
        <ol className="dl-matchups">
          {list.map((m) => (
            <li key={m.heroId}>
              <Link
                className="dl-who"
                to="/deadlock/heroes/$heroId"
                params={{ heroId: String(m.heroId) }}
                search={{ rank: search.rank, window: search.window }}
              >
                <HeroIcon heroId={m.heroId} size="sm" />
                {heroName(m.heroId)}
              </Link>
              <span className="dl-num dl-muted">
                {t('n-games', { defaultValue: '{{n}} games', n: f.compact(m.games) })}
              </span>
              <span className="dl-num">
                <WinRate rate={m.winRate} games={m.games} />
              </span>
            </li>
          ))}
        </ol>
      )}
    </div>
  );
}

/** The most played ability paths as a grid: a row per ability, a column per point, the point's number where it went. */
function AbilityOrder({ abilities, paths }: { abilities: AbilityInfo[]; paths: AbilityPath[] }) {
  const { t } = useTranslation('deadlock');
  const f = useDlFormat();
  const [pick, setPick] = useState(0);
  const path = paths[Math.min(pick, paths.length - 1)]!;
  return (
    <section className="dl-section" aria-labelledby="dl-abilities">
      <h2 className="dl-h2" id="dl-abilities">
        {t('abilities-title', { defaultValue: 'Ability order' })}
        <small>
          {t('abilities-sub', {
            defaultValue: 'The first {{n}} points, as the most played paths spend them',
            n: path.order.length,
          })}
        </small>
      </h2>
      {paths.length > 1 && (
        <div className="dl-chips" role="group" aria-label={t('abilities-paths', { defaultValue: 'Ability paths' })}>
          {paths.map((p, i) => (
            <button key={i} type="button" className="dl-chip" aria-pressed={i === pick} onClick={() => setPick(i)}>
              {t('abilities-path', {
                defaultValue: 'Path {{n}}, {{games}} games, {{rate}} won',
                n: i + 1,
                games: f.compact(p.games),
                rate: f.pct(p.winRate, 1),
              })}
            </button>
          ))}
        </div>
      )}
      <div className="dl-table-wrap">
        <table className="dl-table dl-abilities">
          <caption className="dl-visually-hidden">
            {t('abilities-caption', {
              defaultValue: 'Which ability each point goes into, in order, over {{games}} games with {{rate}} won.',
              games: f.int(path.games),
              rate: f.pct(path.winRate, 1),
            })}
          </caption>
          <thead>
            <tr>
              <th scope="col">{t('col-ability', { defaultValue: 'Ability' })}</th>
              {path.order.map((_, i) => (
                <th key={i} scope="col" className="dl-abilities__n">
                  {i + 1}
                </th>
              ))}
            </tr>
          </thead>
          <tbody>
            {abilities.map((a) => (
              <tr key={a.id}>
                <th scope="row">
                  <span className="dl-who">
                    {a.image && (
                      <img className="dl-ability-icon" src={a.image} alt="" loading="lazy" decoding="async" />
                    )}
                    {a.name}
                  </span>
                </th>
                {path.order.map((id, i) => (
                  <td key={i} className={id === a.id ? 'dl-abilities__on' : undefined}>
                    {id === a.id ? i + 1 : ''}
                  </td>
                ))}
              </tr>
            ))}
          </tbody>
        </table>
      </div>
    </section>
  );
}
