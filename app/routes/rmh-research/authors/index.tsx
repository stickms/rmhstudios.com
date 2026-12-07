import { createFileRoute } from '@tanstack/react-router';
import AuthorsPage from '@/components/rmh-research/AuthorsPage';
import { AUTHOR_SORTS, type AuthorSort } from '@/lib/rmh-research/params';
import { isFieldId } from '@/lib/rmh-research/params';
import type { FieldId } from '@/lib/rmh-research/types';
import { buildMeta, buildCanonical } from '@/lib/seo';
import authorsIndexCss from '@/components/rmh-research/pages/authors-index.css?url';
// Six Caps sets the poster and is loaded by this route only (see lib/fonts/self-hosted.ts).
import sixCapsCss from '@/app/fonts/rmh-research-authors.css?url';
import sixCapsLatin from '@/app/fonts/vendor/@fontsource/six-caps/files/six-caps-latin-400-normal.woff2?url';
import { preloadFont } from '@/lib/fonts/self-hosted';

/** The ranking's URL state: a field filter and a sort, both optional (r-index, all fields by default). */
export interface AuthorsSearch {
  field?: FieldId;
  sort?: AuthorSort;
}

const PATH = '/rmh-research/authors';
const TITLE = 'Authors — RMH Research';
const DESC =
  'Every author in the RMH Research archive, ranked by r-index, with their h-index, citations and fields.';

export const Route = createFileRoute('/rmh-research/authors/')({
  validateSearch: (search: Record<string, unknown>): AuthorsSearch => {
    const out: AuthorsSearch = {};
    if (isFieldId(search.field)) out.field = search.field;
    if (typeof search.sort === 'string' && (AUTHOR_SORTS as readonly string[]).includes(search.sort) && search.sort !== 'r') out.sort = search.sort as AuthorSort;
    return out;
  },
  head: () => ({
    meta: buildMeta({ title: TITLE, description: DESC, path: PATH }),
    links: [buildCanonical(PATH), { rel: 'stylesheet', href: sixCapsCss }, preloadFont(sixCapsLatin), { rel: 'stylesheet', href: authorsIndexCss }],
  }),
  component: AuthorsPage,
});
