import { createFileRoute } from '@tanstack/react-router';
import EthicsPage from '@/components/rmhtech/pages/EthicsPage';
import { buildCanonical, buildMeta } from '@/lib/seo';

const PATH = '/adaptive-intelligence/ethics';
const TITLE = 'Ethics — Adaptive Intelligence';
const DESC =
  'Claims discipline for brain simulation, and the open questions about the moral status of simulated minds.';

export const Route = createFileRoute('/adaptive-intelligence/ethics')({
  head: () => ({
    meta: buildMeta({ title: TITLE, description: DESC, path: PATH, image: '/brand/adaptive-intelligence-og.png' }),
    links: [buildCanonical(PATH)],
  }),
  component: EthicsPage,
});
