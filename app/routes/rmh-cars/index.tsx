import { createFileRoute } from '@tanstack/react-router';
import { HomePage } from '@/components/rmh-cars/HomePage';
import indexCss from '@/components/rmh-cars/pages/index.css?url';
// Cormorant (the wall's title and door names) belongs to this page alone; its two Latin files (the italic title, the upright headings) are preloaded.
import fontsCss from '@/app/fonts/rmh-cars-index.css?url';
import cormorantUpright from '@/app/fonts/vendor/@fontsource-variable/cormorant/files/cormorant-latin-wght-normal.woff2?url';
import cormorantItalic from '@/app/fonts/vendor/@fontsource-variable/cormorant/files/cormorant-latin-wght-italic.woff2?url';
import { preloadFont } from '@/lib/fonts/self-hosted';
import { buildCanonical, buildMeta } from '@/lib/seo';

const PATH = '/rmh-cars';

export const Route = createFileRoute('/rmh-cars/')({
  head: () => ({
    meta: buildMeta({
      title: 'RMH Cars: the Royal Mews',
      description: 'Seven coachbuilt bodies, one rideshare. Tour the showroom, read the tariff, request a ride or drive for RMH.',
      path: PATH,
    }),
    links: [
      buildCanonical(PATH),
      { rel: 'stylesheet', href: fontsCss },
      preloadFont(cormorantItalic),
      preloadFont(cormorantUpright),
      { rel: 'stylesheet', href: indexCss },
    ],
  }),
  component: HomePage,
});
