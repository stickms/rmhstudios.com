/**
 * An rmhcode CLI token is a second credential for the same member. A site ban refuses the member's session
 * writes, so a token minted before the ban must stop authenticating too, and work again once the ban ends.
 */
import { beforeEach, describe, expect, it, vi } from 'vitest';

const row = vi.hoisted(() => ({
  bannedUntil: null as Date | null,
}));
const update = vi.hoisted(() => vi.fn(async () => ({})));

vi.mock('@/lib/prisma.server', () => ({
  prisma: {
    rmhCodeToken: {
      findUnique: async () => ({
        id: 't1',
        revokedAt: null,
        expiresAt: new Date(Date.now() + 86_400_000),
        user: {
          id: 'u1',
          name: 'Ada',
          username: 'ada',
          email: 'a@example.test',
          image: null,
          bannedUntil: row.bannedUntil,
        },
      }),
      update,
    },
  },
}));

import { validateRmhCodeToken } from '@/lib/rmhcode-auth';

beforeEach(() => {
  row.bannedUntil = null;
  update.mockClear();
});

describe('validateRmhCodeToken and site bans', () => {
  it('returns the member, without the ban field, while there is no ban', async () => {
    const user = await validateRmhCodeToken('t'.repeat(64));
    expect(user).toEqual({ id: 'u1', name: 'Ada', username: 'ada', email: 'a@example.test', image: null });
  });

  it('does not authenticate a banned member, and does not touch the token', async () => {
    row.bannedUntil = new Date(Date.now() + 3_600_000);
    expect(await validateRmhCodeToken('t'.repeat(64))).toBeNull();
    expect(update).not.toHaveBeenCalled();
  });

  it('authenticates again once the ban has ended', async () => {
    row.bannedUntil = new Date(Date.now() - 1_000);
    expect((await validateRmhCodeToken('t'.repeat(64)))?.id).toBe('u1');
  });
});
