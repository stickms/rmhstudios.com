import { prisma } from '@/lib/prisma.server';
import { transferCoins } from '@/lib/economy/ledger.server';
import { isAppError } from '@/lib/errors/codes';

const PERIOD_DAYS = 30;

export interface MembershipStatus {
  /** The creator's monthly price in coins, or null if memberships are off. */
  priceCoins: number | null;
  /** Number of currently-active members. */
  memberCount: number;
  /** Whether the viewer has an active membership (false when signed out). */
  isMember: boolean;
  /** The viewer's membership expiry, if any. */
  expiresAt: string | null;
}

/** Resolve membership state for a creator, from a viewer's perspective. */
export async function getMembershipStatus(
  creatorId: string,
  priceCoins: number | null,
  viewerId: string | null,
): Promise<MembershipStatus> {
  const now = new Date();
  const [memberCount, viewerMembership] = await Promise.all([
    prisma.creatorMembership.count({ where: { creatorId, expiresAt: { gt: now } } }),
    viewerId
      ? prisma.creatorMembership.findUnique({
          where: { creatorId_supporterId: { creatorId, supporterId: viewerId } },
          select: { expiresAt: true },
        })
      : Promise.resolve(null),
  ]);

  const active = !!viewerMembership && viewerMembership.expiresAt > now;
  return {
    priceCoins: priceCoins && priceCoins > 0 ? priceCoins : null,
    memberCount,
    isMember: active,
    expiresAt: viewerMembership ? viewerMembership.expiresAt.toISOString() : null,
  };
}

export type JoinResult =
  | { ok: true; expiresAt: string; newBalance: number }
  | { ok: false; error: string; status: number }
  /** The creator's price is not the one the supporter was shown: nothing was charged. */
  | { ok: false; priceChanged: true; price: number; status: 409 };

/** Thrown inside the transaction when the stored price is not the one the supporter saw; it rolls the charge back. */
class PriceChanged extends Error {
  constructor(readonly price: number) {
    super('PRICE_CHANGED');
  }
}

/**
 * Join or renew a coin-funded membership: debit the supporter, credit the
 * creator, record the ledger entry, and extend the membership by 30 days. The
 * debit uses a conditional atomic decrement (WHERE coins >= price) so
 * concurrent joins can't overdraft — mirrors the tip flow.
 *
 * `expectedPrice` is the price the supporter was shown. The creator can change
 * their price at any time, so the charge is taken only at that price: the price
 * is read again under a row lock inside the transaction, and a different one
 * charges nothing and answers `priceChanged` with the current price.
 */
export async function joinOrRenewMembership(
  creatorId: string,
  supporterId: string,
  expectedPrice: number,
): Promise<JoinResult> {
  if (creatorId === supporterId) {
    return { ok: false, error: 'You cannot become a member of yourself', status: 400 };
  }

  const creator = await prisma.userProfile.findUnique({
    where: { userId: creatorId },
    select: { membershipPriceCoins: true },
  });
  const shown = creator?.membershipPriceCoins ?? 0;
  if (!shown || shown <= 0) {
    return { ok: false, error: 'This creator is not offering memberships', status: 400 };
  }
  if (shown !== expectedPrice) return { ok: false, priceChanged: true, price: shown, status: 409 };

  try {
    const now = new Date();
    const expiresAt = await prisma.$transaction(async (tx) => {
      // Read again under a row lock, so a price change racing this join waits for it, and the charge is the price the
      // supporter was shown or nothing.
      const [row] = await tx.$queryRaw<{ membershipPriceCoins: number | null }[]>`
        SELECT "membershipPriceCoins" FROM "user_profile" WHERE "userId" = ${creatorId} FOR UPDATE`;
      const current = row?.membershipPriceCoins ?? 0;
      if (current !== expectedPrice) throw new PriceChanged(current);
      const price = current;

      await transferCoins(supporterId, creatorId, price, {
        tx,
        type: 'MEMBERSHIP',
        entityType: 'profile',
        entityId: creatorId,
      });

      // Extend from the later of now / current expiry, so renewing early stacks.
      const existing = await tx.creatorMembership.findUnique({
        where: { creatorId_supporterId: { creatorId, supporterId } },
        select: { expiresAt: true },
      });
      const base = existing && existing.expiresAt > now ? existing.expiresAt : now;
      const nextExpiry = new Date(base.getTime() + PERIOD_DAYS * 24 * 60 * 60 * 1000);

      await tx.creatorMembership.upsert({
        where: { creatorId_supporterId: { creatorId, supporterId } },
        create: { creatorId, supporterId, priceCoins: price, startedAt: now, expiresAt: nextExpiry },
        update: { priceCoins: price, expiresAt: nextExpiry },
      });
      return nextExpiry;
    });

    const profile = await prisma.userProfile.findUnique({
      where: { userId: supporterId },
      select: { coins: true },
    });
    return { ok: true, expiresAt: expiresAt.toISOString(), newBalance: Number(profile?.coins ?? 0) };
  } catch (error) {
    if (error instanceof PriceChanged) return { ok: false, priceChanged: true, price: error.price, status: 409 };
    if (error instanceof Error && error.message === 'INSUFFICIENT_COINS') {
      return { ok: false, error: 'Not enough coins', status: 400 };
    }
    // A refusal the member asked for (the monthly budget) carries its own code
    // and numbers; let the handler answer with them rather than a bare 500.
    if (isAppError(error)) throw error;
    console.error('Membership join error:', error);
    return { ok: false, error: 'Internal Server Error', status: 500 };
  }
}
