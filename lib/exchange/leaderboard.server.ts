import { prisma } from '@/lib/prisma.server';
import type { LeaderboardRow } from '@/lib/exchange/contracts';
import { excludeHidden } from '@/lib/game/leaderboard-privacy';
import { leaderboardHiddenUserIds } from '@/lib/game/leaderboard-privacy.server';

/**
 * Leaves out members who turned leaderboards off (or are banned), re-ranks what is left from 1, and adds each
 * member's display name and handle; rmx-server only knows user ids.
 */
export async function withDisplayNames(
  upstream: Omit<LeaderboardRow, 'name' | 'handle'>[],
): Promise<LeaderboardRow[]> {
  const rows = excludeHidden(upstream, await leaderboardHiddenUserIds(), upstream.length);
  const users = rows.length
    ? await prisma.user.findMany({
        where: { id: { in: rows.map((r) => r.userId) } },
        select: { id: true, name: true, handle: true },
      })
    : [];
  const byId = new Map(users.map((u) => [u.id, u]));
  return rows.map((r) => ({ ...r, name: byId.get(r.userId)?.name ?? null, handle: byId.get(r.userId)?.handle ?? null }));
}
