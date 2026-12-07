import { useLayoutEffect, type ReactNode } from 'react';
import { useTranslation } from 'react-i18next';
import { ArrowLeft } from 'lucide-react';
import { markRouteArrival, useArrival } from '@/components/ui/arrive';
import { PageFrame } from './PageLayout';
import { cn } from '@/lib/utils';
import { Button } from '@/components/ui/button';
import { Spine, SpineItem } from '@/components/ui/spine';
import { useResolvedUser, useSession } from '@/components/Providers';
import { useFreshUser } from '@/stores/userDisplayStore';
import { Link, useLocation, useNavigate, useParams } from '@tanstack/react-router';
import { RelatedPosts } from './RelatedPosts';
import type { PostRemoval } from './RMHarkOverflowMenu';
import type { FeedItem } from '@/lib/feed-types';
import { AdminModerateButton } from '@/components/moderation/moderation-ui';
import { PostArticle } from './post-detail/PostArticle';
import { PostArticleSkeleton, ReplyListSkeleton } from './post-detail/PostSkeleton';
import type { PostSeed } from './post-detail/PostSkeleton';
import { ReplyComposer } from './post-detail/ReplyComposer';
import { ReplyList } from './post-detail/ReplyList';
import { withResolvedIdentity } from './post-detail/post-detail-state';
import { useFeedSync } from './post-detail/useFeedSync';
import { usePostData } from './post-detail/usePostData';
import { usePostTranslation } from './post-detail/usePostTranslation';
import { useReplyComposer } from './post-detail/useReplyComposer';
import { useReplyThread } from './post-detail/useReplyThread';

interface PostDetailProps {
  postId: string;
  /** The author and the post's rough size, from the route loader: what the page draws while the body loads. */
  seed?: PostSeed | null;
  /**
   * The post left the reader's view from its menu (deleted, its author blocked or muted). The page goes home; a post
   * open over the 3D world closes instead (components/world/WorldPost.tsx).
   */
  onRemove?: (why: PostRemoval, post: FeedItem) => void;
  /** The post's own address, where the router's location is another page's (a post open over the 3D world). */
  pathname?: string;
}

/**
 * The post page's frame: the visually hidden title, the Back word and the one spine everything hangs on. None of it
 * needs the post, so it is the same element from the first frame (the router's pending page, the page while the body
 * loads, the loaded page) and only what hangs on the spine changes.
 */
export function PostPageFrame({
  title,
  className,
  children,
}: {
  title: string;
  className?: string;
  children: ReactNode;
}) {
  const { t } = useTranslation('feed');
  return (
    <div className={cn('post-page', className)} data-slot="site-main-column" data-flyover-surface="thread">
      <h1 className="sr-only">{title}</h1>
      <div className="post-page__back">
        <button type="button" onClick={() => window.history.back()} className="page-heading__back">
          <ArrowLeft aria-hidden />
          <span>{t('back', { defaultValue: 'Back' })}</span>
        </button>
      </div>
      <Spine flyover="thread">
        {children}
      </Spine>
    </div>
  );
}

/**
 * The router's pending page for a post (and QOTD's wait for its thread): the post page's own frame with the post and a
 * few replies reserved, so it is the same shape the page keeps while the body loads and the post lands in place.
 */
export function PostPagePending() {
  const { t } = useTranslation('feed');
  return (
    <PostPageFrame title={t('post-page-title', { defaultValue: 'Post' })}>
      <span role="status" className="sr-only">
        {t('loading-post', { defaultValue: 'Loading post…' })}
      </span>
      <PostArticleSkeleton />
      <PendingReplyComposer />
      <ReplyListSkeleton count={2} />
    </PostPageFrame>
  );
}

const noop = () => undefined;

/**
 * The reply field itself while the page loads: it needs no post, and the loaded page draws it in this same place, so the
 * replies below it no longer start where a composer is about to be. Inert, so nothing typed into it is lost when the page
 * that owns the real one replaces this.
 */
function PendingReplyComposer() {
  const postId = useParams({ strict: false, select: (p) => (p as { postid?: string }).postid ?? '' });
  const pathname = useLocation({ select: (l) => l.pathname });
  const { data: session } = useSession();
  const { resolved: resolvedUser } = useResolvedUser();
  const composer = useReplyComposer(postId, noop, noop, noop);
  return (
    <div inert className="contents">
      <ReplyComposer
        post={null}
        postId={postId}
        sessionUser={session?.user ?? null}
        resolvedUser={resolvedUser}
        composer={composer}
        pathname={pathname}
      />
    </div>
  );
}

/**
 * The post route's `pendingComponent` (loaded lazily by the route: a pending component is not split out of the route
 * module, so a static one would sit in the entry chunk). The post page's shape inside the page frame; the page that
 * replaces it fades in, as after the router's generic pending page (Steel M9).
 */
export function PostRoutePending() {
  useLayoutEffect(() => () => markRouteArrival('site'), []);
  return (
    <PageFrame>
      <PostPagePending />
    </PageFrame>
  );
}

