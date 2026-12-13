import { apiRoute } from '@/lib/api/route.server';
import { defineHandler } from '@/lib/api/handler.server';
import { OG_RATE_LIMIT } from '@/lib/og/rate-limit.server';
import { prisma } from '@/lib/prisma.server';
import { renderPostOgImage } from '@/lib/og/post-image.server';
import { postCardCommunityName, postCardContentWarning, postCardShowsContent } from '@/lib/og/post-visibility';
import { contentWarningNotice } from '@/lib/feed/content-warning';
import { resolveUser, userDisplaySelect } from '@/lib/user-display';

/** GET /api/og/post/$id — dynamic Open Graph card image (PNG) for a post. */
export const route = apiRoute('/api/og/post/$id', {
  GET: defineHandler({ auth: 'none', rateLimit: OG_RATE_LIMIT }, async ({ params }) => {
    const post = await prisma.rMHark.findUnique({
      where: { id: params.id },
      select: {
        id: true,
        content: true,
        gifUrl: true,
        imageUrls: true,
        isSensitive: true,
        contentWarning: true,
        deletedAt: true,
        audience: true,
        unlockPrice: true,
        createdAt: true,
        updatedAt: true,
        likeCount: true,
        commentCount: true,
        repostCount: true,
        // The display shape, not the raw columns: an author who set a
        // custom name or avatar has one everywhere else on the site, and a
        // card is not the place they revert to their OAuth identity.
        user: { select: userDisplaySelect },
        poll: {
          select: {
            question: true,
            options: { select: { text: true }, orderBy: { position: 'asc' } },
          },
        },
        community: { select: { name: true, isPrivate: true } },
        // The quoted post, for a quote-repost. Selected with its own
        // visibility columns because it is a different post with a
        // different audience — quoting something does not republish it.
        original: {
          select: {
            content: true,
            isSensitive: true,
            deletedAt: true,
            audience: true,
            unlockPrice: true,
            updatedAt: true,
            community: { select: { isPrivate: true } },
            user: { select: userDisplaySelect },
          },
        },
      },
    });

    const author = post?.user ? resolveUser(post.user) : null;
    const hidesCounts = author?.hideCounts === true;
    const quoted = post?.original?.user ? resolveUser(post.original.user) : null;

    // Only public, visible, free, unflagged posts get a content card;
    // otherwise a generic branded card, so nothing private, paid or
    // content-warned leaks into a preview. The gate covers the text, the
    // poll AND the attachments — see lib/og/post-visibility.ts.
    const showContent = postCardShowsContent(post);
    // A post with a content warning reason is a card that names the reason and draws nothing else (sprint 06 #16).
    const warning = postCardContentWarning(post);
    const showQuote = showContent && postCardShowsContent(post?.original);
    // A private community's name is members-only; the card is public and cached.
    const communityName = postCardCommunityName(post);

    const png = await renderPostOgImage({
      // A missing post draws the generic card under one key: an id that names nothing must not be a fresh cache
      // entry and a fresh render each time.
      id: post ? params.id : 'missing',
      // Re-render on edit (and the moment a content warning is applied)
      // rather than when the ten-minute PNG cache happens to expire.
      // The quote is part of the card, so its state is part of the key: a quoted
      // original that goes private / deleted / edited must not keep its text on
      // a cached card.
      revision: `${post?.updatedAt?.getTime() ?? 0}:${showContent ? 1 : warning ? 2 : 0}:${communityName ? 1 : 0}:${hidesCounts ? 'q' : 'c'}:${
        showQuote ? `q${post?.original?.updatedAt?.getTime() ?? 0}` : 'n'
      }`,
      content: showContent ? (post?.content ?? '') : warning ? contentWarningNotice(warning) : '',
      authorName: author?.name ?? 'RMH Studios',
      authorHandle: author?.handle ?? null,
      authorImage: author?.image ?? null,
      authorVerified: author?.isVerified ?? false,
      createdAt: post?.createdAt ?? null,
      // The card is public and cached, so it has no viewer: an author who hides their counts gets a card drawn
      // without them (lib/feed/quiet-counts).
      ...(hidesCounts
        ? { likeCount: null, commentCount: null, repostCount: null }
        : {
            likeCount: post?.likeCount ?? 0,
            commentCount: post?.commentCount ?? 0,
            repostCount: post?.repostCount ?? 0,
          }),
      // The pictures themselves, not a sentence about them. Suppressed with
      // the text for anything that isn't public and free.
      images: showContent ? (post?.imageUrls ?? []) : [],
      gifUrl: showContent ? (post?.gifUrl ?? null) : null,
      pollQuestion: showContent ? (post?.poll?.question ?? null) : null,
      pollOptions: showContent ? (post?.poll?.options.map((o) => o.text) ?? []) : [],
      community: communityName,
      quote:
        showQuote && post?.original
          ? {
              authorName: quoted?.name ?? 'Someone',
              authorHandle: quoted?.handle ?? null,
              content: post.original.content ?? '',
            }
          : null,
    });

    return new Response(new Uint8Array(png), {
      headers: {
        'Content-Type': 'image/png',
        'Cache-Control': 'public, max-age=600, s-maxage=3600, stale-while-revalidate=86400',
      },
    });
  }),
});
