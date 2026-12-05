import { lazy } from 'react';
import { ArrivalSuspense } from '@/components/ui/arrive';
import { DailyShopPending } from './DailyShopPending';

// The daily shop, bundles and loadouts are a separate chunk, fetched only when
// the store's Daily tab opens. The split lives here rather than in the route
// module because routes import their page statically (docs/performance, FOUC
// contract) — this wrapper is what the route imports.
const DailyShopPanel = lazy(() => import('./DailyShopPanel'));

export function DailyTab({ signedIn }: { signedIn: boolean }) {
  // The fallback is the panel's own loading view (today's real rows and chrome), so the panel does not fade in over
  // it as a whole (wrap={false}); it fades in only each row's buttons when the daily-shop answer lands.
  return (
    <ArrivalSuspense wrap={false} fallback={<DailyShopPending signedIn={signedIn} />}>
      <DailyShopPanel signedIn={signedIn} />
    </ArrivalSuspense>
  );
}
