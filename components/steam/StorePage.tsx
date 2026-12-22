import { useMemo, useState, type ReactNode } from 'react';
import { Link, useSearch } from '@tanstack/react-router';
import { Check, Star, Users } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import { Skeleton } from '@/components/ui/skeleton';
import { hueFromString, listCuratedBuilds } from '@/lib/builds/curated';
import { filterStore, tagCounts } from '@/lib/games/store';
import { storeCategories } from '@/lib/games/store-categories';
import type { StoreCard, StoreData } from '@/lib/games/store-types';
import { OptimizedImage } from '@/components/ui/OptimizedImage';
import { StoreCarousel } from './StoreCarousel';
import { StoreNav } from './StoreNav';
import { TitleArt } from './TitleArt';
import { CapsuleChip, WideArt, WideCapsule } from './WideCapsule';

/** Drawn widths for the shelves: three or four boxes to the 1200px column, one and a peek on a phone. */
const TALL_SIZES = '(max-width: 767px) 72vw, 390px';
const WIDE_SIZES_3 = '(max-width: 767px) 135vw, 660px';
const WIDE_SIZES_4 = '(max-width: 767px) 135vw, 490px';
const ROW_SIZES = '300px';

/**
 * The Store's chrome: the store bar with its search, and the column under it. None of it waits for the loader, so the
 * pending page draws the same frame and a search never takes the search box away while its results load.
 */
function StoreFrame({ children, pending = false }: { children: ReactNode; pending?: boolean }) {
  const { t } = useTranslation('games-hub');
  return (
    <div
      className="stm-web stm-store"
      aria-busy={pending || undefined}
      data-route-pending={pending ? '' : undefined}
    >
      <StoreNav />
      <main className="stm-col">
        <h1 className="stm-sr">{t('steam-nav-store', { defaultValue: 'Store' })}</h1>
        {children}
      </main>
    </div>
  );
}

/** A shelf: a bold heading, an optional grey "See all" at the end, and what it holds. `panel` boxes it, as Steam does. */
function Shelf({
  id,
  title,
  note,
  all,
  panel = false,
  children,
}: {
  id: string;
  title: string;
  note?: string;
  all?: ReactNode;
  panel?: boolean;
  children: ReactNode;
}) {
  return (
    <section className="stm-shelf" data-panel={panel || undefined} aria-labelledby={id}>
      <div className="stm-shelf-top">
        <div>
          <h2 id={id}>{title}</h2>
          {note ? <p>{note}</p> : null}
        </div>
        {all}
      </div>
      {children}
    </section>
  );
}

function SeeAll({ kind }: { kind: 'game' | 'app' }) {
  const { t } = useTranslation('games-hub');
  return (
    <Link to="/games" search={{ kind }} className="stm-seeall">
      {kind === 'game'
        ? t('steam-see-all-games', { defaultValue: 'See all games' })
        : t('steam-see-all-apps', { defaultValue: 'See all apps' })}
    </Link>
  );
}

/** One row of a store list: the wide art, the name over its tags, then players, rating and "Free" at the end. */
function StoreRow({ card, pending = false }: { card: StoreCard; pending?: boolean }) {
  const { t } = useTranslation('games-hub');
  return (
    <li>
      <Link to="/games/$gameId" params={{ gameId: card.id }} className="stm-srow">
        <WideArt build={card} sizes={ROW_SIZES} />
        <span className="stm-srow-body">
          <span className="stm-srow-name">{card.title}</span>
          <span className="stm-srow-tags">{card.tags.join(', ')}</span>
        </span>
        {pending ? (
          <Skeleton className="stm-srow-stats h-[0.8em] w-16" aria-hidden />
        ) : (
          <span className="stm-srow-stats">
            {card.players > 0 ? (
              <span>
                <Users aria-hidden />
                {t('steam-store-players', { defaultValue: 'Players: {{n}}', n: card.players })}
              </span>
            ) : null}
            {card.rating ? (
              <span>
                <Star aria-hidden />
                <span className="stm-sr">{t('rating', { defaultValue: 'Rating' })}</span>
                {card.rating.average.toFixed(1)} ({card.rating.count})
              </span>
            ) : null}
          </span>
        )}
        <span className="stm-srow-price">{t('steam-free', { defaultValue: 'Free' })}</span>
      </Link>
    </li>
  );
}

