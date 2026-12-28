/**
 * GET /api/rmharks/:id/history returns every version of a post's text, the current one last, so it answers only
 * what the post itself would show: a paid post stays closed until it is unlocked (403 POST_LOCKED, the summary's
 * answer), and an expired post, a deleted one, one the viewer may not see and one by an author who blocked the
 * viewer are not found. No edit row is read for a viewer who is refused.
 */
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { handlersOf } from '@/lib/__tests__/api-handlers-of';

type Post = {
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
};

const h = vi.hoisted(() => ({
  viewer: null as string | null,
  post: null as Post | null,
  unlockers: [] as string[],
  blocked: [] as string[],
  editsRead: 0,
}));

vi.mock('@/lib/auth', () => ({
  auth: {
    api: {
      getSession: async () => (h.viewer ? { user: { id: h.viewer }, session: {} } : null),
    },
  },
}));
vi.mock('@/lib/rate-limit.server', () => ({ withRateLimitAsync: async () => null }));
vi.mock('@/lib/moderation.server', () => ({
  getHiddenAuthorIds: async () => h.blocked,
  getBlockedAuthorIds: async () => h.blocked,
}));
vi.mock('@/lib/db.server', () => ({
  db: {
    rMHark: {
      // The unlock relation is filtered to the viewer in the query, the way the query layer would answer it.
      findUnique: async (args: { select: { unlocks?: { where: { userId: string } } } }) => {
        if (!h.post) return null;
        const who = args.select.unlocks?.where.userId;
        return {
          ...h.post,
          ...(args.select.unlocks ? { unlocks: h.unlockers.includes(who ?? '') ? [{ id: 'u1' }] : [] } : {}),
        };
      },
    },
    rMHarkEdit: {
      findMany: async () => {
        h.editsRead += 1;
        return [{ content: 'first draft', createdAt: new Date('2026-12-01T10:00:00Z') }];
      },
    },
    follow: { findUnique: async () => null },
    closeFriend: { findUnique: async () => null },
    creatorMembership: { findUnique: async () => null },
  },
}));

import { route } from '@/lib/feed/api/rmharks.$id.history.server';

type Handler = (a: { request: Request; params: Record<string, string> }) => Promise<Response>;
const get = () =>
  handlersOf<Handler>(route).GET!({
    request: new Request('https://x.test/api/rmharks/p1/history', {
      headers: { 'cf-connecting-ip': '1.1.1.1', cookie: 'better-auth.session_token=t' },
    }),
    params: { id: 'p1' },
  });

beforeEach(() => {
  h.viewer = null;
  h.unlockers = [];
  h.blocked = [];
  h.editsRead = 0;
  h.post = {
    id: 'p1',
    userId: 'author',
    audience: 'PUBLIC',
    communityId: null,
    content: 'the paid text',
    createdAt: new Date('2026-12-01T10:00:00Z'),
    editedAt: new Date('2026-12-02T10:00:00Z'),
    deletedAt: null,
    expiresAt: null,
    unlockPrice: null,
  };
});

describe('GET /api/rmharks/:id/history', () => {
  it('serves a free public post to anyone, current text last', async () => {
    const res = await get();
    expect(res.status).toBe(200);
    const body = (await res.json()) as { versions: { content: string }[] };
    expect(body.versions.at(-1)?.content).toBe('the paid text');
  });

  describe('a paid post', () => {
    beforeEach(() => {
      h.post!.unlockPrice = 50;
    });

    it.each([
      ['a signed-out reader', null],
      ['a signed-in reader who has not unlocked it', 'stranger'],
    ])('is 403 POST_LOCKED to %s, and no edit row is read', async (_l, viewer) => {
      h.viewer = viewer;
      const res = await get();
      expect(res.status).toBe(403);
      const body = (await res.json()) as { code?: string; versions?: unknown };
      expect(body.code).toBe('POST_LOCKED');
      expect(body.versions).toBeUndefined();
      expect(h.editsRead).toBe(0);
    });

    it('is served to its author', async () => {
      h.viewer = 'author';
      expect((await get()).status).toBe(200);
    });

    it('is served to a reader who unlocked it', async () => {
      h.viewer = 'payer';
      h.unlockers = ['payer'];
      expect((await get()).status).toBe(200);
    });

    it('does not count another member’s unlock for this reader', async () => {
      h.viewer = 'stranger';
      h.unlockers = ['payer'];
      expect((await get()).status).toBe(403);
    });
  });

  it('is not found once the post has expired, even before the sweep', async () => {
    h.post!.expiresAt = new Date(Date.now() - 1000);
    h.viewer = 'author';
    expect((await get()).status).toBe(404);
    expect(h.editsRead).toBe(0);
  });

  it('is not found for a deleted post', async () => {
    h.post!.deletedAt = new Date();
    expect((await get()).status).toBe(404);
  });

  it('is not found for a post the viewer may not see', async () => {
    h.post!.audience = 'FOLLOWERS';
    h.viewer = 'stranger';
    expect((await get()).status).toBe(404);
  });

  it('is not found for a reader the author blocked', async () => {
    h.viewer = 'stranger';
    h.blocked = ['author'];
    expect((await get()).status).toBe(404);
    expect(h.editsRead).toBe(0);
  });
});
