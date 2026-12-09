/**
 * Lists — server logic (§3). A list is a Feed of kind 'list' (`CustomFeed`,
 * `lib/feeds/kinds.ts`) whose people are its `CustomFeedMember` rows. List
 * CRUD, membership, and a lightweight list timeline, paged by the same
 * `readFeedPage` every feed uses (posts from the members, honoring audience,
 * blocks and mutes).
 */
import { previewTextFor } from '@/lib/feed/content-warning';
import { isLocked } from '@/lib/feed/map-feed-item.server';
import { prisma } from '@/lib/prisma.server';
import { lockKey } from '@/lib/db/advisory-lock.server';
import { isDeletedAccount } from '@/lib/account-lifecycle';
import {
  feedSourceSelect,
  readFeedPage,
  readableByOthers,
  setFeedPeople,
  toFeedSource,
} from '@/lib/feeds/feeds.server';
import { resolveUser, userDisplaySelect, type ResolvedUser } from '@/lib/user-display';
import { MAX_LISTS, MAX_MEMBERS, MAX_PINNED, type ListView } from '@/lib/lists/constants';

export class ListError extends Error {}

/** The lock a list's membership writes take: the cap, the leave check and the block check all happen under it. */
export const listMembersLockKey = (listId: string) => `list-members:${listId}`;

/** An account nobody may add to a list: erased, with a deletion scheduled, or banned now. */
function unaddableAccount(u: {
  id?: string;
  banReason?: string | null;
  bannedUntil?: Date | null;
  deletionScheduledAt?: Date | null;
}): boolean {
  return (
    isDeletedAccount(u) ||
    u.deletionScheduledAt != null ||
    (u.bannedUntil != null && u.bannedUntil.getTime() > Date.now())
  );
}

export async function getUserLists(
  ownerId: string,
  targetUserId?: string,
): Promise<(ListView & { containsTarget?: boolean })[]> {
  const lists = await prisma.customFeed.findMany({
    where: { ownerId, kind: 'list' },
    orderBy: [{ pinned: 'desc' }, { createdAt: 'desc' }],
    select: {
      id: true,
      name: true,
      description: true,
      visibility: true,
      pinned: true,
      _count: { select: { members: true } },
      ...(targetUserId
        ? { members: { where: { userId: targetUserId }, select: { userId: true } } }
        : {}),
    },
  });
  return lists.map((l) => ({
    id: l.id,
    name: l.name,
    bio: l.description,
    visibility: String(l.visibility),
    pinned: l.pinned,
    memberCount: l._count.members,
    isOwner: true,
    ...(targetUserId
      ? { containsTarget: ((l as { members?: { userId: string }[] }).members?.length ?? 0) > 0 }
      : {}),
  }));
}

export async function createList(
  ownerId: string,
  data: { name: string; bio?: string; visibility?: 'PRIVATE' | 'UNLISTED' },
): Promise<ListView> {
  const count = await prisma.customFeed.count({ where: { ownerId, kind: 'list' } });
  if (count >= MAX_LISTS) throw new ListError('LIST_LIMIT');
  const list = await prisma.customFeed.create({
    data: {
      ownerId,
      kind: 'list',
      name: data.name,
      description: data.bio ?? null,
      visibility: data.visibility ?? 'PRIVATE',
      tags: [],
      keywords: [],
    },
    select: { id: true, name: true, description: true, visibility: true, pinned: true },
  });
  return {
    id: list.id,
    name: list.name,
    bio: list.description,
    visibility: String(list.visibility),
    pinned: list.pinned,
    memberCount: 0,
    isOwner: true,
  };
}

export async function updateList(
  ownerId: string,
  listId: string,
  data: {
    name?: string;
    bio?: string | null;
    visibility?: 'PRIVATE' | 'UNLISTED';
    pinned?: boolean;
  },
): Promise<void> {
  if (data.pinned === true) {
    const pinnedCount = await prisma.customFeed.count({
      where: { ownerId, kind: 'list', pinned: true, id: { not: listId } },
    });
    if (pinnedCount >= MAX_PINNED) throw new ListError('PIN_LIMIT');
  }
  const { bio, ...rest } = data;
  const res = await prisma.customFeed.updateMany({
    where: { id: listId, ownerId, kind: 'list' },
    data: { ...rest, ...(bio !== undefined ? { description: bio } : {}) },
  });
  if (res.count === 0) throw new ListError('NOT_FOUND');
}

