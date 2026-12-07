/**
 * "Who to follow" suggests people: never the site's own accounts (the deleted-user owner, Question of the Day,
 * RMH News) and never a deleted account's tombstone. The exclusion lives in the cached pool's query.
 */
import { describe, expect, it, vi } from 'vitest';
import { DELETED_ACCOUNT_BAN_REASON } from '@/lib/account-lifecycle';
import { DELETED_USER_ID } from '@/lib/account/deleted-user';
import { QOTD_USER_ID } from '@/lib/posts-plus/qotd-thread';
import { NEWS_USER_ID } from '@/lib/news-wire/discussion';

const h = vi.hoisted(() => ({ userWhere: [] as unknown[] }));

vi.mock('@/lib/cached.server', () => ({
  cached: async (_k: string, _t: number, fn: () => unknown) => fn(),
}));
vi.mock('@/lib/moderation.server', () => ({ getHiddenAuthorIds: async () => [] }));
vi.mock('@/lib/feed/map-feed-item.server', () => ({
  rmharkIncludeLite: () => ({}),
  mapRmharksWithBoundedReactions: async () => [],
}));
vi.mock('@/lib/feed/timeline', () => ({
  getMutedWords: async () => [],
  applyMutedWords: (items: unknown[]) => items,
}));
vi.mock('@/lib/prisma.server', () => ({
  prisma: {
    $queryRaw: async () => [],
    hashtag: { findMany: async () => [] },
    community: { findMany: async () => [] },
    libraryDocument: { findMany: async () => [] },
    user: {
      findMany: async (args: { where: unknown }) => {
        h.userWhere.push(args.where);
        return [];
      },
    },
    follow: { findMany: async () => [] },
    rMHark: { findMany: async () => [] },
  },
}));

import { listExplore } from '@/lib/explore.server';

describe('who to follow: people only', () => {
  it('leaves system accounts and deleted-account tombstones out of the pool', async () => {
    await listExplore(null);
    expect(h.userWhere).toHaveLength(1);
    expect(h.userWhere[0]).toEqual({
      isBot: false,
      id: { notIn: expect.arrayContaining([DELETED_USER_ID, QOTD_USER_ID, NEWS_USER_ID]) },
      OR: [{ banReason: null }, { banReason: { not: DELETED_ACCOUNT_BAN_REASON } }],
    });
  });
});
