import { useId } from 'react';
import { Link } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { ArrowUpRight, LayoutGrid, Play } from 'lucide-react';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import type { FeedItem } from '@/lib/feed-types';
import { HomeObject } from './HomeObject';
import './home-orbit.css';

/**
 * Home's hero (Orbit, 2026-12-14, second cut): the studio's latest release as one compact deck, so the feed starts on
 * the first screen of a phone (owner: "I want the feed to be more easily accessible without scrolling").
 *
 * A plate on the card curve. On the inline-start side the words: the accent "New" badge alone (no eyebrow
 * text; owner, 2026-12-14), the headline rising through a mask line by
 * line, the lede (wide screens only) and two actions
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
  const id = useId();
  const headingId = `${id}-h`;
  if (!item) return <HomeHeroFallback />;

  const href = item.href ?? '/';
  const external = href.startsWith('http');
  const game = item.type === 'game_announcement';
  const app = item.type === 'app_announcement';
  const product = game || app;
  const cta = game
    ? t('release-play', { defaultValue: 'Play now' })
    : app
      ? t('release-open', { defaultValue: 'Open' })
      : t('release-read', { defaultValue: 'Read' });
  const banner = item.bannerPath ?? item.imagePath ?? null;
  const title = item.title ?? '';

  return (
    <section className="home-hero" aria-labelledby={headingId} data-slot="home-hero">
      <p className="home-hero__kicker">
        <Badge variant="solid" className="home-badge">
          {t('home-hero-new', { defaultValue: 'New' })}
        </Badge>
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
        {/* The studio's own line (owner, 2026-12-14), and the way into everything it has made: Explore. */}
        <h1 id="home-hero-fallback" className="home-hero__title home-hero__title--presents">
          <Link to="/explore" search={{ q: '', tab: 'top' }} className="home-hero__title-link">
            {/* One line in one face (owner, 2026-12-14): it runs out over the laptop rather than break. */}
            <span className="home-line">
              <span>
                {t('home-hero-presents-a', { defaultValue: 'RMH Studios' })}{' '}
                {t('home-hero-presents-b', { defaultValue: 'Presents' })}
              </span>
            </span>
          </Link>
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
