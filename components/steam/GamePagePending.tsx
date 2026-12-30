import { Link, useParams } from '@tanstack/react-router';
import { ArrowLeft, FolderPlus, Play } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import { useSession } from '@/components/Providers';
import { RadialLoader } from '@/components/ui/radial-loader';
import { Skeleton } from '@/components/ui/skeleton';
import { apps, games } from '@/lib/catalog';
import { getCuratedBuild, hueFromString } from '@/lib/builds/curated';
import { isOffSite } from '@/lib/games/library';
import { storeStatus } from '@/lib/games/store';
import { CommunityNav } from './CommunityNav';
import { DownloadButtons } from './DownloadButtons';
import { GameHero, GamePlayBar, PlayLabel } from './GameHero';
import { StoreFrame } from './StoreFrame';
import { StoreNav } from './StoreNav';
import { AboutTitle, PlayBox, StoreTitleTop } from './StoreTitleTop';
import { gameDescription } from './game-descriptions';

/** A title's catalog entry, the way the hub's loader finds it: games first (unlisted ones too), then visible apps. */
export function catalogTitle(id: string | undefined) {
  if (!id) return undefined;
  const game = games.find((g) => g.id === id);
  if (game) return { entry: game, kind: 'game' as const };
  const app = apps.find((a) => a.id === id && !a.hidden);
  return app ? { entry: app, kind: 'app' as const } : undefined;
}

/** A page inside the Steam frame that has no layout of its own to show yet: the pane, with one ring in it. */
export function SteamPanePending() {
  return (
    <div className="grid min-h-[50vh] place-items-center" data-route-pending="">
      <RadialLoader size={28} />
    </div>
  );
}

/** The screen-reader half of a pending page: one polite "Loading…". */
function PendingStatus() {
  const { t } = useTranslation('c-ui');
  return (
    <span role="status" className="sr-only">
      {t('loading', { defaultValue: 'Loading…' })}
    </span>
  );
}

/** A person-shaped row (`.stm-person`: a 32px avatar, a name, a line under it), the row most of the hub's cards draw. */
function PersonRowPending() {
  return (
    <li>
      <div className="stm-person">
        <Skeleton className="size-8 shrink-0 rounded-full" />
        <span className="stm-person-body flex-1 gap-1.5 py-0.5">
          <Skeleton className="h-3 w-32 max-w-full" />
          <Skeleton className="h-2.5 w-48 max-w-full" />
        </span>
      </div>
    </li>
  );
}

/** One of the hub's `.stm-card` sections: its real heading when the heading is static, then person-shaped rows. */
function CardPending({ title, rows = 3 }: { title?: string; rows?: number }) {
  return (
    <section className="stm-card">
      {title ? (
        <h2 className="stm-card-head">{title}</h2>
      ) : (
        <div className="stm-card-head" aria-hidden>
          <Skeleton className="h-3.5 w-32" />
        </div>
      )}
      <ul className="stm-people" aria-hidden>
        {Array.from({ length: rows }, (_, i) => (
          <PersonRowPending key={i} />
        ))}
      </ul>
    </section>
  );
}

/**
 * A title's library page while its hub loader (reviews, guides, the viewer's numbers, friends) is on its way. The hero,
 * the green Play button, the back link, the hub's links and the About card all come from the static catalog, so they
 * are the real thing from the first frame; only the cards that hold the viewer's and the community's data wait, as
 * rows the shape of theirs. The router's generic pending page used to stand in for the whole page: a viewport-tall ring
 * that pushed the client's bottom bar off screen.
 */
