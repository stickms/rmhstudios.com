import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { exploreMapApi } from '@/lib/discovery/explore.contract';
import { loadExploreIndex, loadExploreShelves } from '@/lib/explore-index.server';

/**
 * GET /api/explore/map — Explore's index for the `~` modal over any page (docs/explore-modal.md).
 * Per viewer (hidden authors and muted words leave the people and posts in it), so private, and `Vary: Cookie` from the
 * wrapper's private policy: a copy fetched signed out is never replayed after sign-in. A minute in the browser covers a
 * reader opening and closing the modal a few times; the client keeps its own copy for as long.
 */
export const route = apiRoute('/api/explore/map', {
  GET: implement(
    exploreMapApi,
    { auth: 'optional', rateLimit: 'read', cache: { visibility: 'private', maxAge: 60 } },
    async ({ userId }) => {
      const [index, sidebar] = await Promise.all([loadExploreIndex(userId), loadExploreShelves()]);
      return { index, sidebar };
    },
  ),
});
