/** A post's trade card (R10), fetched when it nears the viewport. A card the viewer may not see renders nothing. */
import { useEffect, useState } from 'react';
import { useArrival } from '@/components/ui/arrive';
import { useNearViewport } from '@/hooks/useNearViewport';
import { TradeShareCard } from '@/components/feed/TradeShareCard';
import { fetchPostTrade } from '@/lib/exchange/trade-share-client';
import type { TradeCard } from '@/lib/exchange/trade-share';
import { cn } from '@/lib/utils';

export default function TradeShareEmbed({ postId }: { postId: string }) {
  const { ref, visible } = useNearViewport<HTMLDivElement>('400px 0px');
  const [card, setCard] = useState<TradeCard | null>(null);
  const arrival = useArrival(card !== null);
  useEffect(() => {
    if (!visible) return;
    let cancelled = false;
    // Another post's card never shows here while this one's loads.
    setCard(null);
    void fetchPostTrade(postId).then((c) => {
      if (!cancelled) setCard(c);
    });
    return () => {
      cancelled = true;
    };
  }, [visible, postId]);
  return (
    <div ref={ref} className={cn(card && 'mt-3', arrival)}>
      {card && <TradeShareCard card={card} />}
    </div>
  );
}
