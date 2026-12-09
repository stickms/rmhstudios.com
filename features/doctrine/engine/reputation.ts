/**
 * Doctrine Engine — Reputation System
 *
 * XP calculation, rank determination, streak tracking, and decay logic.
 */

import { prisma } from '@/lib/prisma.server';
import { cached, invalidateCached, invalidateCachedPrefix } from '@/lib/cached.server';
import { RANKS, WEEKLY_DECAY_RATE, XP_ACTIONS } from './constants';
import type { RankDefinition } from './types';

/**
 * Get the rank for a given XP total.
 * Iterates ranks in reverse to find the highest qualifying rank.
 */
export function getRank(xp: number): RankDefinition {
  for (let i = RANKS.length - 1; i >= 0; i--) {
    if (xp >= RANKS[i].minXp) return RANKS[i];
  }
  return RANKS[0];
}

/**
 * Calculate XP after decay for inactive users.
 */
export function calculateDecay(currentXp: number, weeksInactive: number): number {
  return Math.floor(currentXp * Math.pow(1 - WEEKLY_DECAY_RATE, weeksInactive));
}

/**
 * Award XP to a user for a specific action.
 * Creates a reputation record if one doesn't exist, then logs to the ledger.
 */
export async function awardXp(
  userId: string,
  action: string,
  metadata?: Record<string, unknown>,
): Promise<{
  totalXp: number;
  rank: RankDefinition;
}> {
  // Resolve the XP delta
  let xpDelta: number;
  if (action === 'PUZZLE_SOLVE_STREAK_BONUS' && metadata?.streak) {
    xpDelta = XP_ACTIONS.PUZZLE_SOLVE_STREAK_BONUS(metadata.streak as number);
  } else {
    const staticAction = action as keyof typeof XP_ACTIONS;
    const value = XP_ACTIONS[staticAction];
    xpDelta = typeof value === 'number' ? value : 0;
  }

  if (xpDelta === 0)
    return {
      totalXp: 0,
      rank: RANKS[0],
    };

  // Upsert reputation record
  const reputation = await prisma.doctrineReputation.upsert({
    where: {
      userId,
    },
    create: {
      userId,
      totalXp: xpDelta,
      lastActiveAt: new Date(),
    },
    update: {
      totalXp: {
        increment: xpDelta,
      },
      lastActiveAt: new Date(),
    },
  });

  // Log to ledger
  await prisma.doctrineReputationLedger.create({
    data: {
      reputationId: reputation.id,
      action,
      xpDelta,
      reason: `${action} +${xpDelta}XP`,
      metadata: metadata ? (metadata as Record<string, string | number | boolean>) : undefined,
    },
  });

  // Invalidate cache
  void invalidateCached(`doctrine:rep:${userId}`);
  void invalidateCachedPrefix('doctrine:leaderboard');

  const rank = getRank(reputation.totalXp);
  return {
    totalXp: reputation.totalXp,
    rank,
  };
}

/**
 * Get user reputation data with caching.
 */
export async function getReputation(userId: string) {
  const cacheKey = `doctrine:rep:${userId}`;
  return cached(
    cacheKey,
    60_000,
    async () => {
      const result = await fetchReputation(userId);
      return result;
    },
    {
      l2: false,
    },
  );
}

async function fetchReputation(userId: string) {
  const rep = await prisma.doctrineReputation.findUnique({
    where: {
      userId,
    },
  });

  if (!rep) {
    return {
      totalXp: 0,
      currentStreak: 0,
      longestStreak: 0,
      lastActiveAt: new Date(),
      coalitionScore: 1.0,
      sahurCount: 0,
      rank: RANKS[0],
    };
  }

  return {
    totalXp: rep.totalXp,
    currentStreak: rep.currentStreak,
    longestStreak: rep.longestStreak,
    lastActiveAt: rep.lastActiveAt,
    coalitionScore: rep.coalitionScore,
    sahurCount: rep.sahurCount,
    rank: getRank(rep.totalXp),
  };
}

/** The UTC calendar day of a puzzle date, as a whole number of days since the epoch. */
function utcDay(date: Date): number {
  return Math.floor(date.getTime() / 86_400_000);
}

