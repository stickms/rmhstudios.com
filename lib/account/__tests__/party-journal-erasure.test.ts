import { describe, expect, it, vi } from 'vitest';

/**
 * Account deletion anonymises the user row in place, so the game master's journal entries (which only cascade from the
 * user) must be deleted explicitly. Entries are authored only by a party's game master, so there is no second direction:
 * a player has no row in the table. An entry holds no other member's name; the party's own cascade removes what is left
 * when the member's parties go, and the explicit delete covers every entry the member wrote.
 */

interface Op {
  model: string;
  method: string;
  args: unknown;
}

const prismaMock = vi.hoisted(() => {
  const model = (name: string) =>
    new Proxy({}, { get: (_t, method: string) => (args: unknown) => ({ model: name, method, args }) });
  return new Proxy({ $transaction: vi.fn(async (ops: unknown[]) => ops) } as Record<string, unknown>, {
    get: (t, key: string) => (key in t ? t[key] : model(key)),
  });
});
vi.mock('@/lib/prisma.server', () => ({ prisma: prismaMock }));

import { anonymizeAccount } from '@/lib/account/deletion.server';

describe('anonymizeAccount (party journal)', () => {
  it('deletes every journal entry the account wrote, inside the one transaction', async () => {
    await anonymizeAccount('user-1');
    const tx = (prismaMock.$transaction as ReturnType<typeof vi.fn>).mock.calls[0]![0] as Op[];
    const ops = tx.filter((o) => o.model === 'rmhCharacterPartyJournalEntry');
    expect(ops).toHaveLength(1);
    expect(ops[0]).toMatchObject({ method: 'deleteMany', args: { where: { authorId: 'user-1' } } });
  });

  it('deletes no other member’s entry: the filter is the account, never a party', async () => {
    await anonymizeAccount('user-2');
    const tx = (prismaMock.$transaction as ReturnType<typeof vi.fn>).mock.calls.at(-1)![0] as Op[];
    const op = tx.find((o) => o.model === 'rmhCharacterPartyJournalEntry');
    expect(JSON.stringify(op?.args)).toBe(JSON.stringify({ where: { authorId: 'user-2' } }));
  });

  it('still removes the parties the member runs (which cascades their entries in the database)', async () => {
    await anonymizeAccount('user-1');
    const tx = (prismaMock.$transaction as ReturnType<typeof vi.fn>).mock.calls.at(-1)![0] as Op[];
    expect(tx.some((o) => o.model === 'rmhCharacterParty' && o.method === 'deleteMany')).toBe(true);
  });
});
