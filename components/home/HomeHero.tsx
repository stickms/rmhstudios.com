import { useId } from 'react';
import { Link } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { ArrowRight, ArrowUpRight, LayoutGrid, Play } from 'lucide-react';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { OptimizedImage } from '@/components/ui/OptimizedImage';
import { releaseGenre } from '@/components/feed/FeedRelease';
import { useLocaleFormat } from '@/hooks/useLocaleFormat';
import type { FeedItem } from '@/lib/feed-types';
import './home-orbit.css';

/**
 * Home's hero (Orbit, 2026-12-14): the studio's latest release, first thing on the page.
 *
 * Kicker (the accent "New" badge, then the kind and genre in mono), the display headline rising through a mask line by
 * line, the lede, three actions (the release's own primary, a secondary to everything of its kind, a ghost to the feed)
 * and a three-column spec row, then the release's banner. The words come first at every width, so on a phone the
 * headline is read before any picture and the primary action sits high on the first screen, clear of the globe dock.
 *
 * A product's headline is its name and one word in the serif italic accent ("out now", `home-orbit.css` sets Instrument
 * Serif for this one line, Latin only). A post's headline is its title, set without the accent.
 *
 * The whole hero is server-rendered from the streamed first page; the rise is CSS only and is off under Still and
 * reduced motion (home-orbit.css).
 */
export function HomeHero({ item }: { item: FeedItem | null }) {
  const { t } = useTranslation('feed');
  const fmt = useLocaleFormat();
  const id = useId();
  const headingId = `${id}-h`;
  if (!item) return <HomeHeroFallback />;

  const href = item.href ?? '/';
  const external = href.startsWith('http');
  const game = item.type === 'game_announcement';
  const app = item.type === 'app_announcement';
  const product = game || app;
  const genre = releaseGenre(t, item);
  const kind = game
    ? t('home-hero-kind-game', { defaultValue: 'Game' })
    : app
      ? t('home-hero-kind-app', { defaultValue: 'App' })
      : t('home-hero-kind-post', { defaultValue: 'From the blog' });
  const cta = game
    ? t('release-play', { defaultValue: 'Play now' })
    : app
      ? t('release-open', { defaultValue: 'Open' })
      : t('release-read', { defaultValue: 'Read' });
  const banner = item.bannerPath ?? item.imagePath;
  const title = item.title ?? '';
  // A catalog release carries a placeholder date; only a post's date is real, so only a post shows one.
  const dated = !product && item.createdAt ? fmt.date(item.createdAt, { day: 'numeric', month: 'short', year: 'numeric' }) : null;
  const where = external
    ? safeHost(href)
    : product
      ? t('home-hero-where-browser', { defaultValue: 'In your browser' })
      : t('home-hero-where-site', { defaultValue: 'On RMH Studios' });

  return (
    <section className="home-hero" aria-labelledby={headingId} data-slot="home-hero">
      <p className="home-hero__kicker">
        <Badge variant="solid" className="home-badge">
          {t('home-hero-new', { defaultValue: 'New' })}
        </Badge>
        <span className="home-mono">
          {dated ? <time dateTime={item.createdAt}>{dated}</time> : <bdi>{kind}</bdi>}
          <span aria-hidden> · </span>
          <bdi>{genre}</bdi>
        </span>
      </p>
      <h1 id={headingId} className="home-hero__title" data-long={title.length > 36 ? '' : undefined}>
        <span className="home-line">
          <span>
            <bdi>{title}</bdi>
            {product ? <span className="home-hero__comma">,</span> : null}
          </span>
        </span>
        {product ? (
          <>
            {' '}
            <span className="home-line">
              <span>
                <em className="home-serif">{t('home-hero-out-now', { defaultValue: 'out now' })}</em>
              </span>
            </span>
          </>
        ) : null}
      </h1>
      {item.description ? (
        <p className="home-hero__lede" dir="auto">
          {item.description}
        </p>
      ) : null}
      <div className="home-hero__actions">
        <Button asChild variant="primary" className="home-btn">
          {external ? (
            <a href={href} target="_blank" rel="noopener noreferrer">
              {game ? <Play aria-hidden /> : null}
              {cta}
              <ArrowUpRight aria-hidden className="flip" />
              <span className="sr-only">{t('release-new-tab', { defaultValue: '(opens in a new tab)' })}</span>
            </a>
          ) : (
            <Link to={href}>
              {game ? <Play aria-hidden /> : null}
              {cta}
            </Link>
          )}
        </Button>
        <Button asChild variant="default" className="home-btn">
          {product ? (
            <Link to="/games">
              <LayoutGrid aria-hidden />
              {t('home-hero-all-games', { defaultValue: 'All games' })}
            </Link>
          ) : (
            <Link to="/explore" search={{ q: '', tab: 'blog' }}>
              <LayoutGrid aria-hidden />
              {t('home-hero-all-posts', { defaultValue: 'All posts' })}
            </Link>
          )}
        </Button>
        <Button asChild variant="ghost" className="home-btn home-btn--ghost">
          <a href="#home-feed">
            {t('home-hero-to-feed', { defaultValue: 'See the feed' })}
            <ArrowRight aria-hidden className="flip" />
          </a>
        </Button>
      </div>
      <dl className="home-spec">
        <div>
          <dt>{t('home-spec-kind', { defaultValue: 'Kind' })}</dt>
          <dd>{kind}</dd>
        </div>
        <div>
          <dt>{t('home-spec-genre', { defaultValue: 'Genre' })}</dt>
          <dd>
            <bdi>{genre}</bdi>
          </dd>
        </div>
        <div>
          <dt>{t('home-spec-where', { defaultValue: 'Where' })}</dt>
          <dd>
            <bdi>{where}</bdi>
          </dd>
        </div>
      </dl>
      {banner ? (
        <div className="home-hero__art" data-home-spot>
          <span className="home-hero__frame" data-home-tilt>
            <OptimizedImage src={banner} alt="" width={1280} sizes="(max-width: 640px) 100vw, 640px" priority />
          </span>
        </div>
      ) : null}
    </section>
  );
}

