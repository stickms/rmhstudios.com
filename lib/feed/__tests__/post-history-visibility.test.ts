/**
 * GET /api/rmharks/:id/history follows the post's read rules, paywall included.
 *
 * The version list always ends with the post's current body, so the route handed
 * the full text of a PUBLIC paid post (and every earlier draft) to anyone who had
 * its id, and to a viewer the author had blocked. It now applies the thread rule
 * (`canReadThread`: audience, community, blocks), the expiry the post itself has,
 * and the paywall (`isLocked`) before any version is read.
 */
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { handlersOf } from '@/lib/__tests__/api-handlers-of';

const h = vi.hoisted(() => ({
  viewer: null as string | null,
  post: null as null | {
    id: string;
    userId: string;
    audience: string;
    communityId: string | null;
    content: string;
    createdAt: Date;
    editedAt: Date | null;
    deletedAt: Date | null;
    expiresAt: Date | null;
    unlockPrice: number | null;
  },
  unlockers: [] as string[],
  blocked: [] as string[],
  editReads: 0,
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
vi.mock('@/lib/prisma.server', () => ({
  prisma: {
    rMHark: {
      findUnique: async (args: { select: { unlocks?: { where: { userId: string } } } }) => {
        if (!h.post) return null;
        const who = args.select.unlocks?.where.userId ?? '';
        return { ...h.post, unlocks: h.unlockers.includes(who) ? [{ id: 'u1' }] : [] };
      },
    },
    rMHarkEdit: {
      findMany: async () => {
        h.editReads += 1;
        return [{ content: 'first draft', createdAt: new Date('2026-12-01T00:00:00Z') }];
      },
    },
    follow: { findUnique: async () => null },
    closeFriend: { findUnique: async () => null },
    creatorMembership: { findUnique: async () => null },
    community: { findUnique: async () => null },
  },
}));

import { route } from '@/lib/feed/api/rmharks.$id.history.server';

type Handler = (a: { request: Request; params: Record<string, string> }) => Promise<Response>;
const history = () =>
  handlersOf<Handler>(route).GET({
    request: new Request('https://x.test/api/rmharks/p1/history', {
      headers: { 'cf-connecting-ip': '1.1.1.1', cookie: 'better-auth.session_token=t' },
    }),
    params: { id: 'p1' },
  });

beforeEach(() => {
  h.viewer = null;
  h.unlockers = [];
  h.blocked = [];
  h.editReads = 0;
  h.post = {
    id: 'p1',
    userId: 'author',
    audience: 'PUBLIC',
    communityId: null,
    content: 'the whole paid text',
    createdAt: new Date('2026-12-01T00:00:00Z'),
    editedAt: new Date('2026-12-02T00:00:00Z'),
    deletedAt: null,
    expiresAt: null,
    unlockPrice: 500,
  };
});

describe('GET /api/rmharks/:id/history', () => {
  it('refuses a paid post to an anonymous viewer without reading any version', async () => {
    const res = await history();
    expect(res.status).toBe(403);
    const body = await res.json();
    expect(body.code).toBe('POST_LOCKED');
    expect(JSON.stringify(body)).not.toContain('paid text');
    expect(h.editReads).toBe(0);
  });

  it('refuses a paid post to a signed-in viewer who has not unlocked it', async () => {
    h.viewer = 'stranger';
    const res = await history();
    expect(res.status).toBe(403);
    expect(h.editReads).toBe(0);
  });

  it('serves the versions to the author and to a viewer who unlocked the post', async () => {
    h.viewer = 'author';
    let res = await history();
    expect(res.status).toBe(200);
    expect((await res.json()).versions.at(-1).content).toBe('the whole paid text');

    h.viewer = 'buyer';
    h.unlockers = ['buyer'];
    res = await history();
    expect(res.status).toBe(200);
    expect((await res.json()).versions.length).toBeGreaterThan(0);
  });

  it('serves a free PUBLIC post to anyone', async () => {
    h.post!.unlockPrice = null;
    const res = await history();
    expect(res.status).toBe(200);
  });

  it('404s for a viewer in a blocked pair with the author', async () => {
    h.post!.unlockPrice = null;
    h.viewer = 'blocked-viewer';
    h.blocked = ['author'];
    const res = await history();
    expect(res.status).toBe(404);
    expect(h.editReads).toBe(0);
  });

  it('404s for an expired post', async () => {
    h.post!.unlockPrice = null;
    h.post!.expiresAt = new Date(Date.now() - 60_000);
    const res = await history();
    expect(res.status).toBe(404);
    expect(h.editReads).toBe(0);
  });

  it('404s for a deleted post', async () => {
    h.post!.unlockPrice = null;
    h.post!.deletedAt = new Date();
    const res = await history();
    expect(res.status).toBe(404);
  });
});
