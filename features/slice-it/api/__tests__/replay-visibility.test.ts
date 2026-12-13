/**
 * Slice It — `GET /api/slice-it/replay/$id` follows `canViewReplay`, as `/api/replays/$id` does: an unlisted replay is
 * its owner's alone, and a blocked pair cannot open each other's public replays. Each refusal is the 404 a missing
 * replay gets. In-memory stand-ins, no database.
 */

import { beforeEach, describe, expect, it, vi } from 'vitest';

const h = vi.hoisted(() => ({
  replay: null as null | { id: string; game: string; visibility: string; author: { id: string } } & Record<
    string,
    unknown
  >,
  blocked: [] as string[],
  session: null as null | { user: { id: string } },
}));

vi.mock('@/lib/auth', () => ({ auth: { api: { getSession: async () => h.session } } }));
vi.mock('@/lib/rate-limit.server', () => ({ withRateLimitAsync: async () => null }));
vi.mock('@/lib/moderation.server', () => ({ getBlockedAuthorIds: async () => h.blocked }));
vi.mock('@/lib/prisma.server', () => ({ prisma: {}, prismaRead: {} }));
vi.mock('@/lib/replays.server', async (orig) => ({
  ...(await orig<typeof import('@/lib/replays.server')>()),
  getReplay: async () => h.replay,
}));

import { handlersOf } from '@/lib/__tests__/api-handlers-of';
import { route } from '@features/slice-it/api/slice-it.replay.$id.server';

const handlers = handlersOf(route);

async function read(id = 'rep-1') {
  const request = new Request(`https://rmhstudios.com/api/slice-it/replay/${id}`, {
    headers: { cookie: 'better-auth.session_token=abc', 'cf-connecting-ip': `${Math.random()}` },
  });
  const response = await handlers.GET!({ request, params: { id } });
  return { status: response.status, json: (await response.json()) as Record<string, unknown> };
}

const replay = (visibility: 'public' | 'unlisted') => ({
  id: 'rep-1',
  game: 'slice-it',
  version: 1,
  versionMatch: true,
  durationMs: 1000,
  createdAt: new Date('2026-12-01T00:00:00Z'),
  visibility,
  author: { id: 'owner', name: 'Owner', image: null, handle: 'owner' },
  data: { inputs: ['secret-run'] },
});

beforeEach(() => {
  h.replay = replay('public');
  h.blocked = [];
  h.session = null;
});

describe('who may read a Slice It replay', () => {
  it('serves a public replay to anyone, signed out included', async () => {
    const { status, json } = await read();
    expect(status).toBe(200);
    expect(json.data).toEqual({ inputs: ['secret-run'] });
  });

  it('answers an unlisted replay with the 404 a missing one gets, signed out and to another member', async () => {
    h.replay = replay('unlisted');
    const missing = await (async () => {
      const saved = h.replay;
      h.replay = null;
      const r = await read();
      h.replay = saved;
      return r;
    })();
    expect(missing.status).toBe(404);

    const anonymous = await read();
    expect(anonymous).toEqual(missing);

    h.session = { user: { id: 'someone-else' } };
    expect(await read()).toEqual(missing);
  });

  it('serves an unlisted replay to its owner', async () => {
    h.replay = replay('unlisted');
    h.session = { user: { id: 'owner' } };
    const { status, json } = await read();
    expect(status).toBe(200);
    expect(json.id).toBe('rep-1');
  });

  it('answers a public replay with a 404 across a block', async () => {
    h.session = { user: { id: 'viewer' } };
    h.blocked = ['owner'];
    const { status, json } = await read();
    expect(status).toBe(404);
    expect(JSON.stringify(json)).not.toContain('secret-run');
  });

  it('answers a replay of another game with a 404', async () => {
    h.replay = { ...replay('public'), game: 'void-breaker' };
    expect((await read()).status).toBe(404);
  });
});
