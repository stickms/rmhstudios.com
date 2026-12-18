import { createFileRoute, redirect } from '@tanstack/react-router';
import RIndexPage from '@/components/rmh-research/RIndexPage';
import rIndexCss from '@/components/rmh-research/pages/r-index.css?url';
import { parseRIndexSearch, type RIndexSearch } from '@/lib/rmh-research/params';
import { buildMeta, buildCanonical } from '@/lib/seo';

const PATH = '/rmh-research/r-index';

/**
 * The method sheet. `?id=A…`, the address of one researcher's stored r-index before it became a part of their own
 * sheet, answers 301 to `/authors/$authorId#r-index`; any other query is the method sheet, whose canonical address
 * has no query.
 */
export const Route = createFileRoute('/rmh-research/r-index')({
  validateSearch: (search: Record<string, unknown>): RIndexSearch => parseRIndexSearch(search),
  beforeLoad: ({ search }) => {
    // The search still carries keys the validator dropped (?id=foo), so the id is parsed again: only an author id redirects.
    const id = parseRIndexSearch({ id: (search as { id?: unknown }).id }).id;
    if (id) throw redirect({ to: '/rmh-research/authors/$authorId', params: { authorId: id }, hash: 'r-index', statusCode: 301 });
  },
  head: () => ({
    meta: buildMeta({
      title: 'The r-index | RMH Research',
      description:
        'The r-index measures a body of work by resonance: citations that are independent, that were themselves built on, and that crossed into another field. Measure any researcher from live OpenAlex data.',
      path: PATH,
    }),
    links: [buildCanonical(PATH), { rel: 'stylesheet', href: rIndexCss }],
  }),
  component: RIndexPage,
});
