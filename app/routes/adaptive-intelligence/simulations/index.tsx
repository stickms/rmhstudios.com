import { createFileRoute } from '@tanstack/react-router';
import SimulationsPage from '@/components/rmhtech/pages/SimulationsPage';
import { buildCanonical, buildMeta } from '@/lib/seo';
import { preloadFont } from '@/lib/fonts/self-hosted';
import fontsCss from '@/app/fonts/ai-simulations.css?url';
import goudyLatin from '@/app/fonts/vendor/@fontsource/sorts-mill-goudy/files/sorts-mill-goudy-latin-400-normal.woff2?url';
import goudyItalic from '@/app/fonts/vendor/@fontsource/sorts-mill-goudy/files/sorts-mill-goudy-latin-400-italic.woff2?url';

const PATH = '/adaptive-intelligence/simulations';
const TITLE = 'Simulations — Adaptive Intelligence';
const DESC =
  'Five simulation studies on published models: a Brunel network, a cortical microcircuit, a C. elegans connectome, a time-step study and a neuromorphic port.';

export const Route = createFileRoute('/adaptive-intelligence/simulations/')({
  head: () => ({
    meta: buildMeta({ title: TITLE, description: DESC, path: PATH, image: '/brand/adaptive-intelligence-og.png' }),
    links: [buildCanonical(PATH), { rel: 'stylesheet', href: fontsCss }, preloadFont(goudyLatin), preloadFont(goudyItalic)],
  }),
  component: SimulationsPage,
});
