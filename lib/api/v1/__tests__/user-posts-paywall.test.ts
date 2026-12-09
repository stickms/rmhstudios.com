/**
 * `GET /api/v1/users/{handle}/posts` follows the rules every other v1 post read follows: a priced post is for its
 * author and for members who unlocked it (`isLocked`, as `GET /api/v1/posts/{id}` and `/me/bookmarks`), and a
 * banned, deleted or blocked account is a 404. Driven through the real developer-API wrapper and serialiser; Prisma
 * is a stand-in that applies the route's price filter, so both the query and the post-filter are exercised.
 */
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { handlersOf, type TestHandler } from '@/lib/__tests__/api-handlers-of';

interface PostT {
  id: string;
  userId: string;
  content: string;
  unlockPrice: number | null;
  unlockedBy: string[];
  createdAt: Date;
}

const h = vi.hoisted(() => ({
  users: [] as {
    id: string;
    handle: string;
    banReason?: string | null;
    bannedUntil?: Date | null;
    deletionScheduledAt?: Date | null;
  }[],
  posts: [] as PostT[],
  blocked: [] as string[],
  wheres: [] as Record<string, unknown>[],
  applyPriceFilter: true,
}));

vi.mock('@/lib/db/advisory-lock.server', () => ({ lockKey: async () => undefined }));
vi.mock('@/lib/api/developer-auth.server', async (orig) => ({
  ...(await orig<typeof import('@/lib/api/developer-auth.server')>()),
  authenticateApiKey: async () => ({
    ok: true,
    userId: 'reader_1',
    tier: 'pro',
    keyId: 'key_1',
    scopes: ['read:users'],
    testMode: false,
    allowedCidrs: [],
    rateLimitPerMinute: null,
  }),
  touchApiKeyLastUsed: () => undefined,
}));
vi.mock('@/lib/redis.server', () => ({ redisRateLimit: async () => null, redisIncrBy: async () => null }));
vi.mock('@/lib/api/usage.server', () => ({ recordUsage: vi.fn() }));
vi.mock('@tanstack/react-router', () => ({
  createFileRoute: () => (config: unknown) => ({ options: config }),
}));
vi.mock('@/lib/moderation.server', () => ({ getBlockedAuthorIds: async () => h.blocked }));

type PriceClause = { unlockPrice?: null | { lte: number }; unlocks?: { some: { userId: string } } };

vi.mock('@/lib/prisma.server', () => ({
  prisma: {
    user: {
      findUnique: vi.fn(
        async ({ where }: { where: { handle: string } }) => h.users.find((u) => u.handle === where.handle) ?? null,
      ),
    },
    rMHark: {
      findMany: vi.fn(
        async ({
          where,
          select,
        }: {
          where: { userId: string; OR?: PriceClause[] };
          select: { unlocks: { where: { userId: string } } };
        }) => {
          h.wheres.push(where);
          const viewer = select.unlocks.where.userId;
          const matches = (p: PostT, c: PriceClause) =>
            ('unlockPrice' in c && c.unlockPrice === null && p.unlockPrice === null) ||
            (c.unlockPrice &&
              typeof c.unlockPrice === 'object' &&
              p.unlockPrice !== null &&
              p.unlockPrice <= c.unlockPrice.lte) ||
            (c.unlocks && p.unlockedBy.includes(c.unlocks.some.userId));
          return h.posts
            .filter((p) => p.userId === where.userId)
            .filter((p) => !h.applyPriceFilter || !where.OR || where.OR.some((c) => matches(p, c)))
            .map((p) => ({
              id: p.id,
              userId: p.userId,
              content: p.content,
              createdAt: p.createdAt,
              likeCount: 0,
              commentCount: 0,
              repostCount: 0,
              viewCount: 0,
              imageUrls: ['https://cdn.example/secret.webp'],
              imageAlts: [],
              gifUrl: null,
              gifAlt: null,
              isSensitive: false,
              contentWarning: null,
              pinnedCommentId: null,
              unlockPrice: p.unlockPrice,
              unlocks: p.unlockedBy.filter((u) => u === viewer).map((u) => ({ id: `unlock_${u}` })),
              user: { id: p.userId, name: 'Ada', handle: 'ada', image: null, profile: null },
            }));
        },
      ),
    },
  },
}));

