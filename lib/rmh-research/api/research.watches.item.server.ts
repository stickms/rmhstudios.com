import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { refusalBody } from '@/lib/errors/codes';
import { libraryJson, libraryRefusal } from '@/lib/rmh-research/library/library.server';
import { watchRemoveApi, watchUpdateApi } from '@/lib/rmh-research/watches.contract';
import { watchItemQuery, watchUpdateBody } from '@/lib/rmh-research/watch/schemas';
import { removeWatch, setWatchEmail } from '@/lib/rmh-research/watch/watches.server';

/**
 * /api/research/watches/item: one of the signed-in member's watches. PATCH turns its weekly email on or off, DELETE
 * stops watching. Every query names the watch by (member, id), which is the ownership check.
 */
export const route = apiRoute('/api/research/watches/item', {
  PATCH: implement(watchUpdateApi, { rateLimit: 'write', body: watchUpdateBody }, async ({ userId, body }) => {
    const watch = await setWatchEmail(userId, body.id, body.email);
    if (!watch) return libraryRefusal(refusalBody('NOT_FOUND'), 404);
    return libraryJson(watchUpdateApi, { watch });
  }),
  DELETE: implement(watchRemoveApi, { rateLimit: 'write', query: watchItemQuery }, async ({ userId, query }) =>
    libraryJson(watchRemoveApi, { removed: await removeWatch(userId, query.id) }),
  ),
});
