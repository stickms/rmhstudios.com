import { createFileRoute } from '@tanstack/react-router';
import ModelsPage from '@/components/rmhtech/pages/ModelsPage';
import { buildCanonical, buildMeta } from '@/lib/seo';
import { preloadFont } from '@/lib/fonts/self-hosted';
import fontsCss from '@/app/fonts/ai-models.css?url';
import tekoLatin from '@/app/fonts/vendor/@fontsource-variable/teko/files/teko-latin-wght-normal.woff2?url';

const PATH = '/adaptive-intelligence/models';
const TITLE = 'Models — Adaptive Intelligence';
const DESC =
  'Five neuron models, from leaky integrate-and-fire to multi-compartment cables and rate equations, each with its equations, assumptions and costs.';

export const Route = createFileRoute('/adaptive-intelligence/models/')({
  head: () => ({
    meta: buildMeta({ title: TITLE, description: DESC, path: PATH, image: '/brand/adaptive-intelligence-og.png' }),
    links: [buildCanonical(PATH), { rel: 'stylesheet', href: fontsCss }, preloadFont(tekoLatin)],
  }),
  component: ModelsPage,
});
