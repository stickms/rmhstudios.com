/**
 * The post translation endpoint answers only for a post the viewer may read
 * (privacy criterion).
 *
 * Posts are soft-deleted: an author deletion, a moderator removal and an
 * AutoMod hold all keep the original text. The route used to authorise with
 * `canViewPost`, which checks audience only, so anyone with the id could read a
 * removed post in full through a translation. It now uses `canReadThread`
 * (deleted + blocks + audience) and refuses expired posts, as the post route does.
 */
import { beforeEach, describe, expect, it, vi } from 'vitest';

interface Post {
  content: string;
  userId: string;
  audience: 'PUBLIC' | 'PRIVATE';
  communityId: string | null;
  deletedAt: Date | null;
  expiresAt: Date | null;
  unlockPrice: number | null;
  unlocks: { id: string }[];
}

const h = vi.hoisted(() => ({
  post: null as Post | null,
  blocked: [] as string[],
  translate: vi.fn(async (text: string, to: string) => `[${to}] ${text}`),
}));

vi.mock('@/lib/prisma.server', () => ({
  prisma: { rMHark: { findUnique: async () => h.post } },
}));
vi.mock('@/lib/moderation.server', () => ({
  getBlockedAuthorIds: async () => h.blocked,
  getHiddenAuthorIds: async () => [],
}));
vi.mock('@/lib/ai/text.server', () => ({
  isAITextConfigured: () => true,
  translateText: h.translate,
}));
vi.mock('@/lib/api/implement.server', () => ({
  implement: (_contract: unknown, _options: unknown, handler: unknown) => handler,
}));

const { route } = await import('@/lib/ai/api/rmharks.$id.translate.server');

type Handler = (ctx: { request: Request; params: { id: string }; userId: string | null }) => Promise<Response>;
const GET = route.handlers.GET as unknown as Handler;

let ip = 0;
const ask = (userId: string | null, to = 'Spanish') =>
  GET({
    request: new Request(`https://rmhstudios.com/api/rmharks/p1/translate?to=${to}`, {
      headers: { 'cf-connecting-ip': `10.7.${Math.floor(ip / 250)}.${ip++ % 250}` },
    }),
    params: { id: 'p1' },
    userId,
  });

const base = (): Post => ({
  content: 'hello world',
  userId: 'author',
  audience: 'PUBLIC',
  communityId: null,
  deletedAt: null,
  expiresAt: null,
  unlockPrice: null,
  unlocks: [],
});

beforeEach(() => {
  h.post = base();
  h.blocked = [];
  h.translate.mockClear();
});

describe('GET /api/rmharks/$id/translate', () => {
  it('translates a visible public post', async () => {
    const res = await ask(null);
    expect(res.status).toBe(200);
    expect((await res.json()).text).toBe('[Spanish] hello world');
  });

  it('is a 404 for a deleted post, for anyone including its author', async () => {
    h.post = { ...base(), deletedAt: new Date() };
    for (const viewer of [null, 'author', 'someone']) {
      expect((await ask(viewer)).status).toBe(404);
    }
    expect(h.translate).not.toHaveBeenCalled();
  });

  it('is a 404 for an expired post', async () => {
    h.post = { ...base(), expiresAt: new Date(Date.now() - 1000) };
    expect((await ask(null)).status).toBe(404);
    expect(h.translate).not.toHaveBeenCalled();
  });

  it('is a 404 for a viewer who has blocked (or is blocked by) the author', async () => {
    h.blocked = ['author'];
    expect((await ask('viewer')).status).toBe(404);
    expect(h.translate).not.toHaveBeenCalled();
  });

  it('serves an edited post a fresh translation, not the memoized one', async () => {
    h.post = { ...base(), content: 'first version' };
    expect((await (await ask(null, 'French')).json()).text).toBe('[French] first version');
    h.post = { ...base(), content: 'second version' };
    expect((await (await ask(null, 'French')).json()).text).toBe('[French] second version');
  });

  it('does not serve a memoized translation once the post is removed', async () => {
    expect((await ask(null, 'German')).status).toBe(200);
    h.post = { ...base(), deletedAt: new Date() };
    expect((await ask(null, 'German')).status).toBe(404);
  });
});
