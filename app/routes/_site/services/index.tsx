import { createFileRoute, redirect } from '@tanstack/react-router';
import { ServicesPage } from '@/components/hubs/ServicesPage';
import { SERVICE_TABS, type ServiceTab } from '@/components/hubs/identities';
import hubsCss from '@/components/hubs/hubs.css?url';
import servicesCss from '@/components/hubs/services.css?url';
// Work Sans (OFL) sets the directory head and the verbs: self-hosted for this page alone (app/fonts/hubs-services.css),
// its Latin file preloaded because the first screen is set in it.
import fontsCss from '@/app/fonts/hubs-services.css?url';
import workSansLatin from '@/app/fonts/vendor/@fontsource-variable/work-sans/files/work-sans-latin-wght-normal.woff2?url';
import { preloadFont } from '@/lib/fonts/self-hosted';
import { buildMeta, buildCanonical } from '@/lib/seo';

/**
 * /services: the Services hub, a printed directory (components/hubs, design record
 * docs/superpowers/specs/2026-12-07-hubs-page-identities-design.md).
 *
 * The two showcases (RMH Cars, RMH Fashion) are content rather than signposts: they are listed here and live on their own
 * sites, `/rmh-cars` and `/rmh-fashion`. Old `?tab=` links still land: a showcase tab redirects to its page, and a
 * summary tab lands on its entry (`/services#<id>`).
 */
export const Route = createFileRoute('/_site/services/')({
  // Static text and links: the first load ships no JavaScript (lib/static-document.ts).
  staticData: { staticDocument: true },
  head: () => ({
    meta: buildMeta({
      title: 'Services | RMH Studios',
      description:
        'RMHHomes, RMHLadder, Rideshare, RMH Cars and RMH Fashion.',
      path: '/services',
    }),
    links: [
      { rel: 'stylesheet', href: fontsCss },
      preloadFont(workSansLatin),
      { rel: 'stylesheet', href: hubsCss },
      { rel: 'stylesheet', href: servicesCss },
      buildCanonical('/services'),
    ],
  }),
  validateSearch: (search: Record<string, unknown>): { tab?: ServiceTab } => {
    const tab = search.tab;
    return SERVICE_TABS.includes(tab as ServiceTab) ? { tab: tab as ServiceTab } : {};
  },
  beforeLoad: ({ search }) => {
    if (search.tab === 'cars') throw redirect({ to: '/rmh-cars/models', replace: true });
    if (search.tab === 'fashion') throw redirect({ to: '/rmh-fashion', replace: true });
    if (search.tab) throw redirect({ to: '/services', hash: search.tab, replace: true });
  },
  component: ServicesPage,
});