/** Search and tag results: Steam's results page, a list of rows with "Narrow by tag" beside it. */
function Results({
  cards,
  tag,
  q,
  tags,
  pending = false,
}: {
  cards: StoreCard[];
  tag: string | null;
  q: string | null;
  tags: StoreData['tags'];
  pending?: boolean;
}) {
  const { t } = useTranslation('games-hub');
  return (
    <div className="stm-results">
      <section aria-labelledby="stm-store-results">
        <div className="stm-shelf-top">
          <div>
            <h2 id="stm-store-results">
              {q
                ? t('steam-store-results', { defaultValue: 'Results for “{{q}}”', q })
                : t('steam-store-tagged', { defaultValue: 'Tagged: {{tag}}', tag })}
            </h2>
            <p>{t('steam-results-count', { defaultValue: 'Titles found: {{n}}', n: cards.length })}</p>
          </div>
          <Link to="/games/store" className="stm-seeall">
            {t('steam-store-clear', { defaultValue: 'Back to the Store' })}
          </Link>
        </div>
        {cards.length === 0 ? (
          <p className="stm-muted">{t('steam-empty', { defaultValue: 'Nothing matches that search.' })}</p>
        ) : (
          <ul className="stm-srows">
            {cards.map((c) => (
              <StoreRow key={c.id} card={c} pending={pending} />
            ))}
          </ul>
        )}
      </section>
      <nav className="stm-narrow" aria-labelledby="stm-narrow-h">
        <h2 id="stm-narrow-h">{t('steam-narrow-tag', { defaultValue: 'Narrow by tag' })}</h2>
        <ul>
          {tags.map((x) => {
            const on = tag?.toLowerCase() === x.tag.toLowerCase();
            return (
              <li key={x.tag}>
                <Link
                  to="/games/store"
                  // The chosen tag links to the same search without it, so choosing it again takes it off.
                  search={{ ...(q ? { q } : {}), ...(on ? {} : { tag: x.tag }) }}
                  aria-current={on ? 'true' : undefined}
                >
                  <span className="stm-tick" aria-hidden>
                    {on ? <Check /> : null}
                  </span>
                  <span>{x.tag}</span>
                  <span className="stm-count">{x.count}</span>
                </Link>
              </li>
            );
          })}
        </ul>
      </nav>
    </div>
  );
}

/** Steam's paired banners between shelves; ours go to the Arcade Pass and the points shop. */
function Promos() {
  const { t } = useTranslation('games-hub');
  return (
    <div className="stm-promos">
      <Link to="/arcade" className="stm-promo" data-tone="arcade">
        <span>
          <span className="stm-promo-over">{t('steam-promo-arcade-over', { defaultValue: 'Three new challenges a day' })}</span>
          <span className="stm-promo-name">{t('steam-promo-arcade', { defaultValue: 'Arcade Pass' })}</span>
        </span>
        <span className="stm-promo-act">{t('steam-promo-arcade-act', { defaultValue: 'See today’s' })}</span>
      </Link>
      <Link to="/games/shop" className="stm-promo" data-tone="points">
        <span>
          <span className="stm-promo-over">{t('steam-promo-points-over', { defaultValue: 'Spend your coins' })}</span>
          <span className="stm-promo-name">{t('steam-promo-points', { defaultValue: 'Points shop' })}</span>
        </span>
        <span className="stm-promo-act">{t('steam-promo-points-act', { defaultValue: 'Open the shop' })}</span>
      </Link>
    </div>
  );
}