export function PendingGamePage({ gameId }: { gameId: string }) {
  const { t } = useTranslation('games-hub');
  const { data: session } = useSession();
  const found = catalogTitle(gameId);
  if (!found) return <SteamPanePending />;
  const { entry, kind } = found;
  const isGame = kind === 'game';
  const offSite = isOffSite(entry.href);
  const downloads = getCuratedBuild(entry.id)?.downloads;
  const away = offSite || !!downloads;
  const signedIn = !!session;
  const timeLabel =
    kind === 'app'
      ? t('steam-time-used', { defaultValue: 'Time used' })
      : t('steam-play-time', { defaultValue: 'Play time' });

  return (
    <article className="stm-hub" aria-busy="true" data-route-pending="">
      <PendingStatus />
      <Link to="/games" className="stm-back stm-back-phone">
        <ArrowLeft aria-hidden />
        {t('steam-back-library', { defaultValue: 'Library' })}
      </Link>

      <GameHero
        title={entry.title}
        image={entry.imagePath ?? null}
        bannerUrl={entry.bannerPath ?? null}
        logoUrl={entry.logoPath ?? null}
        hue={hueFromString(entry.id)}
      />

      <div className="stm-actionbar">
        {downloads ? (
          <DownloadButtons gameId={entry.id} systems={downloads} />
        ) : (
          <a
            className="stm-btn stm-btn-play"
            href={entry.href}
            {...(offSite ? { target: '_blank', rel: 'noopener noreferrer' } : {})}
          >
            <Play aria-hidden />
            <PlayLabel kind={kind} />
          </a>
        )}
        {signedIn ? (
          // The collection menu reads the library's collections; until they are here it is the button, inert.
          <span className="stm-btn" aria-disabled="true">
            <FolderPlus aria-hidden size={16} />
            {t('steam-collections-add', { defaultValue: 'Add to collection' })}
          </span>
        ) : null}
        {away ? null : (
          <dl className="stm-stats">
            {signedIn ? (
              <>
                <div>
                  <dt>{timeLabel}</dt>
                  <dd aria-hidden className="flex h-[1lh] items-center">
                    <Skeleton className="h-3.5 w-16" />
                  </dd>
                </div>
                <div>
                  <dt>{t('steam-last-played', { defaultValue: 'Last played' })}</dt>
                  <dd aria-hidden className="flex h-[1lh] items-center">
                    <Skeleton className="h-3.5 w-20" />
                  </dd>
                </div>
              </>
            ) : (
              <div>
                <dt>{timeLabel}</dt>
                <dd className="stm-stat-note">
                  {t('steam-signin-track', { defaultValue: 'Sign in to track your time and progress.' })}
                </dd>
              </div>
            )}
          </dl>
        )}
      </div>

      <nav className="stm-hubnav" aria-label={t('steam-hub-nav', { defaultValue: 'On this page' })}>
        {away ? null : <a href="#friends">{t('steam-friends-short', { defaultValue: 'Friends' })}</a>}
        {isGame ? <a href="#reviews">{t('reviews', { defaultValue: 'Reviews' })}</a> : null}
        {isGame ? <a href="#guides">{t('guides', { defaultValue: 'Player guides' })}</a> : null}
        <Link to="/games/hub/$gameId" params={{ gameId: entry.id }}>
          {t('steam-hub-heading', { defaultValue: 'Community Hub' })}
        </Link>
        <a href="#community">{t('steam-community', { defaultValue: 'Community' })}</a>
      </nav>

      <div className="stm-hub-cols">
        <div className="stm-hub-main">
          {away ? null : <CardPending rows={4} />}
          {isGame ? (
            <>
              <CardPending title={t('reviews', { defaultValue: 'Reviews' })} rows={3} />
              <CardPending title={t('guides', { defaultValue: 'Player guides' })} rows={2} />
            </>
          ) : null}
        </div>
        <aside className="stm-hub-side">
          <section className="stm-card" aria-labelledby="stm-about-h">
            <h2 id="stm-about-h" className="stm-card-head">
              {t('steam-about', { defaultValue: 'About' })}
            </h2>
            <p className="stm-about">{gameDescription(t, entry.id) ?? entry.description}</p>
            <ul className="stm-tags" aria-label={t('steam-tags', { defaultValue: 'Tags' })}>
              {entry.tags.map((tag) => (
                <li key={tag}>{tag}</li>
              ))}
            </ul>
          </section>
          {away ? null : (
            <CardPending
              title={
                kind === 'app'
                  ? t('steam-friends-use', { defaultValue: 'Friends who use it' })
                  : t('steam-friends-play', { defaultValue: 'Friends who play' })
              }
              rows={2}
            />
          )}
          <CardPending title={t('steam-community', { defaultValue: 'Community' })} rows={3} />
        </aside>
      </div>
    </article>
  );
}

