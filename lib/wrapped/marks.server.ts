/**
 * When a member's week or year happened, counted by the database. Each source is one grouped read over an index the
 * recap's own counts already use; a year is at most 366 rows of each kind.
 */
import { Prisma } from '@prisma/client';
import { prisma } from '@/lib/prisma.server';

export async function markRows(
  userId: string,
  from: Date,
  to: Date,
  /** Where slot 0 starts; `from` may be earlier, and then its slots are negative. */
  zero: Date,
  slotSeconds: number,
): Promise<Array<{ kind: string; slot: number; n: number }>> {
  const slot = (column: string) =>
    Prisma.sql`floor((extract(epoch from ${Prisma.raw(column)}) - ${zero.getTime() / 1000}::float8) / ${slotSeconds}::float8)::int AS "slot", count(*)::int AS "n"`;
  return prisma.$queryRaw`
    SELECT 'checkIns' AS "kind", ${slot('"createdAt"')} FROM "coin_transaction"
      WHERE "recipientId" = ${userId} AND "createdAt" >= ${from} AND "createdAt" < ${to} AND "entityType" = 'streak'
      GROUP BY 2
    UNION ALL
    SELECT 'posts', ${slot('"createdAt"')} FROM "rmheet"
      WHERE "userId" = ${userId} AND "deletedAt" IS NULL AND "createdAt" >= ${from} AND "createdAt" < ${to}
      GROUP BY 2
    UNION ALL
    SELECT 'likes', ${slot('l."createdAt"')} FROM "rmheet_like" l JOIN "rmheet" p ON p."id" = l."rmheetId"
      WHERE p."userId" = ${userId} AND l."createdAt" >= ${from} AND l."createdAt" < ${to}
      GROUP BY 2
    UNION ALL
    SELECT 'comments', ${slot('c."createdAt"')} FROM "rmheet_comment" c JOIN "rmheet" p ON p."id" = c."rmheetId"
      WHERE p."userId" = ${userId} AND c."userId" <> ${userId} AND c."createdAt" >= ${from} AND c."createdAt" < ${to}
      GROUP BY 2
    UNION ALL
    SELECT 'followers', ${slot('"createdAt"')} FROM "follow"
      WHERE "followingId" = ${userId} AND "createdAt" >= ${from} AND "createdAt" < ${to}
      GROUP BY 2
    UNION ALL
    SELECT 'achievements', ${slot('"unlockedAt"')} FROM "user_achievement"
      WHERE "userId" = ${userId} AND "unlockedAt" >= ${from} AND "unlockedAt" < ${to}
      GROUP BY 2`;
}
