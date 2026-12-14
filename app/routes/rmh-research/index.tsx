import { createFileRoute } from '@tanstack/react-router';
import HomePage from '@/components/rmh-research/HomePage';
import fieldsCss from '@/components/rmh-research/pages/fields.css?url';
import homeCss from '@/components/rmh-research/pages/home.css?url';
import { pulseQueryOptions } from '@/lib/rmh-research/scholar.queries';
import { prefetchRouteQuery } from '@/lib/route/route-query';
import { buildMeta, buildCanonical } from '@/lib/seo';

const PATH = '/rmh-research';
const TITLE = 'RMH Research | A co-scientist for any field';
const DESC =
  'Write a question and see it drawn as a concept: every paper and researcher in every field, free to read and cite, and the r-index to measure how far a result travelled.';

export const Route = createFileRoute('/rmh-research/')({
  head: () => ({
    meta: buildMeta({ title: TITLE, description: DESC, path: PATH }),
    links: [buildCanonical(PATH), { rel: 'stylesheet', href: fieldsCss }, { rel: 'stylesheet', href: homeCss }],
  }),
  loader: ({ context }) => prefetchRouteQuery(context.queryClient, pulseQueryOptions()),
  component: HomePage,
});
