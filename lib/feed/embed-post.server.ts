/** What `/embed/post/$id` shows: a public, live, free post, or nothing. An embed has no viewer. */

import { contentWarningOrNull } from '@/lib/feed/content-warning';
import { db } from '@/lib/db.server';
import { userDisplaySelect, resolveUser } from '@/lib/user-display';
import { nullPostCounts } from '@/lib/feed/quiet-counts';

export async function getEmbedPost(id: string) {
  const post = await db.rMHark.findUnique({
    where: { id },
    select: {
      id: true,
      content: true,
      createdAt: true,
      deletedAt: true,
      audience: true,
      unlockPrice: true,
      community: { select: { isPrivate: true } },
      likeCount: true,
      commentCount: true,
      repostCount: true,
      imageUrls: true,
      imageAlts: true,
      gifUrl: true,
      gifAlt: true,
      isSensitive: true,
      contentWarning: true,
      user: { select: userDisplaySelect },
    },
  });

  if (
    !post ||
    post.deletedAt ||
    post.audience !== 'PUBLIC' ||
    post.community?.isPrivate ||
    (post.unlockPrice ?? 0) > 0
  ) {
    return null;
  }
  const user = resolveUser(post.user as any);
  // An embed has no viewer: an author who hides their counts gets an embed without them (lib/feed/quiet-counts).
  const counts = {
    likeCount: post.likeCount as number | null,
    commentCount: post.commentCount as number | null,
    repostCount: post.repostCount as number | null,
  };
  // An embed has no way to reveal a post, so a content warning reason stands in for the text and media (sprint 06 #16).
  const reason = contentWarningOrNull(post.contentWarning);
  return {
    id: post.id,
    content: reason ? '' : post.content,
    contentWarning: reason,
    createdAt: post.createdAt.toISOString(),
    ...(user.hideCounts ? nullPostCounts(counts) : counts),
    imageUrl: reason ? null : (post.imageUrls?.[0] ?? null),
    imageAlt: reason ? null : post.imageAlts?.[0]?.trim() || null,
    // The GIF (sprint 06 #15) with its description; a sensitive post's GIF stays out of an embed.
    gifUrl: post.isSensitive || reason ? null : (post.gifUrl ?? null),
    gifAlt: post.isSensitive || reason ? null : post.gifAlt?.trim() || null,
    user: {
      name: user.name,
      handle: user.handle,
      image: user.image,
      id: user.id,
    },
  };
}

export type EmbedPostView = NonNullable<Awaited<ReturnType<typeof getEmbedPost>>>;
