/**
 * Undoing a report takedown, one branch per reversible type (sprint 15, feature 16). The list is
 * `REVERSIBLE_REMOVAL_TYPES` (`removal-reviews.ts`); `removal-restore-coverage.test.ts` holds that every entry has a
 * branch here and is a removable report type.
 *
 * A restore clears the stamp the takedown wrote (`moderatedAt`, and a pack's `autoHiddenAt`) and nothing else. It never
 * makes anything public on the owner's behalf: where the owner holds a visibility switch the takedown already set it
 * off (a deck and a persona `isPublic: false`, a pack `hidden: true`, a listing `status: 'REMOVED'`, a HUD and a
 * loadout `visibility: 'PRIVATE'`), and the restore leaves it off, so the owner republishes, unhides or relists. An item
 * with no switch (a review, a guide, a tip, a Versecraft story listing) comes back where it was: putting it back is the
 * decision being made.
 *
 * Each branch is one `updateMany` that repeats the condition (`moderatedAt: { not: null }`), so a second restore, or a
 * restore of an item the owner has since deleted, matches nothing and changes nothing.
 */
import type { Db } from '@/lib/db';
import { db } from '@/lib/db.server';
import type { ReversibleRemovalType } from '@/lib/moderation/removal-reviews';

type DbHandle = Db.Tx | typeof db;

/** Clear the takedown of one item. Returns whether this call changed a row. */
export async function restoreRemovedItem(tx: DbHandle, type: ReversibleRemovalType, id: string): Promise<boolean> {
  const stamped = { id, moderatedAt: { not: null } } as const;
  const cleared = { moderatedAt: null } as const;
  switch (type) {
    case 'study-deck': {
      const done = await tx.flashcardDeck.updateMany({ where: stamped, data: cleared });
      return done.count === 1;
    }
    case 'persona': {
      const done = await tx.aiPersona.updateMany({ where: stamped, data: cleared });
      return done.count === 1;
    }
    case 'home-listing': {
      const done = await tx.homeListing.updateMany({ where: stamped, data: cleared });
      return done.count === 1;
    }
    case 'rmhbox-pack': {
      const done = await tx.rmhboxPack.updateMany({ where: stamped, data: { moderatedAt: null, autoHiddenAt: null } });
      return done.count === 1;
    }
    case 'game-review': {
      const done = await tx.gameReview.updateMany({ where: stamped, data: cleared });
      return done.count === 1;
    }
    case 'game-guide': {
      const done = await tx.gameGuide.updateMany({ where: stamped, data: cleared });
      return done.count === 1;
    }
    case 'achievement-tip': {
      const done = await tx.achievementTip.updateMany({ where: stamped, data: cleared });
      return done.count === 1;
    }
    case 'tf2-hud': {
      const done = await tx.tf2Hud.updateMany({ where: stamped, data: cleared });
      return done.count === 1;
    }
    case 'tf2-loadout': {
      const done = await tx.tf2Loadout.updateMany({ where: stamped, data: cleared });
      return done.count === 1;
    }
    case 'versecraft-seed': {
      const done = await tx.versecraftSeedListing.updateMany({ where: stamped, data: cleared });
      return done.count === 1;
    }
    case 'deadlock-build': {
      const done = await tx.deadlockBuild.updateMany({ where: stamped, data: cleared });
      return done.count === 1;
    }
  }
}

/** What a restore leaves to do once its transaction has committed: a review's game rating is cached for a minute. */
export async function afterRestoredItem(type: ReversibleRemovalType, id: string): Promise<void> {
  if (type !== 'game-review') return;
  const row = await db.gameReview.findUnique({ where: { id }, select: { gameId: true } });
  if (!row) return;
  const { invalidateRatingCache } = await import('@/lib/games/meta.server');
  invalidateRatingCache(row.gameId);
}

/**
 * The titles of the removed items that still exist, keyed `type:id`. With `authorId` only that member's own items are
 * read (their own list); without it, any author's (an admin reading a review), whatever the item's state.
 */
export async function removedItemTitles(
  targets: readonly { entityType: string; entityId: string }[],
  authorId?: string,
): Promise<Map<string, string>> {
  const out = new Map<string, string>();
  const idsOf = (type: string): string[] => targets.filter((t) => t.entityType === type).map((t) => t.entityId);
  const key = (type: string, id: string): string => `${type}:${id}`;
  const [decks, personas, listings, packs, guides, huds, loadouts, seeds, deadlockBuilds] = await Promise.all([
    idsOf('study-deck').length
      ? db.flashcardDeck.findMany({
          where: { id: { in: idsOf('study-deck') }, ...(authorId ? { userId: authorId } : {}) },
          select: { id: true, title: true },
        })
      : [],
    idsOf('persona').length
      ? db.aiPersona.findMany({
          where: { id: { in: idsOf('persona') }, ...(authorId ? { ownerId: authorId } : {}) },
          select: { id: true, name: true },
        })
      : [],
    idsOf('home-listing').length
      ? db.homeListing.findMany({
          where: { id: { in: idsOf('home-listing') }, ...(authorId ? { authorId } : {}) },
          select: { id: true, title: true },
        })
      : [],
    idsOf('rmhbox-pack').length
      ? db.rmhboxPack.findMany({
          where: { id: { in: idsOf('rmhbox-pack') }, ...(authorId ? { ownerId: authorId } : {}) },
          select: { id: true, name: true },
        })
      : [],
    idsOf('game-guide').length
      ? db.gameGuide.findMany({
          where: { id: { in: idsOf('game-guide') }, ...(authorId ? { authorId } : {}) },
          select: { id: true, title: true },
        })
      : [],
    idsOf('tf2-hud').length
      ? db.tf2Hud.findMany({
          where: { id: { in: idsOf('tf2-hud') }, ...(authorId ? { ownerId: authorId } : {}) },
          select: { id: true, title: true },
        })
      : [],
    idsOf('tf2-loadout').length
      ? db.tf2Loadout.findMany({
          where: { id: { in: idsOf('tf2-loadout') }, ...(authorId ? { ownerId: authorId } : {}) },
          select: { id: true, title: true },
        })
      : [],
    idsOf('versecraft-seed').length
      ? db.versecraftSeedListing.findMany({
          where: { id: { in: idsOf('versecraft-seed') }, ...(authorId ? { authorId } : {}) },
          select: { id: true, title: true },
        })
      : [],
    idsOf('deadlock-build').length
      ? db.deadlockBuild.findMany({
          where: { id: { in: idsOf('deadlock-build') }, ...(authorId ? { ownerId: authorId } : {}) },
          select: { id: true, name: true },
        })
      : [],
  ]);
  for (const r of decks) out.set(key('study-deck', r.id), r.title);
  for (const r of personas) out.set(key('persona', r.id), r.name);
  for (const r of listings) out.set(key('home-listing', r.id), r.title);
  for (const r of packs) out.set(key('rmhbox-pack', r.id), r.name);
  for (const r of guides) out.set(key('game-guide', r.id), r.title);
  for (const r of huds) out.set(key('tf2-hud', r.id), r.title);
  for (const r of loadouts) out.set(key('tf2-loadout', r.id), r.title);
  for (const r of seeds) out.set(key('versecraft-seed', r.id), r.title);
  for (const r of deadlockBuilds) out.set(key('deadlock-build', r.id), r.name);
  return out;
}
