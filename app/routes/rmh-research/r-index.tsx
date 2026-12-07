import { createFileRoute } from '@tanstack/react-router';
import RIndexPage from '@/components/rmh-research/RIndexPage';
import { buildMeta, buildCanonical } from '@/lib/seo';
import rIndexCss from '@/components/rmh-research/pages/r-index.css?url';
// Sono (a mono with a MONO axis) sets the formula and the labels; loaded by this route only (see lib/fonts/self-hosted.ts).
import sonoCss from '@/app/fonts/rmh-research-rindex.css?url';
import sonoLatin from '@/app/fonts/vendor/@fontsource-variable/sono/files/sono-latin-full-normal.woff2?url';
import { preloadFont } from '@/lib/fonts/self-hosted';

const PATH = '/rmh-research/r-index';
const TITLE = 'The r-index — RMH Research';
const DESC =
  'The r-index measures a body of work by resonance: citations that are independent, that were themselves built on, and that crossed into another field. How it is computed, and how it differs from the h-index.';

export const Route = createFileRoute('/rmh-research/r-index')({
  head: () => ({
    meta: buildMeta({ title: TITLE, description: DESC, path: PATH }),
    links: [buildCanonical(PATH), { rel: 'stylesheet', href: sonoCss }, preloadFont(sonoLatin), { rel: 'stylesheet', href: rIndexCss }],
  }),
  component: RIndexPage,
});
