import { apiRoute } from '@/lib/api/route.server';
import { defineHandler } from '@/lib/api/handler.server';
import { listPublishedNotes } from '@/lib/developer/release-notes.server';

/** GET /api/release-notes — published changelog entries (public). */
export const route = apiRoute('/api/release-notes', {
  GET: defineHandler(
    {
      auth: 'none',
      rateLimit: 'read',
      // Opt out of the 30 s micro-cache: the admin editor and the deploy's patch notes write these, and the writes
      // drop the home-updates tag, which the micro-cache does not hear.
      microCache: false,
      cache: { visibility: 'public', maxAge: 60, sMaxAge: 300, staleWhileRevalidate: 600 },
    },
    async () => Response.json({ notes: await listPublishedNotes() }),
  ),
});
