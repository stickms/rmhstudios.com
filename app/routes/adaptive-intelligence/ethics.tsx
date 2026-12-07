import { createFileRoute } from '@tanstack/react-router';
import EthicsPage from '@/components/rmhtech/pages/EthicsPage';
import { buildCanonical, buildMeta } from '@/lib/seo';
import { preloadFont } from '@/lib/fonts/self-hosted';
import fontsCss from '@/app/fonts/ai-ethics.css?url';
import font0 from '@/app/fonts/vendor/@fontsource-variable/faustina/files/faustina-latin-wght-normal.woff2?url';
import font1 from '@/app/fonts/vendor/@fontsource-variable/faustina/files/faustina-latin-wght-italic.woff2?url';

const PATH = '/adaptive-intelligence/ethics';
const TITLE = 'Ethics — Adaptive Intelligence';
const DESC =
  'Claims discipline for brain simulation, and the open questions about the moral status of simulated minds.';

export const Route = createFileRoute('/adaptive-intelligence/ethics')({
  head: () => ({
    meta: buildMeta({ title: TITLE, description: DESC, path: PATH, image: '/brand/adaptive-intelligence-og.png' }),
    links: [buildCanonical(PATH), { rel: 'stylesheet', href: fontsCss }, preloadFont(font0), preloadFont(font1)],
  }),
  component: EthicsPage,
});
