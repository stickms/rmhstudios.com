/**
 * Account deletion grace period (B12).
 *
 * `POST /api/account/delete` is immediate and irreversible: it destroys every
 * credential and anonymizes the profile in one transaction. That is the correct
 * *end state* and the wrong *timing*. Deletions are overwhelmingly made in a bad
 * moment — after an argument, a ban, a bad week — and the person who regrets it
 * six hours later has nothing to come back to. GDPR asks for erasure on request,
 * not erasure within the second; a documented 30-day window with the account
 * fully signed out and hidden satisfies it and is what every mature platform
 * ships.
 *
 * So deletion becomes two phases:
 *
 *   1. **Schedule** (`scheduleDeletion`) — `user.deletionScheduledAt` is set 30
 *      days out. The caller still tears down credentials and hides the account,
 *      so from the outside it is gone the moment the button is pressed.
 *   2. **Finalize** (`finalizeDueDeletions`) — a nightly sweep runs the SAME
 *      anonymisation the immediate path runs. There is exactly one definition of
 *      "erased" (`lib/account-lifecycle.ts` markers + the scrub below) because
 *      two definitions is how one of them ends up leaving PII behind.
 *
 * **Signing back in cancels.** That is the recovery path, and it is deliberately
 * the *only* one a user needs to discover — a cancellation link in an email
 * expires, gets lost, or lands in spam, while "log in again" is what a person
 * tries unprompted. See {@link cancelDeletion} for the call site.
 */

import { cloudSaveKeysOf } from '@/lib/cloud-saves/cloud-saves.server';
import { deleteSaves, saveKeysOf } from '@/lib/worlds/saves.server';
import { deckFolderErasureOps } from '@/lib/study/folders.server';
import { cardSoundErasureOps, deleteMemberCardSoundObjects } from '@/lib/study/card-sound.server';
import { groupMentionErasureOps } from '@/lib/group-chat/mentions.server';
import { awayErasureOps } from '@/lib/messages/away.server';
import { buildCommentErasureOps } from '@/lib/builds/comments.server';
import { communityBanErasureOps } from '@/lib/communities/bans.server';
import { communityNoteErasureOps } from '@/lib/communities/member-notes.server';
import { feedbackErasureOps } from '@/lib/feedback/inbox.server';
import { typeGhostErasureOps } from '@/lib/rmhtype/ghost.server';
import { jamThemeErasureOps } from '@/lib/competitive/jam-themes.server';
import { eventOverrideErasureOps } from '@/lib/events/occurrences.server';
import { eventUpdateErasureOps } from '@/lib/events/updates.server';
import { groupInviteErasureOps } from '@/lib/group-chat/invites.server';
import type { Db } from '@/lib/db';
import { db } from '@/lib/db.server';
import { lockKey } from '@/lib/db/advisory-lock.server';
import { erasureErrorName } from '@/lib/admin/deletions';
import { removeMemberFromFlagLists } from '@/lib/flags/targeting.server';
import { musicErasureOps } from '@/lib/rmhmusic/learn/account-data.server';
import { partyErasureOps } from '@/lib/rmhtube/parties.server';
import { redisPublish } from '@/lib/redis.server';
import { MEMBER_ERASED_CHANNEL } from '@/lib/rmhtube/events';
import {
  DELETED_ACCOUNT_BAN_REASON,
  DELETED_ACCOUNT_LOCK_UNTIL,
  isDeletedAccount,
} from '@/lib/account-lifecycle';
import { DELETED_USER_ID } from '@/lib/account/deleted-user';
import { deleteActiveCardListingsOf } from '@/lib/listings/listings.server';
import { recordSecurityEvent } from '@/lib/auth/security-log.server';
import { deleteFollowEventsFor } from '@/lib/social/follow-events.server';
import { adjustmentErasureOps } from '@/lib/economy/adjustments.server';
import { releaseSeatsOf } from '@/lib/events/waitlist.server';
import { cohostErasureOps } from '@/lib/events/cohosts.server';
import { jamTeamErasureOps } from '@/lib/competitive/jam-teams.server';
import { jamFeedbackErasureOps } from '@/lib/competitive/jam-feedback.server';
import { replayErasureOps } from '@/lib/replays.server';
import { rmhTubeStatsErasureOps } from '@/lib/rmhtube/stats.server';
import { leaveAllGroups } from '@/lib/group-chat/manage.server';
import { repostMuteErasureOps } from '@/lib/feed/repost-mutes.server';
import { blockMuteErasureOps } from '@/lib/moderation/blocked-muted.server';
import { savedReplyErasureOps } from '@/lib/messages/saved-replies.server';
import { LEADERBOARD_HIDDEN_CACHE_KEY, leaderboardErasureOps } from '@/lib/game/leaderboard-privacy.server';
import { invalidateCached } from '@/lib/cached.server';
import { assistErasureOps } from '@/lib/game/assist-run.server';
import { matchResultErasureOps } from '@/lib/tournaments/match-results.server';
import { matchScheduleErasureOps } from '@/lib/tournaments/scheduling.server';
import { studioHistoryErasureOps } from '@/lib/studio/project-history.server';
import { studioShareErasureOps } from '@/lib/studio/share.server';
import { readingTimeErasureOps } from '@/lib/reading/time.server';
import { bulkErasureOps } from '@/lib/bulk/bulk.server';
import { coverageErasureOps } from '@/lib/account/erasure-coverage.server';
import { privateDataErasureOps } from '@/lib/account/erasure-private.server';
import { listsErasureOps } from '@/lib/account/erasure-lists.server';
import { medschoolsErasureOps } from '@/lib/account/erasure-medschools.server';
import { researchErasureOps } from '@/lib/account/erasure-research.server';
import { eraseSharedMedEvents } from '@features/medschools/api/share-sync.server';
import { gameProgressErasureOps } from '@/lib/account/erasure-games.server';
import { boardsErasureOps } from '@/lib/account/erasure-boards.server';
import {
  deleteMemberListingImageObjects,
  followsErasureOps,
  readListingImageUrls,
} from '@/lib/account/erasure-follows.server';
import { runAfterErasureInline } from '@/lib/account/after-erasure-jobs.server';
import { recurringThreadErasureOps } from '@/lib/communities/recurring.server';
import { readAlongErasureOps, readAlongHandoverTargets } from '@/lib/communities/read-along.server';
import { restoreAfterCancel } from '@/lib/account/deletion-hold.server';
import { cancelRemainingBilling } from '@/lib/account/deletion-billing.server';