export function PostDetail({ postId, seed, onRemove, pathname: ownPathname }: PostDetailProps) {
  const { t } = useTranslation('feed');
  const navigate = useNavigate();
  const routerPathname = useLocation({ select: (l) => l.pathname });
  // Sign-in from the reply field comes back here.
  const pathname = ownPathname ?? routerPathname;
  const { post, setPost, comments, setComments, loading, loadingComments, notFound } =
    usePostData(postId);
  const { data: session } = useSession();
  const { resolved: resolvedUser } = useResolvedUser();
  const { syncToFeed, bumpFeedComment } = useFeedSync(postId);
  const composer = useReplyComposer(postId, setComments, setPost, bumpFeedComment);
  const translation = usePostTranslation(postId);
  const thread = useReplyThread(setComments, setPost, bumpFeedComment);

  const isAuthor = session?.user?.id === post?.user?.id;
  const freshPostUser = useFreshUser(post?.user ?? seed?.author ?? undefined);
  const freshOriginalUser = useFreshUser(post?.original?.user);
  // Steel M9: on a cold open the post replaces its skeleton and fades in; a warm open (seeded from the feed card) does not.
  const arrival = useArrival(!loading);
  // Flyover (20): the replies arrive as one list, so the thread has nothing more to load once they have.

  if (!loading && (notFound || !post)) {
    return (
      <div
        className={cn(
          'flex flex-col items-center justify-center px-4 pt-4 pb-12 text-center',
          arrival,
        )}
      >
        <p className="text-lg font-medium text-site-text mb-2">
          {t('post-not-found', { defaultValue: 'Post not found' })}
        </p>
        <p className="text-sm text-site-text-muted mb-4">
          {t('post-not-found-detail', { defaultValue: "This post doesn't exist or was deleted." })}
        </p>
        <Link to="/">
          <Button variant="default" size="sm">
            {t('go-home', { defaultValue: 'Go Home' })}
          </Button>
        </Link>
      </div>
    );
  }

  const sessionUserForReplies = session?.user
    ? withResolvedIdentity(session.user, resolvedUser)
    : undefined;

  const authorName = freshPostUser?.name || t('unknown-user', { defaultValue: 'Unknown' });
  const deleted = Boolean(post?.deletedAt);
  const article = (p: NonNullable<typeof post>) => (
    <PostArticle
      post={p}
      postId={postId}
      isAuthor={isAuthor}
      authorName={authorName}
      freshPostUser={freshPostUser}
      freshOriginalUser={freshOriginalUser}
      translation={translation}
      setPost={setPost}
      syncToFeed={syncToFeed}
      onRemove={(why) => (onRemove ? onRemove(why, p) : void navigate({ to: '/' }))}
    />
  );

  // One column, one spine: the post, the reply field, every reply and the related posts hang on the same line. The page
  // title is the author's name, visually hidden: the post below already says who wrote it. While the body loads (a cold
  // URL, and the server render of every shared link) the frame, the reply field and the author are real and only the
  // post's text and the replies are reserved at their size, so nothing moves when they land.
  return (
    <PostPageFrame
      title={
        post || freshPostUser?.name
          ? t('post-by', { defaultValue: 'Post by {{name}}', name: authorName })
          : t('post-page-title', { defaultValue: 'Post' })
      }
    >
      {post ? (
        arrival ? (
          // The group has no box, so the article still hangs on the spine; it carries the fade when the post replaced
          // its skeleton.
          <div className="arrive-group">{article(post)}</div>
        ) : (
          article(post)
        )
      ) : (
        <>
          <span role="status" className="sr-only">
            {t('loading-post', { defaultValue: 'Loading post…' })}
          </span>
          <PostArticleSkeleton seed={seed} />
        </>
      )}

      {post?.deletedAt && (
        <SpineItem dot={false}>
          <p className="t-body text-site-text-muted">
            {post.deletedByAdmin
              ? t('removed-by-site-moderation', { defaultValue: 'This post was removed by site moderation.' })
              : t('deleted-by-user', { defaultValue: 'This RMHark was deleted by the user.' })}
          </p>
          {post.deletedByAdmin && (
            <AdminModerateButton
              entityType="rmhark"
              entityId={postId}
              removed
              className="mt-3"
              onDone={() => window.location.reload()}
            />
          )}
        </SpineItem>
      )}

      {!deleted && (
        <ReplyComposer
          post={post}
          postId={postId}
          sessionUser={session?.user ?? null}
          resolvedUser={resolvedUser}
          composer={composer}
          pathname={pathname}
        />
      )}

      {!deleted && (
        <ReplyList
          postId={postId}
          postAuthorId={post?.user?.id}
          pinnedReplyId={post?.pinnedReplyId}
          comments={comments}
          // The replies wait for the post too: their order (the pinned one first) comes from it.
          loadingComments={loadingComments || !post}
          expectedCount={post?.commentCount}
          sessionUser={sessionUserForReplies}
          thread={thread}
        />
      )}

      {post && !deleted && <RelatedPosts postId={postId} />}
    </PostPageFrame>
  );
}

