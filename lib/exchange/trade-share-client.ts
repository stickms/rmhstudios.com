/** Client calls for trade-share cards (kept out of the .tsx: see useeffect-fetch-ratchet). */
import { api } from '@/lib/contract/client';
import { orFallback } from '@/lib/errors/settle';
import { postTradeApi, sharePreviewApi } from '@/lib/exchange/trade-share.contract';
import { createRMHarkApi } from '@/lib/feed/compose-assist.contract';
import type { TradeCard } from '@/lib/exchange/trade-share';

/** The card on a post, or null when there is none the viewer may see (an outage is reported, not swallowed). */
export function fetchPostTrade(postId: string): Promise<TradeCard | null> {
  return orFallback(api(postTradeApi, { params: { id: postId } }), null, { source: 'rmexchange:post-trade' });
}

export type TradeRef = { kind: 'closed'; symbol: string; orderId: string } | { kind: 'open'; symbol: string };

/** The card the signed-in member would share. Throws an `HttpError` (with `.status`) on failure. */
export function fetchSharePreview(ref: TradeRef): Promise<TradeCard> {
  return api(sharePreviewApi, { query: ref });
}

/** Post the trade to the feed through the ordinary post-creation path. Answers the new post's id. */
export async function postTradeShare(ref: TradeRef, caption: string, showAmount: boolean): Promise<{ id: string }> {
  const item = await api(createRMHarkApi, {
    body: { content: caption, trade: { ...ref, showAmount } },
    headers: { 'Idempotency-Key': crypto.randomUUID() },
  });
  return { id: item.id };
}
