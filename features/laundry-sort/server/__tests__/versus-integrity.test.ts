/**
 * The versus socket holds a client's report to what the match could have produced, and writes one result per account
 * with a win only for an unshared first place.
 */
import { beforeEach, describe, expect, it, vi } from 'vitest';

const db = vi.hoisted(() => ({
  findMany: vi.fn(async (_args: unknown) => [] as unknown[]),
  update: vi.fn(async (_args: unknown) => ({})),
  create: vi.fn(async (_args: unknown) => ({})),
}));
vi.mock('../../../../server/socket-server/db-client', () => ({
  getDb: () => ({
    laundryPlayer: { findMany: db.findMany, update: db.update, create: db.create },
  }),
}));

import { persistVersusResults, sanitizeReport } from '../handlers';
import { DIFFICULTIES, MATCH_DURATIONS, maxDropsBy, scoreCeiling } from '../../engine/constants';
import { buildDropSchedule } from '../../engine/match';
import type { FinalStanding } from '../../engine/net/events';

const START = 1_000_000;
const MATCH = { startedAt: START, durationSec: 60, difficulty: 'standard' as const };

describe('maxDropsBy', () => {
  it('is an upper bound on the real drop schedule at every moment, for every shape', () => {
    for (const difficulty of DIFFICULTIES) {
      for (const duration of MATCH_DURATIONS) {
        for (const seed of [1, 7, 42, 0xdeadbeef, 123_456_789]) {
          const drops = buildDropSchedule(seed, duration, difficulty);
          for (let t = 0; t <= duration; t += 0.5) {
            const dropped = drops.filter((d) => d.at <= t).length;
            expect(maxDropsBy(t, duration, difficulty)).toBeGreaterThanOrEqual(dropped);
          }
        }
      }
    }
  });

  it('stops growing at the match duration', () => {
    expect(maxDropsBy(10_000, 60, 'frantic')).toBe(maxDropsBy(60, 60, 'frantic'));
  });
});

describe('sanitizeReport', () => {
  it('turns an instant FINISH claiming a million points into nothing', () => {
    const r = sanitizeReport({ score: 1_000_000, sorted: 0, bestCombo: 9_999 }, MATCH, START + 100);
    expect(r.score).toBe(0);
    expect(r.bestCombo).toBe(0);
  });

  it('bounds the counts by what can have dropped so far', () => {
    const now = START + 5_000;
    const cap = maxDropsBy(7, 60, 'standard');
    const r = sanitizeReport({ score: 999_999, sorted: 10_000, wrong: 10_000, missed: 10_000 }, MATCH, now);
    expect(r.sorted).toBe(cap);
    expect(r.wrong).toBe(0);
    expect(r.missed).toBe(0);
    expect(r.score).toBe(scoreCeiling(cap));
  });

  it('bounds the score by the sorts and the combos by the sorts', () => {
    const r = sanitizeReport({ score: 50_000, sorted: 3, combo: 50, bestCombo: 50 }, MATCH, START + 30_000);
    expect(r.score).toBe(scoreCeiling(3));
    expect(r.combo).toBe(3);
    expect(r.bestCombo).toBe(3);
  });

  it('passes an honest report through unchanged', () => {
    const honest = { score: 2_400, combo: 4, sorted: 18, wrong: 2, missed: 3, bestCombo: 9 };
    expect(sanitizeReport(honest, MATCH, START + 40_000)).toEqual(honest);
  });

  it('still rejects junk', () => {
    const r = sanitizeReport({ score: -5, sorted: Number.NaN, wrong: '7' }, MATCH, START + 40_000);
    expect(r).toEqual({ score: 0, combo: 0, sorted: 0, wrong: 0, missed: 0, bestCombo: 0 });
  });
});

function standing(userId: string, place: number, score: number, socketId = `s-${userId}-${place}`): FinalStanding {
  return {
    socketId,
    userId,
    name: userId,
    avatarUrl: null,
    score,
    sorted: 10,
    wrong: 0,
    missed: 0,
    bestCombo: 5,
    place,
  };
}

function wins(): Record<string, number> {
  const out: Record<string, number> = {};
  for (const [args] of db.create.mock.calls as [{ data: { userId: string; versusWins: number } }][]) {
    out[args.data.userId] = args.data.versusWins;
  }
  return out;
}

describe('persistVersusResults', () => {
  beforeEach(() => {
    db.findMany.mockClear();
    db.update.mockClear();
    db.create.mockClear();
  });

  it('records nothing for a room of one account seated twice', async () => {
    await persistVersusResults([standing('alice', 1, 900, 'tab-1'), standing('alice', 2, 0, 'tab-2')]);
    expect(db.findMany).not.toHaveBeenCalled();
    expect(db.create).not.toHaveBeenCalled();
    expect(db.update).not.toHaveBeenCalled();
  });

  it('records nothing for one account against a guest', async () => {
    await persistVersusResults([standing('alice', 1, 900), standing('guest', 2, 0)]);
    expect(db.create).not.toHaveBeenCalled();
  });

  it('writes one row per account, from its best seat', async () => {
    await persistVersusResults([
      standing('alice', 1, 900, 'tab-1'),
      standing('bob', 2, 500),
      standing('alice', 3, 100, 'tab-2'),
    ]);
    expect(db.create).toHaveBeenCalledTimes(2);
    expect(wins()).toEqual({ alice: 1, bob: 0 });
  });

  it('pays no win for a shared first place', async () => {
    await persistVersusResults([standing('alice', 1, 900), standing('bob', 1, 900)]);
    expect(db.create).toHaveBeenCalledTimes(2);
    expect(wins()).toEqual({ alice: 0, bob: 0 });
  });
});
