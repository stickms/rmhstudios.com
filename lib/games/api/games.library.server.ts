import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { getLibraryPageApi } from '@/lib/games/library-page.contract';
import { libraryPage } from '@/lib/games/library-page.server';

/** GET /api/games/library — the caller's own shelves and friends, for the library page; null when signed out. */
export const route = apiRoute('/api/games/library', {
  GET: implement(getLibraryPageApi, { auth: 'optional', rateLimit: 'read' }, async ({ userId }) => {
    const member = userId ? await libraryPage(userId) : null;
    return Response.json({ member }, { headers: { 'Cache-Control': 'private, no-store' } });
  }),
});