/** `/games/$gameId` pending inside the library (the list beside it stays mounted). */
export function GamePagePending() {
  const { gameId } = useParams({ strict: false }) as { gameId?: string };
  return <PendingGamePage gameId={gameId ?? ''} />;
}

/**
 * A pane page (`SteamPane` without a hero: a guide, its history, a title's updates) while its loader runs: the back
 * link and the page title where they will be (the real title when the catalog knows it), then the body as rows.
 */
export function SteamPaneSkeleton({ backTo, title, rows = 5 }: { backTo: string; title?: string; rows?: number }) {
  const { t } = useTranslation('games-hub');
  return (
    <section className="stm-pane-page" aria-busy="true" data-route-pending="">
      <PendingStatus />
      <Link to={backTo} className="stm-back">
        <ArrowLeft aria-hidden />
        {t('steam-back', { defaultValue: 'Back' })}
      </Link>
      {title ? (
        <h1 className="stm-pane-title">{title}</h1>
      ) : (
        <div className="stm-pane-title flex h-[1lh] items-center" aria-hidden>
          <Skeleton className="h-6 w-72 max-w-full" />
        </div>
      )}
      <div aria-hidden className="flex flex-col">
        {Array.from({ length: rows }, (_, i) => (
          <div key={i} className="flex flex-col gap-2 border-b border-[var(--stm-line)] py-3">
            <Skeleton className="h-3.5 max-w-full" style={{ inlineSize: i % 2 ? '52%' : '38%' }} />
            <Skeleton className="h-3 max-w-full" style={{ inlineSize: i % 2 ? '30%' : '44%' }} />
          </div>
        ))}
      </div>
    </section>
  );
}

/** `/games/$gameId/updates` pending: the title is known from the catalog. */
export function GameUpdatesPending() {
  const { t } = useTranslation('game-updates');
  const { gameId } = useParams({ strict: false }) as { gameId?: string };
  const found = catalogTitle(gameId);
  return (
    <SteamPaneSkeleton
      backTo={`/games/${gameId ?? ''}`}
      title={found ? t('page-title', { defaultValue: '{{game}} updates', game: found.entry.title }) : undefined}
    />
  );
}

/** A guide (or its history) pending: the back link to its game or guide; the guide's own title is not known yet. */
export function GuidePending() {
  const { gameId } = useParams({ strict: false }) as { gameId?: string };
  return <SteamPaneSkeleton backTo={`/games/${gameId ?? ''}`} rows={8} />;
}

export function GuideHistoryPending() {
  const { gameId, guideId } = useParams({ strict: false }) as { gameId?: string; guideId?: string };
  return <SteamPaneSkeleton backTo={`/games/${gameId ?? ''}/guides/${guideId ?? ''}`} rows={6} />;
}

/** Slice It!'s hub pending: its hero and Play bar from the catalog (the same as the page), its library as rows. */
export function SliceItPending() {
  const { t } = useTranslation('games-hub');
  const found = catalogTitle('slice-it');
  if (!found) return <SteamPanePending />;
  const { entry } = found;
  return (
    <article className="stm-hub" aria-busy="true" data-route-pending="">
      <PendingStatus />
      <Link to="/games" className="stm-back">
        <ArrowLeft aria-hidden />
        {t('steam-back', { defaultValue: 'Back' })}
      </Link>
      <GameHero
        title={entry.title}
        image={entry.imagePath ?? null}
        bannerUrl={entry.bannerPath ?? null}
        logoUrl={entry.logoPath ?? null}
        hue={hueFromString(entry.id)}
      />
      <GamePlayBar href={entry.href} kind="game" />
      <div className="stm-pane-page">
        <ul className="stm-people" aria-hidden>
          {Array.from({ length: 6 }, (_, i) => (
            <PersonRowPending key={i} />
          ))}
        </ul>
      </div>
    </article>
  );
}

/**
 * A Store or Community page (`.stm-web`) while its loader runs: its own sub-navigation and its title (each route
 * passes the title it draws, so it lands where it was), then a card of rows. Used where the page's body has no shape
 * worth drawing twice; it replaces the router's viewport-tall ring, which pushed the client's bottom bar off screen.
 */
