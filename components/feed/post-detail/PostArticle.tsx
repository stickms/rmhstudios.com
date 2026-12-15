import { useMemo, useState } from 'react';
import { textWithoutPreviewedLink } from '@/lib/feed/first-link';
import type { CSSProperties, Dispatch, SetStateAction } from 'react';
import { useTranslation } from 'react-i18next';
import { useLocaleFormat } from '@/hooks/useLocaleFormat';
import { Link } from '@tanstack/react-router';
import { ContextNotesLazy } from '@/components/context-notes/ContextNotesLazy';
import { RunnableEmbed } from '@/components/code-embed/RunnableEmbed';
import { VibeEmbedCardLazy } from '@/components/rmhvibe/VibeEmbedCardLazy';
import { TradeShareCardLazy } from '@/components/feed/TradeShareCardLazy';
import { PostPlusBadges } from '@/components/posts-plus/PostPlusBadges';
import type { FeedItem, FeedItemUser } from '@/lib/feed-types';
import { postMediaVTName } from '@/lib/view-transition';
import { RMHarkOverflowMenu } from '../RMHarkOverflowMenu';
import { RMHarkActions } from '../RMHarkActions';
import { RMHarkContent } from '../RMHarkContent';
import { PollDisplay } from '../PollDisplay';
import { TakeMeterLazy } from '../TakeMeterLazy';
import { GifEmbed } from '../GifEmbed';
import { PostImageGrid } from '../PostImageGrid';
import { SensitiveMedia } from '../SensitiveMedia';
import { LinkPreview } from '../LinkPreview';
import { UserAvatar } from '../UserAvatar';
import { EditHistoryButton } from '../EditHistory';
import { SpineItem } from '@/components/ui/spine';
import { REPLY_INPUT_ID } from './reply-input-id';
import { formatFullDate, postLinkPreviewUrl } from './post-detail-state';
import type { PostTranslation } from './usePostTranslation';
import { ARRIVE } from '@/components/ui/arrive';
import { ContentWarningCover } from '@/components/feed/ContentWarningCover';
import { cn } from '@/lib/utils';

import { Handle } from '@/components/ui/handle';
interface PostArticleProps {
  post: FeedItem;
  postId: string;
  isAuthor: boolean;
  authorName: string;
  freshPostUser: FeedItemUser | undefined;
  freshOriginalUser: FeedItemUser | undefined;
  translation: PostTranslation;
  setPost: Dispatch<SetStateAction<FeedItem | null>>;
  syncToFeed: (updates: Partial<FeedItem>) => void;
  onRemove: () => void;
}

/**
 * The opened post, the page's largest card (Orbit, post-detail/post-page.css): author, the text at 21px, its picture,
 * then the card's footer under one hairline with the full time and the action icons. The reply field, the replies and
 * the related posts follow as cards of the same family.
 */
