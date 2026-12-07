import { createFileRoute } from '@tanstack/react-router';
import HomePage from '@/components/rmhtech/pages/HomePage';
import { buildCanonical, buildMeta } from '@/lib/seo';

const PATH = '/adaptive-intelligence';
const TITLE = 'Adaptive Intelligence — the brain in silico';
const DESC =
  'A brain-simulation lab. Software that runs nervous systems on computers, and the Emulator that proposes, runs and validates the simulations, with every run recorded in a reproducibility Ledger.';

export const Route = createFileRoute('/adaptive-intelligence/')({
  head: () => ({
    meta: buildMeta({ title: TITLE, description: DESC, path: PATH, image: '/brand/adaptive-intelligence-og.png' }),
    links: [buildCanonical(PATH)],
  }),
  component: HomePage,
});
