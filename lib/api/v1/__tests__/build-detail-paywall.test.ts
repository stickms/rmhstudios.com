/**
 * `GET /api/v1/builds/{slug}`, driven through the real developer-API wrapper: a paid build's readme, repo and demo
 * are the marketplace's paid content, so the key owner gets them only for a build they made or unlocked, or a free
 * one (the site's `projectBuildDetail` gate). A locked build still answers 200, with those fields null.
 */
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { handlersOf, type TestHandler } from '@/lib/__tests__/api-handlers-of';

interface BuildRow {
  userId: string;
  price: number | null;
  unlockers: string[];
}

const h = vi.hoisted(() => ({
  keyOwner: 'owner_1',
  builds: {} as Record<string, BuildRow>,
}));

vi.mock('@/lib/api/developer-auth.server', async (orig) => ({
  ...(await orig<typeof import('@/lib/api/developer-auth.server')>()),
  authenticateApiKey: async () => ({
    ok: true,
    userId: h.keyOwner,
    tier: 'starter',
    keyId: 'key_1',
    scopes: ['read:builds'],
    testMode: false,
    allowedCidrs: [],
    rateLimitPerMinute: null,
  }),
  touchApiKeyLastUsed: () => undefined,
}));
vi.mock('@/lib/redis.server', () => ({ redisRateLimit: async () => null, redisIncrBy: async () => null }));
vi.mock('@/lib/api/usage.server', () => ({ recordUsage: vi.fn() }));
vi.mock('@tanstack/react-router', () => ({ createFileRoute: () => (config: unknown) => ({ options: config }) }));

const README = 'SECRET-README: the paid walkthrough';
const REPO = 'https://example.test/secret-repo';
const DEMO = 'https://example.test/secret-demo';

vi.mock('@/lib/prisma.server', () => ({
  prisma: {
    userBuild: {
      findUnique: async ({ where }: { where: { slug: string } }) => {
        const b = h.builds[where.slug];
        if (!b) return null;
        return {
          id: where.slug,
          userId: b.userId,
          slug: where.slug,
          title: 'A build',
          description: 'What it does',
          readme: README,
          repoUrl: REPO,
          demoUrl: DEMO,
          thumbnailUrl: null,
          thumbnailAlt: null,
          technologies: ['react'],
          price: b.price,
          visibility: 'PUBLIC',
          likeCount: 0,
          commentCount: 0,
          viewCount: 0,
          createdAt: new Date('2026-01-01T00:00:00Z'),
          publishedAt: new Date('2026-01-01T00:00:00Z'),
          category: null,
          user: { id: b.userId, name: 'Maker', handle: 'maker', image: null },
          tags: [],
          screenshots: [],
          versions: [],
        };
      },
    },
    buildUnlock: {
      findUnique: async ({ where }: { where: { userId_buildId: { userId: string; buildId: string } } }) => {
        const { userId, buildId } = where.userId_buildId;
        return h.builds[buildId]?.unlockers.includes(userId) ? { id: `unlock_${userId}` } : null;
      },
    },
  },
}));

const route = handlersOf<TestHandler>((await import('../../../../app/routes/api/v1/builds/$slug')).Route);
const { KEY_PREFIX } = await import('@/lib/api/developer-auth.server');
const BEARER = `Bearer ${KEY_PREFIX}${'k'.repeat(24)}`;
const get = (slug: string) =>
  route!.GET!({
    request: new Request(`https://x.test/api/v1/builds/${slug}`, { headers: { authorization: BEARER } }),
    params: { slug },
  });

beforeEach(() => {
  h.keyOwner = 'owner_1';
  h.builds = {
    paid: { userId: 'maker_1', price: 50, unlockers: ['buyer_1'] },
    free: { userId: 'maker_1', price: 0, unlockers: [] },
    unpriced: { userId: 'maker_1', price: null, unlockers: [] },
  };
});

describe('GET /api/v1/builds/{slug} paywall', () => {
  it('locks a paid build the key owner neither made nor unlocked', async () => {
    const res = await get('paid');
    expect(res.status).toBe(200);
    const text = await res.text();
    expect(text).not.toContain('SECRET-README');
    expect(text).not.toContain(REPO);
    expect(text).not.toContain(DEMO);
    const body = JSON.parse(text);
    expect(body).toMatchObject({
      readme: null,
      repoUrl: null,
      demoUrl: null,
      locked: true,
      unlocked: false,
      price: 50,
    });
    // The selected owner and build ids are not part of the response.
    expect(body).not.toHaveProperty('userId');
    expect(body).not.toHaveProperty('id');
  });

  it('opens a paid build to its author', async () => {
    h.keyOwner = 'maker_1';
    const body = await (await get('paid')).json();
    expect(body).toMatchObject({ readme: README, repoUrl: REPO, demoUrl: DEMO, locked: false, unlocked: true });
  });

  it('opens a paid build to a member who unlocked it', async () => {
    h.keyOwner = 'buyer_1';
    const body = await (await get('paid')).json();
    expect(body).toMatchObject({ readme: README, repoUrl: REPO, demoUrl: DEMO, locked: false, unlocked: true });
  });

  it.each(['free', 'unpriced'])('opens a %s build to anyone', async (slug) => {
    const body = await (await get(slug)).json();
    expect(body).toMatchObject({ readme: README, repoUrl: REPO, demoUrl: DEMO, locked: false, unlocked: true });
  });
});
