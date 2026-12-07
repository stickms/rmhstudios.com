import { createFileRoute } from '@tanstack/react-router';
import PlatformPage from '@/components/rmh-datacenter/PlatformPage';
import { legacyLinks } from '@/components/rmh-datacenter/legacy-links';
import { buildMeta, buildCanonical } from '@/lib/seo';

const PATH = '/rmh-datacenter/platform';
const TITLE = 'Platform — RMH Datacenter';
const DESC =
  'Colocation, bare metal, liquid-cooled accelerated compute, storage and resilience: the same halls, power and network, sold at five depths and quoted against a load.';

export const Route = createFileRoute('/rmh-datacenter/platform')({
  head: () => ({
    meta: buildMeta({ title: TITLE, description: DESC, path: PATH }),
    links: [...legacyLinks(), buildCanonical(PATH)],
  }),
  component: PlatformPage,
});
