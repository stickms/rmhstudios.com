import { createFileRoute } from '@tanstack/react-router';
import LabPage from '@/components/rmhtech/pages/LabPage';
import { buildCanonical, buildMeta } from '@/lib/seo';

const PATH = '/adaptive-intelligence/lab';
const TITLE = 'Brain lab — Adaptive Intelligence';
const DESC =
  'Compose a brain from spiking populations, add noise, and watch nervous systems evolve under selection, in your browser.';

export const Route = createFileRoute('/adaptive-intelligence/lab')({
  head: () => ({
    meta: buildMeta({ title: TITLE, description: DESC, path: PATH, image: '/brand/adaptive-intelligence-og.png' }),
    links: [buildCanonical(PATH)],
  }),
  component: LabPage,
});
