import { notice } from '@/lib/notifications/notice-keys';
import type { Db } from '@/lib/db';
import { db } from '@/lib/db.server';
import { lockKey } from '@/lib/db/advisory-lock.server';
import { creditCoinsOn, debitCoinsOn, InsufficientFundsError } from '@/lib/economy/ledger-core';
import { logAdminAction } from '@/lib/admin-audit.server';
import { notifyAdminsOfReview } from '@/lib/admin-review.server';
import { createNotification } from '@/lib/notifications.server';
import { invalidateUserTier } from '@/lib/entitlements';
import {
  MIN_PAYOUT_COINS,
  MIN_REDEMPTION_COINS,
  redemptionCost,
  type RequestRedemptionInput,
} from './redemption-schema';

type RedemptionRequest = Db.Row<'redemptionRequest'>;

type DbHandle = Db.Database;
/** `getCreatorEarnings` also runs inside the redemption transaction. */
type ReadDb = Db.Database | Db.Tx;

export class RedemptionError extends Error {
  constructor(
    message: string,
    public readonly code: string,
    public readonly status = 400,
  ) {
    super(message);
    this.name = 'RedemptionError';
  }
}

// "Earned" coins are those provably from creator activity — tips received,
// coin-membership revenue, and storefront / paywalled-post / build unlock sales.
// It is a DERIVED view over the ledger (there is no stored earned-balance
// column). PURCHASE is overloaded (buyer debits, shop sinks) so we additionally
// constrain entityType. Casino/quest/reward coins are deliberately excluded so
// only real creator earnings are bridgeable to value.
const EARNED_ENTITY_TYPES = ['storefront', 'rmhark', 'build'];

export interface CreatorEarnings {
  /** All-time creator-earned coins (derived from the ledger). */
  lifetimeEarned: number;
  /** Coins already committed to redemptions (pending/approved/fulfilled). */
  redeemed: number;
  /** Earned coins still eligible to redeem. */
  redeemable: number;
  /** The user's actual spendable coin balance (the hard cap on any burn). */
  spendable: number;
}

export async function getCreatorEarnings(
  userId: string,
  client: DbHandle | Db.Tx = db,
): Promise<CreatorEarnings> {
  const [tipsAndMemberships, purchases, redeemedAgg, profile] = await Promise.all([
    client.coinTransaction.aggregate({
      _sum: { amount: true },
      where: { recipientId: userId, amount: { gt: 0 }, type: { in: ['TIP', 'MEMBERSHIP'] } },
    }),
    client.coinTransaction.aggregate({
      _sum: { amount: true },
      where: {
        recipientId: userId,
        amount: { gt: 0 },
        type: 'PURCHASE',
        entityType: { in: EARNED_ENTITY_TYPES },
      },
    }),
    client.redemptionRequest.aggregate({
      _sum: { amountCoins: true },
      where: { userId, status: { not: 'REJECTED' } },
    }),
    client.userProfile.findUnique({ where: { userId }, select: { coins: true } }),
  ]);

  const lifetimeEarned =
    Number(tipsAndMemberships._sum.amount ?? 0) + Number(purchases._sum.amount ?? 0);
  const redeemed = redeemedAgg._sum.amountCoins ?? 0;
  const redeemable = Math.max(0, lifetimeEarned - redeemed);
  const spendable = Number(profile?.coins ?? 0);
  return { lifetimeEarned, redeemed, redeemable, spendable };
}

// ─── Request ──────────────────────────────────────────────────────────────

const EXCEEDS_EARNED_MESSAGE =
  'You can only redeem coins earned from creator activity (tips, memberships, sales)';

