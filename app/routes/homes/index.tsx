/**
 * RMHHomes: browse (/homes). The county plat sheet: the map is the page, and the legend sheet beside it is the search.
 * The page lives in `components/homes/index/IndexPage`; this route links its sheet. Filters mirror to the URL.
 */
import { createFileRoute } from '@tanstack/react-router';
import { IndexPage } from '@/components/homes/index/IndexPage';
import indexCss from '@/components/homes/pages/index.css?url';
import { buildCanonical, buildMeta } from '@/lib/seo';

export const Route = createFileRoute('/homes/')({
  head: () => ({
    meta: buildMeta({
      title: 'RMHHomes',
      description: 'Rentals and houses posted by RMH members. Search, map, save, message the poster.',
      path: '/homes',
    }),
    links: [
      buildCanonical('/homes'),
      { rel: 'stylesheet', href: indexCss },
    ],
  }),
  component: IndexPage,
});
