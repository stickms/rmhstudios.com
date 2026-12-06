/**
 * Slice It chart boards, the two HTTP shapes (sprint 17 03): the public top 50 never reads the session and declares a
 * public cache; the private row is per viewer, is never stored, and is empty when signed out; an unknown chart is 404.
 * The engine is a stand-in (its own test drives the queries).
 */
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { assertJsonSafe } from '@/lib/db/query-shape';

const h = vi.hoisted(() => ({
  session: null as null | { user: { id: string } },
  sessionReads: 0,
  board: null as null | Record<string, unknown>,
  mine: null as null | Record<string, unknown>,
  mineArgs: [] as unknown[][],
  replay: null as null | { game: string; visibility: string; author: { id: string } },
  blocked: [] as string[],
}));

vi.mock('@/lib/auth', () => ({
  auth: {
    api: {
      getSession: async () => {
        h.sessionReads += 1;
        return h.session;
      },
    },
  },
}));
vi.mock('@/lib/rate-limit.server', () => ({ withRateLimitAsync: async () => null }));
vi.mock('@/lib/game/leaderboard-privacy.server', () => ({
  leaderboardHiddenUserIds: async () => new Set(['hidden-1']),
}));
vi.mock('@features/slice-it/engine/chart-board.server', () => ({
  chartBoard: async () => h.board,
  myChartRow: async (...args: unknown[]) => {
    h.mineArgs.push(args);
    return h.mine;
  },
}));

vi.mock('@/lib/prisma.server', () => ({ prisma: {} }));
vi.mock('@/lib/replays.server', async (importOriginal) => {
  const real = await importOriginal<typeof import('@/lib/replays.server')>();
  return {
    canViewReplay: real.canViewReplay,
    getReplay: async () =>
      h.replay && { id: 'r1', version: 'v', versionMatch: true, durationMs: 1, createdAt: '', data: {}, ...h.replay },
  };
});
vi.mock('@/lib/moderation.server', () => ({ getBlockedAuthorIds: async () => h.blocked }));

import { clearResponseCache } from '@/lib/api/response-cache.server';
import { handlersOf, type TestHandler } from '@/lib/__tests__/api-handlers-of';
import { route as publicRoute } from '@features/slice-it/api/slice-it.charts.$id.board.server';
import { route as meRoute } from '@features/slice-it/api/slice-it.charts.$id.board.me.server';
import { route as replayRoute } from '@features/slice-it/api/slice-it.replay.$id.server';

const CHART = '0192f3a0-0000-7000-8000-000000000001';

async function get(handlers: Record<string, TestHandler>, path: string) {
  const request = new Request(`https://rmhstudios.com${path}`, {
    headers: { cookie: 'better-auth.session_token=abc', 'cf-connecting-ip': `${Math.random()}` },
  });
  const response = await handlers.GET!({ request, params: { id: CHART } });
  const json = (await response.json()) as Record<string, unknown>;
  assertJsonSafe(json);
  return { status: response.status, json, headers: response.headers };
}

beforeEach(() => {
  clearResponseCache();
  h.session = { user: { id: 'me' } };
  h.sessionReads = 0;
  h.board = { chartId: CHART, entries: [], earlierRuns: 2 };
  h.mine = { chartId: CHART, me: null, hiddenHandles: ['ann'], hiddenUserIds: ['a'] };
  h.mineArgs.length = 0;
  h.replay = { game: 'slice-it', visibility: 'public', author: { id: 'ann' } };
  h.blocked = [];
});

describe('GET /api/slice-it/charts/$id/board', () => {
  it('answers anyone, never reads the session, and is cacheable by everyone', async () => {
    const { status, json, headers } = await get(handlersOf(publicRoute), `/api/slice-it/charts/${CHART}/board`);
    expect(status).toBe(200);
    expect(json.earlierRuns).toBe(2);
    expect(h.sessionReads).toBe(0);
    expect(headers.get('cache-control') ?? '').toMatch(/public/);
  });

  it('is a 404 for a chart that is not there', async () => {
    h.board = null;
    expect((await get(handlersOf(publicRoute), `/api/slice-it/charts/${CHART}/board`)).status).toBe(404);
  });
});

describe('GET /api/slice-it/charts/$id/board/me', () => {
  it('answers the signed-in viewer with their own data, never stored', async () => {
    const { status, json, headers } = await get(handlersOf(meRoute), `/api/slice-it/charts/${CHART}/board/me`);
    expect(status).toBe(200);
    expect(json.hiddenHandles).toEqual(['ann']);
    expect(h.mineArgs[0]!.slice(0, 2)).toEqual([CHART, 'me']);
    expect(headers.get('cache-control') ?? '').not.toMatch(/public/);
  });

  it('is empty when signed out and asks the engine nothing', async () => {
    h.session = null;
    const { status, json } = await get(handlersOf(meRoute), `/api/slice-it/charts/${CHART}/board/me`);
    expect(status).toBe(200);
    expect(json).toMatchObject({ me: null, hiddenHandles: [], hiddenUserIds: [] });
    expect(h.mineArgs).toHaveLength(0);
  });

  it('is a 404 for a chart that is not there', async () => {
    h.mine = null;
    expect((await get(handlersOf(meRoute), `/api/slice-it/charts/${CHART}/board/me`)).status).toBe(404);
  });
});

describe('GET /api/slice-it/replay/$id (a board row’s replay)', () => {
  const path = '/api/slice-it/replay/r1';

  it('plays a public replay', async () => {
    expect((await get(handlersOf(replayRoute), path)).status).toBe(200);
  });

  it('is a 404 to a viewer with a block either way with its author', async () => {
    h.blocked = ['ann'];
    expect((await get(handlersOf(replayRoute), path)).status).toBe(404);
  });

  it('keeps an unlisted replay to its owner', async () => {
    h.replay = { game: 'slice-it', visibility: 'unlisted', author: { id: 'ann' } };
    expect((await get(handlersOf(replayRoute), path)).status).toBe(404);
    h.session = { user: { id: 'ann' } };
    expect((await get(handlersOf(replayRoute), path)).status).toBe(200);
  });
});
