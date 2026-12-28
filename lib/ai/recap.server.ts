/**
 * "Your week on RMH" — a personalized weekly recap.
 *
 * Aggregates a user's last-7-day activity and (optionally) generates a short,
 * upbeat narrative via the configured DeepSeek key. Falls back to a templated
 * blurb when the AI isn't configured.
 */

import OpenAI from 'openai';
import { DEEPSEEK_FLASH } from '@/lib/ai/deepseek-models';
import { prisma } from '@/lib/prisma.server';
import { getStreak } from '@/lib/streak.server';
import { DAY_MS, SLOT_HOURS, sortMarks, WEEK_DAYS, type MarkKind, type Marks } from '@/lib/wrapped/marks';
import { markRows } from '@/lib/wrapped/marks.server';
import { meteredAiFetch } from './metered-fetch.server';

const deepseek = new OpenAI({ fetch: meteredAiFetch('recap'),
  apiKey: process.env.DEEPSEEK_API_KEY || 'missing',
  baseURL: 'https://api.deepseek.com/v1',
  maxRetries: 1,
});

export interface WeeklyRecap {
  rangeStart: string;
  rangeEnd: string;
  posts: number;
  likesReceived: number;
  commentsReceived: number;
  newFollowers: number;
  achievementsUnlocked: number;
  streak: number;
  topPost: { id: string; content: string; likeCount: number } | null;
  blurb: string;
  /** `template` only repeats the numbers beside it, so the page leaves it out. */
  blurbSource: 'ai' | 'template';
  /** When each thing happened, in two-hour slots from `rangeStart`. */
  marks: Marks;
  /** The same counts for the seven days before. */
  before: Record<MarkKind, number>;
}

export async function generateWeeklyRecap(userId: string): Promise<WeeklyRecap> {
  const now = new Date();
  // Seven whole UTC days, today the last of them, so a day on the page is a day.
  const start = new Date((Math.floor(now.getTime() / DAY_MS) - (WEEK_DAYS - 1)) * DAY_MS);
  const weekBefore = new Date(start.getTime() - WEEK_DAYS * DAY_MS);

  const [rows, posts, likesReceived, commentsReceived, newFollowers, achievements, topPost, streak] =
    await Promise.all([
      markRows(userId, weekBefore, now, start, SLOT_HOURS * 3600),
      prisma.rMHark.count({ where: { userId, deletedAt: null, createdAt: { gte: start } } }),
      prisma.rMHarkLike.count({ where: { rmhark: { userId }, createdAt: { gte: start } } }),
      prisma.rMHarkComment.count({
        where: { rmhark: { userId }, createdAt: { gte: start }, NOT: { userId } },
      }),
      prisma.follow.count({ where: { followingId: userId, createdAt: { gte: start } } }),
      prisma.userAchievement.count({ where: { userId, unlockedAt: { gte: start } } }),
      prisma.rMHark.findFirst({
        where: { userId, deletedAt: null, createdAt: { gte: start } },
        orderBy: { likeCount: 'desc' },
        select: { id: true, content: true, likeCount: true },
      }),
      getStreak(userId),
    ]);

  const stats = {
    posts,
    likesReceived,
    commentsReceived,
    newFollowers,
    achievementsUnlocked: achievements,
    streak: streak.current,
  };

  let blurb = templatedBlurb(stats);
  let blurbSource: WeeklyRecap['blurbSource'] = 'template';
  if (process.env.DEEPSEEK_API_KEY) {
    try {
      const res = await deepseek.chat.completions.create({
        ...DEEPSEEK_FLASH,
        messages: [
          {
            role: 'system',
            content:
              'You write short, warm, upbeat weekly recap blurbs (2-3 sentences) for a social/gaming platform called RMH Studios. Use the stats provided. Be encouraging and specific, never generic filler. No emojis-only output; 1-2 emojis max. Do not invent numbers.',
          },
          {
            role: 'user',
            content: `Write a recap from these weekly stats: ${JSON.stringify(stats)}`,
          },
        ],
        max_tokens: 160,
        temperature: 0.7,
        stream: false,
      });
      const written = res.choices[0]?.message?.content?.trim();
      if (written) [blurb, blurbSource] = [written, 'ai'];
    } catch {
      // keep templated blurb
    }
  }

  return {
    rangeStart: start.toISOString(),
    rangeEnd: now.toISOString(),
    ...stats,
    topPost: topPost ?? null,
    blurb,
    blurbSource,
    ...sortMarks(rows),
  };
}

function templatedBlurb(s: {
  posts: number;
  likesReceived: number;
  newFollowers: number;
  streak: number;
}): string {
  if (s.posts === 0 && s.likesReceived === 0 && s.newFollowers === 0) {
    return 'Quiet week! Drop a post or jump into a game to get things rolling.';
  }
  const bits: string[] = [];
  if (s.posts) bits.push(`${s.posts} post${s.posts === 1 ? '' : 's'}`);
  if (s.likesReceived) bits.push(`${s.likesReceived} like${s.likesReceived === 1 ? '' : 's'}`);
  if (s.newFollowers) bits.push(`${s.newFollowers} new follower${s.newFollowers === 1 ? '' : 's'}`);
  return `Nice week — ${bits.join(', ')}${s.streak ? `, and a ${s.streak}-day streak going` : ''}. Keep it up! 🎉`;
}
