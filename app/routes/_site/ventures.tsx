import { createFileRoute, redirect } from '@tanstack/react-router';
import { VenturesPage } from '@/components/hubs/VenturesPage';
import { VENTURE_TABS, type VentureTab } from '@/components/hubs/identities';
import chipsCss from '@/app/styles/hub-chips.css?url';
import menuCss from '@/components/ui/morph-menu.css?url';
import hubMenuCss from '@/components/hubs/hub-menu.css?url';
import hubsCss from '@/components/hubs/hubs.css?url';
import venturesCss from '@/components/hubs/ventures.css?url';
import { buildMeta, buildCanonical } from '@/lib/seo';

/**
 * /ventures: the RMH Ventures hub, a drawer of seven folders on the site's paper (components/hubs, design record
 * docs/superpowers/specs/2026-12-07-hubs-page-identities-design.md).
 *
 * The mirror of /services for the company's brands. `?tab=` is what the old tab strip wrote: it still resolves, and
 * now lands on the folder (`/ventures#<id>`). The three stylesheets are linked from here, so none of it enters the
 * site-wide entry.
 */

export const Route = createFileRoute('/_site/ventures')({
  // Static text and links: the first load ships no JavaScript (lib/static-document.ts).
  staticData: { staticDocument: true },
  head: () => ({
    meta: buildMeta({
      title: 'RMH Ventures | RMH Studios',
      description:
        'RMH Capital, RMH Datacenter, RMH PMC, RMH Research, Adaptive Intelligence, RMH Deeplink and RMH Elections, the brands around RMH Studios.',
      path: '/ventures',
    }),
    links: [
      { rel: 'stylesheet', href: chipsCss },
      { rel: 'stylesheet', href: hubsCss },
      { rel: 'stylesheet', href: venturesCss },
      { rel: 'stylesheet', href: menuCss },
      { rel: 'stylesheet', href: hubMenuCss },
      buildCanonical('/ventures'),
    ],
  }),
  validateSearch: (search: Record<string, unknown>): { tab?: VentureTab } => {
    const tab = search.tab;
    return VENTURE_TABS.includes(tab as VentureTab) ? { tab: tab as VentureTab } : {};
  },
  // `search` here is not always the validated value (an unknown `?tab=` reached the redirect once), so the tab is
  // checked again: only a known tab redirects, anything else is the page itself.
  beforeLoad: ({ search }) => {
    const tab = (search as { tab?: unknown }).tab as VentureTab | undefined;
    if (tab && VENTURE_TABS.includes(tab)) throw redirect({ to: '/ventures', hash: tab, replace: true });
  },
  component: VenturesPage,
});
