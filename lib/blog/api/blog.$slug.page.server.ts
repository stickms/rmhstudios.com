import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { getBlogPageApi } from '@/lib/blog/blog-page.contract';
import { loadBlogPage } from '@/lib/blog/blog-page.server';

/**
 * GET /api/blog/$slug/page — a Log as its page draws it, for the Rust web server. A draft or scheduled Log is an admin's
 * alone and is stored by no cache; anything else that is not live is a 404.
 */
export const route = apiRoute('/api/blog/$slug/page', {
  GET: implement(
    getBlogPageApi,
    { auth: 'optional', rateLimit: 'read', microCache: false },
    async ({ params, isAdmin }) => {
      const page = await loadBlogPage(params.slug ?? '', isAdmin);
      if (!page) return Response.json({ error: 'Not found' }, { status: 404 });
      if (page.status === 'published') return page;
      return Response.json(page, { headers: { 'Cache-Control': 'private, no-store' } });
    },
  ),
});
