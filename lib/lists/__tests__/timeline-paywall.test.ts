/**
 * The list timeline hydrates its own rows (not through `applyLock`), so it applies the
 * paywall itself: a priced post comes back with no text unless the viewer wrote it or
 * unlocked it. A keyword feed never matches a priced post the viewer cannot read, or its
 * search would work as a substring oracle on the locked text.
 */
import { describe, it, expect, vi, beforeEach } from 'vitest';

const h = vi.hoisted(() => ({
  memberFindMany: vi.fn(),
  feedFindUnique: vi.fn(),
  rmharkFindMany: vi.fn(),
  closeFriendFindMany: vi.fn(),
}));

vi.mock('@/lib/prisma.server', () => ({
  prisma: {
    customFeed: { findUnique: h.feedFindUnique },
    customFeedMember: { findMany: h.memberFindMany },
    rMHark: { findMany: h.rmharkFindMany },
    closeFriend: { findMany: h.closeFriendFindMany },
  },
}));
vi.mock('@/lib/social/follow-graph.server', () => ({ getFollowingIds: async () => [] }));
vi.mock('@/lib/moderation.server', () => ({
  getHiddenAuthorIds: async () => [],
  getBlockedAuthorIds: async () => [],
}));

import { listTimeline } from '@/lib/lists/lists.server';
import { readFeedPage } from '@/lib/feeds/feeds.server';

const SECRET = 'the paid walkthrough text';
const at = new Date('2026-12-01T00:00:00Z');
const user = { id: 'creator', name: 'Creator', handle: 'creator', image: null };

interface Row {
  id: string;
  userId: string;
  unlockPrice: number | null;
  unlockedBy: string[];
}
let rows: Row[] = [];

beforeEach(() => {
  h.feedFindUnique.mockReset().mockResolvedValue({ id: 'l1', kind: 'list', tags: [], keywords: [], query: null });
  h.memberFindMany.mockReset().mockResolvedValue([{ userId: 'creator' }]);
  h.closeFriendFindMany.mockReset().mockResolvedValue([]);
  rows = [];
  h.rmharkFindMany
    .mockReset()
    .mockImplementation(
      async ({ select }: { select: { content?: boolean; unlocks?: { where: { userId: string } } } }) => {
        // The page read selects ids only; the hydration read selects the row.
        if (!select.content) return rows.map((r) => ({ id: r.id, createdAt: at }));
        const viewer = select.unlocks?.where.userId;
        return rows.map((r) => ({
          id: r.id,
          userId: r.userId,
          content: SECRET,
          contentWarning: null,
          createdAt: at,
          unlockPrice: r.unlockPrice,
          ...(select.unlocks ? { unlocks: r.unlockedBy.filter((u) => u === viewer).map((u) => ({ id: u })) } : {}),
          user,
        }));
      },
    );
});

describe('listTimeline paywall', () => {
  it('blanks a priced post by someone else that the viewer has not unlocked', async () => {
    rows = [{ id: 'p1', userId: 'creator', unlockPrice: 25, unlockedBy: [] }];
    const out = await listTimeline('viewer', 'l1');
    expect(out.items).toHaveLength(1);
    expect(out.items[0]).toMatchObject({ id: 'p1', content: '', locked: true, unlockPrice: 25 });
    expect(JSON.stringify(out)).not.toContain(SECRET);
  });

  it('locks a priced post for an anonymous reader', async () => {
    rows = [{ id: 'p1', userId: 'creator', unlockPrice: 25, unlockedBy: ['viewer'] }];
    const out = await listTimeline(null, 'l1');
    expect(out.items[0]).toMatchObject({ content: '', locked: true });
    // No viewer, so no unlock rows are read at all.
    expect(h.rmharkFindMany.mock.calls[1][0].select.unlocks).toBeUndefined();
  });

  it('shows the author their own priced post', async () => {
    rows = [{ id: 'p1', userId: 'creator', unlockPrice: 25, unlockedBy: [] }];
    const out = await listTimeline('creator', 'l1');
    expect(out.items[0]).toMatchObject({ content: SECRET });
    expect(out.items[0]!.locked).toBeUndefined();
  });

  it('shows a viewer who unlocked it the text', async () => {
    rows = [{ id: 'p1', userId: 'creator', unlockPrice: 25, unlockedBy: ['viewer'] }];
    const out = await listTimeline('viewer', 'l1');
    expect(out.items[0]).toMatchObject({ content: SECRET });
    expect(h.rmharkFindMany.mock.calls[1][0].select.unlocks).toEqual({
      where: { userId: 'viewer' },
      select: { id: true },
    });
  });

  it('leaves a free post as it was', async () => {
    rows = [{ id: 'p1', userId: 'creator', unlockPrice: null, unlockedBy: [] }];
    const out = await listTimeline('viewer', 'l1');
    expect(out.items[0]).toMatchObject({ content: SECRET });
  });
});

describe('readFeedPage text sources', () => {
  it('matches keywords only in posts the viewer may read in full', async () => {
    h.memberFindMany.mockResolvedValue([]);
    await readFeedPage({ id: 'f1', tags: [], keywords: ['walkthrough'], alertQuery: null }, 'viewer', {
      pageSize: 10,
    });
    const and = JSON.stringify(h.rmharkFindMany.mock.calls[0][0].where.AND);
    expect(and).toContain('{"unlockPrice":null}');
    expect(and).toContain('{"unlocks":{"some":{"userId":"viewer"}}}');
  });

  it('matches an alert only in free posts for an anonymous reader', async () => {
    h.memberFindMany.mockResolvedValue([]);
    await readFeedPage({ id: 'f1', tags: [], keywords: [], alertQuery: 'walkthrough' }, null, { pageSize: 10 });
    const and = h.rmharkFindMany.mock.calls[0][0].where.AND;
    expect(and).toContainEqual({ OR: [{ unlockPrice: null }, { unlockPrice: { lte: 0 } }] });
  });

  it('keeps priced posts in a people source (the hydration blanks them)', async () => {
    await readFeedPage({ id: 'l1', tags: [], keywords: [], alertQuery: null }, 'viewer', { pageSize: 10 });
    expect(JSON.stringify(h.rmharkFindMany.mock.calls[0][0].where)).not.toContain('unlockPrice');
  });
});
