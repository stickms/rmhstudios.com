import { createFileRoute } from '@tanstack/react-router';
import CareersPage from '@/components/rmhtech/pages/CareersPage';
import { buildCanonical, buildMeta } from '@/lib/seo';

const PATH = '/adaptive-intelligence/careers';
const TITLE = 'Careers — Adaptive Intelligence';
const DESC = 'Founding roles in simulation numerics, the Ledger, computational neuroscience and neuromorphic software.';

export const Route = createFileRoute('/adaptive-intelligence/careers')({
  head: () => ({
    meta: buildMeta({ title: TITLE, description: DESC, path: PATH, image: '/brand/adaptive-intelligence-og.png' }),
    links: [buildCanonical(PATH)],
  }),
  component: CareersPage,
});
