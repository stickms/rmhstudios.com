import { createFileRoute } from '@tanstack/react-router';
import CareersPage from '@/components/rmhtech/pages/CareersPage';
import { buildCanonical, buildMeta } from '@/lib/seo';
import { preloadFont } from '@/lib/fonts/self-hosted';
import fontsCss from '@/app/fonts/ai-careers.css?url';
import font0 from '@/app/fonts/vendor/@fontsource-variable/red-hat-display/files/red-hat-display-latin-wght-normal.woff2?url';

const PATH = '/adaptive-intelligence/careers';
const TITLE = 'Careers — Adaptive Intelligence';
const DESC = 'Founding roles in simulation numerics, the Ledger, computational neuroscience and neuromorphic software.';

export const Route = createFileRoute('/adaptive-intelligence/careers')({
  head: () => ({
    meta: buildMeta({ title: TITLE, description: DESC, path: PATH, image: '/brand/adaptive-intelligence-og.png' }),
    links: [buildCanonical(PATH), { rel: 'stylesheet', href: fontsCss }, preloadFont(font0)],
  }),
  component: CareersPage,
});
