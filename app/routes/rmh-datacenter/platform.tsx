import { createFileRoute } from '@tanstack/react-router';
import PlatformPage from '@/components/rmh-datacenter/PlatformPage';
import pageCss from '@/components/rmh-datacenter/pages/platform.css?url';
import { buildMeta, buildCanonical } from '@/lib/seo';

const PATH = '/rmh-datacenter/platform';
const TITLE = 'Platform — RMH Datacenter';
const DESC =
  'Colocation, bare metal, liquid-cooled accelerated compute, storage and resilience: the same halls, power and network, sold at five depths and quoted against a load.';

export const Route = createFileRoute('/rmh-datacenter/platform')({
  head: () => ({
    meta: buildMeta({ title: TITLE, description: DESC, path: PATH }),
    links: [
      { rel: 'stylesheet', href: pageCss },
      buildCanonical(PATH),
    ],
  }),
  component: PlatformPage,
});
