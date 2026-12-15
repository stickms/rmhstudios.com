/**
 * Admin changes to the RMH Stack: add, edit a profile (name, callsign, bio), reorder, remove, sync one member now, and
 * the impact weights. Server-only; the endpoints are `auth: 'admin'`.
 */
import { prisma } from '@/lib/prisma.server';
import { invalidateTag } from '@/lib/cached.server';
import { resolveSteamAccount } from '@/lib/steam/web-api.server';
import { cleanWeights, type ModeWeights } from './impact';
import { DEADLOCK_CACHE_TAG, enrichDetails, refreshProfiles, syncAccount } from './sync.server';

export const MAX_STACK = 40;

export type AddResult =
  { ok: true; accountId: number; added: number } | { ok: false; reason: 'unreadable' | 'exists' | 'full' };

/**
 * Resolve what an admin typed to an account id: any Steam id form or profile link, a custom profile link, or a bare
 * custom profile name (`lib/steam`).
 */
export async function resolveAccount(input: string): Promise<number | null> {
  return (await resolveSteamAccount(input))?.accountId ?? null;
}

export async function addMember(input: string, displayName: string | null, userId: string): Promise<AddResult> {
  const accountId = await resolveAccount(input);
  if (!accountId) return { ok: false, reason: 'unreadable' };
  if (await prisma.deadlockStackMember.findUnique({ where: { accountId }, select: { accountId: true } })) {
    return { ok: false, reason: 'exists' };
  }
  if ((await prisma.deadlockStackMember.count()) >= MAX_STACK) return { ok: false, reason: 'full' };
  await prisma.deadlockPlayer.upsert({ where: { accountId }, create: { accountId }, update: {} });
  await prisma.deadlockStackMember.create({ data: { accountId, displayName, addedById: userId } });
  // The first sync runs now, so the new member's card is filled when the admin's page refreshes. A failure here is
  // recorded on the row and the next scheduled run tries again.
  let added = 0;
  try {
    await refreshProfiles([accountId]);
    added = await syncAccount(accountId);
    await enrichDetails([accountId], 6);
  } catch (err) {
    console.warn('[deadlock] first sync failed', accountId, (err as Error).message);
  }
  await invalidateTag(DEADLOCK_CACHE_TAG);
  return { ok: true, accountId, added };
}

/** Take an account off the stack. Its stored matches stay, so adding it back later keeps its history. */
export async function removeMember(accountId: number): Promise<boolean> {
  const res = await prisma.deadlockStackMember.deleteMany({ where: { accountId } });
  await invalidateTag(DEADLOCK_CACHE_TAG);
  return res.count > 0;
}

export interface ProfilePatch {
  displayName?: string | null;
  nickname?: string | null;
  bio?: string | null;
}

/** Change what the stack shows for a member: their name, callsign and bio. Blank clears a field. */
export async function updateMember(accountId: number, patch: ProfilePatch): Promise<boolean> {
  const clean = (v: string | null | undefined) => (v === undefined ? undefined : v?.trim() || null);
  const data = {
    ...(patch.displayName !== undefined && { displayName: clean(patch.displayName) }),
    ...(patch.nickname !== undefined && { nickname: clean(patch.nickname) }),
    ...(patch.bio !== undefined && { bio: clean(patch.bio) }),
  };
  const res = await prisma.deadlockStackMember.updateMany({ where: { accountId }, data });
  await invalidateTag(DEADLOCK_CACHE_TAG);
  return res.count > 0;
}

/** Put the stack page in this order, top first; members not named follow, in their old order. */
export async function reorderMembers(accountIds: readonly number[]): Promise<void> {
  // bounded: the RMH Stack, at most MAX_STACK rows
  const rows = await prisma.deadlockStackMember.findMany({
    orderBy: [{ sortOrder: 'asc' }, { createdAt: 'asc' }],
    select: { accountId: true },
  });
  const known = new Set(rows.map((r) => r.accountId));
  const listed = [...new Set(accountIds)].filter((id) => known.has(id));
  const order = [...listed, ...rows.map((r) => r.accountId).filter((id) => !listed.includes(id))];
  await prisma.$transaction(
    order.map((accountId, i) => prisma.deadlockStackMember.update({ where: { accountId }, data: { sortOrder: i } })),
  );
  await invalidateTag(DEADLOCK_CACHE_TAG);
}

/** Save how much each kind of game counts toward impact. */
export async function saveImpactWeights(weights: ModeWeights, userId: string): Promise<ModeWeights> {
  const w = cleanWeights(weights);
  const data = { rankedWeight: w.ranked, unrankedWeight: w.unranked, brawlWeight: w.brawl, updatedById: userId };
  await prisma.deadlockSettings.upsert({ where: { id: 1 }, create: { id: 1, ...data }, update: data });
  await invalidateTag(DEADLOCK_CACHE_TAG);
  return w;
}

export async function syncMemberNow(accountId: number): Promise<{ added: number } | null> {
  if (!(await prisma.deadlockStackMember.findUnique({ where: { accountId }, select: { accountId: true } }))) {
    return null;
  }
  await refreshProfiles([accountId]);
  const added = await syncAccount(accountId);
  await enrichDetails([accountId], 8);
  await invalidateTag(DEADLOCK_CACHE_TAG);
  return { added };
}