export function PostArticle({
  post,
  postId,
  isAuthor,
  authorName,
  freshPostUser,
  freshOriginalUser,
  translation,
  setPost,
  syncToFeed,
  onRemove,
}: PostArticleProps) {
  const { t } = useTranslation('feed');
  const { locale } = useLocaleFormat();
  const linkPreviewUrl = useMemo(() => postLinkPreviewUrl(post), [post]);
  // A lone trailing link is drawn as the card instead; a card that cannot load puts it back.
  const [previewFailed, setPreviewFailed] = useState(false);
  const bodyText = previewFailed
    ? (post.content ?? '')
    : textWithoutPreviewedLink(post.content ?? '', linkPreviewUrl);
  const { translatedText, showTranslated, translating, handleTranslate } = translation;

  // The author's bought cosmetics, as the feed row draws them: a name colour (solid or a gradient) and post flair as the
  // edge laid over the spine along this post.
  const cosmetics = freshPostUser?.cosmetics ?? post.user?.cosmetics;
  const nameColor = cosmetics?.nameColor;
  const nameStyle: CSSProperties | undefined = nameColor?.gradient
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

  return (
    <SpineItem as="article" className="lq-focal">
      {postFlair ? <span aria-hidden className="post-flair" style={{ background: postFlair }} /> : null}
      {/* Author, with the menu word at the inline end (shared with the feed row so features match) */}
      <div className="flex items-center gap-3">
        <UserAvatar user={freshPostUser} size="lg" />
        <div className="min-w-0 flex-1">
          <Link
            to={`/u/${freshPostUser?.handle || freshPostUser?.id}` as string}
            className="hover:underline"
          >
            <span
              className={cn('t-body block truncate font-semibold', !nameStyle && 'text-site-text')}
              style={nameStyle}
            >
              {authorName}
            </span>
          </Link>
          {freshPostUser?.handle && <p className="t-meta truncate"><Handle handle={freshPostUser.handle} /></p>}
        </div>
        {!post.deletedAt && (
          <RMHarkOverflowMenu
            className="shrink-0"
            item={post}
            isAuthor={isAuthor}
            onUpdate={(updates) => {
              setPost((prev) => (prev ? { ...prev, ...updates } : prev));
              syncToFeed(updates);
            }}
            onRemove={onRemove}
            translate={{
              translating,
              hasTranslation: translatedText !== null,
              showing: showTranslated,
              onToggle: handleTranslate,
            }}
          />
        )}
      </div>

      {/* A post with a content warning reason is covered whole (text, poll, media) until shown */}
      <ContentWarningCover
        post={{ isSensitive: post.isSensitive, contentWarning: post.contentWarning, userId: post.user?.id }}
      >
      {/* The text, at 19px */}
      {bodyText && (
        <RMHarkContent
          text={bodyText}
          className="post-page__text mt-4 break-words whitespace-pre-wrap text-site-text"
        />
      )}

      {/* Translation (toggled from the menu): set off by a rule, not a box */}
      {showTranslated && translatedText && (
        <p
          className={cn(
            't-body mt-3 border-s-2 border-site-border ps-3 break-words whitespace-pre-wrap',
            ARRIVE,
          )}
        >
          {translatedText}
        </p>
      )}

      {/* Poll */}
      {post.poll && (
        <div className="mt-3">
          <PollDisplay
            poll={post.poll}
            postId={postId}
            onUpdate={(updatedPoll) =>
              setPost((prev) => (prev ? { ...prev, poll: updatedPoll } : prev))
            }
          />
        </div>
      )}

      {/* Take meter (X6): only on posts the author marked as a take */}
      {post.isTake && !post.locked && (
        <div className="mt-3">
          <TakeMeterLazy postId={postId} />
        </div>
      )}

      {post.hasEmbed && !post.locked && <RunnableEmbed postId={postId} />}
      {post.hasVibe && !post.locked && <VibeEmbedCardLazy key={postId} postId={postId} />}
      {post.hasTrade && <TradeShareCardLazy postId={postId} />}

      {/* Context notes (X3): a button until opened; open straight away when a note is visible */}
      {!post.locked && (
        <div className="lq-focal__notes mt-3">
          <ContextNotesLazy postId={postId} hasNote={post.hasNote} />
        </div>
      )}

      {/* Series part (X5) and auto-delete (X8) badges */}
      {!post.locked && (
        <PostPlusBadges
          postId={postId}
          seriesId={post.seriesId}
          expiresAt={post.expiresAt}
          className="mt-3"
        />
      )}

      {/* Image / GIF: hidden behind a content warning when marked sensitive. */}
      {(post.gifUrl || (post.imageUrls && post.imageUrls.length > 0)) && (
        <SensitiveMedia sensitive={post.isSensitive} className="mt-4">
          {post.gifUrl && <GifEmbed url={post.gifUrl} gifAlt={post.gifAlt ?? null} className="mb-1" />}
          {post.imageUrls && post.imageUrls.length > 0 && (
            <PostImageGrid
              urls={post.imageUrls}
              alts={post.imageAlts}
              heroName={postMediaVTName(postId)}
              // This is the single-post page, so the post's first image is the largest element on it and therefore the
              // LCP candidate. No `<link rel=preload>` to pair with: the post body is fetched on the client, so the
              // URL does not exist at head() time.
              priority
            />
          )}
        </SensitiveMedia>
      )}

      {/* Link preview: only when no poll, gif, or image */}
      {linkPreviewUrl && (
        <LinkPreview url={linkPreviewUrl} className="mt-4" onUnavailable={() => setPreviewFailed(true)} />
      )}
      </ContentWarningCover>

      {/* Quoted original: set off by a rule, not a box */}
      {post.original && (
        <div className="mt-3 border-s-2 border-site-border ps-3">
          <div className="t-body mb-1 flex items-center gap-2">
            {freshOriginalUser ? (
              <Link
                to={`/u/${freshOriginalUser.handle || freshOriginalUser.id}` as string}
                className="flex min-w-0 items-center gap-2 hover:underline"
              >
                <span className="truncate font-semibold text-site-text">
                  {freshOriginalUser.name || t('unknown-user', { defaultValue: 'Unknown' })}
                </span>
                {freshOriginalUser.handle && (
                  <span className="t-meta truncate"><Handle handle={freshOriginalUser.handle} /></span>
                )}
              </Link>
            ) : (
              <span className="truncate font-semibold text-site-text">
                {t('unknown-user', { defaultValue: 'Unknown' })}
              </span>
            )}
          </div>
          <RMHarkContent
            text={post.original.content ?? ''}
            className="t-body break-words whitespace-pre-wrap text-site-text"
          />
        </div>
      )}

      {/* The full time and the counts, the card's footer under one hairline. "Reply" takes you to the field below
          instead of reloading this page. */}
      <div className="lq-focal__strip">
        <p className="t-meta">
          {formatFullDate(post.createdAt, locale)}
          {post.edited && !post.deletedAt ? <EditHistoryButton postId={postId} /> : null}
        </p>
        {!post.deletedAt && (
          <RMHarkActions
            item={post}
            onReply={() => document.getElementById(REPLY_INPUT_ID)?.focus()}
            onUpdate={(_, updates) => {
              setPost((prev) => (prev ? { ...prev, ...updates } : prev));
              syncToFeed(updates);
            }}
          />
        )}
      </div>
    </SpineItem>
  );
}
