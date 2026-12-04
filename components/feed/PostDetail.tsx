import { useTranslation } from 'react-i18next';
import { ArrowLeft } from 'lucide-react';
import { Spinner } from '@/components/ui/spinner';
import { useArrival } from '@/components/ui/arrive';
import { useFlyoverEnd } from '@/components/flyover/useFlyoverEnd';
import { cn } from '@/lib/utils';
import { Button } from '@/components/ui/button';
import { Spine, SpineItem } from '@/components/ui/spine';
import { useResolvedUser, useSession } from '@/components/Providers';
import { useFreshUser } from '@/stores/userDisplayStore';
import { Link, useLocation, useNavigate } from '@tanstack/react-router';
import { RelatedPosts } from './RelatedPosts';
import { AdminModerateButton } from '@/components/moderation/moderation-ui';
import { PostArticle } from './post-detail/PostArticle';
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
}

export function PostDetail({ postId }: PostDetailProps) {
  const { t } = useTranslation('feed');
  const navigate = useNavigate();
  const pathname = useLocation({ select: (l) => l.pathname });
  const { post, setPost, comments, setComments, loading, loadingComments, notFound } =
    usePostData(postId);
  const { data: session } = useSession();
  const { resolved: resolvedUser } = useResolvedUser();
  const { syncToFeed, bumpFeedComment } = useFeedSync(postId);
  const composer = useReplyComposer(postId, setComments, setPost, bumpFeedComment);
  const translation = usePostTranslation(postId);
  const thread = useReplyThread(setComments, setPost, bumpFeedComment);

  const isAuthor = session?.user?.id === post?.user?.id;
  const freshPostUser = useFreshUser(post?.user);
  const freshOriginalUser = useFreshUser(post?.original?.user);
  // Steel M9: a cold open fetches the post behind a spinner; a warm open (seeded from the feed card) does not fade.
  const arrival = useArrival(!loading);
  // Flyover (20): the replies arrive as one list, so the thread has nothing more to load once they have.
  const flyEnd = useFlyoverEnd(!loading && !loadingComments && !notFound);

  if (loading) {
    return (
      // The marker is on the loading box too (V-25: the flyover checks the page once, while it may still be loading), and on
      // the loaded page's root below: both are the one `div` React keeps across the swap, so the surface root the engine
      // observes is never replaced mid-flight.
      <div className="flex items-center justify-center px-4 pt-4 pb-12" data-flyover-surface="thread">
        <Spinner size={32} />
      </div>
    );
  }

  if (notFound || !post) {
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

  // One column, one spine: the post, the reply field, every reply and the related posts hang on the same line. The page
  // title is the author's name, visually hidden: the post below already says who wrote it.
  return (
    <div className={cn('post-page', arrival)} data-slot="site-main-column" data-flyover-surface="thread">
      <h1 className="sr-only">
        {t('post-by', { defaultValue: 'Post by {{name}}', name: authorName })}
      </h1>
      <div className="post-page__back">
        <button type="button" onClick={() => window.history.back()} className="page-heading__back">
          <ArrowLeft aria-hidden />
          <span>{t('back', { defaultValue: 'Back' })}</span>
        </button>
      </div>

      <Spine flyover="thread" data-fly-end={flyEnd}>
        <PostArticle
          post={post}
          postId={postId}
          isAuthor={isAuthor}
          authorName={authorName}
          freshPostUser={freshPostUser}
          freshOriginalUser={freshOriginalUser}
          translation={translation}
          setPost={setPost}
          syncToFeed={syncToFeed}
          onRemove={() => navigate({ to: '/' })}
        />

        {post.deletedAt && (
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

        {!post.deletedAt && (
          <ReplyComposer
            post={post}
            postId={postId}
            sessionUser={session?.user ?? null}
            resolvedUser={resolvedUser}
            composer={composer}
            pathname={pathname}
          />
        )}

        {!post.deletedAt && (
          <ReplyList
            postId={postId}
            postAuthorId={post.user?.id}
            pinnedReplyId={post.pinnedReplyId}
            comments={comments}
            loadingComments={loadingComments}
            sessionUser={sessionUserForReplies}
            thread={thread}
          />
        )}

        {!post.deletedAt && <RelatedPosts postId={postId} />}
      </Spine>
    </div>
  );
}
