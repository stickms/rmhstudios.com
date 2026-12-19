import { createFileRoute } from '@tanstack/react-router';
import LibraryPage from '@/components/rmh-research/LibraryPage';
import libraryCss from '@/components/rmh-research/pages/library.css?url';
import { parseLibrarySearch, type LibrarySearch } from '@/lib/rmh-research/params';

/** The library's search: its list's filters, and the page it opens (`view`), which adds export to the two connection views. */
export type LibraryPageSearch = Omit<LibrarySearch, 'view'> & { view?: 'connections' | 'map' | 'export' };
import { buildMeta, buildCanonical } from '@/lib/seo';

const PATH = '/rmh-research/library';

// The library is one member's own list, so nothing is prefetched on the server and the page is kept out of search.
export const Route = createFileRoute('/rmh-research/library')({
  validateSearch: (search: Record<string, unknown>): LibraryPageSearch => {
    const { view, ...list } = parseLibrarySearch(search);
    return search.view === 'export' ? { ...list, view: 'export' } : view ? { ...list, view } : list;
  },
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
  component: LibraryPage,
});
