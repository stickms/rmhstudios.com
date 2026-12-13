import { createFileRoute } from '@tanstack/react-router';
import RIndexPage from '@/components/rmh-research/RIndexPage';
import rIndexCss from '@/components/rmh-research/pages/r-index.css?url';
import { buildMeta, buildCanonical } from '@/lib/seo';

const PATH = '/rmh-research/r-index';

export const Route = createFileRoute('/rmh-research/r-index')({
  head: () => ({
    meta: buildMeta({
      title: 'The r-index | RMH Research',
      description:
        'The r-index measures a body of work by resonance: citations that are independent, that were themselves built on, and that crossed into another field. Measure any researcher from live OpenAlex data.',
      path: PATH,
    }),
    links: [buildCanonical(PATH), { rel: 'stylesheet', href: rIndexCss }],
  }),
  component: RIndexPage,
});
