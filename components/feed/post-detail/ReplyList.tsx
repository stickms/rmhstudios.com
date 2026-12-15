import { useId, type ReactNode } from 'react';
import { useTranslation } from 'react-i18next';
import { MessageCircle } from 'lucide-react';
import { SpineItem } from '@/components/ui/spine';
import { useArrival } from '@/components/ui/arrive';
import { CommentItem } from '../CommentItem';
import type { Comment } from '../CommentItem';
import { HiddenRepliesGroup } from '../HiddenReplies';
import { ThreadSummary } from '../ThreadSummary';
import { ReplyListSkeleton } from './PostSkeleton';
import { orderReplies } from '@/lib/feed/conversation-controls';
import type { ReplyThread } from './useReplyThread';

type ReplySessionUser = NonNullable<React.ComponentProps<typeof CommentItem>['sessionUser']>;

interface ReplyListProps {
  postId: string;
  postAuthorId: string | undefined;
  /** The reply the author pinned: it is shown first, with its label. */
  pinnedReplyId?: string | null;
  comments: Comment[];
  loadingComments: boolean;
  /** The post's reply count, when known: how many reply rows to reserve while they load (none means none). */
  expectedCount?: number | null;
  sessionUser: ReplySessionUser | undefined;
  thread: ReplyThread;
}

/**
 * The replies' section on the post page (components/ui/orbit-page.css, post-page.css): the "Replies" head with the
 * count at its inline end, and one card that holds the reply rows. The loading page, the page while the replies load and
 * the loaded page all draw it, so the card is in place from the first frame and only its rows change.
 */
export function RepliesSection({ count, children }: { count?: number | null; children: ReactNode }) {
  const { t } = useTranslation('feed');
  const headingId = useId();
  return (
    <section className="orbit-section" aria-labelledby={headingId}>
      <div className="orbit-section__head">
        <h2 id={headingId} className="orbit-section__title">
          {t('replies-heading', { defaultValue: 'Replies' })}
        </h2>
        {count != null && count > 0 ? (
          <span className="orbit-section__count">
            {t('replies-count', {
              count: Number(count),
              defaultValue_one: '{{n}} reply',
              defaultValue: '{{n}} replies',
              n: count,
            })}
          </span>
        ) : null}
      </div>
      <div className="orbit-rows post-replies">{children}</div>
    </section>
  );
}

/**
 * The replies, as items on the thread's spine: each reply to the post is one item (CommentItem), and everything under a
 * reply hangs on ONE nested spine inside it (P2), so the column keeps one width all the way down. Rendered as a fragment:
 * the caller owns the `Spine` these items hang on. Nothing here enters or staggers (M6).
 */
export function ReplyList({
  postId,
  postAuthorId,
  pinnedReplyId,
  comments,
  loadingComments,
  expectedCount,
  sessionUser,
  thread,
}: ReplyListProps) {
  const { t } = useTranslation('feed');
  const { handleHiddenChange, handleReplyAdded, handleCommentRemoved, handlePinnedChange } = thread;
  // A post that says it has no replies shows "No replies yet" straight away instead of reserving rows for nothing.
  const knownEmpty = expectedCount === 0;
  // Steel M9: the replies replace their skeleton rows. They are items on the caller's spine, so they fade through a
  // `display: contents` group (the spine's only child selector is on a nested spine, not this one).
  const arrival = useArrival(!loadingComments || knownEmpty);
  const arrive = (children: ReactNode) =>
    arrival ? <div className="arrive-group">{children}</div> : <>{children}</>;
  const renderComment = (comment: Comment) => (
    <CommentItem
      key={comment.id}
      comment={comment}
      postId={postId}
      postAuthorId={postAuthorId}
      onHiddenChange={handleHiddenChange}
      pinnedReplyId={pinnedReplyId}
      onPinnedChange={handlePinnedChange}
      sessionUser={sessionUser}
      onReplyAdded={handleReplyAdded}
      onCommentRemoved={handleCommentRemoved}
    />
  );
  // The pinned reply first among the visible ones; hidden replies still go to the disclosure.
  const { visible, hidden } = orderReplies(comments, pinnedReplyId);
  if (loadingComments && !knownEmpty) {
    // As many rows as the post says it has replies, up to about one screen; three when the count is not known yet.
    return (
      <RepliesSection count={expectedCount}>
        <ReplyListSkeleton count={expectedCount == null ? 3 : Math.min(expectedCount, 4)} />
      </RepliesSection>
    );
  }
  // The empty lines sit in a `bdi`: an English fallback on an Arabic page keeps its own punctuation and still aligns to
  // the page's start.
  return (
    <RepliesSection count={expectedCount ?? comments.length}>
      {arrive(
        comments.length === 0 ? (
          <SpineItem dot={false} className="post-replies__empty">
            <span aria-hidden className="post-replies__glyph">
              <MessageCircle />
            </span>
            <div className="min-w-0">
              <p className="t-body font-semibold text-site-text">
                <bdi>{t('no-replies-title', { defaultValue: 'No replies yet' })}</bdi>
              </p>
              <p className="t-body text-site-text-muted">
                <bdi>{t('no-replies-hint', { defaultValue: 'Be the first to reply.' })}</bdi>
              </p>
            </div>
          </SpineItem>
        ) : (
          <>
            <ThreadSummary postId={postId} commentCount={comments.length} />
            {visible.map(renderComment)}
            <HiddenRepliesGroup count={hidden.length}>{hidden.map(renderComment)}</HiddenRepliesGroup>
          </>
        ),
      )}
    </RepliesSection>
  );
}
