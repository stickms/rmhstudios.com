import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { getMedCohortApi } from '@features/medschools/medschools.contract';
import { getCohort } from './cohort.server';
import { cohortQuery } from './read-schemas';

/**
 * GET /api/medschools/me/cohort: the Admit members nearest the caller who interviewed at a school, as aggregates over a
 * fixed group. Personal (it reads the caller's own tracker and stats), so it declares no `cache` (never stored anywhere)
 * and takes the viewer from the session only: there is no id parameter. Write-tier rate limit, because a probe is a write
 * in spirit: many tracker variations, one group each.
 */
export const route = apiRoute('/api/medschools/me/cohort', {
  GET: implement(getMedCohortApi, { rateLimit: 'write', query: cohortQuery }, async ({ session, query }) => {
    const res = await getCohort(session.user.id, query.school, query);
    return res ?? Response.json({ error: 'Not found' }, { status: 404 });
  }),
});
