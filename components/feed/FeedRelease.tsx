import { useId } from 'react';
import { Link } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import type { TFunction } from 'i18next';
import { ArrowUpRight, Play } from 'lucide-react';
import { OptimizedImage } from '@/components/ui/OptimizedImage';
import { SpineItem } from '@/components/ui/spine';
import type { FeedItem } from '@/lib/feed-types';
import { feedKickerLabel } from '@/components/feed/kicker-labels';

/**
 * How much of the page a release takes (Meniscus, spec decision 6). The home feed picks it from the release's place
 * among the releases it shows (`releaseDensity`); a run of two or more releases in a row is folded into one
 * `ReleaseShelf` instead, so the feed never turns into a wall of the same tile:
 *
 *  - `lead`: the first release, a pool holding its banner (3:1, 2:1 on a phone) inset 8px on the concentric 20px curve,
 *    the squircle icon overlapping the banner's foot, the title at display size, the lede and the call to action.
 *  - `compact`: a row, a squircle, the genre, the title, the lede and a quiet pill.
 *  - `poster`: words beside the 2:3 cover, for a release that has one.
 */
export type ReleaseDensity = 'lead' | 'compact' | 'poster';

/** The density of the release at `index` among the releases shown so far (0-based). */
export function releaseDensity(item: FeedItem, index: number): ReleaseDensity {
  const art = item.bannerPath ?? item.imagePath;
  if (index === 0 && art) return 'lead';
  // A cover is the catalog's 2:3 poster; a blog post's picture is not one.
  const poster = item.imagePath && (item.type === 'game_announcement' || item.type === 'app_announcement');
  if (index % 2 === 1 && poster) return 'poster';
  return 'compact';
}

/** Is this feed item a studio release (anything that is not a person's post)? */
export function isRelease(item: FeedItem): boolean {
  return item.type !== 'rmhark';
}

/** "GAME_ANNOUNCEMENT" → "Game announcement": the last-resort label when a feed category has no translation. */
export function humanizeKicker(raw: string): string {
  const words = raw.replace(/[_-]+/g, ' ').trim().toLowerCase();
  return words.charAt(0).toUpperCase() + words.slice(1);
}

/** Catalog tags that say where or how a game runs, not what it is: never the genre. */
const NOT_GENRE = new Set(['Valve', 'Beta', '3D', 'VR', 'AI-Generated', 'Multiplayer', 'Single-player', 'Daily']);

/**
 * What a release IS, in the catalog's own words: up to two genre tags ("Party · Minigames", "City Builder · Farming"),
 * as the mock's kickers read ("Narrative · from RMH Studios"). A post without genre tags (a blog post, a news item) is
 * named by its kind ("Blog", "News"); a game or app without tags is "Game" or "App". The feed's type names ("Game
 * announcement") are never shown: they are the database's words, not the studio's.
 */
export function releaseGenre(t: TFunction, item: FeedItem): string {
  const product = item.type === 'game_announcement' || item.type === 'app_announcement';
  if (product) {
    const genres = (item.tags ?? []).filter((tag) => !NOT_GENRE.has(tag)).slice(0, 2);
    if (genres.length > 0) return genres.join(' · ');
    return item.type === 'game_announcement'
      ? t('release-kind-game', { ns: 'feed', defaultValue: 'Game' })
      : t('release-kind-app', { ns: 'feed', defaultValue: 'App' });
  }
  const raw = item.category || item.type;
  return feedKickerLabel(t, raw) ?? humanizeKicker(raw);
}

/**
 * The squircle: the catalog's own square icon when it has one. A game or app without one shows its title's first letter,
 * never a crop of its 2:3 poster; an article's picture is a photograph, so it may be cropped square.
 */
function ReleaseIcon({
  item,
  size,
  className = 'lq-release__icon',
}: {
  item: FeedItem;
  size: number;
  className?: string;
}) {
  const product = item.type === 'game_announcement' || item.type === 'app_announcement';
  const src = item.iconPath ?? (product ? undefined : item.imagePath);
  return src ? (
    <span className={className} aria-hidden>
      <OptimizedImage src={src} alt="" width={size} sizes={`${size}px`} />
    </span>
  ) : (
    <span className={`${className} lq-release__icon--glyph`} aria-hidden>
      {(item.title ?? '?').trim().charAt(0)}
    </span>
  );
}

/**
 * The link a release is: one per release (the feed's one-link-per-post contract; feed-nav opens it with `o` and
 * Enter). Named by its title and described by its lede, so a screen reader hears "Hearthworks" and not every span inside
 * run together. An off-site link says it opens a new tab.
 */
function ReleaseLink({
  href,
  className,
  labelledBy,
  describedBy,
  children,
}: {
  href: string;
  className: string;
  labelledBy: string;
  describedBy?: string;
  children: React.ReactNode;
}) {
  const { t } = useTranslation('feed');
  if (href.startsWith('http')) {
    return (
      <a
        href={href}
        className={className}
        target="_blank"
        rel="noopener noreferrer"
        aria-labelledby={labelledBy}
        aria-describedby={describedBy}
      >
        {children}
        <span className="sr-only">{t('release-new-tab', { defaultValue: '(opens in a new tab)' })}</span>
      </a>
    );
  }
  return (
    <Link to={href} className={className} aria-labelledby={labelledBy} aria-describedby={describedBy}>
      {children}
    </Link>
  );
}

