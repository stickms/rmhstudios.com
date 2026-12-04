import { useLayoutEffect, type ReactNode } from 'react';
import { useTranslation } from 'react-i18next';
import { PageLayout } from '@/components/feed/PageLayout';
import { CommunitiesSkeleton } from '@/components/feed/CommunitiesSkeleton';
import { markRouteArrival } from '@/components/ui/arrive';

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
 * The route's pending view: the real frame over a layout-matched skeleton, so the page swaps in without a shift. In its
 * own module so the route can load it lazily: a route's pendingComponent is not split out of the route module, so a
 * static one sat in the entry chunk every page downloads.
 */
export function CommunitiesPending() {
  // Steel M9: as RoutePending does, fade the page in when this skeleton gives way to it.
  useLayoutEffect(() => () => markRouteArrival('site'), []);
  return (
    <CommunitiesShell>
      <CommunitiesSkeleton />
    </CommunitiesShell>
  );
}
