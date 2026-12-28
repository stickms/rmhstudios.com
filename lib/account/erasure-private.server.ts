import { db } from '@/lib/db.server';

/**
 * Sprint 08 erasure of the member's own profile extras, saved places, ladder data, recipes, inbox arrangement,
 * mutes and rivals, and characters. Account deletion anonymises the `User` row in place, so none of the
 * `onDelete: Cascade` relations fire; each table is deleted here by the member's id.
 *
 * Database operations only (no raw SQL, no pre-step read), one `deleteMany` per table; `CallMute` and `ArcadeRival`
 * go both ways (the second pass is the rows that name the member as the muted user or the rival). Every filtered
 * column leads an index except `CallMute.mutedUserId`, a small table scanned once per deletion.
 *
 * `LadderReferralOffer` is the one place another member's rows go: requests sent to the member's offers go by the
 * database cascade, because a request to an offer that no longer exists can never be answered. `Stamp` is a kept
 * model: its `addCount` is an anonymous tally and is not decremented when `ProfileStamp` rows go.
 */
export function privateDataErasureOps(userId: string) {
  return [
    // Profile extras (`ProfileVisitDay` goes with `ProfilePlus` by the database cascade).
    db.profileLink.deleteMany({
      where: {
        userId,
      },
    }),
    db.profilePlus.deleteMany({
      where: {
        userId,
      },
    }),
    db.profileLayout.deleteMany({
      where: {
        userId,
      },
    }),
    db.profileStamp.deleteMany({
      where: {
        userId,
      },
    }),
    db.loadoutPreset.deleteMany({
      where: {
        userId,
      },
    }),
    // RMHLadder.
    db.ladderJobMatch.deleteMany({
      where: {
        userId,
      },
    }),
    db.ladderResumeReview.deleteMany({
      where: {
        userId,
      },
    }),
    db.ladderAiTask.deleteMany({
      where: {
        userId,
      },
    }),
    db.ladderReferralRequest.deleteMany({
      where: {
        applicantId: userId,
      },
    }),
    db.ladderReferralOffer.deleteMany({
      where: {
        userId,
      },
    }),
    // Recipes, saved places, saved homes and searches.
    db.devRecipe.deleteMany({
      where: {
        userId,
      },
    }),
    db.rideSavedPlace.deleteMany({
      where: {
        userId,
      },
    }),
    db.homeFavorite.deleteMany({
      where: {
        userId,
      },
    }),
    db.homeWatch.deleteMany({
      where: {
        userId,
      },
    }),
    // Seen markers, shelves, alerts, exposures, idempotency records.
    db.blogAnnouncementSeen.deleteMany({
      where: {
        userId,
      },
    }),
    db.readingShelfEntry.deleteMany({
      where: {
        userId,
      },
    }),
    db.discordWatchAlert.deleteMany({
      where: {
        userId,
      },
    }),
    db.experimentExposure.deleteMany({
      where: {
        userId,
      },
    }),
    db.siteIdempotencyKey.deleteMany({
      where: {
        userId,
      },
    }),
    // Inbox arrangement and availability (`ChatFolderItem` and the office-hours windows go by cascade).
    db.chatFolder.deleteMany({
      where: {
        userId,
      },
    }),
    db.directMessageHide.deleteMany({
      where: {
        userId,
      },
    }),
    db.officeHoursConfig.deleteMany({
      where: {
        userId,
      },
    }),
    db.availabilityPollInvitee.deleteMany({
      where: {
        userId,
      },
    }),
    // Mutes and rivals, both directions.
    db.callMute.deleteMany({
      where: {
        userId,
      },
    }),
    db.callMute.deleteMany({
      where: {
        mutedUserId: userId,
      },
    }),
    db.arcadeRival.deleteMany({
      where: {
        userId,
      },
    }),
    db.arcadeRival.deleteMany({
      where: {
        rivalUserId: userId,
      },
    }),
    // Fortunes and characters.
    db.fortuneCookie.deleteMany({
      where: {
        userId,
      },
    }),
    db.rmhCharacter.deleteMany({
      where: {
        userId,
      },
    }),
  ];
}
