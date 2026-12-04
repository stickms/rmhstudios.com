import { useMemo, useState, type ReactNode } from 'react';
import { Link, useNavigate, useSearch } from '@tanstack/react-router';
import { Search, Star, Users } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import { Skeleton } from '@/components/ui/skeleton';
import { listCuratedBuilds } from '@/lib/builds/curated';
import { filterStore, tagCounts } from '@/lib/games/store';
import type { StoreCard, StoreData } from '@/lib/games/store-types';
import { capsuleTilt } from './tilt';
import { StoreNav } from './StoreNav';
import { CAPSULE_SIZES, TitleArt } from './TitleArt';

function Capsules({ items }: { items: StoreCard[] }) {
  const { t } = useTranslation('games-hub');
  return (
    <ul className="stm-capsules stm-web-pad">
      {items.map((c) => (
        <li key={c.id}>
          <Link to="/games/$gameId" params={{ gameId: c.id }} className="stm-capsule" {...capsuleTilt}>
            <TitleArt build={c} width={240} height={360} sizes={CAPSULE_SIZES} />
            <span className="stm-capsule-name">{c.title}</span>
            <span className="stm-capsule-sub">
              {c.rating ? (
                <>
                  <Star aria-hidden size={12} className="stm-inline-icon" />
                  {c.rating.average.toFixed(1)}
                  {' · '}
                </>
              ) : null}
              {c.players > 0
                ? t('steam-store-players', { defaultValue: 'Players: {{n}}', n: c.players })
                : c.kind === 'app'
                  ? t('steam-kind-app', { defaultValue: 'App' })
                  : t('steam-kind-game', { defaultValue: 'Game' })}
            </span>
          </Link>
        </li>
      ))}
    </ul>
  );
}

/**
 * The Store's chrome: the store nav, the title, the search box and the tag chips. None of it waits for the loader (the
 * tags are counted from the static catalog), so the pending page draws the same frame and a search never takes the
 * search box away while its results load.
 */
function StoreFrame({
  q: initialQ,
  tag,
  tags,
  children,
  pending = false,
}: {
  q: string | null;
  tag: string | null;
  tags: StoreData['tags'];
  children: ReactNode;
  /** Drawn by the pending page: the frame says it is busy. */
  pending?: boolean;
}) {
  const { t } = useTranslation('games-hub');
  const navigate = useNavigate();
  const [q, setQ] = useState(initialQ ?? '');

  return (
    <div className="stm-web" aria-busy={pending || undefined} data-route-pending={pending ? '' : undefined}>
      <StoreNav />
      <div className="stm-web-single">
        <div className="stm-market-head">
          <h1 className="stm-web-title">{t('steam-nav-store', { defaultValue: 'Store' })}</h1>
        </div>

        <form
          className="stm-store-search"
          role="search"
          onSubmit={(e) => {
            e.preventDefault();
            void navigate({ to: '/games/store', search: q.trim() ? { q: q.trim() } : {} });
          }}
        >
          <label>
            <span className="stm-sr">{t('steam-search', { defaultValue: 'Search games and apps' })}</span>
            <Search aria-hidden size={16} />
            <input
              type="search"
              className="stm-input"
              value={q}
              onChange={(e) => setQ(e.target.value)}
              placeholder={t('steam-search', { defaultValue: 'Search games and apps' })}
            />
          </label>
        </form>

        <nav className="stm-tagchips" aria-label={t('steam-store-tags', { defaultValue: 'Browse by tag' })}>
          {tags.map((x) => (
            <Link
              key={x.tag}
              to="/games/store"
              search={{ tag: x.tag }}
              aria-current={tag?.toLowerCase() === x.tag.toLowerCase() ? 'page' : undefined}
            >
              {x.tag} <span>{x.count}</span>
            </Link>
          ))}
        </nav>

        {children}
      </div>
    </div>
  );
}

