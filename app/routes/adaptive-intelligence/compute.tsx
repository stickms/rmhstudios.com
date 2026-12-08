import { createFileRoute } from '@tanstack/react-router';
import ComputePage from '@/components/rmhtech/pages/ComputePage';
import { buildCanonical, buildMeta } from '@/lib/seo';

const PATH = '/adaptive-intelligence/compute';
const TITLE = 'Compute-budget calculator — Adaptive Intelligence';
const DESC =
  'Neurons, synapses, firing rate and time step in; memory, synaptic events, FLOP and spike communication out. The formula is shown and every constant is editable.';

export const Route = createFileRoute('/adaptive-intelligence/compute')({
  head: () => ({
    meta: buildMeta({ title: TITLE, description: DESC, path: PATH, image: '/brand/adaptive-intelligence-og.png' }),
    links: [buildCanonical(PATH)],
  }),
  component: ComputePage,
});
