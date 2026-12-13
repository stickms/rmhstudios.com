import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { refusalBody } from '@/lib/errors/codes';
import { libraryItemApi, libraryRemoveApi, libraryUpdateApi } from '@/lib/rmh-research/library.contract';
import {
  getSaved,
  libraryJson,
  libraryRefusal,
  removeSaved,
  updateSaved,
} from '@/lib/rmh-research/library/library.server';
import { libraryItemQuery, libraryUpdateBody } from '@/lib/rmh-research/library/schemas';

/**
 * /api/research/library/item: one paper in the signed-in member's library, by its saved address. GET says whether it
 * is saved and in what state, PATCH changes its tags, note, status or last page, DELETE removes it. Every query names
 * the paper by (member, address), which is the ownership check. All answer `private, no-store`.
 */
export const route = apiRoute('/api/research/library/item', {
  GET: implement(libraryItemApi, { rateLimit: 'read', query: libraryItemQuery }, async ({ userId, query }) =>
    libraryJson(libraryItemApi, { item: await getSaved(userId, query.id) }),
  ),
  PATCH: implement(libraryUpdateApi, { rateLimit: 'write', body: libraryUpdateBody }, async ({ userId, body }) => {
    const { id, ...patch } = body;
    const item = await updateSaved(userId, id, patch);
    if (!item) return libraryRefusal(refusalBody('NOT_FOUND'), 404);
    return libraryJson(libraryUpdateApi, { item });
  }),
  DELETE: implement(libraryRemoveApi, { rateLimit: 'write', query: libraryItemQuery }, async ({ userId, query }) =>
    libraryJson(libraryRemoveApi, { removed: await removeSaved(userId, query.id) }),
  ),
});