function safeHost(href: string): string {
  try {
    return new URL(href).host.replace(/^www\./, '');
  } catch {
    return href;
  }
}

/** No release on the first page (a store with only people's posts): the studio's own line, and the way to its games. */
function HomeHeroFallback() {
  const { t } = useTranslation('feed');
  return (
    <section className="home-hero" aria-labelledby="home-hero-fallback" data-slot="home-hero">
      <h1 id="home-hero-fallback" className="home-hero__title">
        <span className="home-line">
          <span>{t('home-hero-fallback-a', { defaultValue: 'Play, talk and' })}</span>
        </span>{' '}
        <span className="home-line">
          <span>
            <em className="home-serif">{t('home-hero-fallback-b', { defaultValue: 'make things' })}</em>
          </span>
        </span>
      </h1>
      <p className="home-hero__lede">
        {t('home-hero-fallback-lede', {
          defaultValue: 'Games, news, communities and a store from RMH Studios, with the people who use them.',
        })}
      </p>
      <div className="home-hero__actions">
        <Button asChild variant="primary" className="home-btn">
          <Link to="/games">{t('home-hero-all-games', { defaultValue: 'All games' })}</Link>
        </Button>
        <Button asChild variant="ghost" className="home-btn home-btn--ghost">
          <a href="#home-feed">
            {t('home-hero-to-feed', { defaultValue: 'See the feed' })}
            <ArrowRight aria-hidden className="flip" />
          </a>
        </Button>
      </div>
    </section>
  );
}

/** While the first page streams: the hero's frame in still blocks, so the real hero lands in place. */
export function HomeHeroSkeleton() {
  return (
    <div className="home-hero home-hero--skeleton" aria-hidden>
      <span className="home-skel home-skel--kicker" />
      <span className="home-skel home-skel--title" />
      <span className="home-skel home-skel--title home-skel--short" />
      <span className="home-skel home-skel--lede" />
      <span className="home-skel home-skel--actions" />
      <span className="home-skel home-skel--art" />
    </div>
  );
}
