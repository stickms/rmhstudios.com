import { createFileRoute } from '@tanstack/react-router';
import SlaPage from '@/components/rmh-datacenter/SlaPage';
import pageCss from '@/components/rmh-datacenter/pages/sla.css?url';
// Ibarra Real Nova sets the form's headline and part titles: self-hosted for this page alone (app/fonts/dc-sla.css),
// its upright Latin file preloaded because the headline is set in it.
import pageFonts from '@/app/fonts/dc-sla.css?url';
import ibarraLatin from '@/app/fonts/vendor/@fontsource-variable/ibarra-real-nova/files/ibarra-real-nova-latin-wght-normal.woff2?url';
import { preloadFont } from '@/lib/fonts/self-hosted';
import { buildMeta, buildCanonical } from '@/lib/seo';

const PATH = '/rmh-datacenter/sla';
const TITLE = 'Service levels — RMH Datacenter';
const DESC =
  '99.999% power and cooling availability, the credit schedule from the first missed minute, response times, maintenance policy and exclusions, with a credit calculator.';

export const Route = createFileRoute('/rmh-datacenter/sla')({
  head: () => ({
    meta: buildMeta({ title: TITLE, description: DESC, path: PATH }),
    links: [
      { rel: 'stylesheet', href: pageFonts },
      preloadFont(ibarraLatin),
      { rel: 'stylesheet', href: pageCss },
      buildCanonical(PATH),
    ],
  }),
  component: SlaPage,
});
