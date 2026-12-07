import { createFileRoute } from '@tanstack/react-router';
import LedgerPage from '@/components/rmhtech/pages/LedgerPage';
import { buildCanonical, buildMeta } from '@/lib/seo';
import { preloadFont } from '@/lib/fonts/self-hosted';
import fontsCss from '@/app/fonts/ai-ledger.css?url';
import radleyLatin from '@/app/fonts/vendor/@fontsource/radley/files/radley-latin-400-normal.woff2?url';
import radleyItalic from '@/app/fonts/vendor/@fontsource/radley/files/radley-latin-400-italic.woff2?url';

const PATH = '/adaptive-intelligence/ledger';
const TITLE = 'The Ledger — Adaptive Intelligence';
const DESC =
  'An append-only record of every simulation run: model version, parameters, seed, integrator, hardware and output hashes, so every figure points back to the run that made it.';

export const Route = createFileRoute('/adaptive-intelligence/ledger')({
  head: () => ({
    meta: buildMeta({ title: TITLE, description: DESC, path: PATH, image: '/brand/adaptive-intelligence-og.png' }),
    links: [buildCanonical(PATH), { rel: 'stylesheet', href: fontsCss }, preloadFont(radleyLatin), preloadFont(radleyItalic)],
  }),
  component: LedgerPage,
});
