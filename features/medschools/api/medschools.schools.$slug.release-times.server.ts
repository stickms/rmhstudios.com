import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { getMedSchoolReleaseTimesApi } from '@features/medschools/release-times.contract';
import { releaseTimesQuery } from './read-schemas';
import { getReleaseTimes } from './read.server';

/**
 * GET /api/medschools/schools/$slug/release-times: anonymous; each release type's favourite times of day (windows,
 * counts and shares, never one report's time), so the body never depends on the viewer and a shared cache may keep it.
 */
export const route = apiRoute('/api/medschools/schools/$slug/release-times', {
  GET: implement(
    getMedSchoolReleaseTimesApi,
    {
      auth: 'none',
      rateLimit: 'read',
      query: releaseTimesQuery,
      cache: { visibility: 'public', maxAge: 60, sMaxAge: 300, staleWhileRevalidate: 600 },
    },
    async ({ params, query }) => {
      const res = await getReleaseTimes(params.slug ?? '', query);
      return res ?? Response.json({ error: 'Not found' }, { status: 404 });
    },
  ),
});
