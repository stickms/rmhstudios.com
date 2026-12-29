/**
 * Post Detail Route
 */

import { createFileRoute, lazyRouteComponent } from '@tanstack/react-router';
import { PageFrame } from '@/components/feed/PageLayout';
import { createServerFn } from '@tanstack/react-start';
import { stringParam } from '@/lib/route/server-fn-input';
import { PostDetail } from '@/components/feed/PostDetail';
import type { PostSeed } from '@/components/feed/post-detail/PostSkeleton';
import { buildMeta, ogCardPath, SITE_URL } from '@/lib/seo';
import { loadPostHead } from '@/lib/feed/post-head.server';
import { prefetchPostDetail } from '@/lib/feed/post-detail-prefetch';
import { knownSize } from '@/lib/image-aspect';
import { countsHiddenFrom } from '@/lib/feed/quiet-counts';
import { postLinkPreviewUrl, textWithoutPreviewedLink } from '@/lib/feed/first-link';

const fetchPostMeta = createServerFn({ method: 'GET' })
  .validator(stringParam)
  .handler(async ({ data: postid }) => {
    const found = await loadPostHead(postid);
    if (!found) return null;
    const { rmhark, user, handle, showContent, ...head } = found;
    const imageCount = rmhark.imageUrls?.length ?? 0;

    // What the page draws while the post's body loads (PostDetail fetches it on the client): the author for real, and the
    // text and media reserved at about their size. Sizes only, never the words, so a restricted post gives nothing away.
    // A lone link in a post with no picture or poll is drawn as a card, and its URL leaves the text (PostArticle).
    const linkUrl = showContent ? postLinkPreviewUrl(rmhark) : null;
    const seed: PostSeed = {
      author: {
        id: user.id,
        name: user.name ?? null,
        image: user.image ?? null,
        handle,
      },
      bodyLines: estimatePostLines(rmhark.content),
      // The length of each line of the text as drawn (never the words), so the reserved text wraps at the reader's own
      // width. Only for a post whose text the page shows.
      bodyParagraphs: showContent
        ? paragraphLengths(textWithoutPreviewedLink(rmhark.content ?? '', linkUrl))
        : undefined,
      hasLink: Boolean(linkUrl),
      hasMedia: showContent && (imageCount > 0 || Boolean(rmhark.gifUrl)),
      // The picture's box, so the reserved media is the real one's size: the grid's tile count, and a lone image's own
      // proportions when its URL names them (the grid reserves the same box from the same URL).
      imageCount: showContent && !rmhark.gifUrl ? imageCount : 0,
      imageSize:
        showContent && !rmhark.gifUrl && imageCount === 1 ? (knownSize(rmhark.imageUrls[0] ?? '') ?? null) : null,
      // A paid post shows no context notes until it is unlocked; every other post draws the notes chip.
      hasNotes: (rmhark.unlockPrice ?? 0) === 0,
      // How many reply rows to reserve. This seed is the same for every visitor, so an author who hides their counts
      // (quiet counts) gives none: it is redacted as for a stranger, and the page reserves the default rows.
      replyCount: countsHiddenFrom(
        user.id,
        (rmhark.user as { profile?: { hideCountsOnMine?: boolean } | null }).profile?.hideCountsOnMine,
        null,
      )
        ? undefined
        : rmhark.commentCount,
    };

    return { seed, handle, ...head };
  });

/**
 * About how many lines of the post page's 21px text a body takes in its desktop card (about 64 characters a line, plus
 * its own line breaks), for the reserved text while the body loads. Clamped to 1 to 8: a long post scrolls past the fold
 * anyway.
 */
function estimatePostLines(content: string | null | undefined): number {
  const text = content?.trim() ?? '';
  if (!text) return 1;
  const lines = text.split('\n').reduce((n, line) => n + Math.max(1, Math.ceil(line.length / 64)), 0);
  return Math.min(8, Math.max(1, lines));
}

