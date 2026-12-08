import { createFileRoute } from '@tanstack/react-router';
import PowerPage from '@/components/rmh-datacenter/PowerPage';
import pageCss from '@/components/rmh-datacenter/pages/power.css?url';
import { buildMeta, buildCanonical } from '@/lib/seo';

const PATH = '/rmh-datacenter/power';
const TITLE = 'Power — RMH Datacenter';
const DESC =
  'The 2N power train from substation to PDU, the trailing PUE of every campus with the worst included, and where the heat goes afterwards.';

export const Route = createFileRoute('/rmh-datacenter/power')({
  head: () => ({
    meta: buildMeta({ title: TITLE, description: DESC, path: PATH }),
    links: [
      { rel: 'stylesheet', href: pageCss },
      buildCanonical(PATH),
    ],
  }),
  component: PowerPage,
});
