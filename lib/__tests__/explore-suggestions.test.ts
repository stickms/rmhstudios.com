/**
 * "Who to follow" suggests people: never the site's own accounts (the deleted-user owner, Question of the Day,
 * RMH News) and never a deleted account's tombstone. Both pools (Explore's and the sidebar's) take the shared
 * `peopleOnlyUserWhere()` fragment; the fragment itself is checked against rows below.
 */
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { DELETED_ACCOUNT_BAN_REASON } from '@/lib/account-lifecycle';
import { peopleOnlyUserWhere } from '@/lib/account/system-accounts';

const h = vi.hoisted(() => ({ userWhere: [] as Record<string, unknown>[] }));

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
vi.mock('@/lib/auth-session.server', () => ({ getRequestSession: async () => null }));
vi.mock('@/lib/social/follow-graph.server', () => ({ getFollowingIds: async () => [] }));
vi.mock('@/lib/db.server', () => ({
  db: {
    $queryRaw: async () => [],
    hashtag: { findMany: async () => [] },
    community: { findMany: async () => [] },
    libraryDocument: { findMany: async () => [] },
    blogPost: { findMany: async () => [] },
    userBuild: { findMany: async () => [] },
    user: {
      findMany: async (args: { where: Record<string, unknown> }) => {
        h.userWhere.push(args.where);
        return [];
      },
    },
    follow: { findMany: async () => [] },
    rMHark: { findMany: async () => [] },
  },
}));

import { listExplore } from '@/lib/explore.server';
import { getSidebarData } from '@/lib/sidebar-data';

beforeEach(() => {
  h.userWhere.length = 0;
});

type Row = { id: string; banReason: string | null };
/** Just enough of the query layer's where semantics for the fragment: `notIn`, `AND`, `OR`, equality and `not`. */
function matches(row: Row, where: Record<string, unknown>): boolean {
  return Object.entries(where).every(([key, cond]) => {
    if (key === 'AND') return (cond as Record<string, unknown>[]).every((w) => matches(row, w));
    if (key === 'OR') return (cond as Record<string, unknown>[]).some((w) => matches(row, w));
    const value = row[key as keyof Row];
    if (cond === null) return value === null;
    const c = cond as { notIn?: string[]; not?: string };
    if (c.notIn) return !c.notIn.includes(value as string);
    if ('not' in c) return value !== null && value !== c.not;
    return value === cond;
  });
}

describe('who to follow: people only', () => {
  it('leaves out the site’s own accounts and deleted-account tombstones, and keeps everyone else', () => {
    const where = peopleOnlyUserWhere();
    const rows: [Row, boolean][] = [
      [{ id: 'deleted-user', banReason: DELETED_ACCOUNT_BAN_REASON }, false],
      [{ id: 'rmh-qotd', banReason: null }, false],
      [{ id: 'rmh-news', banReason: null }, false],
      [{ id: 'gone', banReason: DELETED_ACCOUNT_BAN_REASON }, false],
      [{ id: 'maya', banReason: null }, true],
      [{ id: 'spammer', banReason: 'spam' }, true],
    ];
    for (const [row, kept] of rows) expect(matches(row, where), row.id).toBe(kept);
  });

  it('applies to Explore’s pool', async () => {
    await listExplore(null);
    expect(h.userWhere).toHaveLength(1);
    expect(h.userWhere[0]).toMatchObject({ isBot: false, ...peopleOnlyUserWhere() });
  });

  it('applies to the sidebar’s pool, beside its own handle-or-username OR', async () => {
    await getSidebarData();
    const pool = h.userWhere.find((w) => 'isBot' in w);
    expect(pool).toMatchObject({ isBot: false, ...peopleOnlyUserWhere() });
    expect(pool?.OR).toHaveLength(2);
  });
});
