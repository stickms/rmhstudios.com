import { createFileRoute } from '@tanstack/react-router';
import SiloHome from '@/components/rmh-research/silo/SiloHome';
import siloCss from '@/components/rmh-research/silo/silo.css?url';
import { pulseQueryOptions } from '@/lib/rmh-research/scholar.queries';
import { prefetchRouteQuery } from '@/lib/route/route-query';
import { buildMeta, buildCanonical } from '@/lib/seo';

const PATH = '/rmh-research';
const TITLE = 'RMH Research | A co-scientist for any field';
const DESC =
  'Papers and researchers in every field, free to read and cite, with the r-index to measure how far a result travelled.';

export const Route = createFileRoute('/rmh-research/')({
  head: () => ({
    meta: buildMeta({ title: TITLE, description: DESC, path: PATH }),
    links: [buildCanonical(PATH), { rel: 'stylesheet', href: siloCss }],
  }),
  loader: ({ context }) => prefetchRouteQuery(context.queryClient, pulseQueryOptions()),
  component: SiloHome,
});
