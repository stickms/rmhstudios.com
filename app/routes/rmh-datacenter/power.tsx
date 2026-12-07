import { createFileRoute } from '@tanstack/react-router';
import PowerPage from '@/components/rmh-datacenter/PowerPage';
import pageCss from '@/components/rmh-datacenter/pages/power.css?url';
// Big Shoulders Display sets the station titles: self-hosted for this page alone (app/fonts/dc-power.css), its Latin
// file preloaded because the page title is set in it.
import pageFonts from '@/app/fonts/dc-power.css?url';
import shouldersLatin from '@/app/fonts/vendor/@fontsource-variable/big-shoulders-display/files/big-shoulders-display-latin-wght-normal.woff2?url';
import { preloadFont } from '@/lib/fonts/self-hosted';
import { buildMeta, buildCanonical } from '@/lib/seo';

const PATH = '/rmh-datacenter/power';
const TITLE = 'Power — RMH Datacenter';
const DESC =
  'The 2N power train from substation to PDU, the trailing PUE of every campus with the worst included, and where the heat goes afterwards.';

export const Route = createFileRoute('/rmh-datacenter/power')({
  head: () => ({
    meta: buildMeta({ title: TITLE, description: DESC, path: PATH }),
    links: [
      { rel: 'stylesheet', href: pageFonts },
      preloadFont(shouldersLatin),
      { rel: 'stylesheet', href: pageCss },
      buildCanonical(PATH),
    ],
  }),
  component: PowerPage,
});
