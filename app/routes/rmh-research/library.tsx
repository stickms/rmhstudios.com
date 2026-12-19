import { createFileRoute } from '@tanstack/react-router';
import { lazyPlace } from '@/components/rmh-research/places/lazy-place';
import libraryCss from '@/components/rmh-research/pages/library.css?url';
import { parseLibrarySearch, type LibrarySearch } from '@/lib/rmh-research/params';

import { buildMeta, buildCanonical } from '@/lib/seo';

const PATH = '/rmh-research/library';

// The library is one member's own list, so nothing is prefetched on the server and the page is kept out of search.
// The page and its place load on demand, so neither adds to the router's client entry.
export const Route = createFileRoute('/rmh-research/library')({
  validateSearch: (search: Record<string, unknown>): LibrarySearch => parseLibrarySearch(search),
  head: () => ({
    meta: [
      ...buildMeta({
        title: 'Library | RMH Research',
        description:
          'The papers you keep from any field, with tags, notes and the page you reached, exported to BibTeX, RIS or CSL-JSON. Kept in this browser until you sign in.',
        path: PATH,
      }),
      { name: 'robots', content: 'noindex, follow' },
    ],
    links: [buildCanonical(PATH), { rel: 'stylesheet', href: libraryCss }],
  }),
  component: lazyPlace(() => import('@/components/rmh-research/LibraryPage')),
});
