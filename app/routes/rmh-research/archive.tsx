import { createFileRoute } from '@tanstack/react-router';
import ArchivePage from '@/components/rmh-research/ArchivePage';
import archiveCss from '@/components/rmh-research/pages/archive.css?url';
// Courier Prime sets the catalogue cards and is loaded by this route only (see lib/fonts/self-hosted.ts).
import courierCss from '@/app/fonts/rmh-research-archive.css?url';
import courierLatin from '@/app/fonts/vendor/@fontsource/courier-prime/files/courier-prime-latin-400-normal.woff2?url';
import courierLatinBold from '@/app/fonts/vendor/@fontsource/courier-prime/files/courier-prime-latin-700-normal.woff2?url';
import { preloadFont } from '@/lib/fonts/self-hosted';
import { parseArchiveSearch, type ArchiveSearch } from '@/lib/rmh-research/params';
import { buildMeta, buildCanonical } from '@/lib/seo';

const PATH = '/rmh-research/archive';
const TITLE = 'Archive — RMH Research';
const DESC =
  'Search every paper RMH Research has published: by title, author, keyword, field and year, ranked by relevance, citations or resonance.';

export type { ArchiveSearch };

// The archive's URL state lives in `lib/rmh-research/search.ts` (`parseArchiveSearch`,
// tested there): everything the page shows is in the address, so a search is a link,
// and the search form works as a plain GET form before the page hydrates.
export const Route = createFileRoute('/rmh-research/archive')({
  validateSearch: (search: Record<string, unknown>): ArchiveSearch => parseArchiveSearch(search),
  head: () => ({
    meta: buildMeta({ title: TITLE, description: DESC, path: PATH }),
    links: [
      buildCanonical(PATH),
      { rel: 'stylesheet', href: courierCss },
      preloadFont(courierLatin),
      preloadFont(courierLatinBold),
      { rel: 'stylesheet', href: archiveCss },
    ],
  }),
  component: ArchivePage,
});
