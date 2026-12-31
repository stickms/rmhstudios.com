import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { getGuidePageApi } from '@/lib/games/game-page.contract';
import { getGuidePage } from '@/lib/games/guide-page.server';

/** GET /api/games/:id/guides/:guideId — what a guide's page is drawn from. */
export const route = apiRoute('/api/games/$id/guides/$guideId', {
  GET: implement(getGuidePageApi, { auth: 'optional', rateLimit: 'read' }, async ({ params, userId }) => {
    return (await getGuidePage(params.id, params.guideId, userId)) ?? Response.json({ error: 'Not found' }, { status: 404 });
  }),
});
