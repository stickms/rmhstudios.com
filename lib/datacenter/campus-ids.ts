/**
 * The six campus slugs: the allow-list for `/rmh-datacenter/facilities/$campus` and the list the sitemap reads.
 *
 * Kept apart from `campuses.ts` on purpose. A route's `beforeLoad` and `head()` sit in the entry bundle every page of
 * the site loads (`app/routeTree.gen.ts` imports every route module statically, and only route COMPONENTS are split
 * out), so what the campus route touches here is the slugs and one English name each, not the estate's figures and
 * hall geometry. The page itself reads `campuses.ts` and is translated.
 */
export const CAMPUS_IDS = ['ash-01', 'dub-02', 'sin-01', 'fra-03', 'pdx-01', 'gru-01'] as const;

export type CampusId = (typeof CAMPUS_IDS)[number];

export function isCampusId(value: string): value is CampusId {
  return (CAMPUS_IDS as readonly string[]).includes(value);
}

/** English campus names for the campus route's `<title>`; the page renders the translated names. */
export const CAMPUS_TITLES: Record<CampusId, string> = {
  'ash-01': 'Ashburn, Virginia',
  'dub-02': 'Dublin, Ireland',
  'sin-01': 'Singapore',
  'fra-03': 'Frankfurt, Germany',
  'pdx-01': 'Hillsboro, Oregon',
  'gru-01': 'São Paulo, Brazil',
};
