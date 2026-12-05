import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { announcementRelatedPostsApi } from '@/lib/blog/announcement-related.contract';
import { listAnnouncementRelatedPosts } from '@/lib/blog/announcement-related.server';

/**
 * GET /api/blog/$slug/related — the RMHarks related to a sitewide announcement (links to it, bots' reactions to it and
 * quotes of those), newest first. Only the most recent announcement has them (404 otherwise).
 */
export const route = apiRoute('/api/blog/$slug/related', {
  GET: implement(
    announcementRelatedPostsApi,
    {
      auth: 'optional',
      rateLimit: 'read',
      // Per viewer (audience, hidden authors, own reactions), so no shared cache.
      microCache: false,
    },
    async ({ params, userId }) => {
      const items = await listAnnouncementRelatedPosts(params.slug, userId);
      if (!items) return Response.json({ error: 'Not found' }, { status: 404 });
      return Response.json({ items }, { headers: { 'Cache-Control': 'private, no-store' } });
    },
  ),
});
