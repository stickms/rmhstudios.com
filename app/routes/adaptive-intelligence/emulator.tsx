import { createFileRoute } from '@tanstack/react-router';
import EmulatorPage from '@/components/rmhtech/pages/EmulatorPage';
import { buildCanonical, buildMeta } from '@/lib/seo';

const PATH = '/adaptive-intelligence/emulator';
const TITLE = 'The Emulator — Adaptive Intelligence';
const DESC =
  'A simulation co-scientist: it proposes models, picks integrators and time steps, sizes the compute, runs and validates a simulation and logs it. One run, end to end.';

export const Route = createFileRoute('/adaptive-intelligence/emulator')({
  head: () => ({
    meta: buildMeta({ title: TITLE, description: DESC, path: PATH, image: '/brand/adaptive-intelligence-og.png' }),
    links: [buildCanonical(PATH)],
  }),
  component: EmulatorPage,
});
