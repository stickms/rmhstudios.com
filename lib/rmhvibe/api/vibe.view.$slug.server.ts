import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { vibeViewApi } from '@/lib/rmhvibe/vibe-page.contract';
import { getVibeView } from '@/lib/rmhvibe/vibe-view.server';

/** GET /api/vibe/view/:slug — what React's `/v/:slug` loader answers, for the page Rust draws. */
export const route = apiRoute('/api/vibe/view/$slug', {
  GET: implement(
    vibeViewApi,
    { auth: 'optional', rateLimit: 'read', microCache: false },
    async ({ params, userId, isAdmin }) => {
      const view = await getVibeView(params.slug, userId);
      if (!view) return Response.json({ error: 'Not found' }, { status: 404 });
      return { ...view, isAdmin };
    },
  ),
});
