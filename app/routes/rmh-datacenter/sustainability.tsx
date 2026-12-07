import { createFileRoute } from '@tanstack/react-router';
import SustainabilityPage from '@/components/rmh-datacenter/SustainabilityPage';
import pageCss from '@/components/rmh-datacenter/pages/sustainability.css?url';
// Young Serif sets the chapter heads and the pull-quotes: self-hosted for this page alone
// (app/fonts/dc-sustainability.css), its Latin file preloaded because the opening figure is set in it.
import pageFonts from '@/app/fonts/dc-sustainability.css?url';
import youngLatin from '@/app/fonts/vendor/@fontsource/young-serif/files/young-serif-latin-400-normal.woff2?url';
import { preloadFont } from '@/lib/fonts/self-hosted';
import { buildMeta, buildCanonical } from '@/lib/seo';

const PATH = '/rmh-datacenter/sustainability';
const TITLE = 'Sustainability — RMH Datacenter';
const DESC =
  'Where each RMH campus buys its power, the 91% bought on renewable PPAs, heat exported into district heating, water counted per campus, and what we do not claim.';

export const Route = createFileRoute('/rmh-datacenter/sustainability')({
  head: () => ({
    meta: buildMeta({ title: TITLE, description: DESC, path: PATH }),
    links: [
      { rel: 'stylesheet', href: pageFonts },
      preloadFont(youngLatin),
      { rel: 'stylesheet', href: pageCss },
      buildCanonical(PATH),
    ],
  }),
  component: SustainabilityPage,
});
