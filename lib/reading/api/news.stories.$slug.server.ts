import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { CACHE_POLICY } from '@/lib/api/cache-policies';
import { ogCardPath } from '@/lib/seo';
import { getStoryPageApi } from '@/lib/reading/stories.contract';
import { getStoryPage } from '@/lib/reading/stories.server';

/** GET /api/news/stories/:slug — one story's timeline, for the Rust web server. The same for every reader. */
export const route = apiRoute('/api/news/stories/$slug', {
  GET: implement(
    getStoryPageApi,
    { auth: 'none', rateLimit: 'read', cache: CACHE_POLICY.liveList },
    async ({ params }) => {
      const story = await getStoryPage(params.slug ?? '');
      if (!story) return Response.json({ error: 'Not found' }, { status: 404 });
      return { ...story, card: ogCardPath('story', params.slug ?? '') };
    },
  ),
});
