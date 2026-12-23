/**
 * GET    /api/toolbox/bingo-sets/$id/people  who the set is shared with, for its owner and its editors
 * POST   /api/toolbox/bingo-sets/$id/people  invite someone, or change what they may do, for its owner
 * DELETE /api/toolbox/bingo-sets/$id/people  take someone off: the owner anyone, everyone else themselves
 */
import { apiError, forbidden, notFound } from '@/lib/api/handler.server';
import { implement } from '@/lib/api/implement.server';
import { apiRoute } from '@/lib/api/route.server';
import { bingoPeopleApi, inviteToBingoSetApi, leaveBingoSetApi } from '@/lib/toolbox/bingo-sets.contract';
import {
  inviteBody,
  inviteToBingoSet,
  leaveBody,
  listBingoPeople,
  removeFromBingoSet,
} from '@/lib/toolbox/bingo-sets.server';

export const route = apiRoute('/api/toolbox/bingo-sets/$id/people', {
  GET: implement(bingoPeopleApi, { rateLimit: 'read', microCache: false }, async ({ params, userId }) => {
    const people = await listBingoPeople(params.id, userId);
    return people ? Response.json({ people }, { headers: { 'Cache-Control': 'private, no-store' } }) : notFound();
  }),
  POST: implement(inviteToBingoSetApi, { rateLimit: 'write', body: inviteBody }, async ({ params, userId, body }) => {
    const outcome = await inviteToBingoSet(params.id, userId, body.userId, body.editor);
    if (outcome === 'missing') return notFound();
    if (outcome === 'unavailable') return forbidden('This person cannot be invited');
    if (outcome === 'full') return apiError('This set is shared with as many people as it can be', 409);
    return { people: (await listBingoPeople(params.id, userId)) ?? [] };
  }),
  DELETE: implement(leaveBingoSetApi, { rateLimit: 'write', body: leaveBody }, async ({ params, userId, body }) => {
    await removeFromBingoSet(params.id, userId, body.userId);
    return { ok: true as const };
  }),
});
