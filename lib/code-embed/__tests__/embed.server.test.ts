/**
 * Who a post's runnable snippet (GET /api/rmharks/:id/embed) is served to. The snippet can be what a paid post
 * sells, so it follows the post's lock (like a pinned vibe), and it goes with an expired or deleted post and is
 * kept from a reader the post's visibility rule refuses.
 */
import { beforeEach, describe, expect, it, vi } from 'vitest';

const h = vi.hoisted(() => ({
  post: null as Record<string, unknown> | null,
  unlockers: [] as string[],
  canRead: true,
  selects: [] as Record<string, unknown>[],
}));

vi.mock('@/lib/prisma.server', () => ({
  prisma: {
    rMHark: {
      findUnique: async (args: { select: Record<string, unknown> & { unlocks?: { where: { userId: string } } } }) => {
        h.selects.push(args.select);
        if (!h.post) return null;
        const who = args.select.unlocks?.where.userId;
        return {
          ...h.post,
          ...(args.select.unlocks ? { unlocks: who && h.unlockers.includes(who) ? [{ id: 'u1' }] : [] } : {}),
        };
      },
    },
  },
}));
vi.mock('@/lib/feed/audience.server', () => ({
  canReadThread: async () => h.canRead,
}));

import { getPostEmbed } from '../embed.server';

const snippet = { html: '<canvas></canvas>', css: 'canvas{}', js: 'draw()' };

beforeEach(() => {
  h.canRead = true;
  h.unlockers = [];
  h.selects = [];
  h.post = {
    id: 'p1',
    userId: 'author',
    audience: 'PUBLIC',
    communityId: null,
    deletedAt: null,
    expiresAt: null,
    unlockPrice: null,
    codeEmbed: { id: 'e1', postId: 'p1', ...snippet },
  };
});

describe('getPostEmbed', () => {
  it('serves a free public post’s snippet, and only its html, css and js', async () => {
    expect(await getPostEmbed('p1', null)).toEqual(snippet);
  });

  it('keeps a paid post’s snippet from a signed-out reader and from one who has not unlocked it', async () => {
    h.post!.unlockPrice = 50;
    expect(await getPostEmbed('p1', null)).toBeNull();
    expect(await getPostEmbed('p1', 'stranger')).toBeNull();
    h.unlockers = ['payer'];
    expect(await getPostEmbed('p1', 'stranger')).toBeNull();
  });

  it('serves a paid post’s snippet to its author and to a reader who unlocked it', async () => {
    h.post!.unlockPrice = 50;
    expect(await getPostEmbed('p1', 'author')).toEqual(snippet);
    h.unlockers = ['payer'];
    expect(await getPostEmbed('p1', 'payer')).toEqual(snippet);
  });

  it('reads only the viewer’s own unlock', async () => {
    await getPostEmbed('p1', 'payer');
    expect(h.selects.at(-1)?.unlocks).toEqual({ where: { userId: 'payer' }, select: { id: true } });
  });

  it('is gone once the post expires, even before the sweep', async () => {
    h.post!.expiresAt = new Date(Date.now() - 1000);
    expect(await getPostEmbed('p1', 'author')).toBeNull();
  });

  it('is gone with a deleted post', async () => {
    h.post!.deletedAt = new Date();
    expect(await getPostEmbed('p1', 'author')).toBeNull();
  });

  it('is kept from a reader the post’s visibility refuses (audience, community, a block)', async () => {
    h.canRead = false;
    expect(await getPostEmbed('p1', 'stranger')).toBeNull();
  });

  it('is null for a post without a snippet', async () => {
    h.post!.codeEmbed = null;
    expect(await getPostEmbed('p1', null)).toBeNull();
  });
});
