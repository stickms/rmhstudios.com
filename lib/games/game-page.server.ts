/**
 * What a title's page (`/games/$gameId`) is drawn from: one function for the React loader and for
 * GET /api/games/$id/page. `viewerId` comes from the session, never from input: everything about the
 * viewer in the payload is that member's own.
 */
import { games, apps } from '@/lib/catalog';
import { hueFromString } from '@/lib/builds/curated';
import { getLibraryExtras } from '@/lib/games/detail.server';
import { getAlsoPlayed } from '@/lib/games/store.server';
import { aiAvailable } from '@/lib/developer/ai.server';
import { listReviews, getRatingAgg, listGuides } from '@/lib/games/meta.server';
import { getFollowState, latestPatchNotes, updatesGame } from '@/lib/arcade/updates.server';
import { getTrickOfTheWeek } from '@/lib/trick-week/trick-week.server';
import { boardForGame } from '@/lib/replays.server';
import { orFallback } from '@/lib/errors/settle';
import { listPersonalBests } from '@/lib/game/personal-bests.server';
import { getGameScoreRules, scoredGameIds } from '@/lib/game/registry';
import type { HubPayload } from '@/lib/games/game-page.contract';
import type { RatingAgg } from '@/lib/games/reviews';

const NO_RATINGS: RatingAgg = { average: 0, count: 0 };

/** Null when there is no such page. */
export async function getGamePage(gameId: string, viewerId: string | null): Promise<HubPayload | null> {
  // Games first (an unlisted one is still reachable by direct link), then
  // apps; a hidden app is not a page.
  const game = games.find((g) => g.id === gameId);
  const app = game ? undefined : apps.find((a) => a.id === gameId && !a.hidden);
  const entry = game ?? app;
  if (!entry) return null;
  const kind = game ? 'game' : 'app';
  const hasUpdates = kind === 'game' && !!updatesGame(gameId);
  const scoreRules =
    viewerId && kind === 'game' && scoredGameIds().includes(gameId) ? getGameScoreRules(gameId) : undefined;
  const [reviews, agg, guides, trickOfTheWeek, extras, alsoPlayed, updates, replays, personalBests] = await Promise.all([
    kind === 'game' ? listReviews(gameId, viewerId) : [],
    kind === 'game' ? getRatingAgg(gameId) : NO_RATINGS,
    kind === 'game' ? listGuides(gameId, viewerId) : [],
    gameId === 'nightrail' ? orFallback(getTrickOfTheWeek(), null, { source: 'route:game-trick' }) : null,
    getLibraryExtras(viewerId, gameId),
    getAlsoPlayed(gameId),
    hasUpdates
      ? Promise.all([latestPatchNotes(gameId, 3), getFollowState(viewerId, gameId)]).then(([notes, follow]) => ({
          notes,
          follow,
        }))
      : null,
    kind === 'game' ? boardForGame(gameId, viewerId) : null,
    viewerId && scoreRules
      ? orFallback(
          listPersonalBests(viewerId, scoreRules.id).then((rows) => ({
            lowerIsBetter: scoreRules.direction === 'lower-is-better',
            rows,
          })),
          null,
          { source: 'route:game-personal-bests' },
        )
      : null,
  ]);
  return {
    gameId,
    kind,
    title: entry.title,
    description: entry.description,
    tags: entry.tags,
    playHref: entry.href,
    image: entry.imagePath ?? null,
    bannerUrl: entry.bannerPath ?? null,
    logoUrl: entry.logoPath ?? null,
    hue: hueFromString(entry.id),
    agg,
    reviews,
    guides,
    signedIn: !!viewerId,
    aiEnabled: !!viewerId && aiAvailable(),
    trickOfTheWeek,
    extras,
    alsoPlayed,
    updates,
    replays,
    personalBests,
  };
}