/**
 * How long a scheduled deletion can be undone. 30 days is the window the major
 * platforms use, which matters more than the exact number: it is the period
 * users already expect, so nobody has to read the fine print to know they have
 * time.
 */
export const DELETION_GRACE_DAYS = 30;
const DELETION_GRACE_MS = DELETION_GRACE_DAYS * 24 * 60 * 60 * 1000;

/**
 * Mark an account for deletion and return the date it becomes irreversible.
 *
 * Idempotent by design: calling it twice does NOT push the date out. A user who
 * hits the button again a week later means "yes, still delete it", not "give me
 * another 30 days" — and re-arming the clock on every call would let a stuck
 * client keep an account alive forever.
 */
export async function scheduleDeletion(userId: string, now: Date = new Date()): Promise<Date> {
  const existing = await db.user.findUnique({
    where: { id: userId },
    select: { deletionScheduledAt: true },
  });
  if (existing?.deletionScheduledAt) return existing.deletionScheduledAt;

  // RMH Med Schools (plan Q3): a member's anonymous shared events leave the public figures at the moment of the
  // request, not 30 days later, and sharing is switched off (a cancelled deletion does not restore it). Best effort
  // here, so a missing server secret cannot stop someone deleting their account: `anonymizeAccount` runs the same
  // idempotent step again and refuses to finalise until it succeeds.
  await eraseSharedMedEvents(userId).catch((err) =>
    console.error(`[account] could not remove shared med school events at the deletion request for ${userId}:`, err),
  );

  const scheduledAt = new Date(now.getTime() + DELETION_GRACE_MS);
  // CAS on "not yet scheduled" so a double-submit cannot push the date out, and
  // never on a tombstone (already erased — there is nothing left to schedule).
  const { count } = await db.user.updateMany({
    where: {
      id: userId,
      deletionScheduledAt: null,
      OR: [{ banReason: null }, { banReason: { not: DELETED_ACCOUNT_BAN_REASON } }],
    },
    data: { deletionScheduledAt: scheduledAt },
  });
  if (count === 0) {
    const fresh = await db.user.findUnique({
      where: { id: userId },
      select: { deletionScheduledAt: true },
    });
    if (fresh?.deletionScheduledAt) return fresh.deletionScheduledAt;
    // The account was already erased: nothing was scheduled by this call.
    return scheduledAt;
  }
  void recordSecurityEvent({ userId, kind: 'deletion_scheduled' });
  // Hidden immediately: the game boards' hidden set includes accounts awaiting deletion, so drop its cached copy.
  await invalidateCached(LEADERBOARD_HIDDEN_CACHE_KEY).catch((err) =>
    console.error('[account] could not refresh the leaderboard hidden set after scheduling a deletion:', err),
  );
  return scheduledAt;
}

/**
 * Clear a pending deletion.
 *
 * **Call site:** the sign-in path. Better Auth's
 * `databaseHooks.session.create.after` (the same seam
 * `lib/auth/session-alert.server.ts` uses) is the right place —
 * `void cancelDeletion(session.userId)` — because it fires for every way back
 * in: password, OAuth, passkey. Putting it on a "restore my account" button
 * instead means the user has to find the button.
 *
 * Returns true when a pending deletion was actually cleared, so the caller can
 * show "welcome back — your deletion was cancelled" only when it happened.
 * A row already anonymised is never resurrected: `isDeletedAccount` is the
 * guard, and an anonymised account has no credentials to sign in with anyway.
 */
export async function cancelDeletion(userId: string): Promise<boolean> {
  const user = await db.user.findUnique({
    where: { id: userId },
    select: { deletionScheduledAt: true, banReason: true },
  });
  if (!user?.deletionScheduledAt) {
    // s09-14: a restore that failed on an earlier sign-in (or a pause whose schedule never landed) left a hold
    // behind with nothing pending; every sign-in retries it until it clears. One primary-key read when there is none.
    if (user && !isDeletedAccount(user)) {
      await restoreAfterCancel(userId).catch((err) => console.error('[account] restore retry failed:', err));
    }
    return false;
  }
  if (isDeletedAccount(user)) return false;

  // Conditional: a finalisation racing this sign-in has already tombstoned the
  // row (and cleared the date); do not report a cancellation that did not land.
  const { count } = await db.user.updateMany({
    where: {
      id: userId,
      deletionScheduledAt: { not: null },
      OR: [{ banReason: null }, { banReason: { not: DELETED_ACCOUNT_BAN_REASON } }],
    },
    data: { deletionScheduledAt: null },
  });
  if (count > 0) void recordSecurityEvent({ userId, kind: 'deletion_cancelled' });
  if (count > 0) {
    // Back on the game boards (the hidden set includes accounts awaiting deletion).
    await invalidateCached(LEADERBOARD_HIDDEN_CACHE_KEY).catch((err) =>
      console.error('[account] could not refresh the leaderboard hidden set after cancelling a deletion:', err),
    );
  }
  // s09-14 deletion-pause (restore on cancel)
  if (count > 0) {
    // The sign-in must not fail on this; the hold stays until a restore succeeds.
    await restoreAfterCancel(userId).catch((err) => console.error('[account] restore after cancel failed:', err));
  }

  return count > 0;
}

/** Whether an account is inside its grace window (for the "pending deletion"
 *  banner and for gating writes the user would lose anyway). */
export function isPendingDeletion(
  user: { deletionScheduledAt: Date | null; banReason?: string | null },
  now: Date = new Date(),
): boolean {
  if (!user.deletionScheduledAt) return false;
  if (isDeletedAccount(user)) return false;
  return user.deletionScheduledAt.getTime() > now.getTime();
}

/* -------------------------------------------------------------------------- */
/* Finalization                                                                */
/* -------------------------------------------------------------------------- */

export interface FinalizeResult {
  /** Accounts whose grace window had expired. */
  due: number;
  /** Accounts actually anonymised this run. */
  finalized: number;
  /** Accounts another run already held the claim for (the admin's "Try again now", or an overlapping sweep). */
  skipped?: number;
}

/** An unfinished attempt blocks another for this long; a crashed attempt stops blocking after it (s12-14). */
export const ERASURE_CLAIM_WINDOW_MS = 15 * 60 * 1000;
/** Attempt rows are kept this long (their erasure rule: they hold only an id, times and an error name). */
export const ERASURE_ATTEMPT_RETENTION_MS = 90 * 24 * 60 * 60 * 1000;

export type ErasureTrigger = 'schedule' | 'admin';

