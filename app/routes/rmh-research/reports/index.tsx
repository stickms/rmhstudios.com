import { createFileRoute, lazyRouteComponent } from '@tanstack/react-router';
import { buildMeta, buildCanonical } from '@/lib/seo';

const PATH = '/rmh-research/reports';

// The reports as a place on the silo wall (places/ReportsPlace.tsx). Loaded on demand, so it adds nothing to the
// router's client entry.
export const Route = createFileRoute('/rmh-research/reports/')({
  head: () => ({
    meta: buildMeta({
      title: 'Reports | RMH Research',
      description: 'The reports written at RMH Research, with the sources and credits they stand on.',
      path: PATH,
    }),
    links: [buildCanonical(PATH)],
  }),
  component: lazyRouteComponent(() => import('@/components/rmh-research/places/ReportsPlace')),
});
