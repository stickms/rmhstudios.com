/**
 * GET    /api/toolbox/bingo-sets/$id  open a set (`?since=<tag>` answers null while it is unchanged)
 * PUT    /api/toolbox/bingo-sets/$id  save it, as its owner or an editor
 * PATCH  /api/toolbox/bingo-sets/$id  who can open it, for its owner
 * DELETE /api/toolbox/bingo-sets/$id  delete it, for its owner
 */
import { z } from 'zod';
import { apiError, notFound } from '@/lib/api/handler.server';
import { implement } from '@/lib/api/implement.server';
import { apiRoute } from '@/lib/api/route.server';
import {
  bingoSetApi,
  deleteBingoSetApi,
  setBingoVisibilityApi,
  updateBingoSetApi,
} from '@/lib/toolbox/bingo-sets.contract';
import {
  deleteBingoSet,
  readBingoSet,
  saveSetBody,
  setBingoVisibility,
  updateBingoSet,
  visibilityBody,
} from '@/lib/toolbox/bingo-sets.server';

/** An open page saves as its reader types, a second or more apart. */
const SAVES = { limit: 90, windowMs: 60_000, prefix: 'bingo-set-save' };

export const route = apiRoute('/api/toolbox/bingo-sets/$id', {
  GET: implement(
    bingoSetApi,
    {
      auth: 'optional',
      rateLimit: 'read',
      microCache: false,
      query: z.object({ since: z.string().max(40).optional() }),
    },
    async ({ params, userId, query }) => {
      const set = await readBingoSet(params.id, userId, query.since);
      if (!set) return notFound();
      return Response.json(
        { set: set === 'unchanged' ? null : set },
        { headers: { 'Cache-Control': 'private, no-store' } },
      );
    },
  ),
  PUT: implement(updateBingoSetApi, { rateLimit: SAVES, body: saveSetBody }, async ({ params, userId, body }) => {
    const version = await updateBingoSet(params.id, userId, body.setup, body.base);
    if (version === null) return notFound();
    return version === 'stale' ? apiError('This set has changed since', 409) : { version };
  }),
  PATCH: implement(
    setBingoVisibilityApi,
    { rateLimit: 'write', body: visibilityBody },
    async ({ params, userId, body }) => {
      const version = await setBingoVisibility(params.id, userId, body.visibility);
      return version ? { version } : notFound();
    },
  ),
  DELETE: implement(deleteBingoSetApi, { rateLimit: 'write' }, async ({ params, userId }) => {
    await deleteBingoSet(params.id, userId);
    return { ok: true as const };
  }),
});
