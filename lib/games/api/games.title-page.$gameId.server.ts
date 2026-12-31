import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { AWARD_CATALOG } from '@/lib/awards/catalog';
import { getCuratedBuild } from '@/lib/builds/curated';
import { apps, games } from '@/lib/catalog';
import { ASSIST_CAPABLE, OWN_ASSIST_IMPLEMENTATION } from '@/lib/game/assist';
import { scoredGameIds } from '@/lib/game/registry';
import { capabilitiesFor } from '@/lib/game-capabilities';
import { flattenHead } from '@/lib/games/flat-head';
import { getTitlePageApi } from '@/lib/games/title-page.contract';
import { listReviews } from '@/lib/games/meta.server';
import { titlePageHead } from '@/lib/games/title-head';
import { loadTitlePage } from '@/lib/games/title-page.server';

/** GET /api/games/title-page/$gameId — what `/games/$gameId`'s loader reads, for the same viewer. */
export const route = apiRoute('/api/games/title-page/$gameId', {
  GET: implement(getTitlePageApi, { auth: 'optional', rateLimit: 'read' }, async ({ request, params, userId }) => {
    const gameId = params.gameId ?? '';
    if (!games.some((g) => g.id === gameId) && !apps.some((a) => a.id === gameId && !a.hidden)) {
      return Response.json({ error: 'NOT_FOUND' }, { status: 404 });
    }
    // A downloaded game has its download buttons on React's page (components/steam/DownloadButton.tsx), not yet on
    // Rust's: the failed answer leaves the page to React.
    if (getCuratedBuild(gameId)?.downloads) {
      return Response.json({ error: 'NOT_FOUND' }, { status: 404 });
    }
    const data = await loadTitlePage(gameId, userId);
    // The reviews card's "Newest", which React asks /api/games/$id/reviews for.
    if (data.kind === 'game' && new URL(request.url).searchParams.get('reviews') === 'recent') {
      data.reviews = await listReviews(gameId, userId, 'recent');
    }
    const caps = data.kind === 'game' ? capabilitiesFor(gameId) : undefined;
    return Response.json(
      {
        ...data,
        head: flattenHead(titlePageHead(gameId, data)),
        inStore: !!getCuratedBuild(gameId),
        scored: data.kind === 'game' && scoredGameIds().includes(gameId),
        caps: caps
          ? {
              ...caps,
              sharedAssists: ASSIST_CAPABLE.has(gameId),
              ownAssists: OWN_ASSIST_IMPLEMENTATION.has(gameId),
            }
          : null,
        awardCatalog: AWARD_CATALOG.map(({ id, name, emoji, priceCoins }) => ({
          id,
          name,
          emoji,
          priceCoins,
        })),
      },
      { headers: { 'Cache-Control': 'private, no-store' } },
    );
  }),
});
