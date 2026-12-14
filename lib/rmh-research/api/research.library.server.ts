import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { refusalBody } from '@/lib/errors/codes';
import { LIBRARY_LIMITS, libraryListApi, librarySaveApi } from '@/lib/rmh-research/library.contract';
import {
  isSourceFailure,
  libraryJson,
  libraryRefusal,
  listLibrary,
  SOURCES_DOWN,
  saveWork,
} from '@/lib/rmh-research/library/library.server';
import { isSavedWorkId } from '@/lib/rmh-research/library/model';
import { libraryListQuery, librarySaveBody } from '@/lib/rmh-research/library/schemas';
import { fullWork } from '@/lib/rmh-research/scholar/service.server';
import type { Work } from '@/lib/rmh-research/scholar/types';

/**
 * /api/research/library, for the signed-in member only. GET lists their saved papers, filtered, sorted and paged.
 * POST saves a paper: the server reads it from the sources itself and keeps a snapshot, so no metadata the client
 * sends is ever stored. Both answer `private, no-store`, because the body is one member's own list.
 */
export const route = apiRoute('/api/research/library', {
  GET: implement(libraryListApi, { rateLimit: 'read', query: libraryListQuery }, async ({ userId, query }) => {
    const res = await listLibrary(userId, query);
    if (!res.ok) return libraryRefusal({ ...refusalBody('INVALID_INPUT'), field: 'cursor' }, 400);
    return libraryJson(libraryListApi, res.page);
  }),
  POST: implement(librarySaveApi, { rateLimit: 'write', body: librarySaveBody }, async ({ userId, body }) => {
    let work: Work | null;
    try {
      work = await fullWork(body.id);
    } catch (err) {
      if (!isSourceFailure(err)) throw err;
      return libraryRefusal(SOURCES_DOWN, 502);
    }
    // A paper the item routes could not address is not saved: it could never be read back or removed.
    if (!work || !isSavedWorkId(work.id)) return libraryRefusal(refusalBody('NOT_FOUND'), 404);
    const res = await saveWork(userId, work);
    if (!res.ok) {
      return libraryRefusal(
        refusalBody('QUOTA_EXCEEDED', { scope: 'research-library', limit: LIBRARY_LIMITS.papers }),
        413,
      );
    }
    return libraryJson(librarySaveApi, { item: res.item });
  }),
});
