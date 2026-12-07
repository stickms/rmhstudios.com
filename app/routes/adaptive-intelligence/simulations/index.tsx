import { createFileRoute } from '@tanstack/react-router';
import SimulationsPage from '@/components/rmhtech/pages/SimulationsPage';
import { buildCanonical, buildMeta } from '@/lib/seo';

const PATH = '/adaptive-intelligence/simulations';
const TITLE = 'Simulations — Adaptive Intelligence';
const DESC =
  'Five simulation studies on published models: a Brunel network, a cortical microcircuit, a C. elegans connectome, a time-step study and a neuromorphic port.';

export const Route = createFileRoute('/adaptive-intelligence/simulations/')({
  head: () => ({
    meta: buildMeta({ title: TITLE, description: DESC, path: PATH, image: '/brand/adaptive-intelligence-og.png' }),
    links: [buildCanonical(PATH)],
  }),
  component: SimulationsPage,
});
