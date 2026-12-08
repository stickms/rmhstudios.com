import { createFileRoute } from '@tanstack/react-router';
import HomePage from '@/components/rmh-datacenter/HomePage';
import pageCss from '@/components/rmh-datacenter/pages/index.css?url';
import { buildMeta, buildCanonical } from '@/lib/seo';

const PATH = '/rmh-datacenter';
const TITLE = 'RMH Datacenter — Colocation, Bare Metal and Accelerated Compute';
const DESC =
  'RMH Datacenter is the infrastructure arm of RMH Studios: six owned campuses, 148 MW contracted, a private 400G backbone, and colocation, bare metal, liquid-cooled accelerated compute, storage and disaster recovery on top of it.';

export const Route = createFileRoute('/rmh-datacenter/')({
  head: () => ({
    meta: buildMeta({ title: TITLE, description: DESC, path: PATH }),
    links: [
      { rel: 'stylesheet', href: pageCss },
      // The still of the same view the globe draws is the first screen's picture: fetch the one this screen shows.
      { rel: 'preload', as: 'image', href: '/rmh-datacenter/index-night-wide.webp', media: '(min-width: 761px)' },
      { rel: 'preload', as: 'image', href: '/rmh-datacenter/index-night-tall.webp', media: '(max-width: 760px)' },
      buildCanonical(PATH),
    ],
  }),
  component: HomePage,
});
