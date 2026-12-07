import { contractQuery } from '@/lib/route/route-query';
import type { MedProgramFilter } from './medschools.contract';
import { getMedSchoolReleaseTimesApi } from './release-times.contract';

/**
 * Favourite times of day for every release type (Interviews overview); public and user-independent. Kept out of
 * `medschools.queries.ts`, which the route loaders put on every page's critical path: only the lazy Interviews chunk
 * and the background tab prefetch read it. The cache lifetimes restate that file's school-scoped ones (fresh 5
 * minutes, kept 30, another school's answer never shown while loading) rather than import them, because an import
 * from the entry chunk would add exports to it.
 */
// Generic, as in medschools.queries.ts: a spread into an object literal here would infer a type that names TanStack
// Query's internal chunks, which the lib project's declaration emit cannot write (TS2883).
const schoolScoped = <O extends object>(options: O, slug: string) => ({
  ...options,
  gcTime: 30 * 60_000,
  placeholderData: <T>(previous: T | undefined, previousQuery?: { queryKey: readonly unknown[] }): T | undefined =>
    previousQuery?.queryKey[2] === slug ? previous : undefined,
});

export const releaseTimesQuery = (slug: string, q: { program: MedProgramFilter }) =>
  schoolScoped(
    contractQuery(
      ['medschools', 'release-times', slug, q],
      getMedSchoolReleaseTimesApi,
      { params: { slug }, query: q },
      { staleTime: 5 * 60_000 },
    ),
    slug,
  );