export async function deleteList(ownerId: string, listId: string): Promise<void> {
  const res = await prisma.customFeed.deleteMany({ where: { id: listId, ownerId, kind: 'list' } });
  if (res.count === 0) throw new ListError('NOT_FOUND');
}

/**
 * Add a member (the owner's write). The leave, block, ban and deletion checks and the cap all run inside one
 * transaction under the list's membership lock, so a block or a leave that committed first always wins. Every reason
 * for a refusal is the one `MEMBER_REFUSED`, so a refusal reveals nothing about which it was.
 */
export async function addMember(ownerId: string, listId: string, userId: string): Promise<void> {
  const list = await prisma.customFeed.findFirst({
    where: { id: listId, ownerId, kind: 'list' },
    select: { id: true },
  });
  if (!list) throw new ListError('NOT_FOUND');
  await prisma.$transaction(async (tx) => {
    await lockKey(tx, listMembersLockKey(listId));
    const left = await tx.listLeave.findUnique({
      where: { feedId_userId: { feedId: listId, userId } },
      select: { userId: true },
    });
    const block = await tx.userBlock.findFirst({
      where: {
        OR: [
          { blockerId: ownerId, blockedId: userId },
          { blockerId: userId, blockedId: ownerId },
        ],
      },
      select: { id: true },
    });
    const user = await tx.user.findUnique({
      where: { id: userId },
      select: { id: true, banReason: true, bannedUntil: true, deletionScheduledAt: true },
    });
    if (left || block || !user || unaddableAccount(user)) throw new ListError('MEMBER_REFUSED');
    const count = await tx.customFeedMember.count({ where: { feedId: listId } });
    if (count >= MAX_MEMBERS) throw new ListError('MEMBER_LIMIT');
    await tx.customFeedMember.upsert({
      where: { feedId_userId: { feedId: listId, userId } },
      create: { feedId: listId, userId },
      update: {},
    });
  });
}

/**
 * Replace a list's members with exactly `userIds` (the developer API's one list write). Ownership and kind are
 * checked here, the cap applies to the whole set, and `setFeedPeople` does the delete-and-insert. Members who left
 * the list are dropped under the membership lock and returned (the caller reports them); who else may be a member
 * (blocks, bans, deleted accounts) is the caller's decision: this only stores the ids it is given.
 */
export async function replaceListMembers(ownerId: string, listId: string, userIds: string[]): Promise<string[]> {
  const list = await prisma.customFeed.findFirst({
    where: { id: listId, ownerId, kind: 'list' },
    select: { id: true },
  });
  if (!list) throw new ListError('NOT_FOUND');
  const unique = [...new Set(userIds)];
  if (unique.length > MAX_MEMBERS) throw new ListError('MEMBER_LIMIT');
  return prisma.$transaction(async (tx) => {
    await lockKey(tx, listMembersLockKey(listId));
    const left = unique.length
      ? await tx.listLeave.findMany({ where: { feedId: listId, userId: { in: unique } }, select: { userId: true } })
      : [];
    const gone = new Set(left.map((l) => l.userId));
    await setFeedPeople(
      listId,
      unique.filter((id) => !gone.has(id)),
      tx,
    );
    return [...gone];
  });
}

/** Remove a member. The list owner may remove anyone; a member may remove themselves. */
export async function removeMember(actorId: string, listId: string, userId: string): Promise<void> {
  if (typeof listId !== 'string' || typeof userId !== 'string') throw new ListError('NOT_FOUND');
  const list = await prisma.customFeed.findUnique({
    where: { id: listId },
    select: { id: true, kind: true, ownerId: true },
  });
  if (!list || list.kind !== 'list') throw new ListError('NOT_FOUND');
  if (list.ownerId !== actorId && userId !== actorId) throw new ListError('FORBIDDEN');
  await prisma.customFeedMember.deleteMany({ where: { feedId: list.id, userId } });
}

