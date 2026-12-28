/**
 * The post-recovery economy hold, bound to a caller's database client.
 *
 * For 72 hours after a password reset the account cannot move coins to another
 * member (`lib/recovery/hold.server.ts` has the why). The tip, gift and redeem
 * routes checked it, but every other peer transfer did not: a storefront buy,
 * a post or build unlock, a membership or a market purchase moved a recovered
 * account's balance to a seller whose sales then counted as redeemable
 * earnings. `transferCoinsOn` now calls {@link assertNoRecoveryHoldOn} for the
 * sender, inside the ledger's transaction, so every peer transfer is held.
 * Escrow and sinks that end with another member were a second road: wager and
 * tournament stakes (`debitStake` in `lib/wager/escrow.server.ts`), the
 * tournament seed, and `GIFT` or `toMember` debits in `debitCoinsOn` (gifted
 * memberships, scheduled gifts, hold'em buy-ins). Each calls it too, and so
 * do card trades and card listings, which move tradable cards with no coin
 * debit (`lib/cards/trades.server.ts`, `lib/listings/card.server.ts`).
 *
 * Same split as `spend-budget-core.ts`: the socket tier bundles `ledger-core.ts`,
 * so this module takes the client to use and imports no `.server` module, and
 * its imports are relative.
 */
import { AppError } from '../errors/codes';
import type { DbHandle } from './ledger-core';

/** How long the economy stays paused after a recovery. */
export const RECOVERY_HOLD_MS = 72 * 60 * 60 * 1000;

/** The audit action a completed recovery writes; the hold reads it back. */
export const RECOVERY_COMPLETED_ACTION = 'account.recovery.completed';

/** When the most recent recovery inside the window completed, or null when there is none. */
export async function recoveredAtOn(db: DbHandle, userId: string, now: Date = new Date()): Promise<Date | null> {
  const row = await db.adminAuditLog.findFirst({
    where: {
      action: RECOVERY_COMPLETED_ACTION,
      targetType: 'user',
      targetId: userId,
      createdAt: { gte: new Date(now.getTime() - RECOVERY_HOLD_MS) },
    },
    orderBy: { createdAt: 'desc' },
    select: { createdAt: true },
  });
  return row?.createdAt ?? null;
}

/**
 * Throw `RECOVERY_HOLD` (403) when `userId` is inside the hold. The detail
 * carries `until`, when it lifts. No coins have moved when it throws.
 */
export async function assertNoRecoveryHoldOn(db: DbHandle, userId: string, now: Date = new Date()): Promise<void> {
  const recoveredAt = await recoveredAtOn(db, userId, now);
  if (!recoveredAt) return;
  throw new AppError('RECOVERY_HOLD', {
    until: new Date(recoveredAt.getTime() + RECOVERY_HOLD_MS).toISOString(),
  });
}
