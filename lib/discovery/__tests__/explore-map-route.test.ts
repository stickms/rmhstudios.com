/**
 * `/api/explore/map`: Explore's index for the `~` modal (components/explore/ExploreModal.tsx). It answers the contract's
 * shape, the model `/explore`'s own loader lays out from the same inputs, and it is per viewer, so it is cached privately
 * with `Vary: Cookie` (a copy fetched signed out is never replayed after sign-in).
 */
import { beforeEach, describe, expect, it, vi } from 'vitest';

const getSession = vi.fn();
vi.mock('@/lib/auth', () => ({
  auth: {
    api: {
      getSession: (...a: unknown[]) => getSession(...a),
    },
  },
}));
const listExplore = vi.fn();
vi.mock('@/lib/explore.server', () => ({
  listExplore: (...a: unknown[]) => listExplore(...a),
}));
vi.mock('@/lib/sidebar-data', () => ({
  getBlogPosts: vi.fn(async () => [{ slug: 'hello', title: 'Hello', date: new Date('2026-12-01') }]),
  getUserBuilds: vi.fn(async () => [{ id: 'b1', slug: 'mine', title: 'Mine', thumbnailUrl: null }]),
  getOfficialBuilds: vi.fn(() => []),
}));
vi.mock('@/lib/explore-stats.server', () => ({
  getExploreStats: vi.fn(async () => ({ people: 1284, posts: 0 })),
}));

import { route } from '@/lib/discovery/api/explore.map.server';
import { exploreMapApi } from '@/lib/discovery/explore.contract';
import type { ResOf } from '@/lib/contract/endpoint';

const discovery = {
  trendingTags: [{ tag: 'photography', count: 3 }],
  hotPosts: [],
  suggestedUsers: [{ id: 'u1', name: 'Maya', username: 'maya', handle: 'maya', image: null }],
  communities: [],
  libraryDocs: [],
};

const get = (cookie?: string) =>
  route.handlers.GET!({
    request: new Request('https://rmhstudios.com/api/explore/map', {
      headers: { 'cf-connecting-ip': `${Math.random()}`, ...(cookie ? { cookie } : {}) },
    }),
    params: {},
  });

describe('GET /api/explore/map', () => {
  beforeEach(() => {
    getSession.mockReset();
    listExplore.mockReset();
    listExplore.mockResolvedValue(discovery);
  });

  it('is the contract the modal calls', () => {
    expect(exploreMapApi).toEqual({ method: 'GET', path: '/api/explore/map' });
  });

  it('answers the laid-out index: the hubs that hold something, and only the real, non-zero numbers', async () => {
    const res = await get();
    expect(res.status).toBe(200);
    const body = (await res.json()) as ResOf<typeof exploreMapApi>;
    const ids = body.index.hubs.map((h) => h.id);
    expect(ids).toEqual(expect.arrayContaining(['games', 'people', 'tags', 'writing']));
    expect(ids).not.toContain('communities');
    expect(body.index.hubs.find((h) => h.id === 'people')!.leaves[0]).toMatchObject({ title: 'Maya', href: '/u/maya' });
    expect(body.index.hubs.find((h) => h.id === 'tags')!.leaves[0]).toMatchObject({ href: '/tag/photography' });
    expect(body.index.stats.map((s) => s.id)).toEqual(['people', 'games']);
    expect(body.index.hubs[0]!.wide).toEqual({ x: expect.any(Number), y: expect.any(Number) });
    expect(body.sidebar.userBuilds).toMatchObject([{ slug: 'mine' }]);
    expect(body.sidebar.blogPosts).toMatchObject([{ slug: 'hello' }]);
  });

  it('lays it out for the viewer, signed in or not', async () => {
    await get();
    expect(listExplore).toHaveBeenLastCalledWith(null);
    getSession.mockResolvedValue({ user: { id: 'viewer' } });
    await get('better-auth.session_token=abc');
    expect(listExplore).toHaveBeenLastCalledWith('viewer');
  });

  it('is cached privately, for a minute, and varies on Cookie', async () => {
    const res = await get();
    expect(res.headers.get('cache-control')).toBe('private, max-age=60');
    expect(res.headers.get('vary') ?? '').toMatch(/cookie/i);
  });

  it('answers a failure as a bare 500, never the error', async () => {
    listExplore.mockRejectedValue(new Error('db down: secret detail'));
    const res = await get();
    expect(res.status).toBe(500);
    expect(await res.text()).not.toContain('secret');
  });
});
