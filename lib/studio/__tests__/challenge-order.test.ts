import { beforeEach, describe, expect, it, vi } from 'vitest';

// A studio challenge hides vote counts until the result. The entry list must not give the live ranking
// away by its order: votes order it only once the challenge is finished, and the entry count is the real
// total rather than the length of the capped list.

const h = vi.hoisted(() => ({
  challenge: null as Record<string, unknown> | null,
  findMany: vi.fn(async (_a: { orderBy: unknown }) => [] as unknown[]),
  count: vi.fn(async () => 0),
}));

vi.mock('@/lib/prisma.server', () => ({
  prisma: {
    studioChallenge: {
      findUnique: async () => h.challenge,
      updateMany: async () => ({ count: 0 }),
    },
    studioChallengeEntry: {
      findMany: h.findMany,
      findFirst: async () => null,
      count: h.count,
    },
    studioChallengeVote: { findUnique: async () => null },
  },
}));
vi.mock('@/lib/notifications.server', () => ({ createNotification: vi.fn() }));
vi.mock('@/lib/storage/s3.server', () => ({ getObject: vi.fn(), objectExists: vi.fn(), putObject: vi.fn() }));

import { getChallenge } from '@/lib/studio/challenge/challenge.server';

const DAY = 86_400_000;
const entry = (id: string, voteCount: number) => ({
  id,
  userId: `u-${id}`,
  title: id,
  linkUrl: null,
  audioKey: null,
  voteCount,
  user: { id: `u-${id}`, name: id, image: null, handle: id },
});

function challengeIn(phase: 'voting' | 'finished') {
  const now = Date.now();
  h.challenge = {
    id: 'c1',
    title: 'Flip it',
    brief: '',
    sampleKey: 'studio-challenge/s.mp3',
    sampleName: 's.mp3',
    startsAt: new Date(now - 3 * DAY),
    endsAt: new Date(now - 2 * DAY),
    votingEndsAt: phase === 'voting' ? new Date(now + DAY) : new Date(now - DAY),
    winnerId: phase === 'finished' ? 'b' : null,
    finalizedAt: phase === 'finished' ? new Date(now - DAY) : null,
  };
}

beforeEach(() => {
  h.findMany.mockClear();
  h.count.mockReset();
  h.findMany.mockResolvedValue([entry('a', 0), entry('b', 0)]);
});

describe('getChallenge entry order', () => {
  it('while voting runs, lists entries in submission order and shows no counts', async () => {
    challengeIn('voting');
    h.count.mockResolvedValue(140);
    const detail = await getChallenge('c1', 'viewer');
    const { orderBy } = h.findMany.mock.calls[0]![0];
    expect(JSON.stringify(orderBy)).not.toContain('voteCount');
    expect(orderBy).toEqual([{ createdAt: 'asc' }, { id: 'asc' }]);
    expect(detail?.phase).toBe('voting');
    expect(detail?.entries.every((e) => e.voteCount === 0)).toBe(true);
    // The total, not the 2 rows the (capped) list returned.
    expect(detail?.entryCount).toBe(140);
  });

  it('once finished, ranks by votes and shows them', async () => {
    challengeIn('finished');
    h.count.mockResolvedValue(2);
    h.findMany.mockResolvedValue([entry('b', 7), entry('a', 3)]);
    const detail = await getChallenge('c1', 'viewer');
    expect(h.findMany.mock.calls[0]![0].orderBy).toEqual([{ voteCount: 'desc' }, { createdAt: 'asc' }]);
    expect(detail?.entries.map((e) => e.voteCount)).toEqual([7, 3]);
    expect(detail?.entries[0]?.isWinner).toBe(true);
  });
});
