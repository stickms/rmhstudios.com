import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { vibeVersionApi } from '@/lib/rmhvibe/vibe-page.contract';
import { getVibeVersion } from '@/lib/rmhvibe/vibe.server';

/** GET /api/vibe/view/:slug/versions/:versionId — scoped to its page's slug; none of a removed page. */
export const route = apiRoute('/api/vibe/view/$slug/versions/$versionId', {
  GET: implement(vibeVersionApi, { auth: 'none', rateLimit: 'read', microCache: false }, async ({ params }) => {
    const version = await getVibeVersion(params.slug, params.versionId);
    return version ?? Response.json({ error: 'Not found' }, { status: 404 });
  }),
});
