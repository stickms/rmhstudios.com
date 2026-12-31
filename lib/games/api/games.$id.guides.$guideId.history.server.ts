import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { getGuideHistoryPageApi } from '@/lib/games/game-page.contract';
import { getGuideHistoryPage } from '@/lib/games/guide-history.server';

/** GET /api/games/:id/guides/:guideId/history — the current text, for the author or an admin; else 404. */
export const route = apiRoute('/api/games/$id/guides/$guideId/history', {
  GET: implement(getGuideHistoryPageApi, { auth: 'optional', rateLimit: 'read' }, async ({ params, userId, isAdmin }) => {
    const page = await getGuideHistoryPage({ userId, isAdmin }, params.id, params.guideId);
    return page ?? Response.json({ error: 'Not found' }, { status: 404 });
  }),
});
