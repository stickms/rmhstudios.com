import { createFileRoute } from '@tanstack/react-router';
import MethodPage from '@/components/rmhtech/pages/MethodPage';
import { buildCanonical, buildMeta } from '@/lib/seo';

const PATH = '/adaptive-intelligence/method';
const TITLE = 'Method and validation — Adaptive Intelligence';
const DESC =
  'What it means for a simulation to match: bit-exact, spike-time and statistical agreement, the statistics we use and the failure modes we look for.';

export const Route = createFileRoute('/adaptive-intelligence/method')({
  head: () => ({
    meta: buildMeta({ title: TITLE, description: DESC, path: PATH, image: '/brand/adaptive-intelligence-og.png' }),
    links: [buildCanonical(PATH)],
  }),
  component: MethodPage,
});