const posts = handlersOf<TestHandler>((await import('../../../../app/routes/api/v1/users/$handle/posts')).Route);
const { KEY_PREFIX } = await import('@/lib/api/developer-auth.server');
const BEARER = `Bearer ${KEY_PREFIX}${'k'.repeat(24)}`;
const get = (handle: string) =>
  posts.GET!({
    request: new Request(`https://x.test/api/v1/users/${handle}/posts`, { headers: { authorization: BEARER } }),
    params: { handle },
  });

const at = (i: number) => new Date(Date.UTC(2026, 10, 20, 10, i));

beforeEach(() => {
  h.users = [
    { id: 'creator_1', handle: 'ada' },
    { id: 'reader_1', handle: 'me' },
  ];
  h.blocked = [];
  h.wheres = [];
  h.applyPriceFilter = true;
  h.posts = [
    { id: 'free', userId: 'creator_1', content: 'free text', unlockPrice: null, unlockedBy: [], createdAt: at(4) },
    { id: 'paid', userId: 'creator_1', content: 'paid secret', unlockPrice: 50, unlockedBy: [], createdAt: at(3) },
    {
      id: 'bought',
      userId: 'creator_1',
      content: 'bought text',
      unlockPrice: 50,
      unlockedBy: ['reader_1'],
      createdAt: at(2),
    },
    { id: 'zero', userId: 'creator_1', content: 'zero text', unlockPrice: 0, unlockedBy: [], createdAt: at(1) },
    { id: 'mine', userId: 'reader_1', content: 'my paid post', unlockPrice: 50, unlockedBy: [], createdAt: at(0) },
  ];
});

describe('GET /api/v1/users/{handle}/posts and the paywall', () => {
  it("never returns another member's priced post the key owner has not unlocked", async () => {
    const res = await get('ada');
    expect(res.status).toBe(200);
    const body = await res.json();
    expect(body.data.map((p: { id: string }) => p.id)).toEqual(['free', 'bought', 'zero']);
    expect(JSON.stringify(body)).not.toContain('paid secret');
    // The filter is in the query, so a page is still `limit` rows long.
    expect(h.wheres[0]).toMatchObject({ userId: 'creator_1', audience: 'PUBLIC', communityId: null });
    expect(h.wheres[0]!.OR).toBeDefined();
  });

  it('drops a locked post even if the query let it through', async () => {
    h.applyPriceFilter = false;
    const body = await (await get('ada')).json();
    expect(body.data.map((p: { id: string }) => p.id)).toEqual(['free', 'bought', 'zero']);
  });

  it("returns the key owner's own priced posts", async () => {
    const body = await (await get('me')).json();
    expect(body.data.map((p: { id: string }) => p.id)).toEqual(['mine']);
    expect(h.wheres[0]!.OR).toBeUndefined();
  });

  it('is a 404 for a banned, deleted or blocked account', async () => {
    h.users = [
      { id: 'banned', handle: 'banned', bannedUntil: new Date(Date.now() + 86_400_000) },
      { id: 'leaving', handle: 'leaving', deletionScheduledAt: new Date() },
      { id: 'gone', handle: 'gone', banReason: 'account_deleted' },
      { id: 'creator_1', handle: 'ada' },
    ];
    for (const handle of ['banned', 'leaving', 'gone', 'nobody']) {
      expect((await get(handle)).status).toBe(404);
    }
    h.blocked = ['creator_1'];
    expect((await get('ada')).status).toBe(404);
    expect(h.wheres).toHaveLength(0);
  });
});
