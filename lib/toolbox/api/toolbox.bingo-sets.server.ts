/**
 * GET  /api/toolbox/bingo-sets  the member's saved bingo sets
 * POST /api/toolbox/bingo-sets  save a new one
 */
import { apiError } from '@/lib/api/handler.server';
import { implement } from '@/lib/api/implement.server';
import { apiRoute } from '@/lib/api/route.server';
import { bingoSetsApi, createBingoSetApi } from '@/lib/toolbox/bingo-sets.contract';
import { bingoSetBody, createBingoSet, listBingoSets } from '@/lib/toolbox/bingo-sets.server';

export const route = apiRoute('/api/toolbox/bingo-sets', {
  GET: implement(bingoSetsApi, { rateLimit: 'read', microCache: false }, async ({ userId }) =>
    Response.json({ sets: await listBingoSets(userId) }, { headers: { 'Cache-Control': 'private, no-store' } }),
  ),
  POST: implement(createBingoSetApi, { rateLimit: 'write', body: bingoSetBody }, async ({ userId, body }) => {
    const id = await createBingoSet(userId, body);
    return id ? { id } : apiError('This account holds as many bingo sets as it can', 409);
  }),
});
