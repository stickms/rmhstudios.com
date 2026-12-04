import { lazy } from 'react';
import { ArrivalSuspense } from '@/components/ui/arrive';

// The card, its fetch and its chart load only for posts that HAVE a trade: the feed card is in the client entry, so a
// normal post pays nothing.
const TradeShareEmbed = lazy(() => import('./TradeShareEmbed'));

export function TradeShareCardLazy({ postId }: { postId: string }) {
  return (
    <ArrivalSuspense>
      <TradeShareEmbed postId={postId} />
    </ArrivalSuspense>
  );
}
