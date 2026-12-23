/**
 * Bingo sets saved to an account (`BingoSet`) and the people they are shared with.
 *
 * Every read asks `roleIn` and every write repeats its condition in the query, so nothing here answers for a set the
 * caller may not open: a private set, one removed after a report and one that never existed all read the same.
 */

import { z } from 'zod';
import type { Prisma } from '@prisma/client';
import { lockKey } from '@/lib/db/advisory-lock.server';
import { getBlockedAuthorIds } from '@/lib/moderation.server';
import { blockedEitherWay } from '@/lib/moderation/user-block.server';
import { createNotification } from '@/lib/notifications.server';
import { notice } from '@/lib/notifications/notice-keys';
import { prisma } from '@/lib/prisma.server';
import {
  BINGO_GOALS,
  BINGO_ID_ALPHABET,
  BINGO_ID_LENGTH,
  BINGO_KINDS,
  BINGO_LIMITS,
  faceOf,
  parseSetup,
  storedSetup,
  type BingoSetup,
} from '@/lib/toolbox/bingo';
import {
  BINGO_PEOPLE_MAX,
  BINGO_VISIBILITIES,
  type BingoPerson,
  type BingoRole,
  type BingoSetRow,
  type BingoSetView,
  type BingoVisibility,
} from '@/lib/toolbox/bingo-sets.contract';
import { customAlphabet } from '@/lib/toolbox/ids';
import { resolveUser, userDisplaySelect } from '@/lib/user-display';

/** Sets one account may hold. */
const MAX_SETS = 100;
/** Sets others shared that one page lists. */
const MAX_SHARED = 100;
const PUBLIC_PAGE = 24;

const newId = customAlphabet(BINGO_ID_ALPHABET, BINGO_ID_LENGTH);