/** "Browse by category": a tile per common tag, with art from a title that has it under the tag's own colour. */
function Categories() {
  const { t } = useTranslation('games-hub');
  const { tiles, art } = useMemo(() => {
    const builds = listCuratedBuilds();
    return { tiles: storeCategories(builds), art: new Map(builds.map((b) => [b.id, b])) };
  }, []);
  const label = t('steam-store-categories', { defaultValue: 'Browse by category' });
  return (
    <Shelf id="stm-store-categories" title={label}>
      <StoreCarousel label={label} per={4}>
        {tiles.map((c) => {
          const src = art.get(c.artId)?.bannerUrl ?? art.get(c.artId)?.thumbnailUrl;
          return (
            <Link
              key={c.tag}
              to="/games/store"
              search={{ tag: c.tag }}
              className="stm-cat"
              style={{ '--stm-cat-hue': hueFromString(c.tag.toLowerCase()) } as React.CSSProperties}
            >
              {src ? (
                <OptimizedImage src={src} alt="" width={640} height={213} sizes={WIDE_SIZES_4} suppressHydrationWarning />
              ) : null}
              <span className="stm-cat-name">{c.tag}</span>
            </Link>
          );
        })}
      </StoreCarousel>
    </Shelf>
  );
}

type ListTab = 'trending' | 'top' | 'games' | 'apps';

/** The tabbed list at the foot of the front page. A tab with nothing in it yet is not drawn. */
function StoreLists({ data }: { data: StoreData }) {
  const { t } = useTranslation('games-hub');
  const byTitle = (list: StoreCard[]) => [...list].sort((a, b) => a.title.localeCompare(b.title));
  const tabs = (
    [
      { id: 'trending', label: t('steam-store-trending', { defaultValue: 'New & Trending' }), cards: data.trending },
      { id: 'top', label: t('steam-store-top-rated', { defaultValue: 'Top Rated' }), cards: data.topRated },
      { id: 'games', label: t('steam-all-games', { defaultValue: 'All Games' }), cards: byTitle(data.games) },
      { id: 'apps', label: t('steam-all-apps', { defaultValue: 'All Apps' }), cards: byTitle(data.apps) },
    ] satisfies { id: ListTab; label: string; cards: StoreCard[] }[]
  ).filter((x) => x.cards.length > 0);
  const [picked, setPicked] = useState<ListTab | null>(null);
  const tab = tabs.find((x) => x.id === picked) ?? tabs[0];
  if (!tab) return null;
  return (
    <section className="stm-lists" aria-labelledby="stm-lists-h">
      <h2 id="stm-lists-h" className="stm-sr">
        {t('steam-store-lists', { defaultValue: 'Lists' })}
      </h2>
      <div className="stm-listtabs" role="group" aria-labelledby="stm-lists-h">
        {tabs.map((x) => (
          <button key={x.id} type="button" aria-pressed={x.id === tab.id} onClick={() => setPicked(x.id)}>
            {x.label}
          </button>
        ))}
      </div>
      <ul className="stm-srows">
        {tab.cards.map((c) => (
          <StoreRow key={c.id} card={c} />
        ))}
      </ul>
    </section>
  );
}