/** The Store: discovery for the catalog. Nothing here costs money. */
export function StorePage({ data }: { data: StoreData }) {
  const { t } = useTranslation('games-hub');
  const [hero, ...rest] = data.featured;

  return (
    <StoreFrame q={data.q} tag={data.tag} tags={data.tags}>
        {data.results ? (
          <section className="stm-web-card" aria-labelledby="stm-store-results">
            <h2 id="stm-store-results" className="stm-web-head">
              {data.tag
                ? t('steam-store-tagged', { defaultValue: 'Tagged: {{tag}}', tag: data.tag })
                : t('steam-store-results', { defaultValue: 'Results for “{{q}}”', q: data.q })}
              <span className="stm-count">{data.results.length}</span>
            </h2>
            {data.results.length === 0 ? (
              <p className="stm-web-pad stm-muted">{t('steam-empty', { defaultValue: 'Nothing matches that search.' })}</p>
            ) : (
              <Capsules items={data.results} />
            )}
            <p className="stm-web-pad">
              <Link to="/games/store" className="stm-link">
                {t('steam-store-clear', { defaultValue: 'Back to the Store' })}
              </Link>
            </p>
          </section>
        ) : (
          <>
            {hero ? (
              <section className="stm-web-card" aria-labelledby="stm-store-featured">
                <h2 id="stm-store-featured" className="stm-web-head">
                  {t('steam-store-featured', { defaultValue: 'Featured & Recommended' })}
                </h2>
                <div className="stm-store-hero">
                  <Link to="/games/$gameId" params={{ gameId: hero.id }} className="stm-store-hero-art">
                    <TitleArt build={hero} width={320} height={480} sizes="200px" />
                  </Link>
                  <div className="stm-store-hero-body">
                    <h3>
                      <Link to="/games/$gameId" params={{ gameId: hero.id }}>
                        {hero.title}
                      </Link>
                    </h3>
                    <p>{hero.description}</p>
                    <ul className="stm-tags" aria-label={t('steam-tags', { defaultValue: 'Tags' })}>
                      {hero.tags.map((tag) => (
                        <li key={tag}>{tag}</li>
                      ))}
                    </ul>
                    <p className="stm-muted stm-store-meta">
                      {hero.players > 0 ? (
                        <>
                          <Users aria-hidden size={14} className="stm-inline-icon" />
                          {t('steam-store-players', { defaultValue: 'Players: {{n}}', n: hero.players })}
                        </>
                      ) : null}
                      {hero.rating ? (
                        <>
                          {hero.players > 0 ? ' · ' : ''}
                          <Star aria-hidden size={14} className="stm-inline-icon" />
                          {hero.rating.average.toFixed(1)} ({hero.rating.count})
                        </>
                      ) : null}
                    </p>
                    <div className="stm-store-hero-actions">
                      <Link to="/games/$gameId" params={{ gameId: hero.id }} className="stm-btn stm-btn-blue">
                        {t('steam-store-view', { defaultValue: 'View in Library' })}
                      </Link>
                      <Link to="/games/hub/$gameId" params={{ gameId: hero.id }} className="stm-btn">
                        {t('steam-hub-heading', { defaultValue: 'Community Hub' })}
                      </Link>
                    </div>
                  </div>
                </div>
                {rest.length > 0 ? <Capsules items={rest} /> : null}
              </section>
            ) : null}

            {data.trending.length > 0 ? (
              <section className="stm-web-card" aria-labelledby="stm-store-trending">
                <h2 id="stm-store-trending" className="stm-web-head">
                  {t('steam-store-trending', { defaultValue: 'New & Trending' })}
                </h2>
                <Capsules items={data.trending} />
              </section>
            ) : null}

            {data.topRated.length > 0 ? (
              <section className="stm-web-card" aria-labelledby="stm-store-top">
                <h2 id="stm-store-top" className="stm-web-head">
                  {t('steam-store-top-rated', { defaultValue: 'Top Rated' })}
                </h2>
                <Capsules items={data.topRated} />
              </section>
            ) : null}
          </>
        )}
    </StoreFrame>
  );
}

/** A shelf of covers still on their way: the art box's own empty ground at 2:3, a name line and a sub line. */
function CapsulesPending({ count }: { count: number }) {
  return (
    <ul className="stm-capsules stm-web-pad" aria-hidden>
      {Array.from({ length: count }, (_, i) => (
        <li key={i}>
          <div className="stm-capsule">
            <div className="stm-art" />
            <span className="stm-capsule-name">
              <Skeleton className="inline-block h-[0.8em] w-3/4 align-middle" />
            </span>
            <span className="stm-capsule-sub">
              <Skeleton className="inline-block h-[0.8em] w-1/2 align-middle" />
            </span>
          </div>
        </li>
      ))}
    </ul>
  );
}

