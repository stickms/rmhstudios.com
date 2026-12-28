import { describe, expect, it, vi } from 'vitest';

/**
 * The post-recovery hold at the ledger. Tip, gift and redeem checked it, but a
 * storefront buy, a post or build unlock, a membership or a market purchase
 * moved a recovered account's coins to a seller whose sales count as
 * redeemable earnings. `transferCoinsOn` now refuses for a held sender, before
 * any balance moves, and leaves the recipient side alone.
 */

vi.mock('@/lib/db.server', () => ({ db: {} }));

import { isAppError } from '@/lib/errors/codes';
import { debitCoinsOn, transferCoinsOn } from '@/lib/economy/ledger-core';
import { RECOVERY_COMPLETED_ACTION, RECOVERY_HOLD_MS } from '@/lib/economy/recovery-hold-core';

function makeDb(recoveries: Array<{ targetId: string; createdAt: Date }>) {
  const profiles = new Map<string, number>([
    ['held', 1_000],
    ['seller', 0],
    ['buyer', 1_000],
  ]);
  const txns: Array<Record<string, unknown>> = [];
  const db = {
    adminAuditLog: {
      findFirst: vi.fn(
        async ({
          where,
        }: {
          where: { action: string; targetType: string; targetId: string; createdAt: { gte: Date } };
        }) =>
          recoveries
            .filter(
              (r) =>
                where.action === RECOVERY_COMPLETED_ACTION &&
                where.targetType === 'user' &&
                r.targetId === where.targetId &&
                r.createdAt >= where.createdAt.gte,
            )
            .sort((a, b) => b.createdAt.getTime() - a.createdAt.getTime())
            .map((r) => ({ createdAt: r.createdAt }))[0] ?? null,
      ),
    },
    userPlayLimits: { findUnique: async () => null },
    userProfile: {
      upsert: async ({ where }: { where: { userId: string } }) => {
        if (!profiles.has(where.userId)) profiles.set(where.userId, 10);
        return { userId: where.userId };
      },
      updateMany: async ({
        where,
        data,
      }: {
        where: { userId: string; coins: { gte: number } };
        data: { coins: { decrement: number } };
      }) => {
        const coins = profiles.get(where.userId) ?? 0;
        if (coins < where.coins.gte) return { count: 0 };
        profiles.set(where.userId, coins - data.coins.decrement);
        return { count: 1 };
      },
      update: async ({ where, data }: { where: { userId: string }; data: { coins: { increment: number } } }) => {
        profiles.set(where.userId, (profiles.get(where.userId) ?? 0) + data.coins.increment);
        return { userId: where.userId };
      },
    },
    coinTransaction: {
      findUnique: async () => null,
      create: async ({ data }: { data: Record<string, unknown> }) => {
        txns.push(data);
        return { id: `t${txns.length}` };
      },
    },
  };
  // The ledger opens its own transaction when no tx is passed; a pass-through is enough here.
  const client = Object.assign(db, { $transaction: async <T>(fn: (tx: typeof db) => Promise<T>) => fn(db) });
  return { client, profiles, txns };
}

describe('transferCoinsOn and the post-recovery hold', () => {
  it('refuses a held sender with RECOVERY_HOLD, before any coins move', async () => {
    const { client, profiles, txns } = makeDb([{ targetId: 'held', createdAt: new Date(Date.now() - 60_000) }]);
    const err = await transferCoinsOn(client as never, 'held', 'seller', 500, {
      type: 'PURCHASE',
      entityType: 'storefront',
      fee: 50,
    }).catch((e: unknown) => e);
    expect(isAppError(err)).toBe(true);
    expect(isAppError(err) && err.code).toBe('RECOVERY_HOLD');
    expect(isAppError(err) && err.status).toBe(403);
    expect(isAppError(err) && typeof err.detail?.until).toBe('string');
    expect(profiles.get('held')).toBe(1_000);
    expect(profiles.get('seller')).toBe(0);
    expect(txns).toHaveLength(0);
  });

  it('lets a held account receive coins', async () => {
    const { client, profiles } = makeDb([{ targetId: 'held', createdAt: new Date(Date.now() - 60_000) }]);
    const res = await transferCoinsOn(client as never, 'buyer', 'held', 100, { type: 'PURCHASE' });
    expect(res.applied).toBe(true);
    expect(profiles.get('held')).toBe(1_100);
  });

  it('allows the transfer once the 72 hours have passed', async () => {
    const { client, profiles } = makeDb([
      { targetId: 'held', createdAt: new Date(Date.now() - RECOVERY_HOLD_MS - 60_000) },
    ]);
    const res = await transferCoinsOn(client as never, 'held', 'seller', 100, { type: 'PURCHASE' });
    expect(res.applied).toBe(true);
    expect(profiles.get('seller')).toBe(100);
  });
});

/**
 * A sink can still hand value to another member: a gifted membership, a
 * scheduled gift of a tradable item, chips lost to another seat at hold'em.
 * Those never pass `transferCoinsOn`, so `debitCoinsOn` holds a `GIFT` debit and
 * one marked `toMember`, and leaves an ordinary purchase alone.
 */
describe('debitCoinsOn and the post-recovery hold', () => {
  const recentReset = () => [{ targetId: 'held', createdAt: new Date(Date.now() - 60_000) }];

  it('refuses a GIFT debit (gifted membership, scheduled gift) before any coins move', async () => {
    const { client, profiles, txns } = makeDb(recentReset());
    const err = await debitCoinsOn(client as never, 'held', 900, {
      type: 'GIFT',
      entityType: 'membership',
      entityId: 'pro',
    }).catch((e: unknown) => e);
    expect(isAppError(err) && err.code).toBe('RECOVERY_HOLD');
    expect(isAppError(err) && err.status).toBe(403);
    expect(profiles.get('held')).toBe(1_000);
    expect(txns).toHaveLength(0);
  });

  it("refuses a toMember debit (a hold'em buy-in) before any coins move", async () => {
    const { client, profiles, txns } = makeDb(recentReset());
    const err = await debitCoinsOn(client as never, 'held', 200, {
      type: 'WAGER',
      toMember: true,
      entityType: 'holdem',
    }).catch((e: unknown) => e);
    expect(isAppError(err) && err.code).toBe('RECOVERY_HOLD');
    expect(profiles.get('held')).toBe(1_000);
    expect(txns).toHaveLength(0);
  });

  it('lets a held account buy for itself', async () => {
    const { client, profiles } = makeDb(recentReset());
    const res = await debitCoinsOn(client as never, 'held', 100, { type: 'PURCHASE', entityType: 'shop' });
    expect(res.applied).toBe(true);
    expect(profiles.get('held')).toBe(900);
  });

  it('allows a GIFT debit once the 72 hours have passed, and for an account never reset', async () => {
    const { client, profiles } = makeDb([
      { targetId: 'held', createdAt: new Date(Date.now() - RECOVERY_HOLD_MS - 60_000) },
    ]);
    expect((await debitCoinsOn(client as never, 'held', 100, { type: 'GIFT' })).applied).toBe(true);
    expect((await debitCoinsOn(client as never, 'buyer', 100, { type: 'GIFT' })).applied).toBe(true);
    expect(profiles.get('held')).toBe(900);
    expect(profiles.get('buyer')).toBe(900);
  });
});
