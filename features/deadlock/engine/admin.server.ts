/**
 * Admin changes to the RMH Stack: add, rename, remove, and sync one member now. Server-only; the endpoints are
 * `auth: 'admin'`.
 */
import { prisma } from '@/lib/prisma.server';
import { invalidateTag } from '@/lib/cached.server';
import { parseSteamInput } from './ids';
import { resolveVanity } from './upstream.server';
import { DEADLOCK_CACHE_TAG, enrichDetails, refreshProfiles, syncAccount } from './sync.server';

export const MAX_STACK = 40;

export type AddResult =
  { ok: true; accountId: number; added: number } | { ok: false; reason: 'unreadable' | 'exists' | 'full' };

/** Resolve what an admin typed to an account id: an id, a SteamID64, a SteamID3 or a profile link. */
export async function resolveAccount(input: string): Promise<number | null> {
  const parsed = parseSteamInput(input);
  if (parsed.kind === 'account') return parsed.accountId;
  if (parsed.kind === 'vanity') return resolveVanity(parsed.vanity);
  return null;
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

export async function renameMember(accountId: number, displayName: string | null): Promise<boolean> {
  const res = await prisma.deadlockStackMember.updateMany({ where: { accountId }, data: { displayName } });
  await invalidateTag(DEADLOCK_CACHE_TAG);
  return res.count > 0;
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