/**
 * Claim the erasure of one account (s12-14): the claim IS the attempt row.
 *
 * `lockKey` is a transaction-scoped advisory lock, and `anonymizeAccount` runs its own batch transaction plus
 * pre-steps, so no lock can span the erasure. One short transaction under `erasure:<userId>` therefore refuses when
 * an attempt for the account has no `finishedAt` and began inside {@link ERASURE_CLAIM_WINDOW_MS}, and otherwise
 * inserts the attempt row; the erasure then runs outside any transaction and {@link finishErasureAttempt} stamps the
 * row. Returns the attempt's id, or null when another run holds the claim.
 *
 * `inTx` runs inside the claim's transaction after the claim is free and before the row is written: the admin retry
 * checks the account is overdue and writes its audit row there, so both stand or fall with the attempt row. A throw
 * from it rolls everything back and reaches the caller.
 */
export async function claimErasure(
  userId: string,
  trigger: ErasureTrigger,
  opts: { now?: Date; inTx?: (tx: Db.Tx) => Promise<void> } = {},
): Promise<bigint | null> {
  const now = opts.now ?? new Date();
  return db.$transaction(async (tx) => {
    await lockKey(tx, `erasure:${userId}`);
    const held = await tx.accountErasureAttempt.findFirst({
      where: {
        userId,
        finishedAt: null,
        startedAt: { gt: new Date(now.getTime() - ERASURE_CLAIM_WINDOW_MS) },
      },
      select: { id: true },
    });
    if (held) return null;
    if (opts.inTx) await opts.inTx(tx);
    const row = await tx.accountErasureAttempt.create({
      data: { userId, trigger, startedAt: now },
      select: { id: true },
    });
    return row.id;
  });
}

/** Stamp a claimed attempt: `ok`, and on a failure the error's NAME (never its message). */
export async function finishErasureAttempt(
  id: bigint,
  outcome: { ok: true } | { ok: false; error: unknown },
  now: Date = new Date(),
): Promise<void> {
  await db.accountErasureAttempt.update({
    where: { id },
    data: {
      finishedAt: now,
      ok: outcome.ok,
      errorName: outcome.ok ? null : erasureErrorName(outcome.error),
    },
  });
}

/**
 * Run one claimed erasure: `anonymizeAccount`, then stamp the attempt. A failure leaves `deletionScheduledAt` set
 * (the next sweep retries) and is recorded by name; it is returned, not thrown, so one bad account never aborts a sweep.
 */
export async function runClaimedErasure(
  id: bigint,
  userId: string,
): Promise<{ ok: true } | { ok: false; errorName: string }> {
  try {
    await anonymizeAccount(userId);
  } catch (err) {
    // The message and stack stay out of the database and the response; the log keeps them for whoever fixes it.
    console.error(`[account] finalize failed for ${userId}:`, err);
    await finishErasureAttempt(id, { ok: false, error: err }).catch((e) =>
      console.error(`[account] could not record the failed attempt for ${userId}:`, e),
    );
    return { ok: false, errorName: erasureErrorName(err) };
  }
  await finishErasureAttempt(id, { ok: true }).catch((e) =>
    console.error(`[account] could not record the finished attempt for ${userId}:`, e),
  );
  return { ok: true };
}

/**
 * Anonymise every account whose grace window has expired.
 *
 * **Call site:** a scheduled worker (the web tier runs no cron — see
 * `lib/CLAUDE.md`). `server/jobs` (pg-boss) is the natural home, on a daily
 * schedule. Deliberately batched and resumable: the sweep is bounded by `limit`,
 * and because finalisation clears `deletionScheduledAt` a re-run picks up
 * exactly what it did not finish.
 */
export async function finalizeDueDeletions(
  opts: { limit?: number; now?: Date } = {},
): Promise<FinalizeResult> {
  const now = opts.now ?? new Date();
  const limit = Math.min(Math.max(opts.limit ?? 100, 1), 1000);

  const due = await db.user.findMany({
    where: {
      deletionScheduledAt: { not: null, lte: now },
      // Already-tombstoned rows would otherwise be re-scrubbed on every sweep.
      // (`not` alone is `banReason <> X`, which is NULL — i.e. false — for the
      // ordinary unbanned account, so the sweep would never finalise anyone.)
      OR: [{ banReason: null }, { banReason: { not: DELETED_ACCOUNT_BAN_REASON } }],
    },
    select: { id: true },
    orderBy: { deletionScheduledAt: 'asc' },
    take: limit,
  });

  let finalized = 0;
  let skipped = 0;
  for (const { id } of due) {
    // s12-14: one attempt row per account per run, and the claim that keeps two runs off one account. The claim reads the
    // clock afresh (not the sweep's start): a long sweep must not stamp a live attempt as already stale to a later run.
    const attemptId = await claimErasure(id, 'schedule', { now: opts.now ?? new Date() }).catch((err) => {
      console.error(`[account] could not claim the erasure of ${id}:`, err);
      return null;
    });
    if (attemptId === null) {
      skipped += 1;
      continue;
    }
    // One bad row must not abort the sweep: a failed finalisation leaves `deletionScheduledAt` set, so the next
    // run retries it, and the attempt row says why it failed.
    const out = await runClaimedErasure(attemptId, id);
    if (out.ok) finalized += 1;
  }

  // Attempt rows are kept 90 days.
  await db.accountErasureAttempt
    .deleteMany({ where: { startedAt: { lt: new Date(now.getTime() - ERASURE_ATTEMPT_RETENTION_MS) } } })
    .catch((err) => console.error('[account] could not delete old erasure attempts:', err));

  return { due: due.length, finalized, skipped };
}

/**
 * The erasure itself — the anonymize-in-place path from
 * `lib/account/api/account.delete.server.ts`, reused rather than reimplemented.
 *
 * The user row is NOT dropped: foreign keys from ~250 models point at it, so a
 * hard delete either fails or cascades away other people's content (their
 * replies, their match histories). Instead the row becomes a tombstone —
 * `DELETED_ACCOUNT_BAN_REASON` + `DELETED_ACCOUNT_LOCK_UNTIL` from
 * `lib/account-lifecycle.ts` are the contract other sweeps read to know this is
 * a marker and not a person.
 *
 * Exported so the immediate route and the sweep can converge on one
 * implementation. Note the deliberate omission: object-storage cleanup (résumé
 * files) stays in the HTTP route, which already deletes those objects before it
 * schedules — doing storage I/O inside a batch sweep would make one unreachable
 * bucket stall every pending deletion behind it.
 */
