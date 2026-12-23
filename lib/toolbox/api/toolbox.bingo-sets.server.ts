/**
 * GET  /api/toolbox/bingo-sets  the member's bingo sets, and those shared with them
 * POST /api/toolbox/bingo-sets  a new one, private
 */
import { apiError } from '@/lib/api/handler.server';
import { implement } from '@/lib/api/implement.server';
import { apiRoute } from '@/lib/api/route.server';
import { bingoSetsApi, createBingoSetApi } from '@/lib/toolbox/bingo-sets.contract';
import { createBingoSet, listBingoSets, newSetBody } from '@/lib/toolbox/bingo-sets.server';

export const route = apiRoute('/api/toolbox/bingo-sets', {
  GET: implement(bingoSetsApi, { rateLimit: 'read', microCache: false }, async ({ userId }) =>
    Response.json({ sets: await listBingoSets(userId) }, { headers: { 'Cache-Control': 'private, no-store' } }),
  ),
  POST: implement(createBingoSetApi, { rateLimit: 'write', body: newSetBody }, async ({ userId, body }) => {
    const id = await createBingoSet(userId, body.setup);
    return id ? { id } : apiError('This account holds as many bingo sets as it can', 409);
  }),
});
