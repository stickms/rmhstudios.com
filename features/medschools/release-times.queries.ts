import { contractQuery } from '@/lib/route/route-query';
import type { MedProgramFilter } from './medschools.contract';
import { SCHOOL_STALE, schoolScoped } from './medschools.queries';
import { getMedSchoolReleaseTimesApi } from './release-times.contract';

/**
 * Favourite times of day for every release type (Interviews overview); public and user-independent. Kept out of
 * `medschools.queries.ts`, which the route loaders put on every page's critical path: only the lazy Interviews chunk
 * and the background tab prefetch read it.
 */
export const releaseTimesQuery = (slug: string, q: { program: MedProgramFilter }) =>
  schoolScoped(
    contractQuery(
      ['medschools', 'release-times', slug, q],
      getMedSchoolReleaseTimesApi,
      { params: { slug }, query: q },
      { staleTime: SCHOOL_STALE },
    ),
    slug,
  );
