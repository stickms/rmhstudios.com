/**
 * GET /api/profile/:id/likes honours a block between the viewer and the profile
 * owner, as the posts tab and the activity heatmap do. It only filtered the liked
 * posts' authors, so a viewer the owner blocked (or who blocked the owner) could
 * keep reading the owner's whole like history while `showLikes` was on.
 */
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { handlersOf } from '@/lib/__tests__/api-handlers-of';

const h = vi.hoisted(() => ({
  viewer: null as string | null,
  blocked: [] as string[],
  likeReads: 0,
}));

vi.mock('@/lib/auth', () => ({
  auth: {
    api: {
      getSession: async () => (h.viewer ? { user: { id: h.viewer }, session: {} } : null),
    },
  },
}));
vi.mock('@/lib/rate-limit.server', () => ({
  withRateLimitAsync: async () => null,
}));
vi.mock('@/lib/moderation.server', () => ({
  getHiddenAuthorIds: async () => h.blocked,
  getBlockedAuthorIds: async () => h.blocked,
}));
vi.mock('@/lib/feed/map-feed-item.server', () => ({
  rmharkIncludeLite: () => ({}),
  mapRmharksWithBoundedReactions: async (rows: { id: string }[]) => rows.map((r) => ({ id: r.id })),
}));
vi.mock('@/lib/prisma.server', () => ({
  prisma: {
    user: { findUnique: async () => ({ id: 'owner' }) },
    userProfile: { findUnique: async () => ({ showLikes: true }) },
    rMHarkLike: {
      findMany: async () => {
        h.likeReads += 1;
        return [{ createdAt: new Date('2026-12-01T00:00:00Z'), rmhark: { id: 'liked-post', expiresAt: null } }];
      },
    },
  },
}));

import { route } from '@/lib/profile/api/profile.$id.likes.server';

type Handler = (a: { request: Request; params: Record<string, string> }) => Promise<Response>;
const likes = async () => {
  const res = await handlersOf<Handler>(route).GET({
    request: new Request('https://x.test/api/profile/owner/likes', {
      headers: { 'cf-connecting-ip': '1.1.1.1', cookie: 'better-auth.session_token=t' },
    }),
    params: { id: 'owner' },
  });
  expect(res.status).toBe(200);
  return (await res.json()) as { items: { id: string }[] };
};

beforeEach(() => {
  h.viewer = null;
  h.blocked = [];
  h.likeReads = 0;
});

describe('GET /api/profile/:id/likes and blocks', () => {
  it('a viewer in a blocked pair with the owner gets an empty page', async () => {
    h.viewer = 'blocked-viewer';
    h.blocked = ['owner'];
    expect((await likes()).items).toEqual([]);
    expect(h.likeReads).toBe(0);
  });

  it('an unrelated signed-in viewer still sees the likes', async () => {
    h.viewer = 'friend';
    expect((await likes()).items.map((i) => i.id)).toEqual(['liked-post']);
  });

  it('a signed-out viewer still sees the likes', async () => {
    expect((await likes()).items.map((i) => i.id)).toEqual(['liked-post']);
  });

  it('the owner sees their own likes', async () => {
    h.viewer = 'owner';
    h.blocked = ['owner'];
    expect((await likes()).items.map((i) => i.id)).toEqual(['liked-post']);
  });
});
