import { createFileRoute } from '@tanstack/react-router';
import IndexPage from '@/components/rmh-research/IndexPage';
import indexCss from '@/components/rmh-research/pages/index.css?url';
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
      { rel: 'stylesheet', href: indexCss },
    ],
  }),
  component: IndexPage,
});
