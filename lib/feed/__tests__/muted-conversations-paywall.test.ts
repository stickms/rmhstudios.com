import { beforeEach, describe, expect, it, vi } from 'vitest';

// The Muted conversations list names each muted post by its first line. Muting is allowed on any post the member can
// see, a locked paid post included, so the list must not become a way to read a paid post without unlocking it: the row
// keeps its link and author, never the text, unless the viewer wrote the post or unlocked it.

interface Post {
  id: string;
  content: string;
  userId: string;
  unlockPrice: number | null;
  unlockedBy: string[];
}

const h = vi.hoisted(() => ({
  posts: [] as Post[],
  prefs: [] as { scopeKey: string; muteUntil: Date | null; mentionsOnly: boolean; pinned: boolean }[],
  postArgs: [] as unknown[],
}));

vi.mock('@/lib/prisma.server', () => ({
  prisma: {
    conversationPref: {
      findMany: vi.fn(async () => h.prefs),
    },
    rMHark: {
      findMany: vi.fn(
        async (args: {
          where: { id: { in: string[] } };
          select: { unlocks?: { where: { userId: string } } };
        }) => {
          h.postArgs.push(args);
          const viewer = args.select.unlocks?.where.userId;
          return h.posts
            .filter((p) => args.where.id.in.includes(p.id))
            .map((p) => ({
              id: p.id,
              content: p.content,
              userId: p.userId,
              unlockPrice: p.unlockPrice,
              unlocks: args.select.unlocks
                ? p.unlockedBy.filter((u) => u === viewer).map((u) => ({ id: `unlock-${u}` }))
                : undefined,
              user: { id: p.userId, name: 'Bob', handle: 'bob', image: null },
            }));
        },
      ),
    },
  },
}));
vi.mock('@/lib/feed/audience.server', () => ({
  viewerVisiblePostWhere: async () => ({ deletedAt: null }),
}));
vi.mock('@/lib/moderation.server', () => ({ getBlockedAuthorIds: async () => [] }));

const { listMutedConversations } = await import('@/lib/feed/conversation-controls.server');

const SECRET = 'the paid answer is 42';

beforeEach(() => {
  h.postArgs = [];
  h.prefs = [{ scopeKey: 'post:paid', muteUntil: null, mentionsOnly: true, pinned: false }];
  h.posts = [{ id: 'paid', content: SECRET, userId: 'bob', unlockPrice: 50, unlockedBy: ['carol'] }];
});

describe('listMutedConversations and the paywall', () => {
  it('withholds the text of a paid post the viewer has not unlocked, keeping the row and its link', async () => {
    const { items } = await listMutedConversations('alice', null);
    expect(items).toHaveLength(1);
    expect(items[0]!.post).toMatchObject({ text: '', locked: true, link: '/u/bob/post/paid' });
    expect(JSON.stringify(items)).not.toContain('42');
  });

  it('asks only for the viewer’s own unlock row', async () => {
    await listMutedConversations('alice', null);
    expect(h.postArgs[0]).toMatchObject({
      select: { unlockPrice: true, userId: true, unlocks: { where: { userId: 'alice' } } },
    });
  });

  it('shows the first line to a viewer who unlocked the post', async () => {
    const { items } = await listMutedConversations('carol', null);
    expect(items[0]!.post).toMatchObject({ text: SECRET });
    expect(items[0]!.post).not.toHaveProperty('locked');
  });

  it('shows the first line to the author', async () => {
    const { items } = await listMutedConversations('bob', null);
    expect(items[0]!.post?.text).toBe(SECRET);
  });

  it('shows the first line of a free post', async () => {
    h.posts = [{ id: 'paid', content: 'free words', userId: 'bob', unlockPrice: null, unlockedBy: [] }];
    const { items } = await listMutedConversations('alice', null);
    expect(items[0]!.post?.text).toBe('free words');
  });
});
