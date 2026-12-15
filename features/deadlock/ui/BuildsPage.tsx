/**
 * `/deadlock/builds`: the game's community builds, read from the community API's copy of the in-game build browser.
 * Filter by hero, sort by this week's favourites, all-time favourites or the latest update, and search by name; the
 * choice lives in the address so a filtered list can be shared.
 */
import { useEffect, useState } from 'react';
import { useQuery } from '@tanstack/react-query';
import { useTranslation } from 'react-i18next';
import {
  BUILD_LANGUAGES,
  BUILD_SORTS,
  buildLanguageFor,
  type BuildLanguage,
  type BuildSort,
} from '@features/deadlock/engine/meta';
import { useDlFormat } from './format';
import { buildsQuery } from './queries';
import { ErrorPanel, Loading } from './parts';
import { BuildCard } from './BuildCard';
import { HeroSelect, searchNumber, useMetaSearch, useSetSearch } from './meta-parts';

export function BuildsPage() {
  const { t } = useTranslation('deadlock');
  const search = useMetaSearch();
  const set = useSetSearch();
  const hero = searchNumber(search.hero);
  const sort: BuildSort = (BUILD_SORTS as readonly string[]).includes(search.sort ?? '')
    ? (search.sort as BuildSort)
    : 'weekly';
  const mine = buildLanguageFor(useDlFormat().locale);
  const lang: BuildLanguage | 'any' =
    search.lang === 'any' || (BUILD_LANGUAGES as readonly string[]).includes(search.lang ?? '')
      ? (search.lang as BuildLanguage | 'any')
      : mine;
  const q = search.q ?? '';
  const [draft, setDraft] = useState(q);
  const [starts, setStarts] = useState([0]);
  const key = `${hero ?? 0}|${sort}|${lang}|${q}`;

  // A new filter starts the list again from its first page.
  useEffect(() => setStarts([0]), [key]);
  // The search box follows the address (back and forward), and the address follows the box after a pause in typing.
  useEffect(() => setDraft(q), [q]);
  useEffect(() => {
    const next = draft.trim().slice(0, 60);
    if (next === q) return;
    const timer = setTimeout(() => set({ q: next || undefined }), 450);
    return () => clearTimeout(timer);
  }, [draft, q, set]);

  const sorts: Record<BuildSort, string> = {
    weekly: t('builds-sort-weekly', { defaultValue: 'Popular this week' }),
    favorites: t('builds-sort-favorites', { defaultValue: 'Most favourited' }),
    updated: t('builds-sort-updated', { defaultValue: 'Recently updated' }),
  };

  return (
    <>
      <h1 className="dl-title">{t('builds-page-title', { defaultValue: 'Builds' })}</h1>
      <p className="dl-lede">
        {t('builds-page-lede', {
          defaultValue:
            'The builds players publish in the game, phase by phase. Copy a build’s id to find it in the game’s own build browser.',
        })}
      </p>
      <div className="dl-meta-filters">
        <div className="dl-chips" role="group" aria-label={t('builds-sort-label', { defaultValue: 'Sort builds by' })}>
          {BUILD_SORTS.map((s) => (
            <button
              key={s}
              type="button"
              className="dl-chip"
              aria-pressed={sort === s}
              onClick={() => set({ sort: s === 'weekly' ? undefined : s })}
            >
              {sorts[s]}
            </button>
          ))}
        </div>
        <div className="dl-chips" role="group" aria-label={t('builds-lang-label', { defaultValue: 'Written in' })}>
          <button
            type="button"
            className="dl-chip"
            aria-pressed={lang !== 'any'}
            onClick={() => set({ lang: undefined })}
          >
            {t('builds-lang-mine', { defaultValue: 'Your language' })}
          </button>
          <button type="button" className="dl-chip" aria-pressed={lang === 'any'} onClick={() => set({ lang: 'any' })}>
            {t('builds-lang-any', { defaultValue: 'Every language' })}
          </button>
        </div>
        <div className="dl-form-row">
          <HeroSelect
            id="dl-builds-hero"
            label={t('builds-hero', { defaultValue: 'Hero' })}
            value={hero}
            onChange={(h) => set({ hero: h ? String(h) : undefined })}
            allLabel={t('builds-hero-all', { defaultValue: 'Every hero' })}
          />
          <div className="dl-field">
            <label className="dl-label" htmlFor="dl-builds-q">
              {t('builds-search', { defaultValue: 'Build name' })}
            </label>
            <input
              id="dl-builds-q"
              name="q"
              className="dl-input"
              type="search"
              value={draft}
              maxLength={60}
              autoComplete="off"
              placeholder={t('builds-search-hint', { defaultValue: 'Search by name' })}
              onChange={(e) => setDraft(e.target.value)}
            />
          </div>
        </div>
      </div>
      <div className="dl-builds">
        {starts.map((start, i) => (
          <BuildChunk
            key={`${key}|${start}`}
            hero={hero}
            sort={sort}
            lang={lang}
            q={q}
            start={start}
            last={i === starts.length - 1}
            onMore={(next) => setStarts((s) => [...s, next])}
          />
        ))}
      </div>
    </>
  );
}

function BuildChunk({
  hero,
  sort,
  lang,
  q,
  start,
  last,
  onMore,
}: {
  hero: number | undefined;
  sort: BuildSort;
  lang: BuildLanguage | 'any';
  q: string;
  start: number;
  last: boolean;
  onMore: (next: number) => void;
}) {
  const { t } = useTranslation('deadlock');
  const page = useQuery(buildsQuery({ hero, sort, lang, q, start }));
  if (page.isPending) return <Loading rows={2} />;
  if (page.isError) return <ErrorPanel error={page.error} onRetry={() => void page.refetch()} />;
  const { builds, next } = page.data;
  if (start === 0 && builds.length === 0) {
    return (
      <div className="dl-panel dl-empty">
        <h2>{t('builds-none', { defaultValue: 'No builds match' })}</h2>
        <p>{t('builds-none-hint-lang', { defaultValue: 'Try another hero, a shorter name or every language.' })}</p>
      </div>
    );
  }
  return (
    <>
      {builds.map((b) => (
        <BuildCard key={b.buildId} build={b} />
      ))}
      {last && next !== null && (
        <button type="button" className="dl-btn dl-builds__more" onClick={() => onMore(next)}>
          {t('builds-more', { defaultValue: 'More builds' })}
        </button>
      )}
    </>
  );
}
