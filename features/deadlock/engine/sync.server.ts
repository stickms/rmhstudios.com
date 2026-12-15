/**
 * The tracker's worker: every 15 minutes the `jobs` process reads each RMH Stack account from the community Deadlock
 * API and stores what is new (`deadlock.sync`, registered in server/jobs/index.ts). Server-only.
 *
 * One run, for N members:
 *   - three batched calls for every member at once: Steam profiles, ranks, per-hero aggregates;
 *   - one match-history call per member; only matches we do not have are inserted;
 *   - one mate-stats call per member, at most every six hours;
 *   - up to MAX_DETAIL_FETCHES match-metadata calls for recent stack matches with no details yet (one call fills every
 *     member who was in that match), so damage, healing, accuracy, MVP and items arrive within a few runs;
 *   - the daily briefing, rewritten when the day's games changed (briefing.server.ts).
 * A failure on one member is recorded on its row (`lastSyncError`) and does not stop the others.
 */
import { Prisma } from '@prisma/client';
import { prisma } from '@/lib/prisma.server';
import { invalidateTag } from '@/lib/cached.server';
import { refreshBriefings } from './briefing.server';
import {
  fetchHeroStats,
  fetchMatchHistory,
  fetchMatchMetadata,
  fetchMateStats,
  fetchRanks,
  fetchSteamProfiles,
  type SteamProfile,
} from './upstream.server';
import { readMates, stackAccountIds, storeNewLines } from './store.server';
import type { HeroAggregate } from './stats';
import { orFallback } from '@/lib/errors/settle';

export const DEADLOCK_SYNC_QUEUE = 'deadlock.sync';
/** Every 15 minutes, off the quarter hours the other sweeps use. */
export const DEADLOCK_SYNC_CRON = '7-59/15 * * * *';
/** Cache tag every tracker read is filed under; a sync or an admin change drops them all. */
export const DEADLOCK_CACHE_TAG = 'deadlock';

const MATE_REFRESH_MS = 6 * 60 * 60 * 1000;
const MAX_DETAIL_FETCHES = 24;
const DETAIL_WINDOW_DAYS = 21;

async function settle<T>(label: string, p: Promise<T>): Promise<T | null> {
  try {
    return await p;
  } catch (err) {
    console.warn(`[deadlock] ${label} failed`, (err as Error).message);
    return null;
  }
}

/** Upsert a player's profile row from what the batch calls returned. */
export async function upsertPlayer(
  accountId: number,
  profile: SteamProfile | undefined,
  badge: number | undefined,
  heroStats: HeroAggregate[] | undefined,
): Promise<void> {
  const data = {
    ...(profile
      ? {
          personaName: profile.personaName,
          avatarUrl: profile.avatar,
          profileUrl: profile.profileUrl,
          countryCode: profile.countryCode,
        }
      : {}),
    ...(badge !== undefined ? { rankBadge: badge } : {}),
    ...(heroStats ? { heroStats: heroStats as object[] } : {}),
  };
  await prisma.deadlockPlayer.upsert({ where: { accountId }, create: { accountId, ...data }, update: data });
}

/** Sync one account's matches (and its mates when due). Returns how many matches were new. */
export async function syncAccount(accountId: number): Promise<number> {
  try {
    const added = await storeNewLines(accountId, await fetchMatchHistory(accountId));
    const player = await prisma.deadlockPlayer.findUnique({ where: { accountId }, select: { mateStats: true } });
    const mates = readMates(player?.mateStats);
    const mateUpdate =
      !mates || Date.now() - mates.at > MATE_REFRESH_MS
        ? await settle('mate-stats', fetchMateStats(accountId)).then((rows) =>
            rows ? { mateStats: { at: Date.now(), rows } as unknown as Prisma.InputJsonObject } : {},
          )
        : {};
    await prisma.deadlockPlayer.update({
      where: { accountId },
      data: { lastSyncedAt: new Date(), lastSyncError: null, ...mateUpdate },
    });
    return added;
  } catch (err) {
    // Recording the error is best effort; the sync's own error is what the caller sees.
    await orFallback(
      prisma.deadlockPlayer.update({
        where: { accountId },
        data: { lastSyncError: (err as Error).message.slice(0, 300) },
      }),
      undefined,
      { source: 'deadlock:sync-error-note' },
    );
    throw err;
  }
}