export async function anonymizeAccount(userId: string): Promise<void> {
  // The shared "Deleted user" owner of orphaned vibes is itself a tombstone and must never be
  // scrubbed, scheduled or re-pointed at itself.
  if (userId === DELETED_USER_ID) return;
  // Sprint 04 pre-erasure steps: logic that must read before it writes (each idempotent, so a re-run
  // of a failed sweep is safe). docs/autonomous/sprint-04/plan.md §Anchors.
  // s04-02 event-waitlist
  await releaseSeatsOf(userId);

  // s04-10 group-chat-admin
  await leaveAllGroups(userId);

  // s04-20 flag-targeting
  // Flag allow and deny lists hold member ids in arrays, so no cascade reaches them; read, then rewrite.
  await removeMemberFromFlagLists(userId);
  // s10-19 erasure-follows (counter reads before the transaction)
  const listingImageUrls = await readListingImageUrls(userId);
  // s11-09 read-alongs (hand-over reads before the transaction)
  const readAlongCommunities = await readAlongHandoverTargets(userId);
  // s12-18 deletion-billing (billing stop before the transaction)
  // Stripe is called here, outside any transaction; a failure throws, so the account stays scheduled and is retried.
  await cancelRemainingBilling(userId);

  // RMH Med Schools: the anonymous events of the member's shared milestones are found only through the milestone ids,
  // which the transaction below deletes, so they go first (idempotent; they usually went at the request). A throw
  // here (the server secret is unset while events exist) leaves the account scheduled, to be retried by the next sweep.
  await eraseSharedMedEvents(userId);

  // Sprint 15 pre-erasure steps (docs/autonomous/sprint-15/plan.md §Anchors)
  // s15-09 dream-rift-coop
  // The co-op runs naming the member are read here; the transaction takes their id out of memberIds and makes their
  // slot's name "Deleted user" (new and old rows).
  const dreamRiftCoopUpdates = await (await import('@features/dream-rift/engine/coop-runs.server')).eraseCoopMembership(userId);

  // s15-20 s14-gaps
  // The account's address, read before the profile scrub below removes it: a security report sent while signed out
  // with this address carries no user id, so it is found by the address alone.
  const accountRow = await db.user.findUnique({ where: { id: userId }, select: { email: true } });
  const accountEmail = accountRow && typeof accountRow.email === 'string' ? accountRow.email : null;

  // Hosted worlds and cloud saves: the stored files of the member's own, read before the rows that name them go.
  const worldSaveKeys = [...(await saveKeysOf(userId)), ...(await cloudSaveKeysOf(userId))];

  await db.$transaction([
    // 1. Destroy every way to authenticate as this account. Re-run safe: by the
    //    time the sweep fires these are usually already gone (the schedule step
    //    signs the user out), and deleteMany on an empty set is a no-op.
    db.session.deleteMany({ where: { userId } }),
    db.account.deleteMany({ where: { userId } }),
    db.passkey.deleteMany({ where: { userId } }),
    //    Two-step verification: the encrypted authenticator secret and backup codes.
    db.twoFactor.deleteMany({ where: { userId } }),
    //    Sign in with RMH Studios: every app the account is signed in to, and what it allowed them.
    db.oauthAccessToken.deleteMany({ where: { userId } }),
    db.oauthRefreshToken.deleteMany({ where: { userId } }),
    db.oauthConsent.deleteMany({ where: { userId } }),
    // Hosted worlds: their own go with everybody's place in them (members and saves cascade). In the worlds of others
    // they are no longer a member, and a save they wrote as host no longer names them.
    db.hostedWorld.deleteMany({ where: { ownerId: userId } }),
    db.hostedWorldMember.deleteMany({ where: { userId } }),
    // The worlds they keep on the account for games of their own machine (versions cascade).
    db.cloudSave.deleteMany({ where: { userId } }),
    // Their harbours (routes cascade). A ship on its way keeps only the other side, who still gets their own goods back.
    db.harbour.deleteMany({ where: { ownerId: userId } }),
    db.hostedWorldSave.updateMany({ where: { byId: userId }, data: { byId: null } }),
    db.hostedWorld.updateMany({
      where: { hostId: userId },
      data: { hostId: null, hostKey: null, leaseUntil: null, playerIds: [] },
    }),
    db.pushSubscription.deleteMany({ where: { userId } }),
    // 1b. Credentials and outbound access that live in their own tables. The user row is anonymised,
    //     not removed, so their `onDelete: Cascade` never fires and each of these would otherwise stay
    //     live for a tombstone. (Stripe billing rows stay for accounting: `subscription` and
    //     `user.stripeCustomerId` hold no secret and cannot authenticate anyone.)
    //     Developer API keys: hashed bearer secrets for /api/v1/**. Deleting a key cascades its usage,
    //     refusal and idempotency rows (and the stored response bodies).
    db.developerApiKey.deleteMany({ where: { userId } }),
    //     Webhook endpoints: would keep POSTing this account's events to third-party URLs, signed with
    //     the stored secret. Deleting an endpoint cascades its queued deliveries and their payloads.
    db.webhookEndpoint.deleteMany({ where: { userId } }),
    //     rmhcode CLI tokens (hashed bearer tokens checked by /api/rmhcode/auth/validate).
    db.rmhCodeToken.deleteMany({ where: { userId } }),
    //     Account-recovery material: single-use codes, in-flight recovery requests (their token hash),
    //     and the vouch graph in both directions (as the owner, and as someone else's contact).
    db.recoveryCode.deleteMany({ where: { userId } }),
    db.recoveryRequest.deleteMany({ where: { userId } }),
    db.trustedContact.deleteMany({ where: { OR: [{ userId }, { contactId: userId }] } }),
    //     Better Auth verification rows (password-reset tokens) carry the user id as `value`.
    db.verification.deleteMany({ where: { value: userId } }),
    //     Private calendar feed: the URL token is the only credential calendar apps send.
    db.calendarFeed.deleteMany({ where: { userId } }),
    //     Invite links this account created (community invites grant entry without approval) and its
    //     Doctrine recruitment codes.
    db.communityInvite.deleteMany({ where: { createdById: userId } }),
    db.doctrineRecruitmentCode.deleteMany({ where: { recruiterId: userId } }),
    //     Read-only share tokens on the TF2 HUDs they own (the HUDs themselves stay as site content).
    db.tf2HudShare.deleteMany({ where: { hud: { ownerId: userId } } }),
    //     Mail still queued for this account in an email campaign: the address is nulled below, and the
    //     row must not be picked up as "pending" by a later send.
    db.emailCampaignRecipient.updateMany({
      where: { userId, status: { in: ['pending', 'claimed'] } },
      data: { status: 'skipped' },
    }),
    // 2. Private RMHLadder data (résumés, applications, salary/EEO answers).
    //    `ladderAnswerBank` has an onDelete: Cascade relation that never fires,
    //    because step 3 anonymises the user row instead of removing it.
    db.ladderAlertEvent.deleteMany({ where: { userId } }),
    db.ladderAlert.deleteMany({ where: { userId } }),
    db.ladderProductEvent.deleteMany({ where: { userId } }),
    db.ladderSavedSearch.deleteMany({ where: { userId } }),
    db.ladderApplication.deleteMany({ where: { userId } }),
    db.ladderJobAction.deleteMany({ where: { userId } }),
    db.ladderWatchlistEntry.deleteMany({ where: { userId } }),
    db.ladderKeyword.deleteMany({ where: { userId } }),
    db.ladderUserPrefs.deleteMany({ where: { userId } }),
    db.ladderAnswerBank.deleteMany({ where: { userId } }),
    db.ladderResume.deleteMany({ where: { userId } }),
    // 2b. Per-title playtime. `game_playtime*` cascade from the user row, but step 4
    //     anonymises that row instead of removing it, so the cascade never fires —
    //     and a tombstone would keep showing in "Most played by" with its hours.
    db.gamePlaytime.deleteMany({ where: { userId } }),
    db.gamePlaytimeDay.deleteMany({ where: { userId } }),
    // 2b-saves. Cloud saves and their version history: private progress that only cascades from the
    //     user row, which step 4 anonymises instead of removing.
    db.gameSaveSnapshot.deleteMany({ where: { userId } }),
    db.gameSave.deleteMany({ where: { userId } }),
    // 2b'. Flashcard review history and SM-2 state: private study activity that only cascades
    //      from the user row, which step 4 anonymises instead of removing.
    db.flashcardReviewLog.deleteMany({ where: { userId } }),
    db.flashcardReview.deleteMany({ where: { userId } }),
    // 2b''. The follow log has no foreign keys, so nothing cascades it: erase this account's own
    //       audience history and de-identify the events where it was the follower.
    ...deleteFollowEventsFor(userId),
    // 2c. Per-user vibe store rows (`scope: 'user'`, `ownerKey` = the user id): the vibe pages
    //     they sit on belong to other people, and the user row is anonymised, not removed.
    db.vibeKv.deleteMany({ where: { scope: 'user', ownerKey: userId } }),
    //     Their vibe pages are not erased (others remixed and embedded them): they move to the
    //     shared "Deleted user" owner, so nothing keeps pointing at this tombstone and nobody's
    //     session can edit them (others remix instead — `lib/rmhvibe/ownership.ts`).
    db.vibePage.updateMany({
      where: { ownerId: userId },
      data: { ownerId: DELETED_USER_ID },
    }),
    // Trading cards, drop ledger and badges — same reason: the cascade never fires.
    db.userCard.deleteMany({ where: { userId } }),
    db.cardDrop.deleteMany({ where: { userId } }),
    db.gameBadge.deleteMany({ where: { userId } }),
    // Pinned achievements (the achievement tracker): same reason, the cascade never fires.
    db.achievementTrack.deleteMany({ where: { userId } }),
    // Their live market listings (the escrowed card goes with the rest of the inventory);
    // finished sales stay as anonymous price history.
    deleteActiveCardListingsOf(userId),
    // Gems and their entries.
    db.gemEntry.deleteMany({ where: { userId } }),
    db.userGems.deleteMany({ where: { userId } }),
    // The achievements and badges they chose to feature.
    db.gameProfileShowcase.deleteMany({ where: { userId } }),
    // Their library collections and favorites.
    db.gameCollectionItem.deleteMany({ where: { userId } }),
    // Open buy orders (nothing was held for them, so there is nothing to refund).
    db.cardBuyOrder.deleteMany({ where: { buyerId: userId, status: 'OPEN' } }),
    // Pending trade offers in either direction; finished trades stay as anonymous history.
    db.cardTrade.deleteMany({
      where: { status: 'PENDING', OR: [{ fromId: userId }, { toId: userId }] },
    }),
    // Community Hub discussions: their replies, then their threads (with everyone's replies).
    db.gameThreadPost.deleteMany({ where: { authorId: userId } }),
    db.gameThread.deleteMany({ where: { authorId: userId } }),
    // RMH Music: every learning table (owner decision Q4); the cascade never fires here either.
    ...musicErasureOps(userId),
    // Sprint 03 erasures (docs/autonomous/sprint-03/plan.md §Anchors): each feature adds its
    // operations under its own line.
    // s03-04 mod-notes
    // Moderators' notes about the member go with them. Notes they wrote, or deleted, as a moderator stay for the
    // next moderator but no longer name the erased account.
    db.moderatorNote.deleteMany({ where: { subjectId: userId } }),
    db.moderatorNote.updateMany({ where: { authorId: userId }, data: { authorId: null } }),
    db.moderatorNote.updateMany({ where: { deletedById: userId }, data: { deletedById: null } }),

    // s03-05 log-drafts: an editor's id on Log revisions and on the Logs they last saved. The Logs and their
    // history stay (they are the site's), but no longer name the erased account.
    db.blogPostRevision.updateMany({ where: { authorId: userId }, data: { authorId: null } }),
    db.blogPost.updateMany({ where: { updatedById: userId }, data: { updatedById: null } }),

    // s03-09 watch-parties
    // Going marks go (the cascade never fires here), and a party the member hosts and has not held is closed so it
    // cannot open as the erased account.
    ...partyErasureOps(userId),

    // s03-10 game-updates
    // Games the member follows: the cascade never fires here, and a row would keep notifying the erased account.
    db.gameFollow.deleteMany({ where: { userId } }),

    // s03-12 send-later
    // Messages held for later: the cascade never fires here, and a pending row would still deliver as the erased account.
    db.scheduledChatMessage.deleteMany({ where: { senderId: userId } }),

    // s03-14 community-modlog
    // The log keeps the action as "a deleted member" and the moderator's own reason text.
    db.communityModAction.updateMany({ where: { actorId: userId }, data: { actorId: null } }),
    db.communityModAction.updateMany({
      where: { targetUserId: userId },
      data: { targetUserId: null },
    }),

    // s03-15 community-insights
    // The membership history keeps its counts and loses the person: nothing links an event to the account.
    db.communityMemberEvent.updateMany({ where: { userId }, data: { userId: null } }),

    // s03-16 my-reports: the free text a member typed on reports they filed (the report itself stays as the
    // moderators' record of what was reported and why).
    db.contentReport.updateMany({ where: { reporterId: userId }, data: { details: null } }),

    // s03-17 ladder-offers
    db.ladderOffer.deleteMany({ where: { userId } }),

    // s03-03 conversation-controls: per-conversation notification choices (muted posts, muted chats). The cascade never
    // fires here, and a leftover row would keep naming the posts the erased account had muted.
    db.conversationPref.deleteMany({ where: { userId } }),

    // Sprint 04 erasures (docs/autonomous/sprint-04/plan.md §Anchors): each feature adds its
    // operations under its own line.
    // s04-01 replay-library: saved replays, except the proofs behind speedrun entries (those stay as board history
    // under the tombstone, like the entry). The cascade never fires here.
    ...(await replayErasureOps(userId)),

    // s04-05 build-insights
    // A first view is a count on the creator's insights, not the viewer's data: the row stays, without its viewer, so
    // totals do not change. Its `ipHash` is already the one-way hash the view recorder stores.
    db.buildView.updateMany({ where: { userId }, data: { userId: null } }),

    // s04-06 coin-adjustments
    // Adjustments are financial records and stay with the ledger rows they explain; the admin's free-text note about
    // the member goes.
    ...adjustmentErasureOps(userId),

    // s04-07 spending-budget
    // The whole play-limits row: staking caps, cool-off and exclusion dates, the monthly budget and its notice month.
    db.userPlayLimits.deleteMany({ where: { userId } }),

    // s04-09 reading-sync: synced places, bookmarks and notes (and their tombstones). The cascade never fires here.
    db.libraryReaderMark.deleteMany({ where: { userId } }),

    // s04-13 rmhbox-presets
    // Saved game settings; the cascade never fires for an anonymised member.
    db.rmhboxSettingsPreset.deleteMany({ where: { userId } }),

    // s04-16 message-requests
    // Requests the member sent or received: the cascade never fires here. A request of theirs still waiting has its
    // chat deleted with it, so the one message it held cannot surface in the recipient's inbox as "Deleted user".
    db.chat.deleteMany({
      where: { messageRequest: { is: { senderId: userId, status: { in: ['draft', 'pending'] } } } },
    }),
    db.messageRequest.deleteMany({ where: { OR: [{ senderId: userId }, { recipientId: userId }] } }),

    // s04-17 community-handover
    // Open ownership offers to or from the member. The cascade never fires here; a decided offer only names the tombstone.
    db.communityHandover.deleteMany({
      where: { status: 'pending', OR: [{ fromId: userId }, { toId: userId }] },
    }),

    // Sprint 05 erasures (docs/autonomous/sprint-05/plan.md §Anchors): each feature adds its
    // operations under its own line.
    // s05-01 leaderboard-privacy
    // Every game player table and the shared GameStat go with the account, and a co-op run loses its host.
    // The cascade never fires on an anonymised account, so a chosen username would stay on every board.
    ...leaderboardErasureOps(userId),

    // s05-04 personal-bests
    // The record history is the member's own; the cascade never fires on an anonymised account.
    db.gamePersonalBest.deleteMany({ where: { userId } }),

    // s05-05 event-cohosts
    // The member's co-host rows, and every row on the events they host (the cascade never fires on an anonymised account).
    ...cohostErasureOps(userId),

    // s05-06 studio-projects
    // Cloud copies of Studio projects (the cascade never fires for an anonymised member).
    db.studioProject.deleteMany({ where: { userId } }),

    // s05-07 repost-mutes
    // Rows where the member is either side: the cascade never fires for an anonymised account.
    ...repostMuteErasureOps(userId),

    // s05-13 saved-replies
    // Private saved replies (the cascade never fires for an anonymised account).
    ...savedReplyErasureOps(userId),

    // s05-14 blocked-muted-accounts
    // The member's own block and mute lists only; rows where others blocked or muted them stay (their safety decisions).
    ...blockMuteErasureOps(userId),

    // s05-15 jam-teams
    // The member's team rows and pending invitations on their entries (the cascade never fires on an anonymised account); entries stay.
    ...jamTeamErasureOps(userId),

    // s05-17 community-post-alerts
    // Memberships survive an anonymised account, so the alert choice is reset: a deleted account never receives one.
    db.communityMember.updateMany({ where: { userId }, data: { postAlerts: 'off' } }),

    // s05-19 profile-pins
    // The member's pinned posts stay (posts are not erased here) but stop being pinned: the cascade never fires on an
    // anonymised account, and a pin is a choice made on a profile that no longer exists.
    db.rMHark.updateMany({ where: { userId, pinnedAt: { not: null } }, data: { pinnedAt: null } }),

    // s05-20 flashcard-reminders
    db.flashcardReminder.deleteMany({ where: { userId } }),

    // Sprint 06 erasures (docs/autonomous/sprint-06/plan.md §Anchors): each feature adds its operations under its own line.
    // s06-01 community-bans
    // Sanctions about the member are deleted; where they were the moderator the reference is nulled.
    ...communityBanErasureOps(userId),

    // s06-02 community-notes
    ...communityNoteErasureOps(userId),

    // s06-05 feedback-inbox
    // The member's feedback is deleted (the cascade never fires on an anonymised account); rows they handled as an admin are unlinked.
    ...feedbackErasureOps(userId),

    // s06-07 jam-feedback
    ...jamFeedbackErasureOps(userId),

    // s06-09 group-invites
    ...groupInviteErasureOps(userId),

    // s06-10 event-occurrences
    // Overrides are event data and stay; where the member made one the reference is nulled.
    ...eventOverrideErasureOps(userId),

    // s06-11 event-updates
    // An update is event content and stays; where the member wrote it the author is nulled.
    ...eventUpdateErasureOps(userId),

    // s06-14 build-comments
    // Published build comments stay under "Deleted user" (as post comments do); only where the member hid comments is the reference unlinked.
    ...buildCommentErasureOps(userId),

    // s06-18 away-message
    // The away message and its reply markers are the member's own; no reference worth keeping.
    ...awayErasureOps(userId),

    // s06-20 match-results
    // Match rows are tournament records and stay; where the member was the claimant or disputer the reference is nulled.
    ...matchResultErasureOps(userId),

    // Sprint 07 erasures (docs/autonomous/sprint-07/plan.md §Anchors): each feature adds its operations under its own line.
    // s07-02 game-assists
    // The cross-game assist preference is deleted with the member; a run-start claim in Redis expires on its own.
    ...assistErasureOps(userId),

    // s07-05 group-mentions
    // Mentions that name the member go; the member's own messages keep theirs.
    ...groupMentionErasureOps(userId),

    // s07-06 match-scheduling
    // A live time proposal the member made is withdrawn (the cascade never fires for an anonymised account).
    ...matchScheduleErasureOps(userId),

    // s07-07 jam-themes
    ...jamThemeErasureOps(userId),

    // s07-09 deck-folders
    // Private deck folders (the cascade never fires for an anonymised account); decks keep, folderless.
    ...deckFolderErasureOps(userId),

    // s07-14 studio-history
    // Earlier Studio project versions (the cascade never fires for an anonymised account).
    ...studioHistoryErasureOps(userId),

    // s07-15 bulk-durable
    // Bulk clean-up operations (the cascade never fires for an anonymised account; a run in progress stops at its next chunk).
    ...bulkErasureOps(userId),

    // s07-18 reading-time
    // Reading time rows and the two reading settings go (the cascade never fires for an anonymised account).
    ...readingTimeErasureOps(userId),

    // s07-20 erasure-coverage
    // The clearly private leaf tables (birthday, reminders, drafts, saves, history, settings, notifications, ...); the
    // registry in erasure-registry.ts classifies every other model.
    ...coverageErasureOps(userId),

    // Sprint 08 erasures (docs/autonomous/sprint-08/plan.md §Anchors): each feature adds its operations under its own line.
    // s08-01 rmhtube-stats
    ...rmhTubeStatsErasureOps(userId),

    // s08-09 recurring-threads
    // s08-09: the member's recurring thread templates go to the community owner, paused (or are deleted).
    ...(await recurringThreadErasureOps(userId)),

    // s08-11 type-ghost
    ...typeGhostErasureOps(userId),

    // s08-19 erasure-private
    ...privateDataErasureOps(userId),

    // s08-20 erasure-games
    ...gameProgressErasureOps(userId),

    // Sprint 09 erasures (docs/autonomous/sprint-09/plan.md §Anchors): each feature adds its operations under its own line.
    // s09-10 api-sync-deletions
    db.syncTombstone.deleteMany({ where: { userId } }),

    // s09-14 deletion-pause
    db.deletionHold.deleteMany({ where: { userId } }),

    // s09-15 erasure-lists
    ...listsErasureOps(userId),

    // s09-16 erasure-boards
    ...boardsErasureOps(userId),

    // Sprint 10 erasures (docs/autonomous/sprint-10/plan.md §Anchors): each feature adds its operations under its own line.
    // s10-02 card-sound
    // The cards stay (decks are an open owner decision); the member's voice recordings are erased (columns nulled).
    ...cardSoundErasureOps(userId),

    // s10-04 deck-suggestions
    // The suggestions the member made are erased (open ones leave the author's list); suggestions to the member's
    // decks stay with the decks (an open owner decision) until the member, as author, would have decided them.
    db.deckSuggestion.deleteMany({ where: { suggesterId: userId } }),

    // s10-05 type-texts
    ...(await import('@/lib/rmhtype/texts.server')).typeTextErasureOps(userId),

    // s10-09 build-issues
    // Published issues stay under "Deleted user" (as build comments do); the member's "I see this too" marks are
    // erased and each issue's count is corrected.
    ...(await (await import('@/lib/builds/issues.server')).buildIssueErasureOps(userId)),

    // s10-19 erasure-follows
    ...followsErasureOps(userId),

    // Sprint 11 erasures (docs/autonomous/sprint-11/plan.md §Anchors): each feature adds its operations under its own line.
    // s11-03 character-party
    // The parties the member runs (their players' characters are untouched) and the member's own memberships; the
    // cascade never fires for an anonymised account. Members of the member's parties go first (foreign-key order).
    ...(await import('@features/rmhcharacters/engine/party.server')).characterPartyErasureOps(userId),

    // s11-05 lights-out-maker
    // The member's plays (their best moves and place on a board) are erased; the boards they made are published
    // content and stay under "Deleted user" (erasure registry: rule 3).
    db.lightsOutBoardPlay.deleteMany({ where: { userId } }),

    // s11-07 studio-share
    // The member's shared links (a share is a link to their work; the copies opened live on the openers' devices)
    // and the opened marks they left on other members' shares (the cascade never fires for an anonymised account).
    ...studioShareErasureOps(userId),

    // s11-09 read-alongs
    // Reader rows are erased; a read-along the member started goes to the community owner, paused (or is cancelled
    // with its unposted parts deleted when they owned the community), as recurring threads do.
    ...readAlongErasureOps(userId, readAlongCommunities),

    // s11-10 deck-coeditors
    // The member's own rows as an editor or an invitee (userId): the rows on decks they own stay with those decks
    // (`FlashcardDeck` is the owner's open decision), `invitedById` pointing at the anonymised row.
    db.deckEditor.deleteMany({ where: { userId } }),

    // s11-12 type-challenges
    // A challenge is a two-person record with no public trace: both sides' rows go, whichever side the member was,
    // with the member's switch and the inbox notices of theirs that name them (the other side's copies).
    db.rmhTypeChallenge.deleteMany({ where: { OR: [{ challengerId: userId }, { opponentId: userId }] } }),
    db.rmhTypeChallengeOptOut.deleteMany({ where: { userId } }),
    db.notification.deleteMany({ where: { entityType: 'type-challenge', actorId: userId } }),

    // s11-16 rmhtube-subtitles
    // Subtitle tracks the member added (to their own items or, as host, to others'). The queue item they hang from is
    // shared room content and stays; its row of this member's subtitles goes.
    db.rmhTubeSubtitle.deleteMany({ where: { addedById: userId } }),

    // Sprint 12 erasures (docs/autonomous/sprint-12/plan.md §Anchors): each feature adds its operations under its own line.
    // s12-01 party-rolls
    // The member's rolls in any party and every roll in a party they run, before the parties go (the rows also cascade
    // from the party, but account deletion anonymises in place and never relies on a cascade).
    ...(await import('@features/rmhcharacters/engine/party-rolls.server')).partyRollErasureOps(userId),

    // s12-06 connections-maker
    // Unpublished drafts only: a published grid is content other members use and stays under "Deleted user" (rule 3).
    db.connectionsGrid.deleteMany({ where: { authorId: userId, draft: true } }),

    // s12-08 deck-ratings
    // The member's ratings, and each rated deck's sum and count corrected by what is removed (the decks stay, so no copyCount moves).
    ...(await (await import('@/lib/study/deck-ratings.server')).deckRatingErasureOps(userId)),

    // Sprint 13 erasures (docs/autonomous/sprint-13/plan.md §Anchors): each feature adds its operations under its own line.
    // s13-06 tube-chat-reports
    // The erased member's messages in every RMHTube room lose their name (the text stays); `RmhTubeChatMessage` has no
    // `User` relation, so this operation and its test are the record.
    ...(await import('@/lib/rmhtube/chat-reports.server')).chatMessageErasureOps(userId),

    // s13-08 ladder-own-jobs
    // Jobs the member added themselves (their applications, events and offer go with each job), then their own
    // companies, which those jobs referenced. The shared catalogue rows have no owner and are never touched.
    ...(await import('@/lib/rmhladder/own-jobs.server')).ladderOwnJobErasureOps(userId),

    // s13-11 lists-on
    // The member's own leave rows (the ones on a list they own go with the list).
    ...(await import('@/lib/lists/lists-on.server')).listLeaveErasureOps(userId),

    // s13-12 news-stories
    // The member's story follows (the cascade never fires: the account is anonymised in place).
    ...(await import('@/lib/reading/story-follows.server')).storyFollowErasureOps(userId),

    // s13-17 dm-reports
    // Every earlier version of a message the member sent (the messages stay under "Deleted user"); the model has no
    // `User` relation, so this operation and its test are the record.
    ...(await import('@/lib/messages/edit-history.server')).messageEditErasureOps(userId),

    // Sprint 14 erasures (docs/autonomous/sprint-14/plan.md §Anchors): each feature adds its operations under its own line.
    // s14-03 synapse-matches
    // The member's Synapse Storm match, lobby-seat and lobby-host rows keep their numbers but lose the name and the id
    // (`deleted:<row id>`); the three models have no `User` relation, so this operation and its test are the record.
    ...(await import('@features/synapse-storm/engine/matches.server')).synapseMatchErasureOps(userId),

    // s14-06 puzzle-reports
    // The member's reports that a daily puzzle is wrong (and any note they wrote); the cascade never fires on an anonymised row.
    ...(await import('@/lib/daily-puzzles/reports.server')).puzzleReportErasureOps(userId),

    // s14-18 erasure-plain-columns
    // Models that hold a member's id in a plain column, with no `User` relation to cascade or null it: a security
    // report loses the member's id, name, e-mail and address hash; chat removals go; Doctrine incident reporters,
    // RMHBox and RMHType match winners and the authors of staff content are nulled or take the deleted-user id.
    ...(await import('@/lib/account/erasure-plain.server')).plainColumnErasureOps(userId),

    // Sprint 15 erasures (docs/autonomous/sprint-15/plan.md §Anchors): each feature adds its operations under its own line.
    // s15-08 calc-graphs
    // The member's saved calculator graphs (rows that no longer cascade once the user row is anonymised in place).
    ...(await import('@/lib/rmhcalculator/graphs.server')).calcGraphErasureOps(userId),

    // s15-09 dream-rift-coop
    ...(await import('@features/dream-rift/engine/coop-runs.server')).dreamRiftCoopErasureOps(userId, dreamRiftCoopUpdates),

    // s15-13 jam-suggestions
    // The member's suggested jam themes (rows that no longer cascade once the user row is anonymised in place).
    ...(await import('@/lib/competitive/jam-suggestions.server')).jamSuggestionErasureOps(userId),

    // s15-16 removal-appeals
    // The member's own removal records go (their notices and items are separate). A moderator's erased account is
    // dropped from the records they decided; `reviewedById` is a plain column, so no relation nulls it.
    db.contentRemoval.deleteMany({ where: { authorId: userId } }),
    db.contentRemoval.updateMany({ where: { reviewedById: userId }, data: { reviewedById: null } }),

    // s15-20 s14-gaps
    ...(await import('@/lib/account/erasure-plain.server')).securityReportEmailErasureOps(accountEmail),

    // med-schools-phase-4 tracker, lists, preferences (the shared anonymous events go in a pre-step, plan Task 6)
    ...medschoolsErasureOps(userId),

    // RMH Research: the member's saved library of papers (tags, notes, reading status)
    ...researchErasureOps(userId),

    // 3. Scrub PII from the profile.
    db.userProfile.updateMany({
      where: { userId },
      data: {
        displayName: null,
        bio: null,
        location: null,
        website: null,
        customImage: null,
        profileSongTitle: null,
        profileSongArtist: null,
        profileSongSpotifyId: null,
        profileSongPreviewUrl: null,
        profileSongAlbumArt: null,
      },
    }),
    // 4. Anonymize + lock the user record, and clear the schedule so the sweep
    //    does not consider this row again.
    db.user.update({
      where: { id: userId },
      data: {
        name: 'Deleted user',
        email: null,
        emailVerified: false,
        username: null,
        handle: null,
        image: null,
        password: null,
        referralCode: null,
        botPersona: null,
        bannedUntil: DELETED_ACCOUNT_LOCK_UNTIL,
        banReason: DELETED_ACCOUNT_BAN_REASON,
        deletionScheduledAt: null,
      },
    }),
  ]);
  // Off the RMH Music Daily boards and the game boards now, and the member's name out of match records: each step
  // runs once here and, if one throws, the idempotent `account.after-erasure` job retries them all.
  // s08-20 erasure-games, s09-16 erasure-boards (after the transaction)
  await runAfterErasureInline(userId);
  // s10-02 card-sound (stored objects deleted after the transaction)
  await deleteMemberCardSoundObjects(userId).catch(() => {});
  // s10-19 erasure-follows (listing photo objects, after the transaction)
  await deleteMemberListingImageObjects(userId, listingImageUrls).catch(() => {});

  await deleteSaves(worldSaveKeys);

  // Sprint 15 after the transaction (docs/autonomous/sprint-15/plan.md §Anchors)
  // s15-18 s13-gaps
  // Running RMHTube rooms rename the member now the stored rows are renamed. A publish never fails the erasure.
  // The stored rows are already renamed: without Redis, or on a failed publish, a running room keeps the old name until
  // the hub restarts, and that is logged rather than thrown.
  try {
    if (!redisPublish(MEMBER_ERASED_CHANNEL, { userId })) {
      console.warn(`[account] no Redis: running RMHTube rooms keep the erased name of ${userId} until the hub restarts`);
    }
  } catch (err) {
    console.error(`[account] could not tell RMHTube rooms about the erasure of ${userId}:`, err);
  }

}
