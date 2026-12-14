import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { libraryNoticesApi } from '@/lib/rmh-research/library-notices.contract';
import { libraryJson } from '@/lib/rmh-research/library/library.server';
import { noticesForMany } from '@/lib/rmh-research/library/notices.server';

/**
 * GET /api/research/library/notices: the notices Crossref holds on the signed-in member's saved papers. Asked by the
 * library page once its list has drawn. At most 8 Crossref calls cold (4 batches of 50 for a library of 200), none
 * warm, never an OpenAlex credit. `private, no-store`: the list is the member's own. A Crossref failure is reported in
 * the body (`partial` or `down`), never as an empty "no notices".
 */
export const route = apiRoute('/api/research/library/notices', {
  GET: implement(
    libraryNoticesApi,
    { rateLimit: { limit: 6, windowMs: 60_000, prefix: 'rr-lib-notices', scope: 'user' } },
    async ({ userId }) => libraryJson(libraryNoticesApi, await noticesForMany(userId)),
  ),
});
