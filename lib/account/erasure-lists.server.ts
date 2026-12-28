import { db } from '@/lib/db.server';

/**
 * Sprint 09 15: the member's own lists, tools and study data are erased with the account. Account deletion
 * anonymises the `User` row in place, so none of the `onDelete: Cascade` relations fire; each table is deleted here
 * by the member's id. Database operations only (no raw SQL, no pre-step read), one `deleteMany` per table.
 *
 * Children go by the database cascade, and each was checked: `AiPersona` takes its `AiPersonaMessage` rows (only
 * for a private persona no other member ever chatted with; see below), `CustomFeed` takes its `CustomFeedMember` and
 * `CustomFeedSubscription` rows (a list that no longer exists lists and serves nobody), `RmhStudyProfile` takes its
 * `RmhStudySession` rows. `MemberMemory`, `ReadingSubscription`, `SavingsGoal`, `WishlistEntry`, `MarathonList`,
 * `SharedMoment` and `StudyBuddyRequest` have no child rows. Nothing else references these tables by a plain id.
 *
 * Partial erasures: `AiPersona` only where `isPublic = false` and no other member has chatted with it (a persona made
 * private after being public keeps those members' chats; it is unreachable, as its owner is a tombstone); `CustomFeed` only where the legacy `isPublic` flag and
 * `visibility` both say not public (the site's `readableByOthers` reads both); `CommunityJoinRequest` pending rows go
 * and decided rows stay with `message` cleared. `FeedSignal` rows that name the member as a `less_author` target are
 * other members' tuning and are left (no index on `targetId`). Counters on kept models (`EmojiPack.subscriberCount`)
 * are anonymous tallies and are left.
 */
export function listsErasureOps(userId: string) {
  return [
    // Persona chats (any persona), then the member's private personas.
    db.aiPersonaMessage.deleteMany({ where: { userId } }),
    // A persona that was public and later made private may hold other members' chats (the chat route writes rows under
    // the chatter's userId); it is kept, since deleting it would cascade their messages.
    db.aiPersona.deleteMany({
      where: { ownerId: userId, isPublic: false, messages: { none: { userId: { not: userId } } } },
    }),
    // What the delete above left of a private persona is kept for the other members' chats, which show its name,
    // emoji and avatar; the member's own words on it (prompt, tagline, greeting) go in the same step.
    db.aiPersona.updateMany({
      where: { ownerId: userId, isPublic: false },
      data: { systemPrompt: '', tagline: null, greeting: null },
    }),
    db.emojiPackSubscription.deleteMany({ where: { userId } }),
    // Feed tuning, own rows only.
    db.feedSignal.deleteMany({ where: { userId } }),
    db.postAutoDelete.deleteMany({ where: { userId } }),
    // Lists and tools.
    db.marathonList.deleteMany({ where: { userId } }),
    db.memberMemory.deleteMany({ where: { userId } }),
    db.readingSubscription.deleteMany({ where: { userId } }),
    db.savingsGoal.deleteMany({ where: { userId } }),
    db.wishlistEntry.deleteMany({ where: { userId } }),
    db.customFeed.deleteMany({ where: { ownerId: userId, isPublic: false, visibility: { not: 'PUBLIC' } } }),
    // Community answers and requests.
    db.communityOnboardingAnswer.deleteMany({ where: { userId } }),
    db.communityJoinRequest.deleteMany({ where: { userId, status: 'PENDING' } }),
    db.communityJoinRequest.updateMany({
      where: { userId, status: { not: 'PENDING' }, message: { not: null } },
      data: { message: null },
    }),
    // Study.
    db.rmhStudyProfile.deleteMany({ where: { userId } }),
    db.flashcardTestResult.deleteMany({ where: { userId } }),
    db.studyBuddyRequest.deleteMany({ where: { userId } }),
    // Close friends, both directions.
    db.closeFriend.deleteMany({ where: { ownerId: userId } }),
    db.closeFriend.deleteMany({ where: { memberId: userId } }),
    // Share cards snapshot the member's name in `payload`.
    db.sharedMoment.deleteMany({ where: { userId } }),
  ];
}
