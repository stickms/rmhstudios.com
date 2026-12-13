import { beforeEach, describe, expect, it, vi } from 'vitest';

/**
 * `rmhbox:leaderboard:fetch` goes through validated(): its rate-limit rule applies, the payload is checked, and
 * every fetch is served from one shared read per board instead of a query per packet. Match persistence records
 * only registered minigames, so an inherited name can neither be recorded nor write onto Object.prototype.
 */

const profileFindMany = vi.hoisted(() => vi.fn());
const matchCreate = vi.hoisted(() => vi.fn());
vi.mock('../prisma-client', () => ({
  getPrismaClient: () => ({
    rMHboxProfile: { findMany: profileFindMany },
    rMHboxMatch: { create: matchCreate },
    userProfile: { findMany: async () => [] },
    user: { findMany: async () => [] },
  }),
}));
vi.mock('../logger', () => ({
  logger: { error: vi.fn(), info: vi.fn(), warn: vi.fn() },
}));

import { LeaderboardService, invalidateLeaderboardBoards } from '../leaderboard';
import { resetRateLimits } from '../rate-limit';
import { config } from '../config';
import { S2C } from '../../../lib/rmhbox/events';

function profiles(n: number) {
  return Array.from({ length: n }, (_, i) => ({
    userId: `u${i}`,
    totalWins: 100 - i,
    totalGamesPlayed: 200 - i,
    totalScore: 1000 - i,
    user: { name: `Player ${i}`, image: null },
  }));
}

let nextSocket = 0;
function connect() {
  nextSocket += 1;
  let handler: ((p: unknown) => void) | undefined;
  const socket = {
    id: `sock-${nextSocket}`,
    data: { userId: `user-${nextSocket}` },
    on: (e: string, fn: (p: unknown) => void) => {
      if (e === 'rmhbox:leaderboard:fetch') handler = fn;
    },
    emit: vi.fn(),
  };
  new LeaderboardService().handleConnection(socket as never);
  return {
    socket,
    fetch: (p?: unknown) => handler!(p),
    data: () =>
      socket.emit.mock.calls.filter((c) => c[0] === S2C.LEADERBOARD_DATA).map((c) => c[1]) as Array<{
        entries: Array<{ rank: number; userId: string; value: number }>;
        metric: string;
      }>,
    errors: () =>
      socket.emit.mock.calls.filter((c) => c[0] === S2C.ERROR).map((c) => (c[1] as { code: string }).code),
  };
}

beforeEach(() => {
  resetRateLimits();
  invalidateLeaderboardBoards();
  profileFindMany.mockReset();
  profileFindMany.mockResolvedValue(profiles(50));
  matchCreate.mockReset();
});

describe('rmhbox:leaderboard:fetch', () => {
  it('serves the default score board to a fetch with no payload (the lobby panel sends none)', async () => {
    const a = connect();
    a.fetch(undefined);
    a.fetch(null);
    await vi.waitFor(() => expect(a.data()).toHaveLength(2));
    for (const d of a.data()) {
      expect(d.metric).toBe('score');
      expect(d.entries).toHaveLength(20);
      expect(d.entries[0]).toMatchObject({ rank: 1, userId: 'u0', value: 1000 });
    }
    expect(a.errors()).toEqual([]);
  });

  it('reads each board once per window, whoever asks and at whatever length', async () => {
    const a = connect();
    const b = connect();
    a.fetch({ metric: 'wins', limit: 5 });
    b.fetch({ metric: 'wins', limit: 50 });
    a.fetch({ metric: 'wins' });
    await vi.waitFor(() => expect(a.data().length + b.data().length).toBe(3));
    expect(profileFindMany).toHaveBeenCalledTimes(1);
    expect(a.data()[0]!.entries).toHaveLength(5);
    expect(b.data()[0]!.entries).toHaveLength(50);
    expect(a.data()[0]!.entries.map((e) => e.value)).toEqual([100, 99, 98, 97, 96]);
    // Another metric is its own read.
    b.fetch({ metric: 'games' });
    await vi.waitFor(() => expect(b.data()).toHaveLength(2));
    expect(profileFindMany).toHaveBeenCalledTimes(2);
  });

  it('does not remember a failed read', async () => {
    profileFindMany.mockRejectedValueOnce(new Error('pool exhausted'));
    const a = connect();
    a.fetch({});
    await vi.waitFor(() => expect(a.data()).toHaveLength(1));
    expect(a.data()[0]!.entries).toEqual([]);
    a.fetch({});
    await vi.waitFor(() => expect(a.data()).toHaveLength(2));
    expect(a.data()[1]!.entries).toHaveLength(20);
    expect(profileFindMany).toHaveBeenCalledTimes(2);
  });

  it('rate-limits one socket by the configured rule', async () => {
    const max = config.SOCKET_RATE_LIMITS['rmhbox:leaderboard:fetch']!.max;
    const a = connect();
    for (let i = 0; i < max + 25; i += 1) a.fetch({ metric: 'score' });
    await vi.waitFor(() => expect(a.data()).toHaveLength(max));
    expect(a.errors()).toEqual(Array(25).fill('RATE_LIMITED'));
    expect(profileFindMany).toHaveBeenCalledTimes(1);
  });

  it('refuses a payload outside the schema without reading anything', async () => {
    const a = connect();
    a.fetch({ metric: 'totalScore; drop' });
    a.fetch({ limit: 5000 });
    a.fetch({ limit: 0 });
    a.fetch('wins');
    expect(a.errors()).toEqual(['INVALID_PAYLOAD', 'INVALID_PAYLOAD', 'INVALID_PAYLOAD', 'INVALID_PAYLOAD']);
    await Promise.resolve();
    expect(profileFindMany).not.toHaveBeenCalled();
  });
});

describe('persistMatchResults', () => {
  it('records nothing for an id that is not a registered minigame, and leaves Object.prototype alone', async () => {
    const before = Object.getOwnPropertyNames(Object.prototype).sort();
    const players = new Map([['u1', { userId: 'u1', userName: 'Solo' }]]);
    const results = {
      rankings: [{ userId: 'u1', userName: 'Solo', score: 0, rank: 1, deltas: {} }],
      awards: [],
      gameSpecificData: {},
      duration: 60_000,
    };
    const service = new LeaderboardService();
    for (const id of ['__proto__', 'constructor', 'toString', 'hasOwnProperty', 'not-a-game']) {
      await service.persistMatchResults('LOBBY1', id, results as never, players as never, null);
    }
    expect(matchCreate).not.toHaveBeenCalled();
    expect(profileFindMany).not.toHaveBeenCalled();
    expect(Object.getOwnPropertyNames(Object.prototype).sort()).toEqual(before);
    expect(({} as Record<string, unknown>).gamesPlayed).toBeUndefined();
  });
});
