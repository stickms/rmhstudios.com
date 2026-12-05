import { useTranslation } from 'react-i18next';
import { Skeleton, SkeletonText } from '@/components/ui/skeleton';
import { SpineItem } from '@/components/ui/spine';
import type { FeedItemUser } from '@/lib/feed-types';
import { UserAvatar } from '../UserAvatar';

/**
 * What the post page knows about a post before its body arrives: the route loader (`fetchPostMeta`) already reads the
 * post for the page's meta tags, so it hands over the author and the rough size of the post as well. The author is
 * drawn for real; the text and the media are reserved at their size. Nothing here reveals more than the meta tags do.
 */
export interface PostSeed {
  author: FeedItemUser | null;
  /** About how many lines of 19px text the body takes (1 to 8). */
  bodyLines: number;
  /** The post carries an image or a GIF. */
  hasMedia: boolean;
}

/** The post page's 19px text (`.post-page__text`), one line box per line, so the reserved text is as tall as the real. */
function PostTextSkeleton({ lines }: { lines: number }) {
  const widths = ['100%', '94%', '97%', '90%', '95%', '92%', '96%', '88%'];
  return (
    <div className="mt-3" aria-hidden>
      {Array.from({ length: lines }, (_, i) => (
        <div key={i} className="post-page__text flex h-[1lh] items-center">
          <Skeleton
            className="h-[0.72em] max-w-full"
            style={{ inlineSize: lines > 1 && i === lines - 1 ? '64%' : widths[i % widths.length] }}
          />
        </div>
      ))}
    </div>
  );
}

/**
 * The opened post (`PostArticle`) before its body arrives: the same spine item, the 48px avatar beside the name
 * (`t-body`) and handle (`t-meta`), the 19px text, the media, the full time (`t-meta mt-3`) and the action row in its
 * own `.feed-actions`. With a seed the author is the real one (name, handle and picture), so only the body waits.
 */
export function PostArticleSkeleton({ seed }: { seed?: PostSeed | null }) {
  const author = seed?.author ?? null;
  return (
    <SpineItem data-slot="post-article-skeleton">
      <div className="flex items-center gap-3">
        {author ? (
          <UserAvatar user={author} size="lg" linkToProfile={false} />
        ) : (
          <Skeleton aria-hidden className="size-12 shrink-0 rounded-full" />
        )}
        <div className="min-w-0 flex-1">
          {author?.name ? (
            <span className="t-body block truncate font-semibold text-site-text">{author.name}</span>
          ) : (
            <SkeletonText variant="t-body" widths={['9rem']} />
          )}
          {author ? (
            author.handle ? (
              <p className="t-meta truncate">
                <bdi>{`@${author.handle}`}</bdi>
              </p>
            ) : null
          ) : (
            <SkeletonText variant="t-meta" widths={['6rem']} />
          )}
        </div>
      </div>
      <PostTextSkeleton lines={seed?.bodyLines ?? 3} />
      {seed?.hasMedia ? <Skeleton aria-hidden className="mt-3 aspect-video w-full rounded-site" /> : null}
      {/* The full time, then like, repost and reply. */}
      <SkeletonText variant="t-meta" widths={['11rem']} className="mt-3" />
      <div className="feed-actions" aria-hidden>
        <Skeleton className="h-4 w-9" />
        <Skeleton className="h-4 w-9" />
        <Skeleton className="h-4 w-9" />
      </div>
    </SpineItem>
  );
}

/**
 * One reply (`CommentItem`) before it arrives: a spine item with the 32px avatar beside a `t-body` name and a `t-meta`
 * handle and time (`gap-2.5`), the text in `t-post mt-2`, and the reply's `.feed-actions`.
 */
export function ReplyRowSkeleton({ lines = 2 }: { lines?: number }) {
  return (
    <SpineItem aria-hidden data-slot="reply-row-skeleton">
      <div className="flex items-center gap-2.5">
        <Skeleton className="size-8 shrink-0 rounded-full" />
        <div className="min-w-0 flex-1">
          <SkeletonText variant="t-body" widths={['8rem']} />
          <SkeletonText variant="t-meta" widths={['5rem']} />
        </div>
      </div>
      <SkeletonText variant="t-post" lines={lines} className="mt-2" />
      <div className="feed-actions">
        <Skeleton className="h-4 w-9" />
        <Skeleton className="h-4 w-9" />
        <Skeleton className="h-4 w-9" />
      </div>
    </SpineItem>
  );
}

const REPLY_LINES = [2, 1, 3, 2];

/**
 * The replies before they arrive: as many reply rows as the post says it has (up to four, about one screen), each a
 * different length like real replies. Fragment: the caller owns the spine. One translated status names the wait.
 */
export function ReplyListSkeleton({ count = 3 }: { count?: number }) {
  const { t } = useTranslation('feed');
  return (
    <>
      <span role="status" className="sr-only">
        {t('loading-replies', { defaultValue: 'Loading replies…' })}
      </span>
      {Array.from({ length: count }, (_, i) => (
        <ReplyRowSkeleton key={i} lines={REPLY_LINES[i % REPLY_LINES.length]} />
      ))}
    </>
  );
}
