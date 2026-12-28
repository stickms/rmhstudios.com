/** GET /api/admin/analytics, shared with the admin page's route loader (redesign audit B4). */
import { db } from '@/lib/db.server';

/** Headline counts for the admin analytics page; the caller has already checked `isAdmin`. */
export async function getAdminAnalytics() {
  const now = Date.now();
  const d7 = new Date(now - 7 * 24 * 60 * 60 * 1000);
  const d30 = new Date(now - 30 * 24 * 60 * 60 * 1000);

  const [
    totalUsers,
    newUsers7,
    newUsers30,
    totalPosts,
    posts7,
    totalComments,
    totalBuilds,
    activeUsers7,
    pendingReports,
    coinsAgg,
    postSeries,
  ] = await Promise.all([
    db.user.count(),
    db.user.count({ where: { createdAt: { gte: d7 } } }),
    db.user.count({ where: { createdAt: { gte: d30 } } }),
    db.rMHark.count({ where: { deletedAt: null } }),
    db.rMHark.count({ where: { deletedAt: null, createdAt: { gte: d7 } } }),
    db.rMHarkComment.count({ where: { deletedAt: null } }),
    db.userBuild.count(),
    db.rMHark.findMany({
      where: { createdAt: { gte: d7 } },
      select: { userId: true },
      distinct: ['userId'],
    }),
    db.contentReport.count({ where: { status: { in: ['PENDING', 'REVIEWING'] } } }),
    db.userProfile.aggregate({ _sum: { coins: true } }),
    // Posts per day for the last 14 days.
    db.$queryRaw<{ day: Date; count: bigint }[]>`
      SELECT date_trunc('day', "createdAt") AS day, count(*) AS count
      FROM "rmheet"
      WHERE "createdAt" >= ${new Date(now - 14 * 24 * 60 * 60 * 1000)} AND "deletedAt" IS NULL
      GROUP BY 1 ORDER BY 1 ASC
    `,
  ]);

  return {
    users: {
      total: totalUsers,
      new7: newUsers7,
      new30: newUsers30,
      active7: activeUsers7.length,
    },
    content: { posts: totalPosts, posts7, comments: totalComments, builds: totalBuilds },
    moderation: { pendingReports },
    economy: { coinsInCirculation: Number(coinsAgg._sum.coins ?? 0) },
    postsPerDay: postSeries.map((r) => ({
      day: r.day.toISOString().slice(0, 10),
      count: Number(r.count),
    })),
  };
}
