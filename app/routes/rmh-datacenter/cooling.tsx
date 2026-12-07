import { createFileRoute } from '@tanstack/react-router';
import CoolingPage from '@/components/rmh-datacenter/CoolingPage';
import pageCss from '@/components/rmh-datacenter/pages/cooling.css?url';
// Martian Mono sets the page's display and its readouts: self-hosted for this page alone (app/fonts/dc-cooling.css),
// its Latin file preloaded because the heading is set in it.
import pageFonts from '@/app/fonts/dc-cooling.css?url';
import martianLatin from '@/app/fonts/vendor/@fontsource-variable/martian-mono/files/martian-mono-latin-wdth-normal.woff2?url';
import { preloadFont } from '@/lib/fonts/self-hosted';
import { buildMeta, buildCanonical } from '@/lib/seo';

const PATH = '/rmh-datacenter/cooling';
const TITLE = 'Cooling — RMH Datacenter';
const DESC =
  'Free cooling, rear-door exchangers and direct-to-chip liquid, chosen by climate; a thermal model of one hall under each, and the PUE and WUE of every campus.';

export const Route = createFileRoute('/rmh-datacenter/cooling')({
  head: () => ({
    meta: buildMeta({ title: TITLE, description: DESC, path: PATH }),
    links: [
      { rel: 'stylesheet', href: pageFonts },
      preloadFont(martianLatin),
      { rel: 'stylesheet', href: pageCss },
      buildCanonical(PATH),
    ],
  }),
  component: CoolingPage,
});