export interface ListDetail {
  list: ListView;
  members: ResolvedUser[];
}

/**
 * Resolve a list for a viewer, honoring visibility. Returns null if not visible.
 *
 * The id is looked up with `findUnique` (whose `id` takes only a plain string) and the members are read by the id of
 * the row that passed the visibility check, never the caller's value: an object id such as `{ not: '' }` reaching a
 * `findFirst` / `findMany` filter would check one list's visibility and return the members of every feed it matched.
 */
export async function getListDetail(
  listId: string,
  viewerId: string | null,
): Promise<ListDetail | null> {
  if (typeof listId !== 'string') return null;
  const list = await prisma.customFeed.findUnique({
    where: { id: listId },
    select: {
      id: true,
      kind: true,
      ownerId: true,
      name: true,
      description: true,
      visibility: true,
      isPublic: true,
      pinned: true,
      _count: { select: { members: true } },
    },
  });
  if (!list || list.kind !== 'list') return null;
  const isOwner = viewerId === list.ownerId;
  if (!isOwner && !readableByOthers(list)) return null;

  const memberRows = await prisma.customFeedMember.findMany({
    where: { feedId: list.id },
    orderBy: { addedAt: 'desc' },
    take: 200,
    select: { user: { select: userDisplaySelect } },
  });
  return {
    list: {
      id: list.id,
      name: list.name,
      bio: list.description,
      visibility: String(list.visibility),
      pinned: list.pinned,
      memberCount: list._count.members,
      isOwner,
    },
    members: memberRows.map((m) => resolveUser(m.user)),
  };
}

export interface ListTimelinePost {
  id: string;
  content: string;
  createdAt: string;
  author: ResolvedUser;
  /** A priced post the viewer has not unlocked: `content` is empty, as on every other feed (`applyLock`). */
  locked?: boolean;
  unlockPrice?: number;
}

const TIMELINE_PAGE = 30;

/** Lightweight chronological timeline of the list's members' posts (the shared feed reader). */
export async function listTimeline(
  viewerId: string | null,
  listId: string,
  cursor?: string,
): Promise<{ items: ListTimelinePost[]; nextCursor: string | null }> {
  const list = await prisma.customFeed.findUnique({
    where: { id: listId },
    select: feedSourceSelect,
  });
  if (!list) return { items: [], nextCursor: null };
  const { page, nextCursor } = await readFeedPage(toFeedSource(list), viewerId, {
    cursor,
    pageSize: TIMELINE_PAGE,
  });
  if (!page.length) return { items: [], nextCursor: null };
  const rows = await prisma.rMHark.findMany({
    where: { id: { in: page.map((p) => p.id) } },
    select: {
      id: true,
      userId: true,
      content: true,
      contentWarning: true,
      createdAt: true,
      unlockPrice: true,
      // The paywall check (`isLocked`): with no viewer, nothing is unlocked.
      ...(viewerId ? { unlocks: { where: { userId: viewerId }, select: { id: true } } } : {}),
      user: { select: userDisplaySelect },
    },
  });
  const byId = new Map(rows.map((r) => [r.id, r]));
  return {
    items: page
      .map((p) => byId.get(p.id))
      .filter((r): r is NonNullable<typeof r> => !!r)
      .map((r): ListTimelinePost => {
        const base = {
          id: r.id,
          createdAt: r.createdAt.toISOString(),
          author: resolveUser(r.user),
        };
        // A priced post the viewer has not bought carries no text, as on every other feed.
        if (isLocked(r, viewerId)) {
          return { ...base, content: '', locked: true, unlockPrice: r.unlockPrice ?? 0 };
        }
        // A list row cannot be revealed: a content warning reason stands in for the text (sprint 06 #16).
        return { ...base, content: previewTextFor(r) ?? '' };
      }),
    nextCursor,
  };
}
