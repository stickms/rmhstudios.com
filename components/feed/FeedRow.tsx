import { Suspense, lazy, memo, useEffect, useId, useRef, useState } from 'react';
import { getI18n, useTranslation } from 'react-i18next';
import { Link, useNavigate } from '@tanstack/react-router';
import { BadgeCheck } from 'lucide-react';
import { UserAvatar } from '@/components/ui/UserAvatar';
import { RelativeTime } from '@/components/ui/RelativeTime';
import { SpineItem } from '@/components/ui/spine';
import { BadgeMark } from '@/components/shop/art/BadgeMark';
import { RMHarkActions } from '@/components/feed/RMHarkActions';
import { PostMenuTrigger } from '@/components/feed/PostMenuTrigger';
import { AutomatedBadge } from '@/components/feed/AutomatedBadge';
import { FeedMedia } from '@/components/feed/FeedMedia';
import { TakeMeterLazy } from '@/components/feed/TakeMeterLazy';
import { PostPlusBadges } from '@/components/posts-plus/PostPlusBadgesLazy';
import { cn, relativeTimeShort } from '@/lib/utils';
import type { FeedItem } from '@/lib/feed-types';
import { useLocaleStore } from '@/stores/localeStore';
import { ARRIVE, ArrivalSuspense } from '@/components/ui/arrive';
import { CoveredLine } from '@/components/feed/CoveredLine';
import { useAppliedContentWarning } from '@/components/feed/use-show-content-warnings';
import { FeedRelease, type ReleaseDensity } from '@/components/feed/FeedRelease';
import { usePostAction } from '@/components/feed/feed-nav';
import { postLinkPreviewUrl, textWithoutPreviewedLink } from '@/lib/feed/first-link';
import { LinkPreviewSkeleton } from '@/components/feed/LinkPreviewSkeleton';
import { preloadable } from '@/components/ui/preloadable';
import { whenIdle } from '@/lib/shared/platform';
import { shouldSpeculate } from '@/lib/network-quality';

/**
 * The post menu's rows and dialogs: never with the feed's first paint. The chunk is fetched once the page is idle, and
 * sooner if the reader reaches for a row's three dots (pointer over, focus, press), so a press opens the menu on the
 * next frame instead of starting a download.
 */
// Its mute rows read three namespaces of their own; fetched with the chunk, so the rows do not render their English
// fallback and then re-render in the reader's language a moment after the menu opens.
const FEED_ROW_MENU_NAMESPACES = ['conversation-controls', 'repost-mutes', 'timed-mutes'];
const loadFeedRowMenu = () => {
  void getI18n()?.loadNamespaces(FEED_ROW_MENU_NAMESPACES);
  return import('@/components/feed/FeedRowMenu');
};
// The link card loads with the first row that has a link, not with the feed.
const LinkPreview = lazy(() =>
  import('@/components/feed/LinkPreview').then((m) => ({ default: m.LinkPreview })),
);
// `preloadable`, not `lazy`: once the chunk is in, the menu renders on the press. A plain `lazy()` suspends on its first
// render anyway, and React holds a revealed boundary back for 300 ms (components/ui/preloadable.tsx).
const FeedRowMenu = preloadable(loadFeedRowMenu);
let feedRowMenuWarm = false;
/**
 * Fetches the menu's chunk once the first row is on screen and the page has gone idle, unless the visitor asked for less
 * data or the connection is slow (then the approach and the press still fetch it).
 */
function warmFeedRowMenu() {
  if (feedRowMenuWarm || !shouldSpeculate()) return;
  feedRowMenuWarm = true;
  whenIdle(() => void FeedRowMenu.preload());
}