export async function requestRedemption(
  opts: { userId: string; input: RequestRedemptionInput; isVerified?: boolean },
  client: DbHandle = db,
): Promise<RedemptionRequest> {
  const cost = redemptionCost(opts.input);
  if (cost < MIN_REDEMPTION_COINS) {
    throw new RedemptionError(
      `Minimum redemption is ${MIN_REDEMPTION_COINS} coins`,
      'TOO_SMALL',
    );
  }
  if (opts.input.kind === 'PAYOUT') {
    if (!opts.isVerified) {
      throw new RedemptionError('Cash payouts require a verified creator account', 'NOT_VERIFIED', 403);
    }
    if (cost < MIN_PAYOUT_COINS) {
      throw new RedemptionError(`Minimum payout is ${MIN_PAYOUT_COINS} coins`, 'PAYOUT_TOO_SMALL');
    }
  }

  try {
    const request = await client.$transaction(async (tx) => {
      // The earned-only cap is checked inside the transaction that burns the
      // coins, behind one lock per member. Checked before it, parallel requests
      // all read the same `redeemable`, all passed, and together redeemed more
      // than was earned. The second request now waits here, and its sum of
      // redemptions (a fresh statement under READ COMMITTED) includes the first.
      await lockKey(tx, `redeem:${opts.userId}`);
      const earnings = await getCreatorEarnings(opts.userId, tx);
      if (cost > earnings.redeemable) {
        throw new RedemptionError(EXCEEDS_EARNED_MESSAGE, 'EXCEEDS_EARNED');
      }

      // Burn the coins now (immediate sink) so they can't be double-spent
      // while the request is pending. Refunded if an admin rejects it.
      //
      // The audit row used to name the user as BOTH sender and recipient — a
      // self-transfer that nets to zero over the ledger even though the balance
      // really dropped by `cost`. As a sink it reconciles.
      try {
        await debitCoinsOn(tx, opts.userId, cost, {
          tx,
          type: 'PURCHASE',
          entityType: 'redemption',
          note: `Redemption requested (${opts.input.kind})`,
        });
      } catch (err) {
        if (err instanceof InsufficientFundsError) {
          throw new RedemptionError('Not enough coins', 'INSUFFICIENT_COINS');
        }
        throw err;
      }
      return tx.redemptionRequest.create({
        data: {
          userId: opts.userId,
          kind: opts.input.kind,
          amountCoins: cost,
          tierGranted: opts.input.kind === 'SUB_CREDIT' ? opts.input.tier : null,
          monthsGranted: opts.input.kind === 'SUB_CREDIT' ? opts.input.months : null,
          note: opts.input.note?.slice(0, 500) ?? null,
          status: 'PENDING',
        },
      });
    });

    void notifyAdminsOfReview({
      notice: notice('admin-review-redemption', { kind: opts.input.kind, count: cost }),
      kind: 'redemptions',
      link: '/admin/redemptions',
    }).catch(() => {});
    return request;
  } catch (err) {
    if (err instanceof RedemptionError) throw err;
    throw err;
  }
}

// ─── Read ────────────────────────────────────────────────────────────────

export async function listMyRedemptions(
  userId: string,
  client: DbHandle = db,
): Promise<RedemptionRequest[]> {
  return client.redemptionRequest.findMany({
    where: { userId },
    orderBy: { createdAt: 'desc' },
    take: 30,
  });
}

export async function listPendingRedemptions(
  opts: { take?: number } = {},
  client: DbHandle = db,
): Promise<
  (RedemptionRequest & { user: { id: string; name: string | null; handle: string | null } })[]
> {
  return client.redemptionRequest.findMany({
    where: { status: 'PENDING' },
    orderBy: { createdAt: 'asc' },
    take: Math.min(Math.max(opts.take ?? 30, 1), 60),
    include: { user: { select: { id: true, name: true, handle: true } } },
  });
}

// ─── Admin review ───────────────────────────────────────────────────────────

async function grantSubMonths(
  tx: Db.Tx,
  userId: string,
  tier: string,
  months: number,
): Promise<void> {
  const existing = await tx.giftMembership.findFirst({
    where: { userId, tier, expiresAt: { gt: new Date() } },
    orderBy: { expiresAt: 'desc' },
  });
  const base = existing ? existing.expiresAt : new Date();
  const expiresAt = new Date(base.getTime() + months * 30 * 24 * 60 * 60 * 1000);
  if (existing) {
    await tx.giftMembership.update({ where: { id: existing.id }, data: { expiresAt } });
  } else {
    await tx.giftMembership.create({ data: { userId, gifterId: null, tier, expiresAt } });
  }
}

