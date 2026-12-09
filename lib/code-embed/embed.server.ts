import { prisma } from '@/lib/prisma.server';
import { canReadThread } from '@/lib/feed/audience.server';
import { isLocked } from '@/lib/feed/map-feed-item.server';
import { isExpired } from '@/lib/posts-plus/constants';
import type { CodeEmbed } from './shared';

/**
 * The snippet for a post the viewer is allowed to see, or null: the post is gone (deleted or expired), the viewer
 * may not read it (audience, private community, a blocked author), or it is a paid post the viewer has not unlocked.
 * A paid post's snippet can be the thing being sold, so it follows the same lock the feed blanks the post by
 * (`getPostVibe` does the same for a pinned vibe).
 */
export async function getPostEmbed(
  postId: string,
  viewerId: string | null,
): Promise<CodeEmbed | null> {
  const post = await prisma.rMHark.findUnique({
    where: { id: postId },
    select: {
      id: true,
      userId: true,
      audience: true,
      communityId: true,
      deletedAt: true,
      expiresAt: true,
      unlockPrice: true,
      ...(viewerId ? { unlocks: { where: { userId: viewerId }, select: { id: true } } } : {}),
      codeEmbed: true,
    },
  });
  if (!post || post.deletedAt || !post.codeEmbed) return null;
  if (isExpired(post.expiresAt)) return null;
  if (isLocked(post, viewerId)) return null;
  if (!(await canReadThread(post, viewerId))) return null;
  const { html, css, js } = post.codeEmbed;
  return { html, css, js };
}