const TAG_OR_MENTION = /([@#][A-Za-z0-9_]+)/;

/**
 * The body text with its #tags and @mentions as links (the accent goes on tags, spec decision 13), each in a `<bdi>`.
 * They sit above the row's stretch link (feed.css), so a press on a tag opens the tag and a press anywhere else opens
 * the post. Web addresses stay text: the first one is the link card under the post.
 */
function linkifyTags(text: string): React.ReactNode {
  const parts = text.split(TAG_OR_MENTION);
  if (parts.length === 1) return text;
  return parts.map((part, i) => {
    if (i % 2 === 0) return part;
    const name = part.slice(1);
    return part.startsWith('#') ? (
      <Link key={i} to={`/tag/${name}` as string} className="lq-post__tag">
        <bdi>{part}</bdi>
      </Link>
    ) : (
      <Link key={i} to="/u/$userid" params={{ userid: name }} className="lq-post__tag">
        <bdi>{part}</bdi>
      </Link>
    );
  });
}

function hrefFor(item: FeedItem): string {
  if (item.href) return item.href;
  if (item.type === 'rmhark' && item.user) {
    return `/u/${item.user.handle || item.user.id}/post/${item.actualId || item.id}`;
  }
  return '/';
}

/**
 * A `FeedItem` as one post in the home feed (Meniscus, spec decision 7): a 40px avatar in the inline-start column, the
 * byline (the name at 600, the handle and time muted, one line), the text at 17/28 set in its own direction
 * (`dir="auto"`, `unicode-bidi: plaintext`) and capped at 34em, the picture on the 20px curve, and the action row. No
 * box: posts are separated by one hairline that starts at the text column.
 *
 * A post is ONE stretch link to the thread laid over the avatar, author, text and media (`lq-post__hit`), named by the
 * byline and the text so a screen reader hears "Ines Carvalho @ines 1h Walked up…" and not the avatar's initials. The
 * #tags and @mentions in the text are links of their own raised above it, and the action row is beside it, never
 * inside it (an anchor cannot hold buttons). The three dots at the top end open the post's menu (owner, 2026-11-13): the same
 * menu the post card and the post page have, in a chunk of its own (`FeedRowMenu`) so the feed does not pay for it. A
 * studio release (a game, an app, an article) is a warm pool instead, at the density the feed gives it (`FeedRelease`).
 *
 * **This is deliberately not `components/feed/RMHarkCard`.** They render the same `FeedItem`, but the card owns a heavier
 * interactive post (reactions, view tracking, the profile hover card) for the pages that show one post at full size; the home
 * feed keeps this compact row and shares the action words with it. What they must not do is disagree about the same
 * post: the shared pieces are shared for real (`relativeTimeShort`, `RelativeTime`, `UserAvatar`, `RMHarkActions`).
 */
export const FeedRow = memo(function FeedRow({
  item,
  density = 'compact',
  first = false,
}: {
  item: FeedItem;
  /** The feed's first row: its picture is above the fold and loads eagerly (FeedMedia `priority`). */
  first?: boolean;
  /** A studio release's size (FeedRelease): the home feed picks it from the release's place in the feed. */
  density?: ReleaseDensity;
}) {
  const { t } = useTranslation('feed');
  const contentRef = useRef<HTMLElement | null>(null);
  const [clamped, setClamped] = useState(false);
  const isRmhark = item.type === 'rmhark';
  const warning = useAppliedContentWarning({
    isSensitive: item.isSensitive,
    contentWarning: item.contentWarning,
    userId: item.user?.id,
  });
  const covered = isRmhark && warning.coverText;
  // The first link of a post with no media of its own unfurls under it (lib/feed/first-link.ts).
  const linkPreviewUrl = isRmhark && !covered && !item.locked ? postLinkPreviewUrl(item) : null;
  // The card carries a lone trailing link, so the row's text drops it; a card that cannot load puts it back.
  const [previewFailed, setPreviewFailed] = useState(false);
  const bodyText = previewFailed
    ? (item.content ?? '')
    : textWithoutPreviewedLink(item.content ?? '', linkPreviewUrl && !item.pending ? linkPreviewUrl : null);
  const href = hrefFor(item);
  const rowId = useId();
  const nameId = `${rowId}-n`;
  const metaId = `${rowId}-m`;
  const textId = `${rowId}-b`;
  const external = href.startsWith('http');
  // An optimistic post has a temporary id: there is nothing to open and nothing to like until the server answers.
  const pending = Boolean(item.pending);
  // `o` and Enter on the focused row (feed-nav.tsx): the row's one link.
  const navigate = useNavigate();
  const openRow = () => {
    if (external) window.open(href, '_blank', 'noopener,noreferrer');
    else navigate({ to: href } as never);
  };
  usePostAction(item.id, 'open', openRow, !pending);
  const menuAnchor = useRef<HTMLButtonElement | null>(null);
  const [menuOpen, setMenuOpen] = useState(false);
  const [menuMounted, setMenuMounted] = useState(false);
  const locale = useLocaleStore((s) => s.locale);
  const [made, setTranslation] = useState<{ text: string; locale: string } | null>(null);
  // A translation is into the site's language: after a change of language it is no longer shown.
  const translation = made && made.locale === locale ? made.text : null;
  const hasMenu = isRmhark && !pending && !item.deletedAt;
  useEffect(() => {
    if (hasMenu) warmFeedRowMenu();
  }, [hasMenu]);

  // The body hard-clamps at five lines, so a long post would end mid-word with nothing to say more existed. Measured
  // once the text is laid out, so short posts get no cue. It is a span, not a link: the body is already one.
  useEffect(() => {
    const el = contentRef.current;
    if (el) setClamped(el.scrollHeight - el.clientHeight > 1);
  }, [item.content]);

  const displayName =
    item.user?.name || item.user?.handle || t('someone', { defaultValue: 'Someone' });
  // The author's bought cosmetics: a name colour, a badge after the name, post flair as the edge on the spine.
  const cosmetics = item.user?.cosmetics;
  const nameColor = cosmetics?.nameColor;
  const nameStyle = nameColor?.gradient
    ? {
        backgroundImage: nameColor.gradient,
        WebkitBackgroundClip: 'text',
        backgroundClip: 'text',
        color: 'transparent',
      }
    : nameColor?.color
      ? { color: nameColor.color }
      : undefined;
  const postFlair = cosmetics?.postFlair?.gradient ?? cosmetics?.postFlair?.color ?? null;

  // The stretch link's name: who, when, and what they said (the text is clamped visually, not for a screen reader).
  const linkName = [nameId, metaId, bodyText && !covered ? textId : null].filter(Boolean).join(' ');

  const body = isRmhark ? (
    <>
      <span className="lq-post__ava" aria-hidden>
        <UserAvatar
          src={item.user?.image ?? undefined}
          alt=""
          size={40}
          fallback="initials"
          fallbackName={item.user?.name || item.user?.handle || undefined}
        />
      </span>
      <div className="lq-post__main">
        <span className="lq-post__by">
          <bdi id={nameId} className="lq-post__name" style={nameStyle} data-slot="author-name">
            {displayName}
          </bdi>
          <BadgeMark
            badge={cosmetics?.badge}
            size={16}
            title={t('equipped-badge', { defaultValue: 'Equipped badge' })}
            className="shrink-0"
          />
          {item.user?.isVerified ? (
            <>
              <BadgeCheck className="size-3.5 shrink-0" aria-hidden />
              <span className="sr-only">{t('verified', { defaultValue: 'Verified' })}</span>
            </>
          ) : null}
          {item.user?.isBot ? <AutomatedBadge /> : null}
          <span id={metaId} className="lq-post__meta">
            {item.user?.handle ? <bdi>{`@${item.user.handle}`}</bdi> : ''}
            {item.createdAt ? (
              <>
                {item.user?.handle ? ' · ' : ''}
                <RelativeTime date={item.createdAt} format={relativeTimeShort} />
              </>
            ) : null}
          </span>
        </span>
        {covered ? (
          // A content warning reason stands in for the text and media (sprint 06 #16). The row is one link, so there is
          // no button here: the post page has the reveal.
          <CoveredLine reason={warning.reason} className="lq-post__body break-words" />
        ) : bodyText ? (
          <p
            id={textId}
            ref={contentRef as React.Ref<HTMLParagraphElement>}
            dir="auto"
            className="lq-post__body line-clamp-5 break-words whitespace-pre-wrap"
          >
            {linkifyTags(bodyText)}
          </p>
        ) : null}
        {clamped && !covered ? (
          <span className="lq-post__more-text">{t('read-more', { defaultValue: 'Read more' })}</span>
        ) : null}
        {translation && !covered ? (
          <span
            dir="auto"
            className={cn('lq-post__body lq-post__translation break-words whitespace-pre-wrap', ARRIVE)}
          >
            {translation}
          </span>
        ) : null}
        {pending ? (
          <span className="lq-post__meta mt-2 block">{t('posting', { defaultValue: 'Posting…' })}</span>
        ) : covered ? null : (
          <FeedMedia
            imageUrls={item.imageUrls}
            imageAlts={item.imageAlts}
            gifUrl={item.gifUrl}
            gifAlt={item.gifAlt}
            sensitive={item.isSensitive}
            priority={first}
          />
        )}
      </div>
    </>
  ) : null;

  // The take meter's buttons can't sit inside the link, so like the action row it is the link's sibling.
  const take =
    isRmhark && item.isTake && !item.locked && !pending ? (
      <TakeMeterLazy postId={item.actualId ?? item.id} />
    ) : null;

  return (
    <SpineItem
      as="article"
      className={cn(isRmhark ? 'lq-post' : `lq-release lq-release--${density}`, pending && 'opacity-60')}
      aria-busy={pending || undefined}
      // The current post of the feed keys (j / k): a real focus target. Enter on the row itself opens it.
      data-feed-post={item.id}
      tabIndex={-1}
      onKeyDown={(e) => {
        if (e.key === 'Enter' && e.target === e.currentTarget && !pending) {
          e.preventDefault();
          openRow();
        }
      }}
    >
      {postFlair ? <span aria-hidden className="post-flair" style={{ background: postFlair }} /> : null}
      {!isRmhark ? (
        <FeedRelease item={item} density={density} first={first} />
      ) : (
        <div className="lq-post__link">
          {pending ? null : external ? (
            // The stretch link is empty by design: aria-labelledby names it from the byline and the text.
            // eslint-disable-next-line jsx-a11y/anchor-has-content
            <a
              href={href}
              className="lq-post__hit"
              target="_blank"
              rel="noopener noreferrer"
              aria-labelledby={linkName}
            />
          ) : (
            <Link to={href} className="lq-post__hit" aria-labelledby={linkName} />
          )}
          {body}
        </div>
      )}
      {hasMenu ? (
        <div className="feed-row__menu">
          <PostMenuTrigger
            ref={menuAnchor}
            label={t('post-actions', { defaultValue: 'Post actions' })}
            open={menuOpen}
            // Warm the chunk on approach (a touch has no hover, so the press itself counts), in case idle has not.
            onPointerEnter={() => void FeedRowMenu.preload()}
            onPointerDown={() => void FeedRowMenu.preload()}
            onFocus={() => void FeedRowMenu.preload()}
            onClick={() => {
              const toggle = () => {
                setMenuMounted(true);
                setMenuOpen((open) => !open);
              };
              // Pressed before the chunk arrived: open when it does. Mounting the lazy menu now would put it behind
              // React's 300 ms reveal throttle on top of the download.
              if (FeedRowMenu.isLoaded()) toggle();
              else void FeedRowMenu.preload().then(toggle, toggle);
            }}
          />
          {menuMounted ? (
            <Suspense fallback={null}>
              <FeedRowMenu
                item={item}
                open={menuOpen}
                onClose={() => setMenuOpen(false)}
                anchorRef={menuAnchor}
                onTranslation={setTranslation}
              />
            </Suspense>
          ) : null}
        </div>
      ) : null}
      {isRmhark ? (
        // Everything after the link hangs on the text column (avatar 40 + 14), as the mock's post does.
        <div className="lq-post__tail">
          {/* The link card is the row link's sibling: an anchor cannot sit inside another. */}
          {linkPreviewUrl && !pending ? (
            <ArrivalSuspense fallback={<LinkPreviewSkeleton className="mt-4" />}>
              <LinkPreview url={linkPreviewUrl} className="mt-4" onUnavailable={() => setPreviewFailed(true)} />
            </ArrivalSuspense>
          ) : null}
          {take}
          {!item.locked && !pending && (
            <PostPlusBadges
              postId={item.actualId ?? item.id}
              seriesId={item.seriesId}
              expiresAt={item.expiresAt}
            />
          )}
          {!pending ? <RMHarkActions item={item} /> : null}
        </div>
      ) : null}
    </SpineItem>
  );
});
