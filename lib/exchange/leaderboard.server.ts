import { prisma } from '@/lib/prisma.server';
import type { LeaderboardRow, leaderboardUpstream } from '@/lib/exchange/contracts';
import type { z } from 'zod';
import { excludeHidden } from '@/lib/game/leaderboard-privacy';
import { leaderboardHiddenUserIds } from '@/lib/game/leaderboard-privacy.server';

type LeaderboardUpstreamRow = z.infer<typeof leaderboardUpstream>[number];

/**
 * Leaves out members who turned leaderboards off (or are banned), re-ranks what is left from 1, and adds each
 * member's display name and handle; rmx-server only knows user ids.
 */
export async function withDisplayNames(upstream: LeaderboardUpstreamRow[]): Promise<LeaderboardRow[]> {
  const rows = excludeHidden(upstream, await leaderboardHiddenUserIds(), upstream.length);
  const users = rows.length
    ? await prisma.user.findMany({
        where: { id: { in: rows.map((r) => r.userId) } },
        select: { id: true, name: true, handle: true },
      })
    : [];
  const byId = new Map(users.map((u) => [u.id, u]));
  // The account id stays here: the public board names members by display name and handle only.
  return rows.map(({ userId, ...r }) => ({
    ...r,
    name: byId.get(userId)?.name ?? null,
    handle: byId.get(userId)?.handle ?? null,
  }));
}
