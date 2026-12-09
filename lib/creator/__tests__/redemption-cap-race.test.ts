/**
 * The earned-coin cap on redemptions holds under concurrency (money criterion).
 *
 * Only coins from creator activity (tips, memberships, sales) may be redeemed.
 * The cap used to be read before the transaction opened, so parallel requests
 * all saw the same `redeemable` and each passed; only the spendable balance
 * limited the total, and casino/quest coins could be queued for a cash payout.
 * The check now runs inside the transaction under a per-member advisory lock.
 *
 * The fake below models what matters: `pg_advisory_xact_lock` serialises the
 * holders of one key until their transaction ends, and reads inside a
 * transaction see what earlier holders committed.
 */
import { beforeEach, describe, expect, it, vi } from 'vitest';

const state = vi.hoisted(() => ({
  earned: 0,
  coins: 0,
  requests: [] as { userId: string; amountCoins: number; status: string }[],
  lockSql: [] as string[],
}));

vi.mock('@/lib/prisma.server', () => ({ prisma: {} }));
vi.mock('@/lib/admin-audit.server', () => ({ logAdminAction: async () => {} }));
vi.mock('@/lib/admin-review.server', () => ({ notifyAdminsOfReview: async () => {} }));
vi.mock('@/lib/notifications.server', () => ({ createNotification: async () => {} }));
vi.mock('@/lib/entitlements', () => ({ invalidateUserTier: () => {} }));
vi.mock('@/lib/economy/ledger-core', () => {
  class InsufficientFundsError extends Error {}
  return {
    InsufficientFundsError,
    creditCoinsOn: async () => ({ applied: true, replayed: false, transactionId: 'c' }),
    debitCoinsOn: async (_tx: unknown, _userId: string, amount: number) => {
      // Yield first, as a real round trip would, so unlocked callers interleave.
      await new Promise((r) => setTimeout(r, 1));
      if (state.coins < amount) throw new InsufficientFundsError('INSUFFICIENT_COINS');
      state.coins -= amount;
      return { applied: true, replayed: false, transactionId: 'd' };
    },
  };
});

import { requestRedemption, reviewRedemption, RedemptionError } from '@/lib/creator/earnings.server';

function fakeDb() {
  const locks = new Map<string, Promise<void>>();
  const reads = {
    coinTransaction: {
      aggregate: async (args: { where: { type: unknown } }) => ({
        // Count the earnings once (the TIP/MEMBERSHIP half); the PURCHASE half is zero.
        _sum: { amount: typeof args.where.type === 'object' ? state.earned : 0 },
      }),
    },
    redemptionRequest: {
      aggregate: async () => ({
        _sum: {
          amountCoins: state.requests.filter((r) => r.status !== 'REJECTED').reduce((n, r) => n + r.amountCoins, 0),
        },
      }),
    },
    userProfile: { findUnique: async () => ({ coins: state.coins }) },
  };
  return {
    ...reads,
    $transaction: async <T>(fn: (tx: unknown) => Promise<T>): Promise<T> => {
      const held: Promise<void>[] = [];
      let release: () => void = () => {};
      const done = new Promise<void>((r) => (release = r));
      const tx = {
        ...reads,
        $executeRaw: async (strings: TemplateStringsArray, key: string) => {
          state.lockSql.push(strings.join('?'));
          const prev = locks.get(key) ?? Promise.resolve();
          const mine = prev.then(() => done);
          locks.set(key, mine);
          held.push(mine);
          await prev;
          return 1;
        },
        redemptionRequest: {
          ...reads.redemptionRequest,
          create: async ({ data }: { data: { userId: string; amountCoins: number; status: string } }) => {
            state.requests.push({ ...data });
            return { id: `r${state.requests.length}`, ...data };
          },
        },
      };
      try {
        return await fn(tx);
      } finally {
        release();
      }
    },
  };
}

beforeEach(() => {
  state.earned = 1_000;
  state.coins = 20_000;
  state.requests = [];
  state.lockSql = [];
});

describe('requestRedemption earned-coin cap', () => {
  it('lets only the in-cap requests through when many race', async () => {
    const db = fakeDb();
    const input = { kind: 'MERCH' as const, amountCoins: 1_000 };
    const results = await Promise.allSettled(
      Array.from({ length: 8 }, () => requestRedemption({ userId: 'u1', input }, db as never)),
    );

    const ok = results.filter((r) => r.status === 'fulfilled');
    const refused = results.filter(
      (r) => r.status === 'rejected' && r.reason instanceof RedemptionError && r.reason.code === 'EXCEEDS_EARNED',
    );
    expect(ok).toHaveLength(1);
    expect(refused).toHaveLength(7);
    expect(state.requests).toHaveLength(1);
    // Only the one request's coins were burned.
    expect(state.coins).toBe(19_000);
    expect(state.lockSql[0]).toContain('pg_advisory_xact_lock');
  });

  it('two requests that together fit the cap both succeed', async () => {
    state.earned = 2_000;
    const db = fakeDb();
    const input = { kind: 'MERCH' as const, amountCoins: 1_000 };
    const results = await Promise.allSettled([
      requestRedemption({ userId: 'u1', input }, db as never),
      requestRedemption({ userId: 'u1', input }, db as never),
    ]);
    expect(results.every((r) => r.status === 'fulfilled')).toBe(true);
    expect(state.requests).toHaveLength(2);
  });
});

describe('reviewRedemption earned-coin re-check', () => {
  function reviewDb(req: { id: string; userId: string; kind: string; amountCoins: number; status: string }) {
    const base = fakeDb();
    const claims: unknown[] = [];
    return {
      claims,
      db: {
        ...base,
        redemptionRequest: { ...base.redemptionRequest, findUnique: async () => req },
        $transaction: <T>(fn: (tx: unknown) => Promise<T>) =>
          base.$transaction((tx) =>
            fn({
              ...(tx as object),
              redemptionRequest: {
                ...(tx as { redemptionRequest: object }).redemptionRequest,
                findUnique: async () => req,
                updateMany: async (args: unknown) => {
                  claims.push(args);
                  return { count: 1 };
                },
              },
            }),
          ),
      },
    };
  }

  it('refuses to approve a request queued past the earned cap', async () => {
    state.earned = 1_000;
    state.requests = [
      { userId: 'u1', amountCoins: 1_000, status: 'PENDING' },
      { userId: 'u1', amountCoins: 1_000, status: 'PENDING' },
    ];
    const { db, claims } = reviewDb({ id: 'r2', userId: 'u1', kind: 'PAYOUT', amountCoins: 1_000, status: 'PENDING' });
    await expect(reviewRedemption({ id: 'r2', action: 'approve', adminId: 'a1' }, db as never)).rejects.toMatchObject({
      code: 'EXCEEDS_EARNED',
    });
    expect(claims).toHaveLength(0);
  });

  it('approves a request inside the cap', async () => {
    state.earned = 1_000;
    state.requests = [{ userId: 'u1', amountCoins: 1_000, status: 'PENDING' }];
    const { db, claims } = reviewDb({ id: 'r1', userId: 'u1', kind: 'PAYOUT', amountCoins: 1_000, status: 'PENDING' });
    await expect(reviewRedemption({ id: 'r1', action: 'approve', adminId: 'a1' }, db as never)).resolves.toEqual({
      status: 'APPROVED',
    });
    expect(claims).toHaveLength(1);
  });
});
