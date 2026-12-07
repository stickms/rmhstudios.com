import { createFileRoute } from '@tanstack/react-router';
import FacilitiesPage from '@/components/rmh-datacenter/FacilitiesPage';
import pageCss from '@/components/rmh-datacenter/pages/facilities.css?url';
// Asap Condensed sets the sheet titles: self-hosted for this page alone (app/fonts/dc-facilities.css), the 600 Latin
// file preloaded because the first sheet's title is set in it.
import pageFonts from '@/app/fonts/dc-facilities.css?url';
import asapLatin from '@/app/fonts/vendor/@fontsource/asap-condensed/files/asap-condensed-latin-600-normal.woff2?url';
import { preloadFont } from '@/lib/fonts/self-hosted';
import { buildMeta, buildCanonical } from '@/lib/seo';

const PATH = '/rmh-datacenter/facilities';
const TITLE = 'Facilities — RMH Datacenter';
const DESC =
  'Six owned campuses — Ashburn, Dublin, Singapore, Frankfurt, Hillsboro and São Paulo — with hall counts, contracted power, design standard, trailing PUE, cooling, attestations and committed capacity for each.';

export const Route = createFileRoute('/rmh-datacenter/facilities/')({
  head: () => ({
    meta: buildMeta({ title: TITLE, description: DESC, path: PATH }),
    links: [
      { rel: 'stylesheet', href: pageFonts },
      preloadFont(asapLatin),
      { rel: 'stylesheet', href: pageCss },
      buildCanonical(PATH),
    ],
  }),
  component: FacilitiesPage,
});
