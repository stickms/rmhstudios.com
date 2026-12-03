import { prisma } from '@/lib/prisma.server';
import type { LeaderboardRow } from '@/lib/exchange/contracts';

/** Adds each ranked member's display name and handle; rmx-server only knows user ids. */
export async function withDisplayNames(
  rows: Omit<LeaderboardRow, 'name' | 'handle'>[],
): Promise<LeaderboardRow[]> {
  const users = rows.length
    ? await prisma.user.findMany({
        where: { id: { in: rows.map((r) => r.userId) } },
        select: { id: true, name: true, handle: true },
      })
    : [];
  const byId = new Map(users.map((u) => [u.id, u]));
  return rows.map((r) => ({ ...r, name: byId.get(r.userId)?.name ?? null, handle: byId.get(r.userId)?.handle ?? null }));
}
