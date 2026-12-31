import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { getBlogPageApi } from '@/lib/blog/blog-page.contract';
import { loadBlogPage } from '@/lib/blog/blog-page.server';

/** GET /api/blog/$slug/page — a live Log as its page draws it, for the Rust web server. 404 for anything else. */
export const route = apiRoute('/api/blog/$slug/page', {
  GET: implement(getBlogPageApi, { auth: 'none', rateLimit: 'read' }, async ({ params }) => {
    const page = await loadBlogPage(params.slug ?? '');
    if (!page) return Response.json({ error: 'Not found' }, { status: 404 });
    return page;
  }),
});
