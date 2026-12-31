/** GET /api/builds/$id/page: what /builds/$slug is drawn from (`$id` is the slug or the id). */
import { refusalBody } from '@/lib/errors/codes';
import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { getBuildPageApi } from '@/lib/builds/page.contract';
import { loadBuildPage } from '@/lib/builds/page.server';

export const route = apiRoute('/api/builds/$id/page', {
  GET: implement(getBuildPageApi, { auth: 'optional', rateLimit: 'read' }, async ({ params, userId, isAdmin }) => {
    const page = await loadBuildPage(params.id, userId, isAdmin);
    return page ?? Response.json({ ...refusalBody('BUILD_NOT_FOUND') }, { status: 404 });
  }),
});
