import { createFileRoute } from '@tanstack/react-router';
import NetworkPage from '@/components/rmh-datacenter/NetworkPage';
import pageCss from '@/components/rmh-datacenter/pages/network.css?url';
import { buildMeta, buildCanonical } from '@/lib/seo';

const PATH = '/rmh-datacenter/network';
const TITLE = 'Network — RMH Datacenter';
const DESC =
  'One autonomous system across six campuses: a 400G private backbone, 640+ settlement-free peers, always-on DDoS scrubbing and the measured latency between every pair of campuses.';

export const Route = createFileRoute('/rmh-datacenter/network')({
  head: () => ({
    meta: buildMeta({ title: TITLE, description: DESC, path: PATH }),
    links: [
      { rel: 'stylesheet', href: pageCss },
      buildCanonical(PATH),
    ],
  }),
  component: NetworkPage,
});
