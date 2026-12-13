/**
 * Slice It — `/api/slice-it/daily/submit` takes the day's one attempt through the score route's checks.
 *
 * The properties: a typed-in score above the song's ceiling, a combo the chart cannot hold, a run with no run token,
 * a token for another song and a run that finished before the song could play are all refused with nothing filed and
 * no Arcade report; an honest run is filed and reported once. In-memory stand-ins, no database.
 */

import { beforeEach, describe, expect, it, vi } from 'vitest';

const h = vi.hoisted(() => {
  const calls: [string, unknown][] = [];
  const stub = (label: string, result?: (args: unknown) => unknown) =>
    vi.fn(async (args: unknown) => {
      calls.push([label, args]);
      return result ? result(args) : null;
    });
  /** 400 taps, one every 0.4 s, on the day's chart. */
  const notes = Array.from({ length: 400 }, (_, i) => ({ id: `c${i}`, time: i * 0.4, lane: i % 2, type: 'TAP' }));
  const prismaMock = {
    chart: {
      findMany: stub('chart.findMany', () => [
        {
          id: 'chart-1',
          songId: 'song-1',
          difficulty: 'normal',
          song: { title: 'Song', artist: 'Artist', coverUrl: null, duration: 180 },
        },
      ]),
      findUnique: stub('chart.findUnique', () => ({ notes })),
    },
    song: { findUnique: stub('song.findUnique', () => ({ analysisData: null })) },
    sliceDailyEntry: {
      create: stub('sliceDailyEntry.create', () => ({ id: 'entry-1' })),
      count: stub('sliceDailyEntry.count', () => 0),
    },
  };
  return { calls, prismaMock, getSession: vi.fn(), reported: [] as unknown[] };
});

vi.mock('@/lib/auth', () => ({ auth: { api: { getSession: (...a: unknown[]) => h.getSession(...a) } } }));
vi.mock('@/lib/prisma.server', () => ({ prisma: h.prismaMock }));
vi.mock('@/lib/rate-limit.server', () => ({ withRateLimitAsync: async () => null }));
vi.mock('@/lib/game/results.server', () => ({
  reportGameResult: async (_userId: string, result: unknown) => {
    h.reported.push(result);
  },
}));
vi.mock('@/lib/game/leaderboard-privacy.server', () => ({ leaderboardHiddenUserIds: async () => new Set<string>() }));

import { handlersOf } from '@/lib/__tests__/api-handlers-of';
import { route } from '@features/slice-it/api/slice-it.daily.submit.server';
import { issueRunToken } from '@features/slice-it/engine/run-token.server';

const handlers = handlersOf(route);

/** A token minted `agoMs` before now, as the song read would have. */
const tokenFrom = (agoMs: number, songId = 'song-1') => issueRunToken('user-1', songId, Date.now() - agoMs);

async function submit(body: Record<string, unknown>) {
  const request = new Request('https://rmhstudios.com/api/slice-it/daily/submit', {
    method: 'POST',
    headers: {
      'content-type': 'application/json',
      'cf-connecting-ip': `${Math.random()}`,
      cookie: 'better-auth.session_token=abc',
    },
    body: JSON.stringify({
      songId: 'song-1',
      score: 50_000,
      accuracy: 0.97,
      maxCombo: 200,
      cleared: true,
      notesResolved: 400,
      runToken: tokenFrom(200_000),
      ...body,
    }),
  });
  const response = await handlers.POST!({ request, params: {} });
  return { status: response.status, json: (await response.json()) as Record<string, unknown> };
}

const created = () => h.calls.filter(([name]) => name === 'sliceDailyEntry.create');

beforeEach(() => {
  vi.stubEnv('BETTER_AUTH_SECRET', 'test-secret-for-run-tokens');
  h.calls.length = 0;
  h.reported.length = 0;
  h.getSession.mockReset();
  h.getSession.mockResolvedValue({ user: { id: 'user-1', name: 'Ada' } });
});

describe('the daily attempt', () => {
  it('files an honest run and reports it to the Arcade once', async () => {
    const { status, json } = await submit({});
    expect(status).toBe(200);
    expect(json.ok).toBe(true);
    expect(created()).toHaveLength(1);
    expect(h.reported).toHaveLength(1);
  });

  it('refuses a typed-in score above the song ceiling, filing nothing', async () => {
    const { status } = await submit({ score: 50_000_000, accuracy: 100, maxCombo: 1_000_000 });
    expect(status).toBe(422);
    expect(created()).toHaveLength(0);
    expect(h.reported).toHaveLength(0);
  });

  it('refuses a combo longer than the notes the run resolved', async () => {
    const { status } = await submit({ maxCombo: 401 });
    expect(status).toBe(422);
    expect(created()).toHaveLength(0);
  });

  it('refuses a run that claims more notes than the chart holds', async () => {
    const { status } = await submit({ notesResolved: 2_000, maxCombo: 1_500, score: 2_000_000 });
    expect(status).toBe(422);
    expect(created()).toHaveLength(0);
  });

  it('refuses a run without a run token', async () => {
    const { status } = await submit({ runToken: undefined });
    expect(status).toBe(400);
    expect(created()).toHaveLength(0);
  });

  it('refuses a token minted for another song, or a forged one', async () => {
    expect((await submit({ runToken: tokenFrom(200_000, 'song-2') })).status).toBe(422);
    const forged = tokenFrom(200_000).replace(/\.[^.]+$/, '.forged');
    expect((await submit({ runToken: forged })).status).toBe(422);
    expect(created()).toHaveLength(0);
  });

  it('refuses a run that finished before the song could have played', async () => {
    const { status } = await submit({ runToken: tokenFrom(5_000) });
    expect(status).toBe(422);
    expect(created()).toHaveLength(0);
    expect(h.reported).toHaveLength(0);
  });
});
