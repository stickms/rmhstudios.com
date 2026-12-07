import { createFileRoute } from '@tanstack/react-router';
import NeuromorphicPage from '@/components/rmhtech/pages/NeuromorphicPage';
import { buildCanonical, buildMeta } from '@/lib/seo';
import { preloadFont } from '@/lib/fonts/self-hosted';
import fontsCss from '@/app/fonts/ai-neuromorphic.css?url';
import font0 from '@/app/fonts/vendor/@fontsource/krona-one/files/krona-one-latin-400-normal.woff2?url';

const PATH = '/adaptive-intelligence/neuromorphic';
const TITLE = 'Neuromorphic hardware — Adaptive Intelligence';
const DESC =
  'SpiNNaker, TrueNorth and Loihi: what chips built for spiking networks change about a simulation, and what to measure when porting one.';

export const Route = createFileRoute('/adaptive-intelligence/neuromorphic')({
  head: () => ({
    meta: buildMeta({ title: TITLE, description: DESC, path: PATH, image: '/brand/adaptive-intelligence-og.png' }),
    links: [buildCanonical(PATH), { rel: 'stylesheet', href: fontsCss }, preloadFont(font0)],
  }),
  component: NeuromorphicPage,
});
