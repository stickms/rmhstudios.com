/** GET /api/feed/post-head/$id: what the post page's head says. The words obey the post's audience, not the caller's. */
import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { loadPostHead } from '@/lib/feed/post-head.server';
import { getPostHeadApi } from '@/lib/feed/post-head.contract';
import { ogCardPath } from '@/lib/seo';

export const route = apiRoute('/api/feed/post-head/$id', {
  GET: implement(getPostHeadApi, { auth: 'none' }, async ({ params }) => {
    const found = await loadPostHead(params.id);
    if (!found) return { head: null };
    const { title, description, imageAlt, publishedTime, handle, embeddable, indexable } = found;
    const image = ogCardPath('post', params.id);
    return { head: { title, description, imageAlt, image, publishedTime, handle, embeddable, indexable } };
  }),
});
