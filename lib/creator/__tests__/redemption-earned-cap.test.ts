import { beforeEach, describe, expect, it, vi } from 'vitest';

/*
 * Redemptions burn only coins earned from creator activity. The cap used to be
 * read before the transaction that burns the coins, so parallel requests all
 * read the same `redeemable`, all passed, and between them redeemed several
 * times what was earned from a balance topped up elsewhere. The check now runs
 * inside the transaction, behind a per-member advisory lock.
 *
 * The fake treats `pg_advisory_xact_lock` as a real per-key mutex held until
 * the transaction ends, and yields between reads so that without the lock both
 * requests would see the same totals.
 */

const state = vi.hoisted(() => ({
  earned: 50_000,
  coins: 1_000_000,
  requests: [] as Array<{ userId: string; amountCoins: number; status: string }>,
  locks: new Map<string, Promise<void>>(),
  lockWorks: true,
}));

vi.mock('@/lib/db.server', () => ({ db: {} }));
vi.mock('@/lib/admin-audit.server', () => ({ logAdminAction: vi.fn() }));
vi.mock('@/lib/admin-review.server', () => ({ notifyAdminsOfReview: vi.fn(async () => {}) }));
vi.mock('@/lib/notifications.server', () => ({ createNotification: vi.fn(async () => {}) }));
vi.mock('@/lib/entitlements', () => ({ invalidateUserTier: vi.fn() }));
vi.mock('@/lib/economy/ledger-core', async (orig) => {
  const actual = await orig<typeof import('@/lib/economy/ledger-core')>();
  return {
    ...actual,
    debitCoinsOn: vi.fn(async (_db: unknown, userId: string, amount: number) => {
      await Promise.resolve();
      if (state.coins < amount) throw new actual.InsufficientFundsError(userId, amount);
      state.coins -= amount;
      return { applied: true, replayed: false, transactionId: 't' };
    }),
  };
});

const yieldTicks = async () => {
  for (let i = 0; i < 5; i++) await Promise.resolve();
};

function makeTx(releases: Array<() => void>) {
  return {
    $executeRaw: vi.fn(async (strings: TemplateStringsArray, ...values: unknown[]) => {
      if (!strings.join('?').includes('pg_advisory_xact_lock') || !state.lockWorks) return 0;
      const key = String(values[0]);
      const prev = state.locks.get(key) ?? Promise.resolve();
      let release!: () => void;
      const mine = new Promise<void>((r) => (release = r));
      state.locks.set(
        key,
        prev.then(() => mine),
      );
      await prev;
      releases.push(release);
      return 0;
    }),
    coinTransaction: {
      aggregate: vi.fn(async ({ where }: { where: { type: unknown } }) => {
        await yieldTicks();
        // All earnings are tips in this fixture; the PURCHASE query sums to 0.
        return { _sum: { amount: where.type === 'PURCHASE' ? 0 : state.earned } };
      }),
    },
    redemptionRequest: {
      aggregate: vi.fn(async () => {
        await yieldTicks();
        return {
          _sum: {
            amountCoins: state.requests.filter((r) => r.status !== 'REJECTED').reduce((s, r) => s + r.amountCoins, 0),
          },
        };
      }),
      create: vi.fn(async ({ data }: { data: { userId: string; amountCoins: number; status: string } }) => {
        state.requests.push(data);
        return { id: `r${state.requests.length}`, ...data };
      }),
    },
    userProfile: { findUnique: vi.fn(async () => ({ coins: BigInt(state.coins) })) },
  };
}

/** Each transaction gets its own client; its advisory locks release when it ends. */
function makeDb() {
  return {
    $transaction: async <T>(fn: (t: ReturnType<typeof makeTx>) => Promise<T>): Promise<T> => {
      const releases: Array<() => void> = [];
      try {
        return await fn(makeTx(releases));
      } finally {
        for (const r of releases) r();
      }
    },
  };
}

import { requestRedemption } from '@/lib/creator/earnings.server';

beforeEach(() => {
  state.earned = 50_000;
  state.coins = 1_000_000;
  state.requests = [];
  state.locks = new Map();
  state.lockWorks = true;
});

describe('requestRedemption — earned-only cap', () => {
  const payout = (amountCoins: number) => ({
    userId: 'creator',
    input: { kind: 'PAYOUT' as const, amountCoins },
    isVerified: true,
  });

  it('parallel requests cannot redeem more than was earned', async () => {
    const db = makeDb() as never;
    const results = await Promise.allSettled([
      requestRedemption(payout(50_000), db),
      requestRedemption(payout(50_000), db),
      requestRedemption(payout(50_000), db),
    ]);
    const ok = results.filter((r) => r.status === 'fulfilled');
    const refused = results.filter((r) => r.status === 'rejected') as PromiseRejectedResult[];
    expect(ok).toHaveLength(1);
    expect(refused.map((r) => (r.reason as { code?: string }).code)).toEqual(['EXCEEDS_EARNED', 'EXCEEDS_EARNED']);
    expect(state.requests.reduce((s, r) => s + r.amountCoins, 0)).toBe(50_000);
    expect(state.coins).toBe(950_000);
  });

  it('a single request within the earned amount still goes through', async () => {
    const req = await requestRedemption(payout(50_000), makeDb() as never);
    expect(req).toMatchObject({ amountCoins: 50_000, status: 'PENDING' });
  });

  it('the race test has teeth: without the lock the cap is overrun', async () => {
    state.lockWorks = false;
    const db = makeDb() as never;
    const results = await Promise.allSettled([
      requestRedemption(payout(50_000), db),
      requestRedemption(payout(50_000), db),
    ]);
    expect(results.filter((r) => r.status === 'fulfilled').length).toBeGreaterThan(1);
  });
});
