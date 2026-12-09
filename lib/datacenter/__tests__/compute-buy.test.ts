import { beforeEach, describe, expect, it, vi } from 'vitest';

/*
 * Buying a compute pack. The debit carries a per-minute idempotency key, and
 * a repeat inside the minute is replayed by the ledger without moving coins.
 * The grant used to be written regardless, so every repeat was a free pack.
 * A grant is written only when the debit applied.
 */

const state = vi.hoisted(() => ({
  keys: new Set<string>(),
  debits: [] as number[],
  grants: [] as Array<{ userId: string; month: string; aiMicros: number; imageGens: number; librarySlots: number }>,
  calls: [] as string[],
}));

const tx = {
  computeGrant: {
    count: vi.fn(async ({ where }: { where: { userId: string; month: string } }) => {
      state.calls.push('count');
      return state.grants.filter((g) => g.userId === where.userId && g.month === where.month).length;
    }),
    create: vi.fn(async ({ data }: { data: (typeof state.grants)[number] }) => {
      state.grants.push(data);
      return data;
    }),
    findMany: vi.fn(async ({ where }: { where: { userId: string; month: string } }) =>
      state.grants.filter((g) => g.userId === where.userId && g.month === where.month),
    ),
  },
};

vi.mock('@/lib/prisma.server', () => ({
  prisma: { $transaction: (fn: (t: typeof tx) => unknown) => fn(tx) },
}));
vi.mock('@/lib/db/advisory-lock.server', () => ({
  lockKey: vi.fn(async (_tx: unknown, key: string) => {
    state.calls.push(`lock:${key}`);
  }),
}));
vi.mock('@/lib/economy/ledger.server', () => ({
  // Mirrors ledger-core execute(): a key already recorded is a replay, and a
  // replay inside a caller's transaction returns without moving coins.
  debitCoins: vi.fn(async (_u: string, amount: number, opts: { idempotencyKey?: string }) => {
    if (opts.idempotencyKey && state.keys.has(opts.idempotencyKey)) {
      return { applied: false, replayed: true, transactionId: 'first' };
    }
    if (opts.idempotencyKey) state.keys.add(opts.idempotencyKey);
    state.debits.push(amount);
    return { applied: true, replayed: false, transactionId: `t${state.debits.length}` };
  }),
}));

import { buyPack } from '@/lib/datacenter/compute.server';

beforeEach(() => {
  state.keys.clear();
  state.debits = [];
  state.grants = [];
  state.calls = [];
});

describe('buyPack', () => {
  const now = new Date('2026-12-09T12:00:30Z');

  it('a repeat inside the same minute is charged once and grants once', async () => {
    const first = await buyPack('u', 'hall', now);
    expect(first.packs).toBe(1);
    for (let i = 0; i < 9; i++) {
      const again = await buyPack('u', 'hall', new Date(now.getTime() + i * 1_000));
      expect(again.packs).toBe(1);
    }
    expect(state.debits).toEqual([7_500]);
    expect(state.grants).toHaveLength(1);
  });

  it('a purchase a minute later is a second pack, paid for', async () => {
    await buyPack('u', 'hall', now);
    const second = await buyPack('u', 'hall', new Date(now.getTime() + 60_000));
    expect(second.packs).toBe(2);
    expect(state.debits).toEqual([7_500, 7_500]);
    expect(state.grants).toHaveLength(2);
  });

  it('takes the member lock before it counts against the monthly cap', async () => {
    await buyPack('u', 'burst', now);
    expect(state.calls.slice(0, 2)).toEqual(['lock:compute-pack:u', 'count']);
  });
});
