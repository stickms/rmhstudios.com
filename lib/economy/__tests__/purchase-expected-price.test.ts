import { beforeEach, describe, expect, it, vi } from 'vitest';

/**
 * A profile membership, a creator tier and a theme are priced by their seller, who can change the price at any time
 * (the profile editor, `saveTiers` repricing in place, republishing a theme). Each purchase now carries the price the
 * buyer was shown and is charged at that price or not at all: the stored price is compared before the transaction and
 * again under the row lock inside it, so a reprice between view and click (or racing the click) moves no coins.
 */

const h = vi.hoisted(() => ({
  /** The price the outer read sees. */
  shown: 50 as number | null,
  /** The price the locked read inside the transaction sees (a reprice that landed in between). */
  locked: 50 as number | null,
  transfers: [] as { from: string; to: string; amount: number }[],
  upserts: 0,
}));

vi.mock('@/lib/prisma.server', () => {
  const prisma = {
    userProfile: {
      findUnique: vi.fn(async ({ select }: { select: Record<string, true> }) =>
        select.membershipPriceCoins ? { membershipPriceCoins: h.shown } : { coins: 100 },
      ),
    },
    creatorTier: {
      findFirst: vi.fn(async () =>
        h.shown == null ? null : { id: 'tier1', name: 'Gold', creatorId: 'creator', priceCoins: h.shown, active: true },
      ),
    },
    creatorMembership: {
      findUnique: vi.fn(async () => null),
      upsert: vi.fn(async () => {
        h.upserts += 1;
      }),
    },
    userTheme: {
      findUnique: vi.fn(async () => ({ authorId: 'creator', status: 'PUBLISHED', priceCoins: h.shown, name: 'Dusk' })),
      update: vi.fn(async () => ({})),
    },
    userInventory: {
      findFirst: vi.fn(async () => null),
      upsert: vi.fn(async () => ({})),
    },
    // The locked re-read: one row shaped for whichever table the statement names.
    $queryRaw: vi.fn(async (strings: TemplateStringsArray) => {
      const sql = strings.join('?');
      if (sql.includes('"user_profile"')) return [{ membershipPriceCoins: h.locked }];
      if (sql.includes('"creator_tier"')) return [{ priceCoins: h.locked, active: true, creatorId: 'creator' }];
      if (sql.includes('"user_theme"')) return [{ priceCoins: h.locked, status: 'PUBLISHED' }];
      return [];
    }),
    $transaction: vi.fn(async (fn: (tx: unknown) => Promise<unknown>) => fn(prisma)),
  };
  return { prisma };
});
vi.mock('@/lib/economy/ledger.server', () => ({
  InsufficientFundsError: class extends Error {},
  transferCoins: vi.fn(async (from: string, to: string, amount: number) => {
    h.transfers.push({ from, to, amount });
    return { applied: true, replayed: false, id: 't1' };
  }),
}));
vi.mock('@/lib/wager/escrow.server', () => ({
  EscrowError: class extends Error {},
  debitCoins: vi.fn(),
  creditCoins: vi.fn(),
}));
vi.mock('@/lib/notifications.server', () => ({ createNotification: vi.fn(async () => {}) }));
vi.mock('@/lib/entitlements', () => ({ getUserTier: vi.fn(async () => 'free') }));

const { joinOrRenewMembership } = await import('@/lib/memberships.server');
const { joinTier, TierError } = await import('@/lib/creator/tiers.server');
const { buyTheme, ThemePriceChanged } = await import('@/lib/themes/themes.server');

beforeEach(() => {
  h.shown = 50;
  h.locked = 50;
  h.transfers = [];
  h.upserts = 0;
});

describe('profile membership', () => {
  it('charges the price the supporter was shown', async () => {
    const r = await joinOrRenewMembership('creator', 'fan', 50);
    expect(r.ok).toBe(true);
    expect(h.transfers).toEqual([{ from: 'fan', to: 'creator', amount: 50 }]);
  });

  it('charges nothing when the creator raised the price before the click', async () => {
    h.shown = 1_000_000;
    h.locked = 1_000_000;
    expect(await joinOrRenewMembership('creator', 'fan', 50)).toEqual({
      ok: false,
      priceChanged: true,
      price: 1_000_000,
      status: 409,
    });
    expect(h.transfers).toEqual([]);
  });

  it('charges nothing when the reprice lands between the first read and the lock', async () => {
    h.locked = 900;
    expect(await joinOrRenewMembership('creator', 'fan', 50)).toMatchObject({ priceChanged: true, price: 900 });
    expect(h.transfers).toEqual([]);
    expect(h.upserts).toBe(0);
  });
});

describe('creator tier', () => {
  it('charges the price the supporter was shown', async () => {
    const r = await joinTier('fan', 'creator', 'tier1', 50);
    expect(r.priceCoins).toBe(50);
    expect(h.transfers).toEqual([{ from: 'fan', to: 'creator', amount: 50 }]);
  });

  it('refuses a repriced tier with PRICE_CHANGED and the current price, before or under the lock', async () => {
    h.shown = 10_000;
    h.locked = 10_000;
    let err = await joinTier('fan', 'creator', 'tier1', 50).catch((e: unknown) => e);
    expect(err).toBeInstanceOf(TierError);
    expect(err).toMatchObject({ code: 'PRICE_CHANGED', price: 10_000 });

    h.shown = 50;
    h.locked = 5_000;
    err = await joinTier('fan', 'creator', 'tier1', 50).catch((e: unknown) => e);
    expect(err).toMatchObject({ code: 'PRICE_CHANGED', price: 5_000 });
    expect(h.transfers).toEqual([]);
  });
});

describe('theme', () => {
  it('charges the price the buyer was shown', async () => {
    await buyTheme('fan', 'theme1', 50);
    expect(h.transfers).toEqual([{ from: 'fan', to: 'creator', amount: 50 }]);
  });

  it('refuses a republished price, before or under the lock, and charges nothing', async () => {
    h.shown = 5_000;
    h.locked = 5_000;
    let err = await buyTheme('fan', 'theme1', 200).catch((e: unknown) => e);
    expect(err).toBeInstanceOf(ThemePriceChanged);
    expect(err).toMatchObject({ price: 5_000 });

    h.shown = 200;
    h.locked = 5_000;
    err = await buyTheme('fan', 'theme1', 200).catch((e: unknown) => e);
    expect(err).toMatchObject({ message: 'PRICE_CHANGED', price: 5_000 });
    expect(h.transfers).toEqual([]);
  });
});
