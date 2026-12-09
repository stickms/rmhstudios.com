/**
 * Buying a compute pack: the grant follows the debit (money criterion).
 *
 * The debit's idempotency key is bucketed to the minute. Inside the caller's
 * transaction a replayed key does not throw: the ledger answers
 * `{ applied: false, replayed: true }` and moves no coins. `buyPack` used to
 * create the grant anyway, so every repeat purchase inside the minute was free.
 */
import { beforeEach, describe, expect, it, vi } from 'vitest';

const state = vi.hoisted(() => ({
  grants: [] as { aiMicros: number; imageGens: number; librarySlots: number }[],
  keys: new Set<string>(),
  debits: 0,
}));

vi.mock('@/lib/prisma.server', () => {
  const tx = {
    computeGrant: {
      count: async () => state.grants.length,
      create: async ({ data }: { data: { aiMicros: number; imageGens: number; librarySlots: number } }) => {
        state.grants.push(data);
        return data;
      },
      findMany: async () => state.grants,
    },
  };
  return { prisma: { $transaction: async (fn: (t: typeof tx) => unknown) => fn(tx) } };
});

// The per-member purchase lock is a Postgres advisory lock; these calls run one after another.
vi.mock('@/lib/db/advisory-lock.server', () => ({ lockKey: async () => undefined }));

vi.mock('@/lib/economy/ledger.server', () => ({
  // The ledger's own replay rule, as `execute()` applies it with a caller's tx.
  debitCoins: async (_userId: string, _amount: number, opts: { idempotencyKey?: string }) => {
    const key = opts.idempotencyKey;
    if (key && state.keys.has(key)) return { applied: false, replayed: true, transactionId: 'first' };
    if (key) state.keys.add(key);
    state.debits += 1;
    return { applied: true, replayed: false, transactionId: `t${state.debits}` };
  },
}));

import { buyPack } from '@/lib/datacenter/compute.server';

beforeEach(() => {
  state.grants = [];
  state.keys.clear();
  state.debits = 0;
});

describe('buyPack', () => {
  it('grants once and debits once when the same pack is bought twice in one minute', async () => {
    const now = new Date('2026-12-09T12:00:10Z');
    const first = await buyPack('u1', 'hall', now);
    const second = await buyPack('u1', 'hall', new Date('2026-12-09T12:00:40Z'));

    expect(state.debits).toBe(1);
    expect(state.grants).toHaveLength(1);
    expect(first.packs).toBe(1);
    // The replay answers with what the member already holds.
    expect(second).toEqual(first);
  });

  it('a purchase in the next minute is a new purchase', async () => {
    await buyPack('u1', 'hall', new Date('2026-12-09T12:00:10Z'));
    await buyPack('u1', 'hall', new Date('2026-12-09T12:01:10Z'));
    expect(state.debits).toBe(2);
    expect(state.grants).toHaveLength(2);
  });
});
