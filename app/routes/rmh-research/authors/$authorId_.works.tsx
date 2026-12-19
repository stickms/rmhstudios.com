import { createFileRoute } from '@tanstack/react-router';
import { lazyPlace } from '@/components/rmh-research/places/lazy-place';
import registerCss from '@/components/rmh-research/pages/register.css?url';
import { researcherQueryOptions, researcherWorksQueryOptions } from '@/lib/rmh-research/scholar.queries';
import { prefetchRouteQuery } from '@/lib/route/route-query';
import { buildCanonical, buildMeta } from '@/lib/seo';

export interface WorksSearch {
  sort?: 'newest';
  page?: number;
}

// A researcher's papers as a place on the silo wall, reached from the researcher's record. Loaded on demand, so it
// adds nothing to the router's client entry. It lists what the record page lists, so it asks not to be indexed.
export const Route = createFileRoute('/rmh-research/authors/$authorId_/works')({
  validateSearch: (search: Record<string, unknown>): WorksSearch => {
    const out: WorksSearch = {};
    if (search.sort === 'newest') out.sort = 'newest';
    const page = Number(search.page);
    if (Number.isInteger(page) && page >= 2 && page <= 50) out.page = page;
    return out;
  },
  loaderDeps: ({ search }) => search,
  head: ({ params }) => {
    const path = `/rmh-research/authors/${params.authorId}/works`;
    return {
      meta: [...buildMeta({ title: "A researcher's papers | RMH Research", description: 'The papers of one researcher, most cited first.', path }), { name: 'robots', content: 'noindex' }],
      links: [buildCanonical(path), { rel: 'stylesheet', href: registerCss }],
    };
  },
  loader: async ({ context, params, deps }) => {
    await Promise.all([
      prefetchRouteQuery(context.queryClient, researcherQueryOptions(params.authorId)),
      prefetchRouteQuery(context.queryClient, researcherWorksQueryOptions(params.authorId, deps.page ?? 1, deps.sort ?? 'cited')),
    ]);
    return undefined;
  },
  component: lazyPlace(() => import('@/components/rmh-research/places/WorksPlace')),
});
