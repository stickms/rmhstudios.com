import { createFileRoute } from '@tanstack/react-router';
import ResearchersPlace from '@/components/rmh-research/places/ResearchersPlace';
import registerCss from '@/components/rmh-research/pages/register.css?url';
import { parseRegisterSearch, type RegisterSearch } from '@/lib/rmh-research/params';
import { registerQueryOptions } from '@/lib/rmh-research/scholar.queries';
import { prefetchRouteQuery } from '@/lib/route/route-query';
import { buildMeta, buildCanonical } from '@/lib/seo';

const PATH = '/rmh-research/authors';

export const Route = createFileRoute('/rmh-research/authors/')({
  validateSearch: (search: Record<string, unknown>): RegisterSearch => parseRegisterSearch(search),
  loaderDeps: ({ search }) => search,
  head: () => ({
    meta: buildMeta({
      title: 'Researchers | RMH Research',
      description:
        'Find any researcher in any field, and see every researcher whose r-index has been measured here, highest first.',
      path: PATH,
    }),
    links: [buildCanonical(PATH), { rel: 'stylesheet', href: registerCss }],
  }),
  loader: ({ context, deps }) =>
    prefetchRouteQuery(context.queryClient, registerQueryOptions(deps.field, deps.page ?? 1)),
  component: ResearchersPlace,
});
