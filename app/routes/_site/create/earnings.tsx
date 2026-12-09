/**
 * /create/earnings — the creator dashboard and earnings breakdown.
 *
 * Was `/create?tab=earnings`. `noindex` because every figure on it is the
 * viewer's own: there is nothing here for an anonymous crawler to rank, and the
 * page would otherwise be indexed as an empty signed-out shell.
 */

import { createFileRoute } from '@tanstack/react-router';
import { heldBodyPending } from '@/components/ui/held-pending-route';
import { prefetchRouteQuery } from '@/lib/route/route-query';
import { creatorRedemptionsQuery, studioOverviewQuery } from '@/lib/creator/earnings.queries';
import { buildCanonical, buildMeta } from '@/lib/seo';
import { StudioDashboard } from '@/components/create/StudioDashboard';
import { EarningsTab } from '@/components/create/EarningsTab';

export const Route = createFileRoute('/_site/create/earnings')({
  head: () => ({
    meta: [
      ...buildMeta({
        title: 'Earnings | RMH Studios',
        description: 'Your creator dashboard — views, coins earned, and payouts.',
        path: '/create/earnings',
      }),
      { name: 'robots', content: 'noindex' },
    ],
    links: [buildCanonical('/create/earnings')],
  }),
  // The dashboard and the redemption form read their data here (SSR + intent preload).
  loader: async ({ context }) => {
    await Promise.all([
      prefetchRouteQuery(context.queryClient, studioOverviewQuery()),
      prefetchRouteQuery(context.queryClient, creatorRedemptionsQuery()),
    ]);
    return undefined;
  },
  component: CreateEarningsTab,
  // Rows only, under the layout's title and strip, which stay on screen through the load.
  pendingComponent: heldBodyPending,
});

function CreateEarningsTab() {
  return (
    <div className="cstudio-body space-y-[var(--site-section-gap)]">
      <StudioDashboard />
      <EarningsTab />
    </div>
  );
}
