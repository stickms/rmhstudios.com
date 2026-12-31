/** GET /api/builds/$id/issue-head: the build an issues page is about. A private one answers only its creator. */
import { refusalBody } from '@/lib/errors/codes';
import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { getIssuesBuildApi } from '@/lib/builds/page.contract';
import { readIssueBuild } from '@/lib/builds/issues.server';

export const route = apiRoute('/api/builds/$id/issue-head', {
  GET: implement(getIssuesBuildApi, { auth: 'optional', rateLimit: 'read' }, async ({ params, userId }) => {
    const build = await readIssueBuild(params.id, userId);
    if (!build) return Response.json({ ...refusalBody('BUILD_NOT_FOUND') }, { status: 404 });
    return { id: build.id, slug: build.slug, title: build.title, visibility: build.visibility };
  }),
});
