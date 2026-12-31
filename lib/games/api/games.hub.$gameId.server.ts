import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { getGameHubApi } from '@/lib/games/game-page.contract';
import { getHub } from '@/lib/games/hub.server';
import { z } from 'zod';

const query = z.object({ page: z.coerce.number().int().min(1).max(9999).optional() });

/** GET /api/games/hub/:gameId?page= — a title's Community Hub. */
export const route = apiRoute('/api/games/hub/$gameId', {
  GET: implement(getGameHubApi, { auth: 'optional', rateLimit: 'read', query }, async ({ params, userId, isAdmin, query }) => {
    return (await getHub({ id: userId, isAdmin }, params.gameId, query.page ?? 1)) ?? Response.json({ error: 'Not found' }, { status: 404 });
  }),
});
