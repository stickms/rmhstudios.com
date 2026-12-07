import { createFileRoute } from '@tanstack/react-router';
import OpenProblemsPage from '@/components/rmhtech/pages/OpenProblemsPage';
import { buildCanonical, buildMeta } from '@/lib/seo';
import { preloadFont } from '@/lib/fonts/self-hosted';
import fontsCss from '@/app/fonts/ai-open-problems.css?url';
import font0 from '@/app/fonts/vendor/@fontsource/chonburi/files/chonburi-latin-400-normal.woff2?url';

const PATH = '/adaptive-intelligence/open-problems';
const TITLE = 'Open problems — Adaptive Intelligence';
const DESC =
  'What is not known about simulating nervous systems, what has not been achieved, and an annotated bibliography of the literature the site rests on.';

export const Route = createFileRoute('/adaptive-intelligence/open-problems')({
  head: () => ({
    meta: buildMeta({ title: TITLE, description: DESC, path: PATH, image: '/brand/adaptive-intelligence-og.png' }),
    links: [buildCanonical(PATH), { rel: 'stylesheet', href: fontsCss }, preloadFont(font0)],
  }),
  component: OpenProblemsPage,
});
