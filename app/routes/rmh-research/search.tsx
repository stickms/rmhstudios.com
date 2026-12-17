import { createFileRoute } from '@tanstack/react-router';
import SearchPage from '@/components/rmh-research/SearchPage';
import searchCss from '@/components/rmh-research/pages/search.css?url';
import { parseResearchSearch, type ResearchSearch } from '@/lib/rmh-research/params';
import { findQueryOptions } from '@/lib/rmh-research/find.queries';
import { prefetchRouteQuery } from '@/lib/route/route-query';
import { buildMeta, buildCanonical } from '@/lib/seo';

const PATH = '/rmh-research/search';

// Everything the page shows is in the address (`lib/rmh-research/params.ts`), so a search is a link and the form
// works as a plain GET form before the page hydrates.
export const Route = createFileRoute('/rmh-research/search')({
  validateSearch: (search: Record<string, unknown>): ResearchSearch => parseResearchSearch(search),
  loaderDeps: ({ search }) => search,
  head: ({ match }) => ({
    meta: [
      ...buildMeta({
        title: 'Search | RMH Research',
        description:
          'Search papers and the researchers who wrote them, in any field, across OpenAlex, Crossref, PubMed, arXiv and DataCite. Paste a DOI, PMID, arXiv id or ORCID to go straight to it.',
        path: PATH,
      }),
      // A results page is an unbounded address space that spends the indexes' allowances: kept out of search engines
      // (robots.txt disallows it too), while the papers it links to stay followable.
      ...(match.search.q ? [{ name: 'robots', content: 'noindex, follow' }] : []),
    ],
    links: [buildCanonical(PATH), { rel: 'stylesheet', href: searchCss }],
  }),
  // The first pass only, and never on a hover preload: a search asks up to five indexes and costs OpenAlex credit.
  // It is the understood search that is seeded; when that fails the page asks the plain search itself.
  loader: ({ context, deps, preload }) =>
    deps.q && !preload ? prefetchRouteQuery(context.queryClient, findQueryOptions({ ...deps, q: deps.q })) : undefined,
  component: SearchPage,
});
