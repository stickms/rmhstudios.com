import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { getHubThreadApi } from '@/lib/games/game-page.contract';
import { getThreadPage } from '@/lib/games/hub.server';

/** GET /api/games/hub/:gameId/t/:threadId — one discussion with its replies. */
export const route = apiRoute('/api/games/hub/$gameId/t/$threadId', {
  GET: implement(getHubThreadApi, { auth: 'optional', rateLimit: 'read' }, async ({ params, userId, isAdmin }) => {
    return (await getThreadPage({ id: userId, isAdmin }, params.gameId, params.threadId)) ?? Response.json({ error: 'Not found' }, { status: 404 });
  }),
});