const setup = z.object({
  kind: z.enum(BINGO_KINDS),
  title: z.string().max(BINGO_LIMITS.title),
  header: z.string().max(BINGO_LIMITS.header),
  text: z.string().max(BINGO_LIMITS.text),
  size: z.union([z.literal(3), z.literal(4), z.literal(5)]),
  free: z.boolean(),
  freeText: z.string().max(BINGO_LIMITS.freeText),
  cards: z.number().int().min(1).max(BINGO_LIMITS.cards),
  accent: z.string().regex(/^#[0-9a-f]{6}$/i),
  goal: z.enum(BINGO_GOALS),
  seed: z.string().regex(/^[a-z0-9]{1,16}$/),
});
export const newSetBody = z.object({ setup });
export const saveSetBody = z.object({ setup, base: z.iso.datetime() });
export const visibilityBody = z.object({ visibility: z.enum(BINGO_VISIBILITIES) });
export const inviteBody = z.object({ userId: z.string().min(1).max(64), editor: z.boolean() });
export const leaveBody = inviteBody.pick({ userId: true });

const columns = (input: BingoSetup) => ({
  title: input.title.trim(),
  setup: storedSetup(input) as Prisma.InputJsonObject,
});
const setupOf = (row: { title: string; setup: Prisma.JsonValue }) =>
  parseSetup({ ...(row.setup as Prisma.JsonObject), title: row.title });

/** An owner whose sets others may open: not banned, and not a deleted account (which carries a ban that never ends). */
const ownerLive = () => ({ OR: [{ bannedUntil: null }, { bannedUntil: { lte: new Date() } }] });

/* ── Who may open a set ───────────────────────────────────────────────────────────────────────────────────────────── */

/** The caller's own row among the people, if any. */
const mine = (userId: string | null) => ({
  where: { userId: userId ?? '' },
  select: { editor: true },
  take: 1,
});

/** What a member, or a visitor (`null`), is to a set, or null when it is closed to them. A block closes it too. */
async function roleIn(
  row: {
    userId: string;
    visibility: BingoVisibility;
    hidden: boolean;
    people: { editor: boolean }[];
    user: { bannedUntil: Date | null };
  },
  userId: string | null,
): Promise<BingoRole | null> {
  if (row.userId === userId) return 'owner';
  if (row.hidden || (row.user.bannedUntil && row.user.bannedUntil > new Date())) return null;
  const invited = row.people[0];
  const open = row.visibility === 'UNLISTED' || row.visibility === 'PUBLIC';
  if (!open && !invited?.editor && !(invited && row.visibility === 'INVITED')) return null;
  if (userId && (await blockedEitherWay(row.userId, userId))) return null;
  return invited?.editor ? 'editor' : 'viewer';
}

/** The `where` of a set the member may change. A block has already taken an editor off it (`endBingoSharing`). */
const editable = (id: string, userId: string) => ({
  id,
  OR: [{ userId }, { hidden: false, user: ownerLive(), people: { some: { userId, editor: true } } }],
});

/* ── Reading ──────────────────────────────────────────────────────────────────────────────────────────────────────── */

const rowSelect = {
  id: true,
  title: true,
  visibility: true,
  setup: true,
  updatedAt: true,
  userId: true,
  user: { select: userDisplaySelect },
} as const;

const rowOf = (row: Prisma.BingoSetGetPayload<{ select: typeof rowSelect }>, role: BingoRole): BingoSetRow => ({
  id: row.id,
  title: row.title,
  visibility: row.visibility,
  role,
  updatedAt: row.updatedAt.toISOString(),
  face: faceOf(setupOf(row)),
  owner: role === 'owner' ? null : resolveUser(row.user),
});

export async function listBingoSets(userId: string): Promise<BingoSetRow[]> {
  const [own, shared] = await Promise.all([
    prisma.bingoSet.findMany({ where: { userId }, orderBy: { updatedAt: 'desc' }, take: MAX_SETS, select: rowSelect }),
    prisma.bingoSet.findMany({
      where: {
        hidden: false,
        user: ownerLive(),
        OR: [
          { people: { some: { userId, editor: true } } },
          { people: { some: { userId } }, visibility: { not: 'PRIVATE' } },
        ],
      },
      orderBy: { updatedAt: 'desc' },
      take: MAX_SHARED,
      select: { ...rowSelect, people: mine(userId) },
    }),
  ]);
  return [
    ...own.map((row) => rowOf(row, 'owner')),
    ...shared.map((row) => rowOf(row, row.people[0]?.editor ? 'editor' : 'viewer')),
  ].sort((a, b) => b.updatedAt.localeCompare(a.updatedAt));
}

/** Public sets by people the viewer has no block with. A set with too few squares for a card is left out. */
export async function listPublicBingoSets(
  viewerId: string | null,
  cursor: string | undefined,
): Promise<{ sets: BingoSetRow[]; next: string | null }> {
  const blocked = await getBlockedAuthorIds(viewerId);
  const rows = await prisma.bingoSet.findMany({
    where: {
      visibility: 'PUBLIC',
      hidden: false,
      user: ownerLive(),
      ...(blocked.length ? { userId: { notIn: blocked } } : {}),
    },
    orderBy: [{ updatedAt: 'desc' }, { id: 'desc' }],
    take: PUBLIC_PAGE + 1,
    ...(cursor ? { skip: 1, cursor: { id: cursor } } : {}),
    select: rowSelect,
  });
  const page = rows.slice(0, PUBLIC_PAGE);
  return {
    sets: page.map((row) => rowOf(row, row.userId === viewerId ? 'owner' : 'viewer')).filter((set) => set.face.card),
    next: rows.length > PUBLIC_PAGE ? (page.at(-1)?.id ?? null) : null,
  };
}

/** The set as this visitor may see it: null when it is not theirs to open, `unchanged` when `since` is its tag. */
export async function readBingoSet(
  id: string,
  viewerId: string | null,
  since?: string,
): Promise<BingoSetView | 'unchanged' | null> {
  const row = await prisma.bingoSet.findUnique({
    where: { id },
    select: {
      ...rowSelect,
      hidden: true,
      people: mine(viewerId),
      user: { select: { ...userDisplaySelect, bannedUntil: true } },
      _count: { select: { people: true } },
    },
  });
  const role = row && (await roleIn(row, viewerId));
  if (!row || !role) return null;
  const version = row.updatedAt.toISOString();
  const tag = `${row.updatedAt.getTime()}-${role}-${row._count.people}`;
  if (tag === since) return 'unchanged';
  return {
    setup: setupOf(row),
    visibility: row.visibility,
    role,
    version,
    tag,
    // A link does not say whose set it is: only the public list does, and an invitation.
    owner: role === 'owner' || row.people[0] || row.visibility === 'PUBLIC' ? resolveUser(row.user) : null,
    member: role !== 'owner' && row.people.length > 0,
    shared: role !== 'owner' || row._count.people > 0,
    hidden: row.hidden,
  };
}

/* ── Writing ──────────────────────────────────────────────────────────────────────────────────────────────────────── */

/** The new set's id, or null when the account is full. */
export async function createBingoSet(userId: string, input: BingoSetup): Promise<string | null> {
  return prisma.$transaction(async (tx) => {
    await lockKey(tx, `bingo-sets:${userId}`);
    if ((await tx.bingoSet.count({ where: { userId } })) >= MAX_SETS) return null;
    const { id } = await tx.bingoSet.create({ data: { id: newId(), userId, ...columns(input) }, select: { id: true } });
    return id;
  });
}

/** The version saved, `stale` when someone saved since `base`, or null when the set is not the member's to change. */
export async function updateBingoSet(
  id: string,
  userId: string,
  input: BingoSetup,
  base: string,
): Promise<string | 'stale' | null> {
  const where = editable(id, userId);
  // Later than the version it replaces even on a clock that is behind, so no version is ever used twice.
  const updatedAt = new Date(Math.max(Date.now(), Date.parse(base) + 1));
  const { count } = await prisma.bingoSet.updateMany({
    where: { ...where, updatedAt: new Date(base) },
    data: { ...columns(input), updatedAt },
  });
  if (count > 0) return updatedAt.toISOString();
  return (await prisma.bingoSet.findFirst({ where, select: { id: true } })) ? 'stale' : null;
}

/** The set's version, or null when it is not the member's. A set removed after a report stays closed. */
export async function setBingoVisibility(
  id: string,
  userId: string,
  visibility: BingoVisibility,
): Promise<string | null> {
  const changed = await prisma.bingoSet.updateManyAndReturn({
    where: { id, userId, hidden: false },
    data: { visibility },
    select: { updatedAt: true },
  });
  return changed[0]?.updatedAt.toISOString() ?? null;
}

export async function deleteBingoSet(id: string, userId: string): Promise<void> {
  await prisma.bingoSet.deleteMany({ where: { id, userId } });
}

/* ── People ───────────────────────────────────────────────────────────────────────────────────────────────────────── */

/** Who the set is shared with, or null for anyone but its owner and its editors. */
export async function listBingoPeople(id: string, userId: string): Promise<BingoPerson[] | null> {
  if (!(await prisma.bingoSet.findFirst({ where: editable(id, userId), select: { id: true } }))) return null;
  const people = await prisma.bingoSetMember.findMany({
    where: { setId: id },
    orderBy: [{ editor: 'desc' }, { userId: 'asc' }],
    take: BINGO_PEOPLE_MAX,
    select: { editor: true, user: { select: userDisplaySelect } },
  });
  return people.map(({ editor, user }) => ({ editor, user: resolveUser(user) }));
}

/**
 * Invite someone, or change what they may do. A viewer invited to a private set opens it to invited people, since a
 * private one is closed to viewers. `unavailable` never says why (a block, a ban), so it is no way to find out.
 */
export async function inviteToBingoSet(
  id: string,
  ownerId: string,
  userId: string,
  editor: boolean,
): Promise<'missing' | 'unavailable' | 'full' | 'ok'> {
  const own = { id, userId: ownerId, hidden: false };
  if (!(await prisma.bingoSet.findFirst({ where: own, select: { id: true } }))) return 'missing';
  const target = await prisma.user.findFirst({ where: { id: userId, ...ownerLive() }, select: { id: true } });
  if (!target || userId === ownerId || (await blockedEitherWay(ownerId, userId))) return 'unavailable';
  const outcome = await prisma.$transaction(async (tx) => {
    await lockKey(tx, `bingo-people:${id}`);
    const { count } = await tx.bingoSetMember.updateMany({ where: { setId: id, userId }, data: { editor } });
    if (count === 0) {
      if ((await tx.bingoSetMember.count({ where: { setId: id } })) >= BINGO_PEOPLE_MAX) return 'full';
      await tx.bingoSetMember.create({ data: { setId: id, userId, editor } });
    }
    if (!editor) {
      await tx.bingoSet.updateMany({ where: { ...own, visibility: 'PRIVATE' }, data: { visibility: 'INVITED' } });
    }
    return count === 0 ? 'added' : 'changed';
  });
  if (outcome === 'full') return 'full';
  if (outcome === 'added') {
    const owner = await prisma.user.findUnique({ where: { id: ownerId }, select: userDisplaySelect });
    // Its failures are logged and never thrown (lib/notifications.server.ts).
    await createNotification({
      userId,
      actorId: ownerId,
      type: 'SYSTEM',
      entityType: 'bingo-set',
      entityId: id,
      preview: notice(editor ? 'bingo-set-edit' : 'bingo-set-view', {
        name: (owner && resolveUser(owner).name) || 'RMH Studios',
      }),
      link: `/tools/bingo/${id}`,
      dedupeUnread: true,
    });
  }
  return 'ok';
}

/** Take someone off a set: the owner anyone, everyone else themselves. */
export async function removeFromBingoSet(id: string, callerId: string, userId: string): Promise<void> {
  await prisma.bingoSetMember.deleteMany({
    where: { setId: id, userId, ...(userId === callerId ? {} : { set: { userId: callerId } }) },
  });
}

/** A block ends sharing between the two, whichever of them owns the set, in the block's own transaction. */
export async function endBingoSharing(tx: Pick<typeof prisma, 'bingoSetMember'>, a: string, b: string): Promise<void> {
  await tx.bingoSetMember.deleteMany({
    where: {
      OR: [
        { userId: a, set: { userId: b } },
        { userId: b, set: { userId: a } },
      ],
    },
  });
}

/* ── Reports and the data export ──────────────────────────────────────────────────────────────────────────────────── */

/** The owner of a set someone may report: one that anyone can open. */
export async function bingoSetReportAuthor(id: string): Promise<string | null> {
  const row = await prisma.bingoSet.findFirst({
    where: { id, hidden: false, visibility: { in: ['UNLISTED', 'PUBLIC'] } },
    select: { userId: true },
  });
  return row?.userId ?? null;
}

/** A moderator's removal: the set stays with its owner and closes to everyone else. */
export async function hideBingoSet(id: string): Promise<void> {
  await prisma.bingoSet.updateMany({ where: { id }, data: { hidden: true } });
}

/** A reported set's title and squares, for the moderator reading the report. */
export async function bingoSetPreviews(ids: readonly string[]): Promise<Map<string, string>> {
  if (ids.length === 0) return new Map();
  const rows = await prisma.bingoSet.findMany({
    where: { id: { in: [...ids] } },
    select: { id: true, title: true, setup: true },
  });
  return new Map(
    rows.map((row) => {
      const { title, header, freeText, text } = setupOf(row);
      return [row.id, [title, header, freeText, text.split('\n').join(', ')].filter(Boolean).join(' | ')];
    }),
  );
}

/** The member's sets, and which sets of others they were invited to. */
export async function exportBingoSets(userId: string) {
  const [sets, sharedWithMe] = await Promise.all([
    prisma.bingoSet.findMany({
      where: { userId },
      orderBy: { updatedAt: 'desc' },
      take: MAX_SETS,
      omit: { userId: true },
    }),
    prisma.bingoSetMember.findMany({ where: { userId }, take: 1000, select: { setId: true, editor: true } }),
  ]);
  return { sets, sharedWithMe };
}