/**
 * `/games/store` while its loader runs (a search, a tag, the way back from one). The frame is the real one. A search's
 * results are the catalog filtered by the same rules the server uses (`filterStore`), so they draw for real too, with
 * only each title's players and rating waiting; the front page's shelves are ranked by play, so they wait as covers.
 */
export function StorePending() {
  const { t } = useTranslation('games-hub');
  const search = useSearch({ strict: false }) as { tag?: string; q?: string };
  const builds = useMemo(() => listCuratedBuilds(), []);
  const items = useMemo(
    () => builds.map((b) => ({ id: b.id, title: b.title, description: b.description, tags: b.tags, kind: b.kind })),
    [builds],
  );
  const tags = useMemo(() => tagCounts(items).slice(0, 30), [items]);
  const byId = useMemo(() => new Map(builds.map((b) => [b.id, b])), [builds]);
  const tag = search.tag?.trim() || null;
  const q = search.q?.trim() || null;
  const results = tag || q ? filterStore(items, { tag: tag ?? undefined, q: q ?? undefined }) : null;

  return (
      <StoreFrame q={q} tag={tag} tags={tags} pending>
        <span role="status" className="stm-sr">
          {t('steam-store-loading', { defaultValue: 'Loading the Store…' })}
        </span>
        {results ? (
          <section className="stm-web-card" aria-labelledby="stm-store-results">
            <h2 id="stm-store-results" className="stm-web-head">
              {tag
                ? t('steam-store-tagged', { defaultValue: 'Tagged: {{tag}}', tag })
                : t('steam-store-results', { defaultValue: 'Results for “{{q}}”', q })}
              <span className="stm-count">{results.length}</span>
            </h2>
            {results.length === 0 ? (
              <p className="stm-web-pad stm-muted">{t('steam-empty', { defaultValue: 'Nothing matches that search.' })}</p>
            ) : (
              <ul className="stm-capsules stm-web-pad">
                {results.map((it) => {
                  const b = byId.get(it.id);
                  if (!b) return null;
                  return (
                    <li key={it.id}>
                      <Link to="/games/$gameId" params={{ gameId: it.id }} className="stm-capsule" {...capsuleTilt}>
                        <TitleArt build={b} width={240} height={360} sizes={CAPSULE_SIZES} />
                        <span className="stm-capsule-name">{b.title}</span>
                        <span className="stm-capsule-sub" aria-hidden>
                          <Skeleton className="inline-block h-[0.8em] w-1/2 align-middle" />
                        </span>
                      </Link>
                    </li>
                  );
                })}
              </ul>
            )}
            <p className="stm-web-pad">
              <Link to="/games/store" className="stm-link">
                {t('steam-store-clear', { defaultValue: 'Back to the Store' })}
              </Link>
            </p>
          </section>
        ) : (
          <>
            <section className="stm-web-card" aria-labelledby="stm-store-featured">
              <h2 id="stm-store-featured" className="stm-web-head">
                {t('steam-store-featured', { defaultValue: 'Featured & Recommended' })}
              </h2>
              <div className="stm-store-hero" aria-hidden>
                <div className="stm-store-hero-art">
                  <div className="stm-art" />
                </div>
                <div className="stm-store-hero-body">
                  <Skeleton className="h-7 w-56 max-w-full" />
                  <Skeleton className="h-3.5 w-full" />
                  <Skeleton className="h-3.5 w-4/5" />
                  <Skeleton className="h-3 w-40" />
                </div>
              </div>
              <CapsulesPending count={4} />
            </section>
            <section className="stm-web-card" aria-labelledby="stm-store-trending">
              <h2 id="stm-store-trending" className="stm-web-head">
                {t('steam-store-trending', { defaultValue: 'New & Trending' })}
              </h2>
              <CapsulesPending count={6} />
            </section>
          </>
        )}
      </StoreFrame>
  );
}
