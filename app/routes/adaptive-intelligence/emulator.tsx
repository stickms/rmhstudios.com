import { createFileRoute } from '@tanstack/react-router';
import EmulatorPage from '@/components/rmhtech/pages/EmulatorPage';
import { buildCanonical, buildMeta } from '@/lib/seo';
import { preloadFont } from '@/lib/fonts/self-hosted';
import fontsCss from '@/app/fonts/ai-emulator.css?url';
import overpassLatin from '@/app/fonts/vendor/@fontsource-variable/overpass-mono/files/overpass-mono-latin-wght-normal.woff2?url';

const PATH = '/adaptive-intelligence/emulator';
const TITLE = 'The Emulator — Adaptive Intelligence';
const DESC =
  'A simulation co-scientist: it proposes models, picks integrators and time steps, sizes the compute, runs and validates a simulation and logs it. One run, end to end.';

export const Route = createFileRoute('/adaptive-intelligence/emulator')({
  head: () => ({
    meta: buildMeta({ title: TITLE, description: DESC, path: PATH, image: '/brand/adaptive-intelligence-og.png' }),
    links: [buildCanonical(PATH), { rel: 'stylesheet', href: fontsCss }, preloadFont(overpassLatin)],
  }),
  component: EmulatorPage,
});