export function SteamWebPending({
  nav,
  title,
  rows = 5,
}: {
  nav: 'store' | 'community';
  title?: string;
  rows?: number;
}) {
  return (
    <div className="stm-web" aria-busy="true" data-route-pending="">
      {nav === 'store' ? <StoreNav /> : <CommunityNav />}
      <div className="stm-web-single">
        <PendingStatus />
        {title ? (
          <h1 className="stm-web-title">{title}</h1>
        ) : (
          <div className="stm-web-title flex h-[1lh] items-center" aria-hidden>
            <Skeleton className="h-6 w-56 max-w-full" />
          </div>
        )}
        <section className="stm-web-card" aria-hidden>
          <div className="stm-web-head">
            <Skeleton className="h-3.5 w-32" />
          </div>
          <ul className="stm-thread-list">
            {Array.from({ length: rows }, (_, i) => (
              <li key={i}>
                <div className="stm-thread">
                  <Skeleton className="size-8 shrink-0" />
                  <span className="stm-thread-body gap-2 py-0.5">
                    <Skeleton className="h-4 max-w-full" style={{ inlineSize: i % 2 ? '52%' : '38%' }} />
                    <Skeleton className="h-3 max-w-full" style={{ inlineSize: i % 2 ? '30%' : '44%' }} />
                  </span>
                </div>
              </li>
            ))}
          </ul>
        </section>
      </div>
    </div>
  );
}

/** The pending pages of the Store and Community routes, each with the title its page draws. */
export function ShopPending() {
  const { t } = useTranslation('games-hub');
  return <SteamWebPending nav="store" title={t('steam-shop-title', { defaultValue: 'Points shop' })} />;
}
export function MembershipPending() {
  const { t } = useTranslation('games-hub');
  return <SteamWebPending nav="store" title={t('steam-membership-title', { defaultValue: 'Membership' })} />;
}
export function MarketplacePending() {
  const { t } = useTranslation('games-hub');
  return <SteamWebPending nav="store" title={t('steam-marketplace-title', { defaultValue: 'Player marketplace' })} />;
}
export function MarketPending() {
  const { t } = useTranslation('games-hub');
  return <SteamWebPending nav="community" title={t('steam-market', { defaultValue: 'Community Market' })} />;
}
export function InventoryPending() {
  const { t } = useTranslation('games-hub');
  return <SteamWebPending nav="community" title={t('steam-inventory', { defaultValue: 'Inventory' })} />;
}
export function TradesPending() {
  const { t } = useTranslation('games-hub');
  return <SteamWebPending nav="community" title={t('steam-trades', { defaultValue: 'Trade Offers' })} />;
}
/** A page whose title comes from its loader (a thread, a trade, a profile): the title waits with the rest. */
export function CommunityPending() {
  return <SteamWebPending nav="community" />;
}

/** `/games/store/$gameId`: the first screen, the Play box and "About" are catalog data; the pictures and the score wait. */
export function StoreTitlePending() {
  const { t } = useTranslation('games-hub');
  const { gameId } = useParams({ strict: false }) as { gameId?: string };
  const build = gameId ? getCuratedBuild(gameId) : undefined;
  const card = build ? { ...build, logoUrl: build.logoUrl ?? null, players: 0, rating: null } : null;
  return (
    <StoreFrame ownHeading pending>
      <span role="status" className="stm-sr">
        {t('steam-store-loading', { defaultValue: 'Loading the Store…' })}
      </span>
      {build && card ? (
        <article className="stm-title">
          <StoreTitleTop
            card={card}
            status={storeStatus(build.status)}
            agg={null}
            shots={
              <div className="stm-shots" aria-hidden>
                <Skeleton className="stm-shot-main" />
                <div className="stm-shot-strip" />
              </div>
            }
          />
          <div className="stm-title-acts">
            <Link to="/games/$gameId" params={{ gameId: card.id }} className="stm-btn">
              {t('steam-view-library', { defaultValue: 'View in your library' })}
            </Link>
          </div>
          <div className="stm-title-cols">
            <div className="stm-title-main">
              <PlayBox card={card} />
              <AboutTitle card={card} text={build.longDescription || build.description} />
            </div>
          </div>
        </article>
      ) : null}
    </StoreFrame>
  );
}
