import { Link } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { ArrowUpRight, Play } from 'lucide-react';
import { OptimizedImage } from '@/components/ui/OptimizedImage';
import type { FeedItem } from '@/lib/feed-types';
import { feedKickerLabel } from '@/components/feed/kicker-labels';

/**
 * How much of the page a release takes (Meniscus, spec decision 6). The home feed picks it from the release's place
 * among the releases it shows (`releaseDensity`), so a run of them reads as a rhythm, not a wall of the same tile:
 *
 *  - `lead`: the first release, a pool holding its banner (3:1, 2:1 on a phone) inset 8px on the concentric 20px curve,
 *    a squircle icon overlapping the banner's foot, the title at display size, the one-line lede and the ink droplet.
 *  - `compact`: a row, a squircle, the kind, the title and a quiet pill.
 *  - `poster`: words beside the 2:3 cover, for a release that has one.
 */
export type ReleaseDensity = 'lead' | 'compact' | 'poster';

/** The density of the release at `index` among the releases shown so far (0-based). */
export function releaseDensity(item: FeedItem, index: number): ReleaseDensity {
  const art = item.bannerPath ?? item.imagePath;
  if (index === 0 && art) return 'lead';
  // A cover is the catalog's 2:3 poster; a blog post's picture is not one.
  const poster = item.imagePath && (item.type === 'game_announcement' || item.type === 'app_announcement');
  if (index % 3 === 2 && poster) return 'poster';
  return 'compact';
}

/** "GAME_ANNOUNCEMENT" → "Game announcement": the last-resort label when a feed category has no translation. */
export function humanizeKicker(raw: string): string {
  const words = raw.replace(/[_-]+/g, ' ').trim().toLowerCase();
  return words.charAt(0).toUpperCase() + words.slice(1);
}

/**
 * A studio release in the feed (a game, an app, a news or blog post): a pool in the warm hearth tint, so the studio's
 * own voice reads apart from people's posts (figure and ground, Albers), at one of three densities.
 *
 * The whole pool is ONE link, the feed's one-link-per-post contract (feed-nav opens it with `o` and Enter): the banner,
 * the title and the call to action are inside it, and the call to action is that link's visual end, not a second
 * control. Its words are the kind's own ("Play", "Open", "Read").
 */
export function FeedRelease({ item, density }: { item: FeedItem; density: ReleaseDensity }) {
  const { t } = useTranslation('feed');
  const href = item.href ?? '/';
  const external = href.startsWith('http');
  const rawKicker = item.category || item.type;
  const kind = feedKickerLabel(t, rawKicker) ?? humanizeKicker(rawKicker);
  const game = item.type === 'game_announcement';
  const app = item.type === 'app_announcement';
  const cta = game
    ? t('release-play', { defaultValue: 'Play now' })
    : app
      ? t('release-open', { defaultValue: 'Open' })
      : t('release-read', { defaultValue: 'Read' });
  const square = item.imagePath;
  const banner = item.bannerPath ?? item.imagePath;
  const title = <bdi>{item.title}</bdi>;

  const icon = (size: number) =>
    square ? (
      <span className="lq-release__icon" aria-hidden>
        <OptimizedImage src={square} alt="" width={size} sizes={`${size}px`} className="lq-release__icon-img" />
      </span>
    ) : (
      <span className="lq-release__icon lq-release__icon--glyph" aria-hidden>
        {(item.title ?? kind).trim().charAt(0)}
      </span>
    );

  let body: React.ReactNode;
  if (density === 'lead') {
    body = (
      <>
        {banner ? (
          <span className="lq-release__banner">
            <OptimizedImage
              src={banner}
              alt=""
              width={1280}
              sizes="(max-width: 640px) 100vw, 592px"
              className="lq-release__banner-img"
            />
          </span>
        ) : null}
        <span className="lq-release__head">
          {icon(72)}
          <span className="min-w-0">
            <span className="lq-release__kicker">
              {t('release-new-from', { defaultValue: 'New from RMH Studios' })}
            </span>
            <span className="lq-release__title" role="heading" aria-level={2}>
              {title}
            </span>
          </span>
        </span>
        {item.description ? (
          <span className="lq-release__lede" dir="auto">
            {item.description}
          </span>
        ) : null}
        <span className="lq-release__row">
          <span className="lq-release__cta lq-release__cta--ink">
            {game ? <Play aria-hidden /> : null}
            {cta}
          </span>
          <span className="lq-release__meta">{kind}</span>
        </span>
      </>
    );
  } else if (density === 'poster') {
    body = (
      <>
        <span className="lq-release__words">
          <span className="lq-release__kicker">
            {kind} · {t('release-from-studio', { defaultValue: 'from RMH Studios' })}
          </span>
          <span className="lq-release__title" role="heading" aria-level={2}>
            {title}
          </span>
          {item.description ? (
            <span className="lq-release__lede" dir="auto">
              {item.description}
            </span>
          ) : null}
          <span className="lq-release__row">
            <span className="lq-release__cta">
              {cta}
              <ArrowUpRight aria-hidden className="flip" />
            </span>
          </span>
        </span>
        <span className="lq-release__cover">
          <OptimizedImage src={item.imagePath!} alt="" width={264} sizes="132px" className="lq-release__cover-img" />
        </span>
      </>
    );
  } else {
    body = (
      <>
        {icon(64)}
        <span className="lq-release__words">
          <span className="lq-release__kicker">{kind}</span>
          <span className="lq-release__title" role="heading" aria-level={3}>
            {title}
          </span>
          {item.description ? (
            <span className="lq-release__lede" dir="auto">
              {item.description}
            </span>
          ) : null}
        </span>
        <span className="lq-release__cta">{cta}</span>
      </>
    );
  }

  const className = 'lq-release__pool';
  return external ? (
    <a href={href} className={className} target="_blank" rel="noopener noreferrer">
      {body}
    </a>
  ) : (
    <Link to={href} className={className}>
      {body}
    </Link>
  );
}