/**
 * Update the puzzle streak for a correct solve of the puzzle dated `puzzleDate`.
 *
 * The streak counts consecutive puzzle DAYS, read from the member's previous correct submission
 * (`excludeSubmissionId` is the one just written). It used to read `lastActiveAt`, which `awardXp` had just set to
 * now, so the gap was always zero, the streak never reset, and every solve (every mode, every day) advanced it.
 *
 * - the previous correct solve was on the same puzzle day: the streak stands and does not advance;
 * - it was the day before: the streak advances by one;
 * - anything else (an older one, or none): the streak restarts at 1.
 *
 * `advanced` tells the caller whether this solve moved the streak, so the streak bonus is paid once per day.
 */
export async function updateStreak(
  userId: string,
  puzzleDate: Date,
  excludeSubmissionId: string,
): Promise<{ streak: number; advanced: boolean }> {
  const [rep, previous] = await Promise.all([
    prisma.doctrineReputation.findUnique({
      where: {
        userId,
      },
    }),
    prisma.doctrinePuzzleSubmission.findFirst({
      where: { userId, correct: true, id: { not: excludeSubmissionId } },
      orderBy: { puzzle: { date: 'desc' } },
      select: { puzzle: { select: { date: true } } },
    }),
  ]);

  if (!rep) return { streak: 0, advanced: false };

  const today = utcDay(puzzleDate);
  const last = previous ? utcDay(previous.puzzle.date) : null;

  if (last !== null && last >= today) {
    // Another mode of the same day (or a later day solved first): this day already counted.
    return { streak: Math.max(rep.currentStreak, 1), advanced: false };
  }
  const newStreak = last === today - 1 ? rep.currentStreak + 1 : 1;

  const longestStreak = Math.max(rep.longestStreak, newStreak);

  await prisma.doctrineReputation.update({
    where: {
      userId,
    },
    data: {
      currentStreak: newStreak,
      longestStreak,
      lastActiveAt: new Date(),
    },
  });

  void invalidateCached(`doctrine:rep:${userId}`);
  return { streak: newStreak, advanced: true };
}

/**
 * Get the reputation leaderboard.
 */
export async function getReputationLeaderboard(limit = 50, excludeUserIds: readonly string[] = []) {
  // `excludeUserIds` is the site-wide hidden set (the route reads it through `leaderboardHiddenUserIds`), the
  // same for every caller, so one entry per `limit` stays right for everyone.
  const cacheKey = `doctrine:leaderboard:rep:${limit}`;
  return cached(
    cacheKey,
    30_000,
    async () => {
      const result = await fetchLeaderboard(limit, excludeUserIds);
      return result;
    },
    {
      l2: false,
    },
  );
}

async function fetchLeaderboard(limit: number, excludeUserIds: readonly string[]) {
  const entries = await prisma.doctrineReputation.findMany({
    where: excludeUserIds.length > 0 ? { userId: { notIn: [...excludeUserIds] } } : {},
    take: limit,
    orderBy: {
      totalXp: 'desc',
    },
    include: {
      user: {
        select: {
          id: true,
          name: true,
          handle: true,
          image: true,
        },
      },
    },
  });

  return entries.map((entry, index) => ({
    rank: index + 1,
    userId: entry.userId,
    user: entry.user,
    totalXp: entry.totalXp,
    currentStreak: entry.currentStreak,
    level: getRank(entry.totalXp),
  }));
}

/**
 * Calculate coalition multiplier based on how many RMH products a user is active in.
 */
export async function calculateCoalitionScore(userId: string): Promise<number> {
  const [hasAltair, hasPuzzles, hasSliceIt, hasRmhbox, hasSafehouse] = await Promise.all([
    prisma.altairPlayer.findUnique({
      where: {
        userId,
      },
      select: {
        id: true,
      },
    }),
    prisma.dailyPuzzleScore.findFirst({
      where: {
        userId,
      },
      select: {
        id: true,
      },
    }),
    prisma.player.findFirst({
      where: {
        userId,
      },
      select: {
        id: true,
      },
    }),
    prisma.rMHboxProfile.findUnique({
      where: {
        userId,
      },
      select: {
        id: true,
      },
    }),
    prisma.doctrineAccessLog.findFirst({
      where: {
        userId,
      },
      select: {
        id: true,
      },
    }),
  ]);

  const activeProducts = [hasAltair, hasPuzzles, hasSliceIt, hasRmhbox, hasSafehouse].filter(Boolean).length;

  // 1.0x base, +0.15x per additional product, max 2.0x
  return Math.min(2.0, 1.0 + (activeProducts - 1) * 0.15);
}
