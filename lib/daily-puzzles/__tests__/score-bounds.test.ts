/**
 * A Daily Puzzles score is held to what an honest run of that day could produce: a real day inside the window the
 * puzzle read serves, no more than the mode awards, and a Lights Out solve in no fewer presses than the board needs.
 */
import { beforeEach, describe, expect, it, vi } from 'vitest';

const h = vi.hoisted(() => ({
  findUnique: vi.fn(async (_args: unknown) => null as unknown),
  create: vi.fn(async (_args: unknown) => ({})),
  update: vi.fn(async (_args: unknown) => ({})),
}));

vi.mock('@/lib/auth', () => ({
  auth: { api: { getSession: async () => ({ user: { id: 'ana' }, session: {} }) } },
}));
vi.mock('@/lib/prisma.server', () => ({
  prisma: { dailyPuzzleScore: { findUnique: h.findUnique, create: h.create, update: h.update } },
}));
vi.mock('@/lib/cached.server', async (importOriginal) => ({
  ...(await importOriginal<typeof import('@/lib/cached.server')>()),
  invalidateCached: vi.fn(async () => undefined),
}));
vi.mock('@/lib/quests/engine.server', () => ({ recordGamePlay: vi.fn(async () => undefined) }));

import { route } from '@/lib/daily-puzzles/api/daily-puzzles.score.server';
import {
  DAILY_MODE_MAX_SCORE,
  SCORE_MAX_PAST_DAYS,
  lightsOutMinimumMoves,
  scoreDayRefusal,
} from '@/lib/daily-puzzles/score-bounds';
import { puzzleDayOf } from '@/lib/daily-puzzles/reports';
import { addDays } from '@/lib/calendar/tz';
import { getDateSeed, createSeededRng } from '@/lib/lights-out/seed';
import { getDailyShape } from '@/lib/lights-out/shapes';
import { generatePuzzle, getOptimalMoves } from '@/lib/lights-out/lights-out';

let n = 0;
const post = (body: unknown) =>
  route.handlers.POST!({
    request: new Request('https://rmhstudios.com/api/daily-puzzles/score', {
      method: 'POST',
      headers: {
        'cf-connecting-ip': `10.1.0.${++n}`,
        cookie: 'better-auth.session_token=abc',
        'content-type': 'application/json',
      },
      body: JSON.stringify(body),
    }),
    params: {},
  });

beforeEach(() => {
  h.findUnique.mockClear();
  h.create.mockClear();
  h.update.mockClear();
});

describe('scoreDayRefusal', () => {
  // 17:00Z on 2026-12-09 is noon in New York.
  const NOW = Date.parse('2026-12-09T17:00:00Z');

  it('takes today and the window behind it', () => {
    expect(scoreDayRefusal('2026-12-09', NOW)).toBeNull();
    expect(scoreDayRefusal(addDays('2026-12-09', -SCORE_MAX_PAST_DAYS), NOW)).toBeNull();
  });

  it('refuses a day past the window, a day ahead, and a day that does not exist', () => {
    expect(scoreDayRefusal(addDays('2026-12-09', -SCORE_MAX_PAST_DAYS - 1), NOW)).toBe('too-old');
    expect(scoreDayRefusal('2025-01-01', NOW)).toBe('too-old');
    expect(scoreDayRefusal('2026-12-10', NOW)).toBe('future');
    expect(scoreDayRefusal('2026-11-31', NOW)).toBe('invalid');
    expect(scoreDayRefusal('2026-12-9', NOW)).toBe('invalid');
  });

  it('lets a caller allow a local day one ahead, never two', () => {
    expect(scoreDayRefusal('2026-12-10', NOW, 1)).toBeNull();
    expect(scoreDayRefusal('2026-12-11', NOW, 1)).toBe('future');
  });
});

describe('lightsOutMinimumMoves', () => {
  it('is the optimum of the board the game builds for that date', () => {
    for (let i = 0; i < 40; i++) {
      const key = addDays('2026-10-01', i);
      const [y, m, d] = key.split('-').map(Number);
      const seed = getDateSeed(new Date(y!, m! - 1, d!));
      const shape = getDailyShape(seed);
      const expected = getOptimalMoves(generatePuzzle(createSeededRng(seed), shape), shape);
      expect(lightsOutMinimumMoves(key)).toBe(expected);
      expect(expected).toBeGreaterThanOrEqual(1);
    }
  });
});

describe('POST /api/daily-puzzles/score bounds', () => {
  const today = () => puzzleDayOf(Date.now());

  it('refuses a Lights Out solve in fewer presses than the board needs, and takes one at the optimum', async () => {
    const fewest = lightsOutMinimumMoves(today())!;
    // `generatePuzzle` never makes a board that clears in fewer than two presses.
    expect(fewest).toBeGreaterThanOrEqual(2);
    const tooFew = await post({ gameMode: 'lights-out', dateKey: today(), moves: fewest - 1 });
    expect(tooFew.status).toBe(400);
    expect(h.create).not.toHaveBeenCalled();

    const atOptimum = await post({ gameMode: 'lights-out', dateKey: today(), moves: fewest });
    expect(atOptimum.status).toBe(200);
    expect(h.create).toHaveBeenCalledTimes(1);
  });

  it('still takes a give-up without a move count', async () => {
    const res = await post({ gameMode: 'lights-out', dateKey: today(), dnf: true });
    expect(res.status).toBe(200);
  });

  it('refuses a score above what the mode awards', async () => {
    for (const [mode, max] of Object.entries(DAILY_MODE_MAX_SCORE)) {
      const over = await post({ gameMode: mode, dateKey: today(), score: max + 1 });
      expect(over.status).toBe(400);
    }
    expect(h.create).not.toHaveBeenCalled();
    const top = await post({ gameMode: 'impostor', dateKey: today(), score: 100 });
    expect(top.status).toBe(200);
  });

  it('refuses a back-filled day past the window and a day that does not exist', async () => {
    const old = await post({ gameMode: 'alibi', dateKey: addDays(today(), -SCORE_MAX_PAST_DAYS - 1), score: 100 });
    expect(old.status).toBe(400);
    const fake = await post({ gameMode: 'alibi', dateKey: '2026-02-30', score: 100 });
    expect(fake.status).toBe(400);
    expect(h.findUnique).not.toHaveBeenCalled();
  });
});
