import { createFileRoute } from '@tanstack/react-router';
import HomePage from '@/components/rmhtech/pages/HomePage';
import { buildCanonical, buildMeta } from '@/lib/seo';
// Piazzolla sets the odometer and the headlines: its sheet and first-screen file load on this route only.
import fontsCss from '@/app/fonts/ai-index.css?url';
import piazzollaLatin from '@/app/fonts/vendor/@fontsource-variable/piazzolla/files/piazzolla-latin-wght-normal.woff2?url';
import { preloadFont } from '@/lib/fonts/self-hosted';

const PATH = '/adaptive-intelligence';
const TITLE = 'Adaptive Intelligence — the brain in silico';
const DESC =
  'A brain-simulation lab. Software that runs nervous systems on computers, and the Emulator that proposes, runs and validates the simulations, with every run recorded in a reproducibility Ledger.';

export const Route = createFileRoute('/adaptive-intelligence/')({
  head: () => ({
    meta: buildMeta({ title: TITLE, description: DESC, path: PATH, image: '/brand/adaptive-intelligence-og.png' }),
    links: [buildCanonical(PATH), { rel: 'stylesheet', href: fontsCss }, preloadFont(piazzollaLatin)],
  }),
  component: HomePage,
});
