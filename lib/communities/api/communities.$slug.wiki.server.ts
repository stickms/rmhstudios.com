import { z } from 'zod';
import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { wikiViewApi } from '@/lib/communities/wiki-view.contract';
import { getWikiIndex, getWikiPageView, wikiColor } from '@/lib/communities/wiki-view.server';

/** GET /api/communities/$slug/wiki[?page=] — what the wiki's list, or one of its pages, is drawn from. */
export const route = apiRoute('/api/communities/$slug/wiki', {
  GET: implement(
    wikiViewApi,
    { auth: 'optional', rateLimit: 'read', query: z.object({ page: z.string().trim().max(60).optional() }) },
    async ({ params, query, userId, isAdmin }) => {
      const view = query.page
        ? await getWikiPageView(params.slug, query.page, userId, isAdmin)
        : await getWikiIndex(params.slug, userId, isAdmin);
      if (!view) return Response.json({ error: 'Not found' }, { status: 404 });
      return { ...view, color: await wikiColor(view.community.id) };
    },
  ),
});
