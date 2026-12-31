/**
 * What a guide's page is drawn from: one function for the React loader and for
 * GET /api/games/$id/guides/$guideId. `viewerId` comes from the session, never from input.
 */
import { games } from '@/lib/catalog';
import { getGuide } from '@/lib/games/meta.server';
import type { GuidePayload } from '@/lib/games/game-page.contract';

/** Null when there is no such page for this viewer. `new` is the editor, for a signed-in member. */
export async function getGuidePage(
  gameId: string,
  guideId: string,
  viewerId: string | null,
): Promise<GuidePayload | null> {
  if (!games.some((g) => g.id === gameId)) return null;
  if (guideId === 'new') return viewerId ? { gameId, guide: null } : null;
  const guide = await getGuide(guideId, viewerId);
  if (!guide || guide.gameId !== gameId) return null;
  return { gameId, guide };
}
