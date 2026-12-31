import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { getGamePageApi } from '@/lib/games/game-page.contract';
import { getGamePage } from '@/lib/games/game-page.server';

/** GET /api/games/:id/page — what a title's page is drawn from. */
export const route = apiRoute('/api/games/$id/page', {
  GET: implement(getGamePageApi, { auth: 'optional', rateLimit: 'read' }, async ({ params, userId }) => {
    return (await getGamePage(params.id, userId)) ?? Response.json({ error: 'Not found' }, { status: 404 });
  }),
});
