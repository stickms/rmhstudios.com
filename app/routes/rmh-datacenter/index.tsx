import { createFileRoute } from '@tanstack/react-router';
import HomePage from '@/components/rmh-datacenter/HomePage';
import pageCss from '@/components/rmh-datacenter/pages/index.css?url';
// Unbounded sets the hero numeral and the campus megawatts: self-hosted for this page alone (app/fonts/dc-index.css),
// its Latin file preloaded because the first screen is set in it.
import pageFonts from '@/app/fonts/dc-index.css?url';
import unboundedLatin from '@/app/fonts/vendor/@fontsource-variable/unbounded/files/unbounded-latin-wght-normal.woff2?url';
import { preloadFont } from '@/lib/fonts/self-hosted';
import { buildMeta, buildCanonical } from '@/lib/seo';

const PATH = '/rmh-datacenter';
const TITLE = 'RMH Datacenter — Colocation, Bare Metal and Accelerated Compute';
const DESC =
  'RMH Datacenter is the infrastructure arm of RMH Studios: six owned campuses, 148 MW contracted, a private 400G backbone, and colocation, bare metal, liquid-cooled accelerated compute, storage and disaster recovery on top of it.';

export const Route = createFileRoute('/rmh-datacenter/')({
  head: () => ({
    meta: buildMeta({ title: TITLE, description: DESC, path: PATH }),
    links: [
      { rel: 'stylesheet', href: pageFonts },
      preloadFont(unboundedLatin),
      { rel: 'stylesheet', href: pageCss },
      // The still of the same view the globe draws is the first screen's picture: fetch the one this screen shows.
      { rel: 'preload', as: 'image', href: '/rmh-datacenter/index-night-wide.webp', media: '(min-width: 761px)' },
      { rel: 'preload', as: 'image', href: '/rmh-datacenter/index-night-tall.webp', media: '(max-width: 760px)' },
      buildCanonical(PATH),
    ],
  }),
  component: HomePage,
});