/**
 * A studio release in the feed (a game, an app, a news or blog post): a pool in the warm hearth tint, so the studio's
 * own voice reads apart from people's posts (figure and ground, Albers), at one of three densities.
 *
 * The whole pool is ONE link: the banner, the title and the call to action are inside it, and the call to action is that
 * link's visual end, not a second control. Its words are the kind's own ("Play now", "Open", "Read"). Headings are level
 * 3, under the page's h1. The lead's ink "Play now" gives way to a quiet pill while the composer holds text, so the page
 * never shows two ink pills (spec decision 5; feed.css).
 */
export function FeedRelease({ item, density }: { item: FeedItem; density: ReleaseDensity }) {
  const { t } = useTranslation('feed');
  const id = useId();
  const titleId = `${id}-t`;
  const ledeId = `${id}-d`;
  const href = item.href ?? '/';
  const external = href.startsWith('http');
  const genre = releaseGenre(t, item);
  const game = item.type === 'game_announcement';
  const app = item.type === 'app_announcement';
  const cta = game
    ? t('release-play', { defaultValue: 'Play now' })
    : app
      ? t('release-open', { defaultValue: 'Open' })
      : t('release-read', { defaultValue: 'Read' });
  const banner = item.bannerPath ?? item.imagePath;
  const title = (
    <span id={titleId} className="lq-release__title" role="heading" aria-level={3}>
      <bdi>{item.title}</bdi>
    </span>
  );
  const lede = item.description ? (
    <span id={ledeId} className="lq-release__lede" dir="auto">
      {item.description}
    </span>
  ) : null;
  const go = external ? <ArrowUpRight aria-hidden className="flip" /> : null;

  let body: React.ReactNode;
  if (density === 'lead') {
    body = (
      <>
        {banner ? (
          <span className="lq-release__banner">
            <OptimizedImage src={banner} alt="" width={1280} sizes="(max-width: 640px) 100vw, 592px" />
          </span>
        ) : null}
        <span className="lq-release__head">
          <ReleaseIcon item={item} size={72} />
          <span className="min-w-0">
            <span className="lq-release__kicker">
              {t('release-presents', { defaultValue: 'RMH Studios Presents' })} · {genre}
            </span>
            {title}
          </span>
        </span>
        {lede}
        <span className="lq-release__row">
          <span className="lq-release__cta lq-release__cta--ink">
            {game ? <Play aria-hidden /> : null}
            {cta}
            {go}
          </span>
        </span>
      </>
    );
  } else if (density === 'poster') {
    body = (
      <>
        <span className="lq-release__words">
          <span className="lq-release__kicker">
            <span className="lq-release__from">
              {t('release-presents', { defaultValue: 'RMH Studios Presents' })} ·{' '}
            </span>
            {genre}
          </span>
          {title}
          {lede}
          <span className="lq-release__row">
            <span className="lq-release__cta">
              {cta}
              {go}
            </span>
          </span>
        </span>
        <span className="lq-release__cover">
          <OptimizedImage src={item.imagePath!} alt="" width={264} sizes="132px" />
        </span>
      </>
    );
  } else {
    body = (
      <>
        <ReleaseIcon item={item} size={64} />
        <span className="lq-release__words">
          <span className="lq-release__kicker">{genre}</span>
          {title}
          {lede}
        </span>
        <span className="lq-release__cta">
          {cta}
          {go}
        </span>
      </>
    );
  }

  return (
    <ReleaseLink href={href} className="lq-release__pool" labelledBy={titleId} describedBy={lede ? ledeId : undefined}>
      {body}
    </ReleaseLink>
  );
}

/**
 * "RMH Studios Presents": a run of releases folded into one hearth pool holding a sideways row of tiles, the direction's
 * Explore "Releases" pattern. Each tile is its own link (the squircle icon, the title, the genre), so there is still
 * exactly one link per release, and the shelf is one feed article that j / k stop on. The row scrolls sideways with a
 * fade at its inline end, like the trending chips.
 */
export function ReleaseShelf({ items }: { items: readonly FeedItem[] }) {
  const { t } = useTranslation('feed');
  const id = useId();
  return (
    <SpineItem
      as="article"
      dot={false}
      className="lq-release lq-release--shelf"
      aria-labelledby={`${id}-h`}
      data-feed-post={`shelf:${items[0]?.id ?? id}`}
      tabIndex={-1}
    >
      <div className="lq-shelf">
        <h3 id={`${id}-h`} className="lq-shelf__head">
          {t('release-shelf-presents', { defaultValue: 'RMH Studios Presents' })}
          <span className="lq-shelf__count">
            {t('release-shelf-count', {
              count: items.length,
              defaultValue_one: '{{count}} release',
              defaultValue_other: '{{count}} releases',
            })}
          </span>
        </h3>
        <ul className="lq-shelf__list">
          {items.map((item, i) => (
            <li key={item.id}>
              <ReleaseLink
                href={item.href ?? '/'}
                className="lq-shelf__tile"
                labelledBy={`${id}-${i}-t`}
                describedBy={`${id}-${i}-g`}
              >
                <ReleaseIcon item={item} size={128} className="lq-shelf__icon" />
                <span id={`${id}-${i}-t`} className="lq-shelf__title">
                  <bdi>{item.title}</bdi>
                </span>
                <span id={`${id}-${i}-g`} className="lq-shelf__genre">
                  {releaseGenre(t, item)}
                </span>
              </ReleaseLink>
            </li>
          ))}
        </ul>
      </div>
    </SpineItem>
  );
}
