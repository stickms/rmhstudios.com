/**
 * Security audit (2026-12): the list page's server function passed its input straight to `getListDetail`, and a GET
 * server function's input is JSON the caller wrote. An object id such as `{ not: '' }` made the list lookup a filter
 * (visibility was checked on whichever list it matched) and the member query a filter too (members of every feed it
 * matched, private lists and other kinds of feed included). The id must be a string, the lookup is by unique id, and
 * the members are read by the id of the row that passed the visibility check.
 */
import { describe, it, expect, vi, beforeEach } from 'vitest';

const h = vi.hoisted(() => ({
  feedFindUnique: vi.fn(),
  feedFindFirst: vi.fn(),
  memberFindMany: vi.fn(),
  memberDeleteMany: vi.fn(),
}));

vi.mock('@/lib/prisma.server', () => ({
  prisma: {
    customFeed: { findUnique: h.feedFindUnique, findFirst: h.feedFindFirst },
    customFeedMember: { findMany: h.memberFindMany, deleteMany: h.memberDeleteMany },
  },
}));

import { getListDetail, removeMember, ListError } from '@/lib/lists/lists.server';

const LIST = {
  id: 'list-1',
  kind: 'list',
  ownerId: 'owner',
  name: 'Friends',
  description: null,
  visibility: 'UNLISTED',
  isPublic: false,
  pinned: false,
  _count: { members: 0 },
};

beforeEach(() => {
  h.feedFindUnique.mockReset().mockResolvedValue(LIST);
  h.feedFindFirst.mockReset().mockResolvedValue(LIST);
  h.memberFindMany.mockReset().mockResolvedValue([]);
  h.memberDeleteMany.mockReset().mockResolvedValue({ count: 1 });
});

describe('getListDetail', () => {
  it.each([
    ['{ not: "x" }', { not: 'x' }],
    ['{ in: [...] }', { in: ['list-1', 'private-list'] }],
    ['{ gte, lt }', { gte: 'a', lt: 'z' }],
    ['an array', ['list-1']],
    ['a number', 1],
  ])('an id of %s is not found, and nothing is queried', async (_label, id) => {
    expect(await getListDetail(id as unknown as string, null)).toBeNull();
    expect(await getListDetail(id as unknown as string, 'owner')).toBeNull();
    expect(h.feedFindUnique).not.toHaveBeenCalled();
    expect(h.feedFindFirst).not.toHaveBeenCalled();
    expect(h.memberFindMany).not.toHaveBeenCalled();
  });

  it('looks the list up by unique id and reads the members of that row only', async () => {
    const detail = await getListDetail('list-1', null);
    expect(detail?.list.id).toBe('list-1');
    expect(h.feedFindUnique.mock.calls[0][0].where).toEqual({ id: 'list-1' });
    expect(h.memberFindMany.mock.calls[0][0].where).toEqual({ feedId: 'list-1' });
  });

  it('a feed of another kind is not a list', async () => {
    h.feedFindUnique.mockResolvedValue({ ...LIST, kind: 'feed' });
    expect(await getListDetail('list-1', 'owner')).toBeNull();
    expect(h.memberFindMany).not.toHaveBeenCalled();
  });

  it('a private list is hidden from everyone but its owner, members included', async () => {
    h.feedFindUnique.mockResolvedValue({ ...LIST, visibility: 'PRIVATE' });
    expect(await getListDetail('list-1', 'stranger')).toBeNull();
    expect(await getListDetail('list-1', null)).toBeNull();
    expect(h.memberFindMany).not.toHaveBeenCalled();
    expect((await getListDetail('list-1', 'owner'))?.list.isOwner).toBe(true);
  });
});

describe('removeMember', () => {
  it('an id that is not a string is not found, and nothing is deleted', async () => {
    await expect(removeMember('owner', { not: '' } as unknown as string, 'u1')).rejects.toBeInstanceOf(ListError);
    await expect(removeMember('owner', 'list-1', { not: '' } as unknown as string)).rejects.toThrow('NOT_FOUND');
    expect(h.memberDeleteMany).not.toHaveBeenCalled();
  });

  it('deletes by the id of the list that was checked', async () => {
    await removeMember('owner', 'list-1', 'u1');
    expect(h.memberDeleteMany).toHaveBeenCalledWith({ where: { feedId: 'list-1', userId: 'u1' } });
  });

  it('a feed of another kind is not found', async () => {
    h.feedFindUnique.mockResolvedValue({ ...LIST, kind: 'feed' });
    await expect(removeMember('owner', 'list-1', 'u1')).rejects.toThrow('NOT_FOUND');
    expect(h.memberDeleteMany).not.toHaveBeenCalled();
  });
});
