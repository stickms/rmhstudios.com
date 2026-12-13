import { createFileRoute } from '@tanstack/react-router';
import SearchPage from '@/components/rmh-research/SearchPage';
import searchCss from '@/components/rmh-research/pages/search.css?url';
import { parseResearchSearch, type ResearchSearch } from '@/lib/rmh-research/params';
import { searchQueryOptions } from '@/lib/rmh-research/scholar.queries';
import { prefetchRouteQuery } from '@/lib/route/route-query';
import { buildMeta, buildCanonical } from '@/lib/seo';

const PATH = '/rmh-research/search';

// Everything the page shows is in the address (`lib/rmh-research/params.ts`), so a search is a link and the form
// works as a plain GET form before the page hydrates.
export const Route = createFileRoute('/rmh-research/search')({
  validateSearch: (search: Record<string, unknown>): ResearchSearch => parseResearchSearch(search),
  loaderDeps: ({ search }) => search,
  head: () => ({
    meta: buildMeta({
      title: 'Search | RMH Research',
      description:
        'Search 250 million papers and the researchers who wrote them, in any field, through OpenAlex and PubMed. Paste a DOI, PMID, arXiv id or ORCID to go straight to it.',
      path: PATH,
    }),
    links: [buildCanonical(PATH), { rel: 'stylesheet', href: searchCss }],
  }),
  loader: ({ context, deps }) =>
    deps.q ? prefetchRouteQuery(context.queryClient, searchQueryOptions({ ...deps, q: deps.q })) : undefined,
  component: SearchPage,
});
