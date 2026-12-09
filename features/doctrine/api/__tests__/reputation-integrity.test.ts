/**
 * Doctrine reputation integrity.
 *
 * The properties: a puzzle score never exceeds `difficulty * 100 + 500` whatever time is claimed, and the submit route
 * refuses a negative time before scoring; a reaction to an incident pays XP (and writes a ledger row) once, however
 * often it is re-sent or changed; the puzzle streak counts consecutive puzzle days (a second mode the same day does not
 * advance it, the next day does, a gap restarts it at 1). In-memory stand-ins, no database.
 */
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { handlersOf } from '@/lib/__tests__/api-handlers-of';

const h = vi.hoisted(() => {
  const state = {
    reactions: new Set<string>(),
    ledger: 0,
    rep: { id: 'rep-1', totalXp: 0, currentStreak: 0, longestStreak: 0, lastActiveAt: new Date() },
    previousSolve: null as null | { puzzle: { date: Date } },
    streakWrites: [] as unknown[],
  };
  const prisma = {
    doctrineReaction: {
      create: vi.fn(async ({ data }: { data: { userId: string; incidentId: string } }) => {
        const key = `${data.userId}:${data.incidentId}`;
        if (state.reactions.has(key)) throw Object.assign(new Error('unique'), { code: 'P2002' });
        state.reactions.add(key);
        return { id: key };
      }),
      update: vi.fn(async () => ({})),
      upsert: vi.fn(async () => ({})),
    },
    doctrineReputation: {
      upsert: vi.fn(async () => state.rep),
      findUnique: vi.fn(async () => state.rep),
      update: vi.fn(async (args: unknown) => {
        state.streakWrites.push(args);
        return state.rep;
      }),
    },
    doctrineReputationLedger: {
      create: vi.fn(async () => {
        state.ledger += 1;
        return {};
      }),
    },
    doctrinePuzzleSubmission: {
      findFirst: vi.fn(async () => state.previousSolve),
      findUnique: vi.fn(async () => null),
    },
    doctrinePuzzle: { findUnique: vi.fn(async () => null) },
  };
  return { state, prisma };
});

vi.mock('@/lib/prisma.server', () => ({ prisma: h.prisma }));
vi.mock('@/lib/auth', () => ({
  auth: { api: { getSession: async () => ({ user: { id: 'member' }, session: {} }) } },
}));
vi.mock('@/lib/rate-limit.server', () => ({ withRateLimitAsync: async () => null }));
vi.mock('@/lib/cached.server', async (importOriginal) => ({
  ...(await importOriginal<typeof import('@/lib/cached.server')>()),
  invalidateCached: async () => undefined,
  invalidateCachedPrefix: async () => undefined,
  invalidateTag: async () => undefined,
}));

import { calculateScore } from '@features/doctrine/engine/puzzle-engine';
import { updateStreak } from '@features/doctrine/engine/reputation';
import { route as reactions } from '@features/doctrine/api/doctrine.reactions.server';
import { route as submit } from '@features/doctrine/api/doctrine.puzzles.submit.server';

const post = (route: Parameters<typeof handlersOf>[0], path: string, body: unknown) =>
  handlersOf(route).POST!({
    params: {},
    request: new Request(`https://rmhstudios.com${path}`, {
      method: 'POST',
      headers: {
        cookie: 'better-auth.session_token=abc',
        'content-type': 'application/json',
        'cf-connecting-ip': `${Math.random()}`,
      },
      body: JSON.stringify(body),
    }),
  });

beforeEach(() => {
  h.state.reactions.clear();
  h.state.ledger = 0;
  h.state.rep = { id: 'rep-1', totalXp: 0, currentStreak: 0, longestStreak: 0, lastActiveAt: new Date() };
  h.state.previousSolve = null;
  h.state.streakWrites = [];
});

describe('the puzzle score', () => {
  it('never exceeds difficulty * 100 + 500, whatever time or attempts are claimed', () => {
    for (const timeMs of [-2_147_483_648, -1, 0, Number.NaN, Number.NEGATIVE_INFINITY, 3_600_000]) {
      for (const attempts of [-5, 0, 1, Number.NaN]) {
        const score = calculateScore(timeMs, attempts, 5, true);
        expect(score).toBeGreaterThanOrEqual(0);
        expect(score).toBeLessThanOrEqual(5 * 100 + 500);
      }
    }
  });

  it('is refused at the route for a negative time or zero attempts', async () => {
    for (const body of [
      { puzzleId: 'p1', answer: 'x', timeMs: -2_147_483_648, attempts: 1 },
      { puzzleId: 'p1', answer: 'x', timeMs: 1000, attempts: 0 },
      { puzzleId: 'p1', answer: 'x', timeMs: 1.5, attempts: 1 },
    ]) {
      const res = await post(submit, '/api/doctrine/puzzles/submit', body);
      expect(res.status).toBe(400);
    }
    expect(h.prisma.doctrinePuzzle.findUnique).not.toHaveBeenCalled();
  });
});

describe('an incident reaction', () => {
  it('pays XP and writes a ledger row once, however often it is re-sent or changed', async () => {
    for (const reaction of ['FIRE', 'FIRE', 'MID', 'TUNG']) {
      const res = await post(reactions, '/api/doctrine/reactions', { reaction, incidentId: 'inc-1' });
      expect(res.status).toBe(200);
    }
    expect(h.state.ledger).toBe(1);
    expect(h.prisma.doctrineReaction.update).toHaveBeenCalledTimes(3);
    await post(reactions, '/api/doctrine/reactions', { reaction: 'FIRE', incidentId: 'inc-2' });
    expect(h.state.ledger).toBe(2);
  });
});

describe('the puzzle streak', () => {
  const day = (iso: string) => new Date(`${iso}T00:00:00Z`);

  it('starts at 1 on a first solve', async () => {
    expect(await updateStreak('member', day('2026-12-09'), 's1')).toEqual({ streak: 1, advanced: true });
  });

  it('does not advance on a second mode the same day', async () => {
    h.state.rep.currentStreak = 4;
    h.state.previousSolve = { puzzle: { date: day('2026-12-09') } };
    expect(await updateStreak('member', day('2026-12-09'), 's2')).toEqual({ streak: 4, advanced: false });
    expect(h.state.streakWrites).toHaveLength(0);
  });

  it('advances on the next day', async () => {
    h.state.rep.currentStreak = 4;
    h.state.previousSolve = { puzzle: { date: day('2026-12-08') } };
    expect(await updateStreak('member', day('2026-12-09'), 's3')).toEqual({ streak: 5, advanced: true });
  });

  it('restarts at 1 after a gap of two days or more', async () => {
    h.state.rep.currentStreak = 40;
    h.state.rep.longestStreak = 40;
    h.state.previousSolve = { puzzle: { date: day('2026-11-20') } };
    expect(await updateStreak('member', day('2026-12-09'), 's4')).toEqual({ streak: 1, advanced: true });
  });
});
