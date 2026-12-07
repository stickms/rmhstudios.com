/**
 * RMHHomes: browse (/homes). The county plat sheet: the map is the page, and the legend sheet beside it is the search.
 * The page lives in `components/homes/index/IndexPage`; this route links its sheet and display face (Sofia Sans Extra
 * Condensed, Latin preloaded) so no other page of the site downloads them. Filters mirror to the URL.
 */
import { createFileRoute } from '@tanstack/react-router';
import { IndexPage } from '@/components/homes/index/IndexPage';
import indexCss from '@/components/homes/pages/index.css?url';
import fontsCss from '@/app/fonts/homes-index.css?url';
import sofiaLatin from '@/app/fonts/vendor/@fontsource-variable/sofia-sans-extra-condensed/files/sofia-sans-extra-condensed-latin-wght-normal.woff2?url';
import { preloadFont } from '@/lib/fonts/self-hosted';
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
      { rel: 'stylesheet', href: fontsCss },
      preloadFont(sofiaLatin),
      { rel: 'stylesheet', href: indexCss },
    ],
  }),
  component: IndexPage,
});
