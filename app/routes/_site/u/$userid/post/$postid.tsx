/**
 * Post Detail Route
 */

import { createFileRoute, lazyRouteComponent } from '@tanstack/react-router';
import { PageFrame } from '@/components/feed/PageLayout';
import { createServerFn } from '@tanstack/react-start';
import { stringParam } from '@/lib/route/server-fn-input';
import { PostDetail } from '@/components/feed/PostDetail';
import type { PostSeed } from '@/components/feed/post-detail/PostSkeleton';
import { prisma } from '@/lib/prisma.server';
import { userDisplaySelect, resolveUser } from '@/lib/user-display';
import { OG_IMAGE_HEIGHT, OG_IMAGE_WIDTH, ogCardPath, SITE_URL } from '@/lib/seo';
import { postCardContentWarning, postCardShowsContent } from '@/lib/og/post-visibility';
import { contentWarningNotice } from '@/lib/feed/content-warning';
import { prefetchPostDetail } from '@/lib/feed/post-detail-prefetch';
import { knownSize } from '@/lib/image-aspect';
import { countsHiddenFrom } from '@/lib/feed/quiet-counts';
import { postLinkPreviewUrl, textWithoutPreviewedLink } from '@/lib/feed/first-link';

const fetchPostMeta = createServerFn({ method: 'GET' })
  .validator(stringParam)
  .handler(async ({ data: postid }) => {
    const rmhark = await prisma.rMHark.findUnique({
      where: { id: postid },
      select: {
        content: true,
        gifUrl: true,
        gifAlt: true,
        imageUrls: true,
        imageAlts: true,
        audience: true,
        unlockPrice: true,
        isSensitive: true,
        contentWarning: true,
        community: { select: { isPrivate: true } },
        deletedAt: true,
        createdAt: true,
        commentCount: true,
        user: { select: userDisplaySelect },
        poll: { select: { question: true } },
      },
    });

    if (!rmhark) return null;

    const user = resolveUser(rmhark.user as any);
    const userName = user.name || 'Someone';
    const handle = (rmhark.user as { handle?: string | null }).handle ?? null;

    // Only a public, free post may put its own words in a meta tag. This gate
    // used to cover the card image alone, so a followers-only or paid post
    // still emitted its body as `description` and `og:description` — readable
    // by any crawler, and by anyone who viewed source, without ever meeting the
    // audience rule or paying the unlock. It is now the SAME gate the card
    // itself applies (`postCardShowsContent`), which also closes the half it
    // still had open: a post marked sensitive was hidden in the card image and
    // quoted verbatim in `og:description` two tags further down.
    const showContent = postCardShowsContent(rmhark);
    const isPublicFree =
      rmhark.audience === 'PUBLIC' &&
      (rmhark.unlockPrice ?? 0) === 0 &&
      !rmhark.community?.isPrivate;
    const imageCount = rmhark.imageUrls?.length ?? 0;

    // A warned post's link preview names the reason, not the text (sprint 06 #16).
    const warning = postCardContentWarning(rmhark);

    let description: string;
    if (!showContent) {
      description = warning ? contentWarningNotice(warning) : `A post by ${userName} on RMH.`;
    } else if (rmhark.content) {
      description = rmhark.content;
    } else if (rmhark.poll) {
      description = `Poll: ${rmhark.poll.question}`;
    } else if (rmhark.gifUrl) {
      description = 'Shared a GIF';
    } else {
      description = 'Post on RMH';
    }

    const title =
      showContent && rmhark.content
        ? `${userName} on RMH: "${rmhark.content.length > 80 ? rmhark.content.slice(0, 80) + '...' : rmhark.content}"`
        : `${userName} on RMH`;

    // What the card will actually show, so the image has a text alternative
    // that describes the picture rather than repeating the title.
    // The author's own description of the first image wins when there is one (sprint 05 #16).
    // A GIF's description stands in when the post has no described image (sprint 06 #15).
    const firstAlt = showContent
      ? ((rmhark.imageAlts ?? []).find((a) => a.trim().length > 0)?.trim() ??
        (rmhark.gifUrl ? rmhark.gifAlt?.trim() || undefined : undefined))
      : undefined;
    const imageAlt = firstAlt
      ? `Post by ${userName} on RMH: ${firstAlt.length > 200 ? `${firstAlt.slice(0, 199)}…` : firstAlt}`
      : showContent
      ? imageCount
        ? `Post by ${userName} on RMH, with ${imageCount} attached ${imageCount === 1 ? 'image' : 'images'}.`
        : `Post by ${userName} on RMH.`
      : `A post by ${userName} on RMH.`;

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

    return {
      seed,
      title,
      description,
      imageAlt,
      publishedTime: rmhark.createdAt?.toISOString() ?? null,
      postId: postid,
      handle,
      // What `/api/embed/oembed` will actually answer for — the oEmbed
      // `alternate` is a promise that the endpoint resolves, so it tracks the
      // endpoint's own rule (public + free) rather than the card's.
      embeddable: isPublicFree,
      // Restricted posts are excluded from the sitemap, but a link shared into a
      // public channel is enough for a crawler to find one — so say it on the
      // page as well.
      indexable: isPublicFree && Boolean(handle),
    };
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
    const ogImage = `${SITE_URL}${ogCardPath('post', meta.postId)}`;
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
        { title: meta.title },
        ...(meta.indexable ? [] : [{ name: 'robots', content: 'noindex, follow' }]),
        { name: 'description', content: meta.description },
        { property: 'og:type', content: 'article' },
        { property: 'og:title', content: meta.title },
        { property: 'og:description', content: meta.description },
        { property: 'og:site_name', content: 'RMH' },
        { property: 'og:url', content: postUrl },
        { property: 'og:image', content: ogImage },
        // The card is always the 1200×630 render now, so the dimensions are
        // always declarable — which is what makes a consumer pick the large
        // layout up front instead of reflowing when the image lands.
        { property: 'og:image:width', content: String(OG_IMAGE_WIDTH) },
        { property: 'og:image:height', content: String(OG_IMAGE_HEIGHT) },
        { property: 'og:image:alt', content: meta.imageAlt },
        ...(meta.publishedTime
          ? [{ property: 'article:published_time', content: meta.publishedTime }]
          : []),
        { name: 'twitter:card', content: 'summary_large_image' },
        { name: 'twitter:title', content: meta.title },
        { name: 'twitter:description', content: meta.description },
        { name: 'twitter:image', content: ogImage },
        { name: 'twitter:image:alt', content: meta.imageAlt },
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
