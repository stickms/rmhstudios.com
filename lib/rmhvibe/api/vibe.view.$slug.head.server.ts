import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { renderHead } from '@/lib/islands/head';
import { prepaintHeadScripts } from '@/lib/prepaint/config';
import { vibeHead } from '@/lib/rmhvibe/vibe-head';
import { vibeViewHeadApi } from '@/lib/rmhvibe/vibe-page.contract';
import { getVibeView } from '@/lib/rmhvibe/vibe-view.server';
import { ROOT_LINKS, ROOT_META } from '@/lib/root-head';
import { jsonLdScript, organizationSchema, websiteSchema } from '@/lib/schema';

/** GET /api/vibe/view/:slug/head — the head React's `/v/:slug` has, as tags: nothing the page itself does not say. */
export const route = apiRoute('/api/vibe/view/$slug/head', {
  GET: implement(vibeViewHeadApi, { auth: 'none', rateLimit: 'read', microCache: false }, async ({ params }) => {
    const view = await getVibeView(params.slug, null);
    if (!view) return Response.json({ error: 'Not found' }, { status: 404 });
    const root = {
      meta: ROOT_META,
      links: [...ROOT_LINKS],
      scripts: [...prepaintHeadScripts({}), jsonLdScript([organizationSchema(), websiteSchema()])],
    };
    return { state: 'live' as const, head: renderHead([root, vibeHead(params.slug, view)]) };
  }),
});
