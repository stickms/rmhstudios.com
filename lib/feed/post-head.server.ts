/** What a post's head says (title, description, who may index or embed it): the React route and the Rust page. */
import { db } from '@/lib/db.server';
import { userDisplaySelect, resolveUser } from '@/lib/user-display';
import { postCardContentWarning, postCardShowsContent } from '@/lib/og/post-visibility';
import { contentWarningNotice } from '@/lib/feed/content-warning';

export async function loadPostHead(postid: string) {
  const rmhark = await db.rMHark.findUnique({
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

  return {
    rmhark,
    user,
    handle,
    showContent,
    title,
    description,
    imageAlt,
    publishedTime: rmhark.createdAt?.toISOString() ?? null,
    postId: postid,
    // What `/api/embed/oembed` will actually answer for — the oEmbed
    // `alternate` is a promise that the endpoint resolves, so it tracks the
    // endpoint's own rule (public + free) rather than the card's.
    embeddable: isPublicFree,
    // Restricted posts are excluded from the sitemap, but a link shared into a
    // public channel is enough for a crawler to find one — so say it on the
    // page as well.
    indexable: isPublicFree && Boolean(handle),
  };
}
