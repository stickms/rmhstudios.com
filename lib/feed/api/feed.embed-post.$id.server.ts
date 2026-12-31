import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { getEmbedPostApi } from '@/lib/feed/embed-post.contract';
import { getEmbedPost } from '@/lib/feed/embed-post.server';

/**
 * GET /api/feed/embed-post/{id} — what the embed of a post shows: public, live, free posts only, else `{ post: null }`.
 * No viewer, as an embed has none. The same function `/embed/post/$id` calls.
 */
export const route = apiRoute('/api/feed/embed-post/$id', {
  GET: implement(
    getEmbedPostApi,
    {
      auth: 'none',
      rateLimit: { limit: 120, windowMs: 60_000, prefix: 'embed-post' },
    },
    async ({ params }) => Response.json({ post: await getEmbedPost(params.id) }),
  ),
});
