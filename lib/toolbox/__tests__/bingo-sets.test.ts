/** Who may open and change a saved bingo set. */
import { beforeEach, describe, expect, it, vi } from 'vitest';

const bingoSet = vi.hoisted(() => ({
  findUnique: vi.fn(),
  count: vi.fn(),
  create: vi.fn(),
  updateMany: vi.fn(),
  deleteMany: vi.fn(),
}));
vi.mock('@/lib/prisma.server', () => ({ prisma: { bingoSet } }));

import { DEFAULT_SETUP } from '@/lib/toolbox/bingo';
import { createBingoSet, deleteBingoSet, readBingoSet, updateBingoSet } from '@/lib/toolbox/bingo-sets.server';

const row = { id: 'k3m9x2wqpa', userId: 'owner', title: 'Trip', public: false, setup: { seed: 'abcd2345' } };
const input = { setup: { ...DEFAULT_SETUP, title: ' Trip ' }, public: false };

beforeEach(() => vi.resetAllMocks());

describe('saved bingo sets', () => {
  it('opens a private set for its owner alone', async () => {
    bingoSet.findUnique.mockResolvedValue(row);
    expect(await readBingoSet(row.id, 'owner')).toEqual({
      setup: { ...DEFAULT_SETUP, title: 'Trip', seed: 'abcd2345' },
      public: false,
      own: true,
    });
    expect(await readBingoSet(row.id, 'other')).toBeNull();
    expect(await readBingoSet(row.id, null)).toBeNull();
  });

  it('opens a public set for anyone, and does not say who made it', async () => {
    bingoSet.findUnique.mockResolvedValue({ ...row, public: true });
    const seen = await readBingoSet(row.id, null);
    expect(seen).toMatchObject({ public: true, own: false });
    expect(JSON.stringify(seen)).not.toContain('owner');
  });

  it('writes and deletes within the owner only', async () => {
    bingoSet.updateMany.mockResolvedValue({ count: 0 });
    expect(await updateBingoSet(row.id, 'other', input)).toBe(false);
    await deleteBingoSet(row.id, 'other');
    for (const call of [bingoSet.updateMany, bingoSet.deleteMany]) {
      expect(call.mock.calls[0]?.[0].where).toEqual({ id: row.id, userId: 'other' });
    }
  });

  it('refuses a new set once the account is full', async () => {
    bingoSet.count.mockResolvedValue(100);
    expect(await createBingoSet('owner', input)).toBeNull();
    expect(bingoSet.create).not.toHaveBeenCalled();
  });
});
