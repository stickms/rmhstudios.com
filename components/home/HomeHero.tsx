import { useId } from 'react';
import { Link } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { ArrowUpRight, LayoutGrid, Play } from 'lucide-react';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { releaseGenre } from '@/components/feed/FeedRelease';
import { useLocaleFormat } from '@/hooks/useLocaleFormat';
import type { FeedItem } from '@/lib/feed-types';
import { HomeObject } from './HomeObject';
import './home-orbit.css';

/**
 * Home's hero (Orbit, 2026-12-14, second cut): the studio's latest release as one compact deck, so the feed starts on
 * the first screen of a phone (owner: "I want the feed to be more easily accessible without scrolling").
 *
 * A plate on the card curve. On the inline-start side the words: the kicker (the accent "New" badge, then the kind
 * and genre in mono), the headline rising through a mask line by line, the lede (wide screens only) and two actions
 * (the release's own primary, a secondary to everything of its kind). On the inline-end side the OBJECT: a laptop on
 * a plinth showing the release's banner, in 3D once the page is idle (HomeObject.tsx). Under the whole deck the
 * signature measuring rule.
 *
 * A product's headline is its name and one word in the serif italic accent ("out now", Latin only). A post's headline
 * is its title, set without the accent. Server-rendered from the streamed first page; the rise is CSS only and is off
 * under Still and reduced motion (home-orbit.css).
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
  const banner = item.bannerPath ?? item.imagePath ?? null;
  const title = item.title ?? '';
  // A catalog release carries a placeholder date; only a post's date is real, so only a post shows one.
  const dated = !product && item.createdAt ? fmt.date(item.createdAt, { day: 'numeric', month: 'short', year: 'numeric' }) : null;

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
      <div className="home-hero__words">
        <h1 id={headingId} className="home-hero__title" data-long={title.length > 24 ? '' : undefined}>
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
      </div>
      <HomeObject banner={banner} />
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
      </div>
    </section>
  );
}

/** No release on the first page (a store with only people's posts): the studio's own line, and the way to its games. */
function HomeHeroFallback() {
  const { t } = useTranslation('feed');
  return (
    <section className="home-hero" aria-labelledby="home-hero-fallback" data-slot="home-hero">
      <div className="home-hero__words">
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
      </div>
      <HomeObject banner={null} />
      <div className="home-hero__actions">
        <Button asChild variant="primary" className="home-btn">
          <Link to="/games">{t('home-hero-all-games', { defaultValue: 'All games' })}</Link>
        </Button>
      </div>
    </section>
  );
}

/** While the first page streams: the deck's frame in still blocks, so the real hero lands in place. */
export function HomeHeroSkeleton() {
  return (
    <div className="home-hero home-hero--skeleton" aria-hidden>
      <span className="home-skel home-skel--kicker" />
      <span className="home-hero__words">
        <span className="home-skel home-skel--title" />
        <span className="home-skel home-skel--title home-skel--short" />
      </span>
      <span className="home-object home-skel home-skel--object" />
      <span className="home-hero__actions">
        <span className="home-skel home-skel--actions" />
      </span>
    </div>
  );
}
