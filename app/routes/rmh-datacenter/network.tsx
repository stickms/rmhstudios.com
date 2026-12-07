import { createFileRoute } from '@tanstack/react-router';
import NetworkPage from '@/components/rmh-datacenter/NetworkPage';
import pageCss from '@/components/rmh-datacenter/pages/network.css?url';
// Instrument Sans (width axis) sets the station names and the trip planner: self-hosted for this page alone
// (app/fonts/dc-network.css), its Latin file preloaded because the headline and the stations are set in it.
import pageFonts from '@/app/fonts/dc-network.css?url';
import instrumentLatin from '@/app/fonts/vendor/@fontsource-variable/instrument-sans/files/instrument-sans-latin-wdth-normal.woff2?url';
import { preloadFont } from '@/lib/fonts/self-hosted';
import { buildMeta, buildCanonical } from '@/lib/seo';

const PATH = '/rmh-datacenter/network';
const TITLE = 'Network — RMH Datacenter';
const DESC =
  'One autonomous system across six campuses: a 400G private backbone, 640+ settlement-free peers, always-on DDoS scrubbing and the measured latency between every pair of campuses.';

export const Route = createFileRoute('/rmh-datacenter/network')({
  head: () => ({
    meta: buildMeta({ title: TITLE, description: DESC, path: PATH }),
    links: [
      { rel: 'stylesheet', href: pageFonts },
      preloadFont(instrumentLatin),
      { rel: 'stylesheet', href: pageCss },
      buildCanonical(PATH),
    ],
  }),
  component: NetworkPage,
});
