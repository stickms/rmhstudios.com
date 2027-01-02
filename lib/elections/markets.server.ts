/** Opens election markets and settles them. Server-only. See `markets.ts` for the rules. */

import type { Db } from '@/lib/db';
import { db } from '@/lib/db.server';
import { currentCycle, parseCycle } from './calendar';
import { isFeedWindow } from './feed';
import { CHAMBER_RESOLVER, RACE_RESOLVER, electionMarketSpecs, marketTimes } from './markets';
import { getElectionSnapshot } from './source.server';

/**
 * Seed the current cycle's markets. Idempotent (keyed by resolver + subjectUrl, which is unique per
 * market), best-effort, and a no-op once trading would already be closed or before the lead window.
 */
export async function seedElectionMarkets(
  tx: Db.Database = db,
  now: Date = new Date(),
): Promise<number> {
  try {
    const cycle = currentCycle(now);
    if (!isFeedWindow(cycle, now)) return 0;
    if (now.getTime() >= marketTimes(cycle.date).closesAt.getTime()) return 0;

    const snapshot = await getElectionSnapshot(cycle, now);
    if (snapshot.source !== 'nyt' || !snapshot.races.length) return 0;

    const specs = electionMarketSpecs(cycle, snapshot);
    const stored = await tx.prediction.findMany({
      where: { subjectUrl: { in: specs.map((s) => s.subjectUrl) } },
      select: { resolverKey: true, subjectUrl: true },
    });
    const missing = specs.filter(
      (spec) => !stored.some((m) => m.resolverKey === spec.resolverKey && m.subjectUrl === spec.subjectUrl),
    );
    if (missing.length === 0) return 0;
    const { count } = await tx.prediction.createMany({
      data: missing.map((spec) => ({
        title: spec.title,
        description: spec.description,
        status: 'OPEN' as const,
        creatorId: null,
        isAiGenerated: false,
        resolverKey: spec.resolverKey,
        resolverParams: spec.params as unknown as object,
        subjectUrl: spec.subjectUrl,
        closesAt: spec.closesAt,
        autoResolveAt: spec.autoResolveAt,
      })),
    });
    return count;
  } catch (err) {
    console.error('[elections] seedElectionMarkets failed:', err);
    return 0;
  }
}

/** The snapshot a resolver needs, or null (fail closed) when the feed is unreachable. */
export async function snapshotForDate(date: unknown) {
  if (typeof date !== 'string') return null;
  const cycle = parseCycle(date);
  if (!cycle) return null;
  try {
    return await getElectionSnapshot(cycle);
  } catch {
    return null;
  }
}

export const ELECTION_MARKET_KEYS = [CHAMBER_RESOLVER, RACE_RESOLVER] as const;
