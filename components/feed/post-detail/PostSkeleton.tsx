import { useTranslation } from 'react-i18next';
import { Skeleton, SkeletonText } from '@/components/ui/skeleton';
import { SpineItem } from '@/components/ui/spine';
import type { FeedItemUser } from '@/lib/feed-types';
import { UserAvatar } from '../UserAvatar';
import { LinkPreviewSkeleton } from '../LinkPreviewSkeleton';

/**
 * What the post page knows about a post before its body arrives: the route loader (`fetchPostMeta`) already reads the
 * post for the page's meta tags, so it hands over the author and the rough size of the post as well. The author is
 * drawn for real; the text and the media are reserved at their size. Nothing here reveals more than the meta tags do.
 */
export interface PostSeed {
  author: FeedItemUser | null;
  /** About how many lines of the page's post text the body takes (1 to 8). */
  bodyLines: number;
  /** Each line's length in characters, as drawn: the reserved text wraps at the reader's own width (sizes only). */
  bodyParagraphs?: number[];
  /** The post's lone link is drawn as a link card. */
  hasLink?: boolean;
  /** The post carries an image or a GIF. */
  hasMedia: boolean;
  /** How many images the grid draws (0 for a GIF or none): two or more are square tiles, two to a row. */
  imageCount?: number;
  /** A lone image's own size, when its URL names it: the grid reserves exactly this box. */
  imageSize?: { width: number; height: number } | null;
  /** The post draws its context-notes chip (every post that is not locked behind a price). */
  hasNotes?: boolean;
  /** The post's reply count: how many reply rows the page reserves before the post itself arrives. */
  replyCount?: number;
}

/** `PostImageGrid`'s cap on a lone image, as a share of the viewport height. */
const SINGLE_MAX_VH = 80;

/**
 * The post's pictures before they arrive, at the box `PostImageGrid` reserves: square tiles two to a row with its 4px
 * gap, a lone image at its own proportions (capped as the grid caps it), and a 16:9 box when the size is not known.
 */
function PostMediaSkeleton({ seed }: { seed: PostSeed }) {
  const count = seed.imageCount ?? 0;
  if (count >= 2) {
    return (
      <div aria-hidden className="mt-4 grid grid-cols-2 gap-1">
        {Array.from({ length: count }, (_, i) => (
          <Skeleton key={i} className="aspect-square w-full rounded-site-sm" />
        ))}
      </div>
    );
  }
  const size = count === 1 ? seed.imageSize : null;
  if (size && size.width > 0 && size.height > 0) {
    const ratio = size.width / size.height;
    return (
      <Skeleton
        aria-hidden
        className="mx-auto mt-4 block w-full rounded-site-sm"
        style={{
          aspectRatio: String(ratio),
          maxWidth: `min(100%, ${size.width}px, calc(${SINGLE_MAX_VH}vh * ${ratio}))`,
        }}
      />
    );
  }
  return <Skeleton aria-hidden className="mt-4 aspect-video w-full rounded-site" />;
}

/** The post page's text (`.post-page__text`), one line box per line, so the reserved text is as tall as the real. */
function PostTextSkeleton({ lines }: { lines: number }) {
  const widths = ['100%', '94%', '97%', '90%', '95%', '92%', '96%', '88%'];
  return (
    <div className="mt-4" aria-hidden>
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

const FILL_WORDS = [5, 3, 6, 4, 7, 2, 5, 4, 8, 3];

/** Word-shaped filler of about `length` characters: letters only in an attribute, so no page text is invented. */
function fill(length: number): string {
  let out = '';
  for (let i = 0; out.length < length; i++) {
    out += `${out ? ' ' : ''}${'x'.repeat(FILL_WORDS[i % FILL_WORDS.length])}`;
  }
  return out;
}

/**
 * The text before it arrives, wrapping as the text will: each line of the post is filler of its own length in the
 * post's own type (`.post-page__text`), drawn as one bar per line it wraps to (post-page.css, `.post-skeleton-ink`), so
 * the reserved height follows the reader's width instead of a guess. The filler sits in a `data-` attribute and is drawn
 * by CSS, so it is never part of the page's text.
 */
function PostParagraphsSkeleton({ paragraphs }: { paragraphs: number[] }) {
  return (
    <p className="post-page__text mt-4 break-words whitespace-pre-wrap" aria-hidden>
      {paragraphs.map((n, i) => (
        <span key={i}>
          {i > 0 ? <br /> : null}
          {n > 0 ? <span className="post-skeleton-ink" data-fill={fill(n)} /> : null}
        </span>
      ))}
    </p>
  );
}

/**
 * The opened post (`PostArticle`) before its body arrives: the same card (`lq-focal`), the 48px avatar beside the name
 * (`t-body`) and handle (`t-meta`), the text, the media, then the card's footer (`lq-focal__strip`) with the full time
 * (`t-meta`) and the action row in its own `.feed-actions`. With a seed the author is the real one (name, handle and
 * picture), so only the body waits.
 */
export function PostArticleSkeleton({ seed }: { seed?: PostSeed | null }) {
  const author = seed?.author ?? null;
  return (
    <SpineItem data-slot="post-article-skeleton" className="lq-focal">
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
      {seed?.bodyParagraphs && seed.bodyParagraphs.length > 0 ? (
        <PostParagraphsSkeleton paragraphs={seed.bodyParagraphs} />
      ) : seed?.bodyParagraphs ? null : (
        <PostTextSkeleton lines={seed?.bodyLines ?? 3} />
      )}
      {/* The context-notes chip (`ContextNotesLazy`'s 36px pill) and the pictures, each where the post draws it. */}
      {seed?.hasNotes ? <Skeleton aria-hidden className="mt-3 h-9 w-32 rounded-full" /> : null}
      {seed?.hasMedia ? <PostMediaSkeleton seed={seed} /> : null}
      {seed?.hasLink ? <LinkPreviewSkeleton className="mt-4" /> : null}
      {/* The card's footer: the full time, then like, repost and reply. */}
      <div className="lq-focal__strip" aria-hidden>
        <SkeletonText variant="t-meta" widths={['11rem']} />
        <div className="feed-actions">
          <Skeleton className="h-4 w-9" />
          <Skeleton className="h-4 w-9" />
          <Skeleton className="h-4 w-9" />
        </div>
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
