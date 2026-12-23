/**
 * GET    /api/toolbox/bingo-sets/$id  open a set: a public one, or the member's own
 * PUT    /api/toolbox/bingo-sets/$id  save over the member's own
 * DELETE /api/toolbox/bingo-sets/$id  delete the member's own
 *
 * A private set answers everyone but its owner as a missing one does.
 */
import { notFound } from '@/lib/api/handler.server';
import { implement } from '@/lib/api/implement.server';
import { apiRoute } from '@/lib/api/route.server';
import { bingoSetApi, deleteBingoSetApi, updateBingoSetApi } from '@/lib/toolbox/bingo-sets.contract';
import { bingoSetBody, deleteBingoSet, readBingoSet, updateBingoSet } from '@/lib/toolbox/bingo-sets.server';

export const route = apiRoute('/api/toolbox/bingo-sets/$id', {
  GET: implement(
    bingoSetApi,
    { auth: 'optional', rateLimit: 'read', microCache: false },
    async ({ params, userId }) => {
      const set = await readBingoSet(params.id, userId);
      if (!set) return notFound();
      return Response.json(set, { headers: { 'Cache-Control': 'private, no-store' } });
    },
  ),
  PUT: implement(updateBingoSetApi, { rateLimit: 'write', body: bingoSetBody }, async ({ params, userId, body }) =>
    (await updateBingoSet(params.id, userId, body)) ? { ok: true as const } : notFound(),
  ),
  DELETE: implement(deleteBingoSetApi, { rateLimit: 'write' }, async ({ params, userId }) => {
    await deleteBingoSet(params.id, userId);
    return { ok: true as const };
  }),
});
