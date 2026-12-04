import { prisma } from '@/lib/prisma.server';
import { audienceWhereExact, communityVisibleWhere } from '@/lib/feed/audience.server';
import { getBlockedAuthorIds } from '@/lib/moderation.server';
import { isExpired } from '@/lib/posts-plus/constants';
import { HEATMAP_WEEKS, bucketByDay, windowStart } from '@/lib/profile/activity';

export interface ProfileActivity {
  days: Record<string, number>;
  total: number;
  weeks: number;
}

/**
 * Posts per UTC day over the last 26 weeks, for the profile heatmap. Only counts posts the viewer could already open
 * from the profile's post list (same audience, community and block rules), so the grid never reveals activity the list
 * would hide. Shared by `GET /api/profile/:id/activity` and the profile route loader, which sends it with the page so
 * the grid is in the server HTML instead of arriving above the tab bar after paint.
 */
export async function getProfileActivity(idOrHandle: string, viewerId: string | null): Promise<ProfileActivity> {
  const resolved = await prisma.user.findUnique({
    where: { handle: idOrHandle },
    select: { id: true },
  });
  const userId = resolved?.id ?? idOrHandle;

  const blocked = await getBlockedAuthorIds(viewerId);
  const empty = { days: {}, total: 0, weeks: HEATMAP_WEEKS };
  if (viewerId && viewerId !== userId && blocked.includes(userId)) return empty;

  const now = new Date();
  const rows = await prisma.rMHark.findMany({
    where: {
      userId,
      deletedAt: null,
      createdAt: { gte: windowStart(now) },
      AND: [audienceWhereExact(viewerId), communityVisibleWhere(viewerId)],
    },
    select: { createdAt: true, expiresAt: true },
    orderBy: { createdAt: 'desc' },
    take: 5000,
  });

  const days = bucketByDay(
    rows.filter((r) => !isExpired(r.expiresAt)).map((r) => r.createdAt),
    now,
  );
  const total = Object.values(days).reduce((a, b) => a + b, 0);
  return { days, total, weeks: HEATMAP_WEEKS };
}
