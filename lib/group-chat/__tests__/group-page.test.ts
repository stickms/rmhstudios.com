import { beforeEach, describe, expect, it, vi } from 'vitest';

const h = vi.hoisted(() => ({ rows: [] as { id: string }[], asked: [] as unknown[] }));

vi.mock('@/lib/db.server', () => ({
  db: {
    chatMessage: {
      findMany: async (query: { take: number }) => {
        h.asked.push(query);
        return h.rows.slice(0, query.take);
      },
      findFirst: async ({ where }: { where: { id: string } }) =>
        where.id === 'm2' ? { createdAt: new Date(Date.UTC(2026, 11, 1, 12, 2)) } : null,
    },
  },
}));

import { loadGroupPage } from '@/lib/group-chat/page.server';

beforeEach(() => {
  // Newest first, as the query orders them.
  h.rows = [{ id: 'm3' }, { id: 'm2' }, { id: 'm1' }];
  h.asked = [];
});

describe('a page of a group', () => {
  it('holds the newest messages, oldest first, and says there are more', async () => {
    const got = await loadGroupPage('g1', { limit: 2 });
    expect(got.rows.map((m) => m.id)).toEqual(['m2', 'm3']);
    expect(got.hasMore).toBe(true);
    expect(h.asked[0]).toMatchObject({ orderBy: { createdAt: 'desc' }, take: 3 });
  });

  it('carries on before a message of the group', async () => {
    await loadGroupPage('g1', { before: 'm2', limit: 2 });
    expect(h.asked[0]).toMatchObject({ where: { createdAt: { lt: new Date(Date.UTC(2026, 11, 1, 12, 2)) } } });
  });

  it('gives nothing for a cursor that is not a message of the group', async () => {
    const got = await loadGroupPage('g1', { before: 'elsewhere' });
    expect(got).toEqual({ rows: [], hasMore: false });
    expect(h.asked).toEqual([]);
  });
});
