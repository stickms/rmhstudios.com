import { createFileRoute } from '@tanstack/react-router';
import FlyPage from '@/components/rmhtech/pages/FlyPage';
import { buildCanonical, buildMeta } from '@/lib/seo';

const PATH = '/adaptive-intelligence/fly';
const TITLE = 'Fly brain — Adaptive Intelligence';
const DESC =
  'The FlyWire connectome of an adult fruit fly, run as a spiking network in your browser and driving a fly in an arena.';

export const Route = createFileRoute('/adaptive-intelligence/fly')({
  head: () => ({
    meta: buildMeta({ title: TITLE, description: DESC, path: PATH, image: '/brand/adaptive-intelligence-og.png' }),
    links: [buildCanonical(PATH)],
  }),
  component: FlyPage,
});
