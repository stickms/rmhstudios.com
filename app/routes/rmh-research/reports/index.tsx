import { createFileRoute } from '@tanstack/react-router';
import { lazyPlace } from '@/components/rmh-research/places/lazy-place';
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
  component: lazyPlace(() => import('@/components/rmh-research/places/ReportsPlace')),
});
