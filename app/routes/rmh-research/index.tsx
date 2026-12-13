import { createFileRoute } from '@tanstack/react-router';
import HomePage from '@/components/rmh-research/HomePage';
import homeCss from '@/components/rmh-research/pages/home.css?url';
import { pulseQueryOptions } from '@/lib/rmh-research/scholar.queries';
import { prefetchRouteQuery } from '@/lib/route/route-query';
import { buildMeta, buildCanonical } from '@/lib/seo';

const PATH = '/rmh-research';
const TITLE = 'RMH Research | A co-scientist for any field';
const DESC =
  'Look up any paper or researcher across 250 million works in every field, read and cite it, and measure how far a result travelled with the r-index.';

export const Route = createFileRoute('/rmh-research/')({
  head: () => ({
    meta: buildMeta({ title: TITLE, description: DESC, path: PATH }),
    links: [buildCanonical(PATH), { rel: 'stylesheet', href: homeCss }],
  }),
  loader: ({ context }) => prefetchRouteQuery(context.queryClient, pulseQueryOptions()),
  component: HomePage,
});
