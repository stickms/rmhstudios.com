/**
 * The post-recovery economy hold (I3, "security constraints that are not
 * optional").
 *
 * For 72 hours after an account is recovered the account cannot **move coins,
 * change payout details, or file a `RedemptionRequest`**. Without it, recovery
 * is the cheapest route into the economy: a takeover that can cash out in the
 * first minute does not care how slow everything before it was.
 *
 * Recovery is now one thing: a password reset by email (the recovery codes and
 * trusted contacts it used to cover were removed, owner 2026-11-19). Better
 * Auth's `onPasswordReset` (lib/auth.ts) calls {@link startRecoveryHold}.
 *
 * The hold has no column of its own. It is derived from the `AdminAuditLog` row
 * that a completed recovery writes, so the hold and the audit trail can never
 * disagree about whether a recovery happened.
 *
 * Every peer coin transfer is held at the ledger: `transferCoinsOn` calls
 * `assertNoRecoveryHoldOn` (`lib/economy/recovery-hold-core.ts`) for the
 * sender and refuses with `RECOVERY_HOLD`. Value that reaches another member
 * without a transfer is held where it leaves the balance: `debitCoinsOn` for a
 * `GIFT` debit (gifted membership, scheduled gift) or one marked `toMember`
 * (a hold'em buy-in), and `debitStake` (`lib/wager/escrow.server.ts`) for wager
 * and tournament stakes, plus the tournament seed prize. Trading cards are value
 * too, sold for coins on the card market: a card trade in which the held account
 * gives cards (`lib/cards/trades.server.ts`, at propose and at accept) and a card
 * listing (`listCard` in `lib/listings/card.server.ts`) are held. The tip, gift and
 * redeem routes also check up front with `const held = await
 * assertNoRecoveryHold(userId); if (held) return held;`, and redeem has no
 * transfer to catch it otherwise.
 */

import { prisma } from '@/lib/prisma.server';
import { logAdminAction } from '@/lib/admin-audit.server';
import {
  RECOVERY_COMPLETED_ACTION,
  RECOVERY_HOLD_MS,
  recoveredAtOn,
} from '@/lib/economy/recovery-hold-core';

export { RECOVERY_COMPLETED_ACTION, RECOVERY_HOLD_MS };

export interface RecoveryHold {
  active: boolean;
  /** When the hold lifts. Null when there is no hold. */
  until: Date | null;
  /** When the recovery completed. Null when there is none on record. */
  recoveredAt: Date | null;
}

const NO_HOLD: RecoveryHold = { active: false, until: null, recoveredAt: null };

/** Is this account inside the 72-hour post-recovery hold? */
export async function getRecoveryHold(
  userId: string,
  now: Date = new Date(),
): Promise<RecoveryHold> {
  const recoveredAt = await recoveredAtOn(prisma, userId, now);
  if (!recoveredAt) return NO_HOLD;
  return {
    active: true,
    until: new Date(recoveredAt.getTime() + RECOVERY_HOLD_MS),
    recoveredAt,
  };
}

/**
 * A 403 `Response` when the account is inside the hold, otherwise `null`.
 *
 * The message names the reason and the time: a user who genuinely just
 * recovered their account and cannot spend needs to know it is temporary and
 * why, or they file a support ticket that a moderator then has to reconstruct.
 */
export async function assertNoRecoveryHold(
  userId: string,
  now: Date = new Date(),
): Promise<Response | null> {
  const hold = await getRecoveryHold(userId, now);
  if (!hold.active) return null;
  return Response.json(
    {
      error:
        "This account's password was reset recently. Coin transfers, payout changes and redemptions are paused for 72 hours.",
      reason: 'recovery-hold',
      until: hold.until?.toISOString() ?? null,
    },
    { status: 403 },
  );
}

/**
 * Record a completed recovery, which starts the hold. `adminId` is the account
 * itself: no admin acted, and the foreign key needs a real user.
 */
export async function startRecoveryHold(userId: string, detail: string): Promise<void> {
  await logAdminAction(userId, RECOVERY_COMPLETED_ACTION, { targetType: 'user', targetId: userId, detail });
}