export async function reviewRedemption(
  opts: {
    id: string;
    action: 'approve' | 'reject' | 'fulfill';
    adminId: string;
    note?: string;
    externalRef?: string;
  },
  client: DbHandle = db,
): Promise<{ status: string }> {
  // `changed` is false when this call lost the race or found the request
  // already decided: no second notification, audit row or tier bust.
  let changed = false as boolean;
  const finalStatus = await client.$transaction(async (tx) => {
    const req = await tx.redemptionRequest.findUnique({ where: { id: opts.id } });
    if (!req) throw new RedemptionError('Request not found', 'NOT_FOUND', 404);
    if (req.status === 'FULFILLED' || req.status === 'REJECTED') {
      return req.status; // idempotent — already terminal
    }

    // Every transition is a compare-and-swap on the status read above, claimed
    // BEFORE any value moves: two admins approving at once, or an approve
    // racing a reject, leave exactly one winner — the loser's count is 0 and it
    // grants/refunds nothing. Legal edges: PENDING → APPROVED | FULFILLED |
    // REJECTED, APPROVED → FULFILLED | REJECTED.
    const claim = (data: Db.UpdateRow<'redemptionRequest'>) =>
      tx.redemptionRequest.updateMany({ where: { id: req.id, status: req.status }, data });
    const current = async () =>
      (await tx.redemptionRequest.findUnique({ where: { id: req.id }, select: { status: true } }))
        ?.status ?? req.status;

    if (opts.action === 'reject') {
      const { count } = await claim({
        status: 'REJECTED',
        reviewedById: opts.adminId,
        reviewNote: opts.note?.slice(0, 500) ?? null,
        reviewedAt: new Date(),
      });
      if (count === 0) return current();
      // Refund the burned coins. Keyed on the request id so a retried
      // rejection cannot refund twice.
      await creditCoinsOn(tx, req.userId, req.amountCoins, {
        tx,
        type: 'REWARD',
        entityType: 'redemption',
        note: 'Redemption rejected refund',
        idempotencyKey: `redemption-refund:${req.id}`,
      });
      changed = true;
      return 'REJECTED';
    }

    // approve / fulfill → grant the value (coins already burned at request time).
    const terminal = opts.action === 'fulfill' || req.kind === 'SUB_CREDIT';
    if (!terminal && req.status === 'APPROVED') return 'APPROVED'; // already approved

    // Defence in depth for the earned-coin rule: before value leaves PENDING,
    // re-check under the same per-member lock requests take that this request
    // and every other non-rejected one still fit inside lifetime creator
    // earnings. `redeemed` already counts this request. A request queued past
    // the cap (as parallel requests could before the cap was locked) is refused
    // here, so the admin rejects it and the coins are refunded instead.
    if (req.status === 'PENDING') {
      await lockKey(tx, `redeem:${req.userId}`);
      const earned = await getCreatorEarnings(req.userId, tx);
      if (earned.redeemed > earned.lifetimeEarned) {
        throw new RedemptionError(
          'This request exceeds the coins the creator earned from creator activity. Reject it to refund them.',
          'EXCEEDS_EARNED',
          409,
        );
      }
    }
    const { count } = await claim({
      status: terminal ? 'FULFILLED' : 'APPROVED',
      reviewedById: opts.adminId,
      reviewNote: opts.note?.slice(0, 500) ?? req.reviewNote,
      externalRef: opts.externalRef?.slice(0, 120) ?? req.externalRef,
      reviewedAt: new Date(),
      fulfilledAt: terminal ? new Date() : req.fulfilledAt,
    });
    if (count === 0) return current();
    // Granted exactly once: only the claim that took the request out of
    // PENDING grants (a SUB_CREDIT goes straight to FULFILLED, so it is never
    // APPROVED-then-fulfilled).
    if (req.status === 'PENDING' && req.kind === 'SUB_CREDIT' && req.tierGranted && req.monthsGranted) {
      await grantSubMonths(tx, req.userId, req.tierGranted, req.monthsGranted);
    }
    changed = true;
    return terminal ? 'FULFILLED' : 'APPROVED';
  });

  if (!changed) return { status: finalStatus };

  await logAdminAction(opts.adminId, `redemption.${opts.action}`, {
    targetType: 'redemption',
    targetId: opts.id,
  });
  // Tell the creator.
  const req = await client.redemptionRequest.findUnique({ where: { id: opts.id } });
  // A fulfilled SUB_CREDIT redemption just granted membership months — drop the
  // creator's cached tier so it takes effect immediately.
  if (req && req.kind === 'SUB_CREDIT' && finalStatus === 'FULFILLED') {
    invalidateUserTier(req.userId);
  }
  if (req) {
    void createNotification({
      userId: req.userId,
      type: 'SYSTEM',
      entityType: 'redemption',
      entityId: req.id,
      preview:
        finalStatus === 'REJECTED'
          ? notice('redemption-declined', {})
          : finalStatus === 'FULFILLED'
            ? notice('redemption-fulfilled', {})
            : notice('redemption-approved', {}),
      link: '/create/earnings',
    }).catch(() => {});
  }
  return { status: finalStatus };
}