/** The Store: discovery for the catalog. Nothing here costs money. */
export function StorePage({ data }: { data: StoreData }) {
  const { t } = useTranslation('games-hub');
  if (data.results) {
    return (
      <StoreFrame>
        <Results cards={data.results} tag={data.tag} q={data.q} tags={data.tags} />
      </StoreFrame>
    );
  }
  const featured = t('steam-store-featured', { defaultValue: 'Featured & Recommended' });
  const games = t('steam-section-games', { defaultValue: 'Games' });
  const apps = t('steam-section-apps', { defaultValue: 'Apps' });
  return (
    <StoreFrame>
      <Shelf id="stm-store-featured" title={featured}>
        <StoreCarousel label={featured} per={3}>
          {data.featured.map((c, i) => (
            <Link key={c.id} to="/games/$gameId" params={{ gameId: c.id }} className="stm-tall">
              <TallArt card={c} first={i === 0} />
              <span className="stm-tall-foot">
                <span className="stm-widecap-name">{c.title}</span>
                <CapsuleChip card={c} />
              </span>
            </Link>
          ))}
        </StoreCarousel>
      </Shelf>

      <Promos />
      <Categories />

      <Shelf
        id="stm-store-games"
        title={games}
        note={t('steam-store-games-note', { defaultValue: 'Play them in your browser. Nothing to install.' })}
        all={<SeeAll kind="game" />}
        panel
      >
        <StoreCarousel label={games} per={3}>
          {data.games.map((c) => (
            <WideCapsule key={c.id} card={c} sizes={WIDE_SIZES_3} />
          ))}
        </StoreCarousel>
      </Shelf>

      <Shelf id="stm-store-apps" title={apps} all={<SeeAll kind="app" />}>
        <StoreCarousel label={apps} per={4}>
          {data.apps.map((c) => (
            <WideCapsule key={c.id} card={c} sizes={WIDE_SIZES_4} />
          ))}
        </StoreCarousel>
      </Shelf>

      <StoreLists data={data} />
    </StoreFrame>
  );
}

/** A featured title's portrait card. The first one is the page's largest picture, so it alone loads at once. */
function TallArt({ card, first }: { card: StoreCard; first: boolean }) {
  if (!card.thumbnailUrl) return <TitleArt build={card} width={390} height={585} />;
  return (
    <OptimizedImage
      src={card.thumbnailUrl}
      alt=""
      width={390}
      height={585}
      sizes={TALL_SIZES}
      priority={first}
      className="stm-art"
      suppressHydrationWarning
    />
  );
}

/**
 * `/games/store` while its loader runs (a search, a tag, the way back from one). The frame is the real one. A search's
 * results are the catalog filtered by the same rules the server uses (`filterStore`), so they draw for real too, with
 * only each title's players and rating waiting; the front page's first shelf is ranked by play, so it waits as covers.
 */
export function StorePending() {
  const { t } = useTranslation('games-hub');
  const search = useSearch({ strict: false }) as { tag?: string; q?: string };
  const builds = useMemo(() => listCuratedBuilds(), []);
  const tag = search.tag?.trim() || null;
  const q = search.q?.trim() || null;
  const results = useMemo(() => {
    if (!tag && !q) return null;
    const byId = new Map(builds.map((b) => [b.id, b]));
    return filterStore(builds, { tag: tag ?? undefined, q: q ?? undefined }).flatMap((it): StoreCard[] => {
      const b = byId.get(it.id);
      return b ? [{ ...b, logoUrl: b.logoUrl ?? null, players: 0, rating: null }] : [];
    });
  }, [builds, tag, q]);

  return (
    <StoreFrame pending>
      <span role="status" className="stm-sr">
        {t('steam-store-loading', { defaultValue: 'Loading the Store…' })}
      </span>
      {results ? (
        <Results cards={results} tag={tag} q={q} tags={tagCounts(builds).slice(0, 30)} pending />
      ) : (
        <>
          <Shelf id="stm-store-featured" title={t('steam-store-featured', { defaultValue: 'Featured & Recommended' })}>
            <div className="stm-car" data-per={3} aria-hidden>
              <ul className="stm-car-track">
                {[0, 1, 2].map((i) => (
                  <li key={i}>
                    <div className="stm-tall">
                      <div className="stm-art" />
                      <span className="stm-tall-foot" />
                    </div>
                  </li>
                ))}
              </ul>
              <div className="stm-car-dots" />
            </div>
          </Shelf>
          <Promos />
          <Categories />
        </>
      )}
    </StoreFrame>
  );
}