/** Profiles, ranks and hero aggregates for these accounts, in three calls. */
export async function refreshProfiles(accountIds: readonly number[]): Promise<void> {
  if (!accountIds.length) return;
  const [profiles, ranks, heroes] = await Promise.all([
    settle('steam profiles', fetchSteamProfiles(accountIds)),
    settle('ranks', fetchRanks(accountIds)),
    settle('hero stats', fetchHeroStats(accountIds)),
  ]);
  for (const id of accountIds) {
    await upsertPlayer(id, profiles?.get(id), ranks?.get(id), heroes?.get(id));
  }
}

/** Fill `details` for recent stack matches that have none, newest first. */
export async function enrichDetails(accountIds: readonly number[], max = MAX_DETAIL_FETCHES): Promise<number> {
  if (!accountIds.length) return 0;
  const since = new Date(Date.now() - DETAIL_WINDOW_DAYS * 86_400_000);
  const pending = await prisma.deadlockPlayerMatch.findMany({
    where: { accountId: { in: [...accountIds] }, startedAt: { gte: since }, details: { equals: Prisma.DbNull } },
    select: { matchId: true },
    orderBy: { startedAt: 'desc' },
    distinct: ['matchId'],
    take: max,
  });
  let filled = 0;
  const wanted = new Set(accountIds);
  for (const { matchId } of pending) {
    const meta = await settle(`metadata ${matchId}`, fetchMatchMetadata(Number(matchId)));
    if (!meta) continue;
    for (const p of meta.players) {
      if (!wanted.has(p.accountId)) continue;
      const res = await prisma.deadlockPlayerMatch.updateMany({
        where: { accountId: p.accountId, matchId },
        data: { details: p.details as object },
      });
      filled += res.count;
    }
  }
  return filled;
}

export interface SyncResult {
  members: number;
  added: number;
  failed: number;
  details: number;
  briefings: string[];
}

export async function syncStack(): Promise<SyncResult> {
  const ids = await stackAccountIds();
  const result: SyncResult = { members: ids.length, added: 0, failed: 0, details: 0, briefings: [] };
  if (!ids.length) return result;
  await refreshProfiles(ids);
  for (const id of ids) {
    try {
      result.added += await syncAccount(id);
    } catch (err) {
      result.failed++;
      console.warn('[deadlock] sync failed', id, (err as Error).message);
    }
  }
  result.details = await enrichDetails(ids);
  await invalidateTag(DEADLOCK_CACHE_TAG);
  result.briefings = await refreshBriefings();
  if (result.briefings.length) await invalidateTag(DEADLOCK_CACHE_TAG);
  return result;
}

export async function registerDeadlockSyncCron(boss: {
  createQueue: (name: string, options?: object) => Promise<unknown>;
  schedule: (name: string, cron: string, data: object, options: object) => Promise<unknown>;
  work: (name: string, handler: () => Promise<void>) => Promise<unknown>;
}): Promise<void> {
  // No retries: the next run, 15 minutes later, picks up whatever this one missed.
  await boss.createQueue(DEADLOCK_SYNC_QUEUE, { policy: 'exclusive', retryLimit: 0 });
  await boss.schedule(DEADLOCK_SYNC_QUEUE, DEADLOCK_SYNC_CRON, {}, { tz: 'UTC' });
  await boss.work(DEADLOCK_SYNC_QUEUE, async () => {
    const result = await syncStack();
    if (result.added || result.failed || result.briefings.length) console.warn('[deadlock] sync', result);
  });
}
