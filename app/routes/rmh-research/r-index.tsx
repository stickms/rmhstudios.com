import { createFileRoute } from '@tanstack/react-router';
import RIndexPage from '@/components/rmh-research/RIndexPage';
import rIndexCss from '@/components/rmh-research/pages/r-index.css?url';
// RIndexPanel (the measuring flow, reused as it is until phase B rebuilds it) is styled by the researcher sheet.
import researcherCss from '@/components/rmh-research/pages/researcher.css?url';
import { parseRIndexSearch, type RIndexSearch } from '@/lib/rmh-research/params';
import { researcherQueryOptions, rIndexQueryOptions } from '@/lib/rmh-research/scholar.queries';
import { prefetchRouteQuery } from '@/lib/route/route-query';
import { buildMeta, buildCanonical } from '@/lib/seo';

const PATH = '/rmh-research/r-index';

/** The function page: with `?id=A…` it reads that researcher's r-index; without it, it demonstrates the definition. */
export const Route = createFileRoute('/rmh-research/r-index')({
  validateSearch: (search: Record<string, unknown>): RIndexSearch => parseRIndexSearch(search),
  loaderDeps: ({ search }) => ({ id: search.id }),
  loader: async ({ context, deps }) => {
    if (!deps.id) return null;
    const person = researcherQueryOptions(deps.id);
    // Both answers are seeded in-process on the server, so the value is in the first HTML. A source that does not
    // answer leaves the cache empty, and the page and its title fall back to what they know.
    await Promise.all([
      prefetchRouteQuery(context.queryClient, person),
      prefetchRouteQuery(context.queryClient, rIndexQueryOptions(deps.id)),
    ]);
    const name = context.queryClient.getQueryData(person.queryKey)?.researcher.name;
    return name ? { name } : null;
  },
  head: ({ loaderData, match }) => {
    // match.search still carries keys the validator dropped (?id=foo), so the id is parsed again here. Only a
    // researcher the sources found gets an address of their own; a malformed, unknown or unanswered id declares the
    // definition page as canonical, so a junk query never becomes a distinct indexed URL.
    const id = parseRIndexSearch({ id: (match.search as { id?: unknown }).id }).id;
    const path = id && loaderData ? `${PATH}?id=${id}` : PATH;
    return {
      meta: buildMeta({
        title: loaderData ? `r(${loaderData.name}) | RMH Research` : 'The r-index | RMH Research',
        description: loaderData
          ? `The r-index of ${loaderData.name}, measured from live OpenAlex data: each paper scored by its independent, built-on citations, with those carried into other fields counted twice.`
          : 'The r-index measures a body of work by resonance: citations that are independent, that were themselves built on, and that crossed into another field. Measure any researcher from live OpenAlex data.',
        path,
      }),
      links: [buildCanonical(path), { rel: 'stylesheet', href: rIndexCss }, ...(id ? [{ rel: 'stylesheet', href: researcherCss }] : [])],
    };
  },
  component: RIndexPage,
});
