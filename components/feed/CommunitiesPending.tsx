import { useCallback, useLayoutEffect, type ReactNode } from 'react';
import { useNavigate, useSearch } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { Users, CalendarDays, Radio } from 'lucide-react';
import { PageLayout } from '@/components/feed/PageLayout';
import { PageTabs } from '@/components/feed/PageTabs';
import { CommunitiesSkeleton, CommunityListSkeleton } from '@/components/feed/CommunitiesSkeleton';
import { markRouteArrival } from '@/components/ui/arrive';
import type { TabItem } from '@/components/ui/tabs';

/** `/communities`' tabs (the route keeps the list for `validateSearch`, so this module stays off the entry chunk). */
export type CommunitiesTab = 'communities' | 'events' | 'spaces';

/** `/communities`' page frame: its title and description over whichever tab is showing. */
export function CommunitiesShell({ children }: { children: ReactNode }) {
  const { t } = useTranslation('site');
  return (
    <PageLayout
      title={t('communities-title', { defaultValue: 'Communities' })}
      description={t('communities-subtitle', {
        defaultValue: 'Groups to join, events to RSVP to, and live rooms to drop into.',
      })}
    >
      {children}
    </PageLayout>
  );
}

/**
 * Top-of-page section switcher between the three surfaces. §16.2: this is the
 * shared `Tabs` sheet+capsule grammar (was a bare tab row buried in a
 * `surface-chrome border-b` header — the §5.45 "never in header chrome" violation
 * the owner flagged). It sits BELOW the page title, on its own floating pill,
 * exactly like /store and /services. The title itself comes from `PageLayout`
 * now rather than a capsule this page drew for itself. `?tab=` mirroring + the
 * aria-controls tabpanel wiring (idBase="communities" → `communities-tab-*` /
 * `communities-panel-*`) are unchanged; each embedded column stays header-less.
 * Shared with the pending view, so the strip is the real one from the first frame.
 */
export function CommunitiesTabs({
  active,
  prefetch,
}: {
  active: CommunitiesTab;
  /** Warm a tab's data before it is picked (the page passes it; the pending view has nothing to warm with). */
  prefetch?: (id: string) => void;
}) {
  const { t } = useTranslation('site');
  const navigate = useNavigate();

  const tabs: TabItem[] = [
    {
      id: 'communities',
      label: t('communities-tab-communities', { defaultValue: 'Communities' }),
      icon: Users,
    },
    {
      id: 'events',
      label: t('communities-tab-events', { defaultValue: 'Events' }),
      icon: CalendarDays,
    },
    { id: 'spaces', label: t('communities-tab-spaces', { defaultValue: 'Spaces' }), icon: Radio },
  ];

  const setTab = useCallback(
    (next: string) => {
      void navigate({ to: '/communities', search: { tab: next as CommunitiesTab }, replace: true });
    },
    [navigate],
  );

  return (
    <PageTabs
      tabs={tabs}
      value={active}
      onChange={setTab}
      prefetch={prefetch}
      idBase="communities"
      aria-label={t('communities-sections', { defaultValue: 'Community sections' })}
    />
  );
}

/**
 * The route's pending view: the real title and tab strip (they need no data), and under them the communities tab's
 * toolbar and list, or for the other tabs (spaces are directory items too) the list alone. In its own module so the
 * route can load it lazily: a route's pendingComponent is not split out of the route module, so a static one sat in
 * the entry chunk every page downloads.
 */
export function CommunitiesPending() {
  // Steel M9: as RoutePending does, fade the page in when this skeleton gives way to it.
  useLayoutEffect(() => () => markRouteArrival('site'), []);
  const { tab = 'communities' } = useSearch({ strict: false }) as { tab?: CommunitiesTab };
  return (
    <CommunitiesShell>
      <CommunitiesTabs active={tab} />
      {tab === 'communities' ? <CommunitiesSkeleton /> : <CommunityListSkeleton />}
    </CommunitiesShell>
  );
}
