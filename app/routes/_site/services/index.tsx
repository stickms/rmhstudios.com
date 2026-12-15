import { createFileRoute, redirect } from '@tanstack/react-router';
import { ServicesPage } from '@/components/hubs/ServicesPage';
import { SERVICE_TABS, type ServiceTab } from '@/components/hubs/identities';
import chipsCss from '@/app/styles/hub-chips.css?url';
import menuCss from '@/components/ui/morph-menu.css?url';
import hubMenuCss from '@/components/hubs/hub-menu.css?url';
import hubsCss from '@/components/hubs/hubs.css?url';
import servicesCss from '@/components/hubs/services.css?url';
import { buildMeta, buildCanonical } from '@/lib/seo';

/**
 * /services: the Services hub, a directory page in the site's own type and inks (components/hubs, design record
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
        'RMHHomes, RMHLadder, RMH Rideshare, Rebar & Rutabaga, RMH Med Schools, RMH Cars, RMH Fashion and RMexcHange, the services of RMH Studios.',
      path: '/services',
    }),
    links: [
      { rel: 'stylesheet', href: chipsCss },
      { rel: 'stylesheet', href: hubsCss },
      { rel: 'stylesheet', href: servicesCss },
      { rel: 'stylesheet', href: menuCss },
      { rel: 'stylesheet', href: hubMenuCss },
      buildCanonical('/services'),
    ],
  }),
  validateSearch: (search: Record<string, unknown>): { tab?: ServiceTab } => {
    const tab = search.tab;
    return SERVICE_TABS.includes(tab as ServiceTab) ? { tab: tab as ServiceTab } : {};
  },
  // `search` here is not always the validated value (an unknown `?tab=` reached the redirect once), so the tab is
  // checked again: only a known tab redirects, anything else is the page itself.
  beforeLoad: ({ search }) => {
    const tab = (search as { tab?: unknown }).tab;
    if (!SERVICE_TABS.includes(tab as ServiceTab)) return;
    if (tab === 'cars') throw redirect({ to: '/rmh-cars/models', replace: true });
    if (tab === 'fashion') throw redirect({ to: '/rmh-fashion', replace: true });
    throw redirect({ to: '/services', hash: tab as ServiceTab, replace: true });
  },
  component: ServicesPage,
});