/** Each line's length in characters, up to about eight desktop lines in all: a long post scrolls past the fold anyway. */
function paragraphLengths(text: string): number[] {
  const out: number[] = [];
  let left = 8 * 64;
  for (const line of text.trim().split('\n')) {
    if (left <= 0) break;
    const n = Math.min(line.length, left);
    out.push(n);
    left -= Math.max(n, 64);
  }
  return out.length > 0 && out.some((n) => n > 0) ? out : [];
}

export const Route = createFileRoute('/_site/u/$userid/post/$postid')({
  // `PostDetail` reads the post body and comments itself; start them here, at
  // the navigation, so they run alongside the loader and the chunk instead of
  // after the page mounts. `beforeLoad` runs on every navigation, including one
  // whose loader data is still fresh from a hover preload. Not on a preload: a
  // speculative warm-up stays code + loader only (lib/feed/post-detail-prefetch).
  beforeLoad: ({ params, preload }) => {
    if (!preload) prefetchPostDetail(params.postid);
  },
  loader: async ({ params }) => {
    const meta = await fetchPostMeta({ data: params.postid });
    return { meta };
  },
  head: ({ loaderData, params }) => {
    const meta = loaderData?.meta;
    if (!meta) return { meta: [{ title: 'Post Not Found | RMH' }] };
    // Every post points at its rendered card, including the restricted ones.
    // The card route applies the visibility rule itself and draws the author
    // and the counts with no content when it fails, so there is nothing left
    // for this route to withhold by falling back — and what it used to fall
    // back to was the author's avatar, an image of unknown shape that forced
    // `summary` and unfurled a followers-only post as a blurry square crop.
    // Only free, public posts are embeddable — advertise oEmbed for those so
    // Discord/Slack/WordPress unfurl them richly via /api/embed/oembed.
    //
    // `$userid` accepts an id, a handle, or a handle with a legacy `@` prefix,
    // so one post has at least three working URLs — and the RSS feeds link to a
    // fourth, `/thread/{id}`. Every one of them served the same body with no
    // canonical, which is four competing candidates for the same content. The
    // author's handle is the canonical form; `postUrl` (which echoes whichever
    // alias was requested) is still what oEmbed and `og:url` describe, because
    // those identify the page that was actually fetched.
    const postUrl = `${SITE_URL}/u/${params.userid}/post/${params.postid}`;
    const canonicalUrl = meta.handle ? `${SITE_URL}/u/${meta.handle}/post/${params.postid}` : null;
    return {
      meta: [
        ...buildMeta({
          title: meta.title,
          description: meta.description,
          path: `/u/${params.userid}/post/${params.postid}`,
          image: ogCardPath('post', meta.postId),
          imageAlt: meta.imageAlt,
          type: 'article',
        }),
        ...(meta.indexable ? [] : [{ name: 'robots', content: 'noindex, follow' }]),
        ...(meta.publishedTime ? [{ property: 'article:published_time', content: meta.publishedTime }] : []),
      ],
      links: [
        ...(canonicalUrl ? [{ rel: 'canonical', href: canonicalUrl }] : []),
        ...(meta.embeddable
          ? [
              {
                rel: 'alternate',
                type: 'application/json+oembed',
                href: `${SITE_URL}/api/embed/oembed?url=${encodeURIComponent(postUrl)}&format=json`,
                title: meta.title,
              },
            ]
          : []),
      ],
    };
  },
  component: PostPage,
  // The post page's own frame and a post-shaped placeholder while the meta loader runs, the same shape PostDetail keeps
  // while the body loads, so a cold open shows one loading shape instead of the generic page and then this.
  // Lazily, from the component's own module: a route's pendingComponent is not split out of the route module, so a
  // static one would sit in the entry chunk every page downloads. The router preloads it with the route.
  pendingComponent: lazyRouteComponent(() => import('@/components/feed/PostDetail'), 'PostRoutePending'),
});

function PostPage() {
  const { postid } = Route.useParams();
  const { meta } = Route.useLoaderData();
  return (
    <PageFrame>
      <PostDetail postId={postid} seed={meta?.seed} />
    </PageFrame>
  );
}
