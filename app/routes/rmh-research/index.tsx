import { createFileRoute } from '@tanstack/react-router';
import IndexPage from '@/components/rmh-research/IndexPage';
import indexCss from '@/components/rmh-research/pages/index.css?url';
// Petrona sets the index's title and essay and is loaded by this route only (see lib/fonts/self-hosted.ts).
import petronaCss from '@/app/fonts/rmh-research-index.css?url';
import petronaLatin from '@/app/fonts/vendor/@fontsource-variable/petrona/files/petrona-latin-wght-normal.woff2?url';
import petronaLatinItalic from '@/app/fonts/vendor/@fontsource-variable/petrona/files/petrona-latin-wght-italic.woff2?url';
import { preloadFont } from '@/lib/fonts/self-hosted';
import { buildMeta, buildCanonical } from '@/lib/seo';

const PATH = '/rmh-research';
const TITLE = 'RMH Research — Twelve Fields, One Archive';
const DESC =
  'RMH Research is the research institute of RMH Studios: work across every major scientific field, an open archive of its papers, and the r-index, a measure of how far a result travelled.';

export const Route = createFileRoute('/rmh-research/')({
  head: () => ({
    meta: buildMeta({ title: TITLE, description: DESC, path: PATH }),
    links: [
      buildCanonical(PATH),
      { rel: 'stylesheet', href: petronaCss },
      preloadFont(petronaLatin),
      preloadFont(petronaLatinItalic),
      { rel: 'stylesheet', href: indexCss },
    ],
  }),
  component: IndexPage,
});
