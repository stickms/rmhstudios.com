import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { games } from '@/lib/catalog';
import { flattenHead } from '@/lib/games/flat-head';
import { guidePageHead } from '@/lib/games/guide-head';
import { getGuide } from '@/lib/games/meta.server';
import { getGuidePageApi } from '@/lib/games/title-page.contract';

/** GET /api/games/guide-page/$gameId/$guideId — what the guide route's loader reads, for the same viewer. */
export const route = apiRoute('/api/games/guide-page/$gameId/$guideId', {
  GET: implement(getGuidePageApi, { auth: 'optional', rateLimit: 'read' }, async ({ params, userId }) => {
    const gameId = params.gameId ?? '';
    const guideId = params.guideId ?? '';
    const guide = games.some((g) => g.id === gameId) ? await getGuide(guideId, userId) : null;
    if (!guide || guide.gameId !== gameId) return Response.json({ error: 'NOT_FOUND' }, { status: 404 });
    return Response.json(
      { guide, head: flattenHead(guidePageHead(gameId, guideId, guide)) },
      { headers: { 'Cache-Control': 'private, no-store' } },
    );
  }),
});
