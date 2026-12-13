import { createFileRoute } from '@tanstack/react-router';
import { OptimizationPage } from '@/components/optimization/OptimizationPage';
import optimizationCss from '@/components/rmh-research/pages/optimization.css?url';
import { buildMeta, buildCanonical } from '@/lib/seo';
import legacyCss from '@/components/rmh-research/legacy.css?url';

/**
 * /rmh-research/reports/optimization — "Speed & Optimization", an RMH Research
 * report (it was the standalone /optimization page, which now redirects here).
 * It sits inside the RMH Research layout like every other leaf; the archive
 * lists it as a report and links here (`lib/rmh-research/data/reports.ts`).
 */
const PATH = '/rmh-research/reports/optimization';

export const Route = createFileRoute('/rmh-research/reports/optimization')({
  head: () => ({
    meta: buildMeta({
      title: 'Speed & Optimization — RMH Research',
      description:
        'How RMH Studios stays fast — from a server-seeded first paint, intent prefetching, and optimistic writes at runtime to a parallel, cache-warm build and deploy pipeline. With the measured before/after numbers.',
      path: PATH,
    }),
    links: [buildCanonical(PATH), { rel: 'stylesheet', href: legacyCss }, { rel: 'stylesheet', href: optimizationCss }],
  }),
  component: OptimizationPage,
});
