/**
 * Social XP is paid once per target and under a daily cap (`lib/xp/social-xp.server.ts`).
 *
 * The properties: a like, unlike, like of one post pays once; a follow, unfollow, follow pays once; a single-select
 * poll vote flipped A, B, A pays once (through the real vote route); a member's social grants stop at the daily cap
 * however many targets they spread across. Redis is absent, so the in-process limiter answers, as it does in dev.
 */
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { handlersOf } from '@/lib/__tests__/api-handlers-of';

const h = vi.hoisted(() => ({ awardXp: vi.fn(async () => 1) }));

const prisma = vi.hoisted(() => ({
  rMHarkPollOption: { findUnique: vi.fn(), findMany: vi.fn(), updateMany: vi.fn(), update: vi.fn() },
  rMHarkPollVote: {
    findUnique: vi.fn(),
    findMany: vi.fn(),
    findFirst: vi.fn(),
    create: vi.fn(),
    delete: vi.fn(),
    deleteMany: vi.fn(),
  },
  rMHarkPoll: { findUnique: vi.fn() },
  rMHark: { findUnique: vi.fn() },
  $transaction: vi.fn(),
}));

vi.mock('@/lib/prisma.server', () => ({ prisma }));
vi.mock('@/lib/redis.server', () => ({ redisRateLimit: async () => null }));
vi.mock('@/lib/xp/engine.server', () => ({ awardXp: h.awardXp }));
vi.mock('@/lib/achievements/engine.server', () => ({ grantAchievement: vi.fn(async () => undefined) }));
vi.mock('@/lib/quests/engine.server', () => ({ progressQuests: vi.fn(async () => undefined) }));
vi.mock('@/lib/webhooks/emit.server', () => ({ emitWebhookEvent: vi.fn(async () => undefined) }));
vi.mock('@/lib/jobs/boss.server', () => ({ getBoss: async () => null, PROGRESSION_QUEUE: 'progression' }));
vi.mock('@/lib/db/advisory-lock.server', () => ({ lockKey: vi.fn(async () => undefined) }));
vi.mock('@/lib/auth', () => ({
  auth: { api: { getSession: async () => ({ user: { id: 'voter' }, session: {} }) } },
}));
vi.mock('@/lib/rate-limit.server', () => ({
  withRateLimitAsync: async () => null,
  checkRateLimit: async () => ({ allowed: true, retryAfter: 0 }),
}));
vi.mock('@/lib/feed/audience.server', () => ({
  canReadPostThread: async () => true,
  canViewPost: async () => true,
  canReadThread: async () => true,
}));
vi.mock('@/lib/feed/ranked-poll.server', () => ({ resolveEndedResult: async () => null }));

import { runProgression } from '@/lib/social/engagement-effects.server';
import { claimSocialXp, SOCIAL_XP_DAILY_GRANTS } from '@/lib/xp/social-xp.server';

let user = 0;
/** A fresh member per test: the in-process limiter outlives a test. */
const nextUser = () => `member-${++user}`;

beforeEach(() => {
  h.awardXp.mockClear();
});

describe('social XP through runProgression', () => {
  it('pays a like of one post once, however often it is undone and redone', async () => {
    const actorId = nextUser();
    for (let i = 0; i < 5; i++) {
      await runProgression({ actorId, xp: 5, xpOnce: { kind: 'like', targetId: 'post-1' } });
    }
    expect(h.awardXp).toHaveBeenCalledTimes(1);
    await runProgression({ actorId, xp: 5, xpOnce: { kind: 'like', targetId: 'post-2' } });
    expect(h.awardXp).toHaveBeenCalledTimes(2);
  });

  it('pays a follow of one member once', async () => {
    const actorId = nextUser();
    for (let i = 0; i < 3; i++) {
      await runProgression({ actorId, xp: 5, xpOnce: { kind: 'follow', targetId: 'someone' } });
    }
    expect(h.awardXp).toHaveBeenCalledTimes(1);
  });

  it('stops at the daily cap across distinct targets', async () => {
    const actorId = nextUser();
    for (let i = 0; i < SOCIAL_XP_DAILY_GRANTS + 20; i++) {
      await runProgression({ actorId, xp: 5, xpOnce: { kind: 'like', targetId: `post-${i}` } });
    }
    expect(h.awardXp).toHaveBeenCalledTimes(SOCIAL_XP_DAILY_GRANTS);
  });

  it('toggling a target that already paid does not use up the day', async () => {
    const actorId = nextUser();
    expect(await claimSocialXp(actorId, { kind: 'poll', targetId: 'p' })).toBe(true);
    for (let i = 0; i < SOCIAL_XP_DAILY_GRANTS * 2; i++) await claimSocialXp(actorId, { kind: 'poll', targetId: 'p' });
    expect(await claimSocialXp(actorId, { kind: 'poll', targetId: 'q' })).toBe(true);
  });
});

describe('a single-select poll vote flipped A, B, A', () => {
  const optionRow = (id: string) => ({
    id,
    poll: {
      rmheetId: 'post1',
      multiSelect: false,
      ranked: false,
      id: 'poll1',
      closesAt: null,
      closedAt: null,
      correctOptionId: null,
      explanation: null,
    },
  });
  const vote = async (optionId: string) => {
    prisma.rMHarkPollOption.findUnique.mockResolvedValue(optionRow(optionId));
    const { route } = await import('@/lib/feed/api/rmharks.$id.vote.server');
    return handlersOf(route).POST!({
      params: { id: 'post1' },
      request: new Request('https://x.test/api/rmharks/post1/vote', {
        method: 'POST',
        headers: {
          cookie: 'better-auth.session_token=abc',
          'content-type': 'application/json',
          'cf-connecting-ip': '1.2.3.4',
        },
        body: JSON.stringify({ optionId }),
      }),
    });
  };

  beforeEach(() => {
    // The voter's vote is always on the other option, so each request is a cast, never a toggle off.
    prisma.rMHarkPollVote.findUnique.mockResolvedValue(null);
    prisma.rMHarkPollVote.findFirst.mockResolvedValue(null);
    prisma.rMHarkPollVote.findMany.mockResolvedValue([]);
    prisma.rMHarkPollOption.findMany.mockResolvedValue([
      { id: 'a', voteCount: 1 },
      { id: 'b', voteCount: 0 },
    ]);
    prisma.rMHarkPoll.findUnique.mockResolvedValue({ closesAt: null, closedAt: null });
    prisma.$transaction.mockImplementation(async (fn: (t: unknown) => unknown) =>
      fn({
        rMHarkPoll: prisma.rMHarkPoll,
        rMHarkPollOption: prisma.rMHarkPollOption,
        rMHarkPollVote: prisma.rMHarkPollVote,
      }),
    );
  });

  it('pays the vote once', async () => {
    for (const option of ['a', 'b', 'a']) expect((await vote(option)).status).toBe(200);
    expect(h.awardXp).toHaveBeenCalledTimes(1);
  });
});
