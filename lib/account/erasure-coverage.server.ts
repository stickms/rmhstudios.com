import { db } from '@/lib/db.server';

/**
 * Sprint 07 erasure coverage: the clearly private leaf tables that only the member ever reads, none of which
 * `anonymizeAccount` erased before. Account deletion anonymises the `User` row in place, so `onDelete: Cascade` never
 * fires and each of these would otherwise stay behind for a tombstone.
 *
 * Exactly these operations and no others (a test pins it): one `deleteMany` on the member column of each model, every
 * one of which leads an index (`@id`, `@@unique` or `@@index` starting with `userId`). `SavedItem` goes before
 * `SaveFolder`, which its rows refer to. Public reading highlights are published content and stay.
 *
 * Database operations only: no pre-step reads and no raw SQL, so the transaction array stays simple.
 * The registry (`erasure-registry.ts`) classifies every other model.
 */
export function coverageErasureOps(userId: string) {
  return [
    db.userBirthday.deleteMany({
      where: {
        userId,
      },
    }),
    db.reminder.deleteMany({
      where: {
        userId,
      },
    }),
    db.scheduledPost.deleteMany({
      where: {
        userId,
      },
    }),
    db.readingGoal.deleteMany({
      where: {
        userId,
      },
    }),
    db.readingPrefs.deleteMany({
      where: {
        userId,
      },
    }),
    db.historyEntry.deleteMany({
      where: {
        userId,
      },
    }),
    db.savedItem.deleteMany({
      where: {
        userId,
      },
    }),
    db.saveFolder.deleteMany({
      where: {
        userId,
      },
    }),
    db.calcNotebook.deleteMany({
      where: {
        userId,
      },
    }),
    db.studyPlan.deleteMany({
      where: {
        userId,
      },
    }),
    db.appearancePreference.deleteMany({
      where: {
        userId,
      },
    }),
    db.keyboardPreference.deleteMany({
      where: {
        userId,
      },
    }),
    db.layoutPreference.deleteMany({
      where: {
        userId,
      },
    }),
    db.bingoSet.deleteMany({
      where: {
        userId,
      },
    }),
    db.bingoSetMember.deleteMany({
      where: {
        userId,
      },
    }),
    db.notificationPreference.deleteMany({
      where: {
        userId,
      },
    }),
    // Addressed to the member; notifications about them sent to others (`actorId`) stay and render "Deleted user".
    db.notification.deleteMany({
      where: {
        userId,
      },
    }),
    db.heldNotification.deleteMany({
      where: {
        userId,
      },
    }),
    db.keywordAlertHit.deleteMany({
      where: {
        userId,
      },
    }),
    db.targetedNoticeDismissal.deleteMany({
      where: {
        userId,
      },
    }),
    db.rmhTubeWatchLater.deleteMany({
      where: {
        userId,
      },
    }),
    db.memoriesOptIn.deleteMany({
      where: {
        userId,
      },
    }),
    // Private highlights (with their notes) only: a public highlight is published content.
    db.readingHighlight.deleteMany({
      where: {
        userId,
        isPublic: false,
      },
    }),
  ];
}
