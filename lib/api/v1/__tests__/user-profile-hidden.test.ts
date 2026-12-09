/**
 * `GET /api/v1/users/{handle}` and its follower lists hide an account the same way `/posts` does: a member who asked
 * for their account to be deleted is "hidden immediately", so during the 30-day grace period the profile (bio, location,
 * website) and its follow graph answer 404, as they do for a banned or deleted account. The profile is also a 404 across
 * a block with the key owner. Driven through the real developer-API wrapper.
 */
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { handlersOf, type TestHandler } from '@/lib/__tests__/api-handlers-of';

const h = vi.hoisted(() => ({
  users: [] as {
    id: string;
    handle: string;
    name: string;
    image: string | null;
    createdAt: Date;
    banReason?: string | null;
    bannedUntil?: Date | null;
    deletionScheduledAt?: Date | null;
    profile: { bio: string | null; location: string | null; website: string | null; xp: number } | null;
  }[],
  blocked: [] as string[],
  followReads: 0,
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
vi.mock('@/lib/social/follow-list-privacy.server', () => ({
  canSeeFollowLists: async () => true,
  filterBlocked: async (_viewer: string, ids: string[]) => ids,
}));
vi.mock('@/lib/prisma.server', () => ({
  prisma: {
    user: {
      findUnique: vi.fn(async ({ where, select }: { where: { handle: string }; select: Record<string, unknown> }) => {
        const u = h.users.find((x) => x.handle === where.handle);
        if (!u) return null;
        // Like Prisma: only the selected columns come back.
        return Object.fromEntries(Object.keys(select).map((k) => [k, (u as Record<string, unknown>)[k] ?? null]));
      }),
    },
    follow: {
      count: async () => 3,
      findMany: async () => {
        h.followReads += 1;
        return [];
      },
    },
    rMHark: { count: async () => 7 },
  },
}));

const profile = handlersOf<TestHandler>((await import('../../../../app/routes/api/v1/users/$handle')).Route);
const followers = handlersOf<TestHandler>(
  (await import('../../../../app/routes/api/v1/users/$handle/followers')).Route,
);
const following = handlersOf<TestHandler>(
  (await import('../../../../app/routes/api/v1/users/$handle/following')).Route,
);
const { KEY_PREFIX } = await import('@/lib/api/developer-auth.server');
const BEARER = `Bearer ${KEY_PREFIX}${'k'.repeat(24)}`;
const call = (handlers: Record<string, TestHandler | undefined>, path: string, handle: string) =>
  handlers.GET!({
    request: new Request(`https://x.test/api/v1/users/${handle}${path}`, { headers: { authorization: BEARER } }),
    params: { handle },
  });

const user = (id: string, over: Partial<(typeof h.users)[number]> = {}) => ({
  id,
  handle: id,
  name: id,
  image: null,
  createdAt: new Date('2026-01-01T00:00:00Z'),
  profile: { bio: `${id} bio`, location: 'Lisbon', website: 'https://example.com', xp: 0 },
  ...over,
});

beforeEach(() => {
  h.users = [
    user('ada'),
    user('leaving', { deletionScheduledAt: new Date() }),
    user('banned', { bannedUntil: new Date(Date.now() + 86_400_000) }),
    user('gone', { banReason: 'account_deleted' }),
  ];
  h.blocked = [];
  h.followReads = 0;
});

describe('GET /api/v1/users/{handle}', () => {
  it('serves a visible profile, and never the moderation columns it reads', async () => {
    const res = await call(profile, '', 'ada');
    expect(res.status).toBe(200);
    const body = await res.json();
    expect(body).toMatchObject({ handle: 'ada', bio: 'ada bio', location: 'Lisbon' });
    expect(body).not.toHaveProperty('deletionScheduledAt');
    expect(body).not.toHaveProperty('banReason');
    expect(body).not.toHaveProperty('bannedUntil');
  });

  it('is a 404 for an account in its deletion grace period, banned or deleted, with no bio in the body', async () => {
    for (const handle of ['leaving', 'banned', 'gone', 'nobody']) {
      const res = await call(profile, '', handle);
      expect(res.status).toBe(404);
      expect(JSON.stringify(await res.json())).not.toContain('bio');
    }
  });

  it('is a 404 across a block with the key owner', async () => {
    h.blocked = ['ada'];
    expect((await call(profile, '', 'ada')).status).toBe(404);
  });
});

describe('GET /api/v1/users/{handle}/followers and /following', () => {
  it('is a 404 for a hidden account, before any follow row is read', async () => {
    for (const handle of ['leaving', 'banned', 'gone']) {
      expect((await call(followers, '/followers', handle)).status).toBe(404);
      expect((await call(following, '/following', handle)).status).toBe(404);
    }
    expect(h.followReads).toBe(0);
  });

  it('still lists a visible account', async () => {
    expect((await call(followers, '/followers', 'ada')).status).toBe(200);
    expect((await call(following, '/following', 'ada')).status).toBe(200);
    expect(h.followReads).toBe(2);
  });
});
