import { implement } from '@/lib/api/implement.server';
import { apiRoute } from '@/lib/api/route.server';
import { libraryFrontApi } from '@/lib/library/front.contract';
import { loadLibraryFront } from '@/lib/library/front.server';

/** GET /api/library/front — the library's shelves, with the caller's own reading and playlists if signed in. */
export const route = apiRoute('/api/library/front', {
  GET: implement(libraryFrontApi, { auth: 'optional', rateLimit: 'read' }, ({ session }) =>
    loadLibraryFront(
      session ? { id: session.user.id, isAdmin: Boolean((session.user as { isAdmin?: boolean }).isAdmin) } : null,
    ),
  ),
});
