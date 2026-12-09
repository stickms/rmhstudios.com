/**
 * GET /api/rmharks/:id/similar gates its source post like the post itself.
 *
 * The source's first terms pick and rank the (public) results, so a caller who could probe with public posts learned
 * words of a paid, FOLLOWERS-only, PRIVATE or private-community post they could not open. The route now answers the same
 * empty list for a post the viewer could not read, a locked paid post, and a missing one, before any candidate query.
 */
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { handlersOf } from '@/lib/__tests__/api-handlers-of';

type Audience = 'PUBLIC' | 'FOLLOWERS' | 'PRIVATE' | 'SUPPORTERS' | 'CIRCLE';

const h = vi.hoisted(() => ({
  viewer: null as string | null,
  post: null as null | {
    userId: string;
    audience: Audience;
    communityId: string | null;
    content: string;
    deletedAt: Date | null;
    expiresAt: Date | null;
    unlockPrice: number | null;
  },
  unlockers: [] as string[],
  followers: [] as string[],
  blocked: [] as string[],
  privateCommunity: false,
  candidateReads: 0,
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
      findMany: async () => {
        h.candidateReads += 1;
        return [{ id: 'c1', content: 'quarterly ticker secret plans' }];
      },
    },
    follow: {
      findUnique: async (args: { where: { followerId_followingId: { followerId: string } } }) =>
        h.followers.includes(args.where.followerId_followingId.followerId) ? { id: 'f1' } : null,
    },
    closeFriend: { findUnique: async () => null },
    creatorMembership: { findUnique: async () => null },
    community: {
      findUnique: async () => ({ isPrivate: h.privateCommunity, members: [] }),
    },
  },
}));
vi.mock('@/lib/feed/map-feed-item.server', async (importOriginal) => ({
  ...(await importOriginal<typeof import('@/lib/feed/map-feed-item.server')>()),
  rmharkIncludeLite: () => ({}),
  mapRmharksWithBoundedReactions: async (rows: { id: string }[]) => rows.map((r) => ({ id: r.id })),
}));

import { route } from '@/lib/feed/api/rmharks.$id.similar.server';

type Handler = (a: { request: Request; params: Record<string, string> }) => Promise<Response>;
async function similar(): Promise<{ status: number; items: { id: string }[] }> {
  const res = await handlersOf<Handler>(route).GET({
    request: new Request('https://x.test/api/rmharks/p1/similar', {
      headers: { 'cf-connecting-ip': '1.1.1.1', cookie: 'better-auth.session_token=t' },
    }),
    params: { id: 'p1' },
  });
  return { status: res.status, items: (await res.json()).items };
}

beforeEach(() => {
  h.viewer = null;
  h.unlockers = [];
  h.followers = [];
  h.blocked = [];
  h.privateCommunity = false;
  h.candidateReads = 0;
  h.post = {
    userId: 'author',
    audience: 'PUBLIC',
    communityId: null,
    content: 'quarterly ticker secret plans',
    deletedAt: null,
    expiresAt: null,
    unlockPrice: 500,
  };
});

describe('GET /api/rmharks/:id/similar', () => {
  it('answers an empty list for a locked paid post, without searching on its text', async () => {
    h.viewer = 'stranger';
    expect(await similar()).toEqual({ status: 200, items: [] });
    h.viewer = null;
    expect(await similar()).toEqual({ status: 200, items: [] });
    expect(h.candidateReads).toBe(0);
  });

  it('searches for the author and for a viewer who unlocked the post', async () => {
    h.viewer = 'author';
    expect((await similar()).items).toEqual([{ id: 'c1' }]);
    h.viewer = 'buyer';
    h.unlockers = ['buyer'];
    expect((await similar()).items).toEqual([{ id: 'c1' }]);
  });

  it('answers an empty list for a FOLLOWERS post to a stranger, and searches for a follower', async () => {
    h.post!.unlockPrice = null;
    h.post!.audience = 'FOLLOWERS';
    h.viewer = 'stranger';
    expect((await similar()).items).toEqual([]);
    expect(h.candidateReads).toBe(0);
    h.viewer = 'fan';
    h.followers = ['fan'];
    expect((await similar()).items).toEqual([{ id: 'c1' }]);
  });

  it('answers an empty list for a PRIVATE post and for a private-community post to a non-member', async () => {
    h.post!.unlockPrice = null;
    h.post!.audience = 'PRIVATE';
    h.viewer = 'stranger';
    expect((await similar()).items).toEqual([]);
    h.post!.audience = 'PUBLIC';
    h.post!.communityId = 'club';
    h.privateCommunity = true;
    expect((await similar()).items).toEqual([]);
    expect(h.candidateReads).toBe(0);
  });

  it('answers an empty list across a block, and for a deleted, expired or missing post', async () => {
    h.post!.unlockPrice = null;
    h.viewer = 'blocked-viewer';
    h.blocked = ['author'];
    expect((await similar()).items).toEqual([]);
    h.blocked = [];
    h.post!.deletedAt = new Date();
    expect((await similar()).items).toEqual([]);
    h.post!.deletedAt = null;
    h.post!.expiresAt = new Date(Date.now() - 60_000);
    expect((await similar()).items).toEqual([]);
    h.post = null;
    expect((await similar()).items).toEqual([]);
    expect(h.candidateReads).toBe(0);
  });

  it('searches for a free PUBLIC post, signed in or not', async () => {
    h.post!.unlockPrice = null;
    expect((await similar()).items).toEqual([{ id: 'c1' }]);
    expect(h.candidateReads).toBe(1);
  });
});
