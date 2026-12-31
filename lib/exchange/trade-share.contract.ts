/**
 * Contracts for trade-share cards (R10). Client-safe: types only, by `import type`.
 */
import { endpoint } from '@/lib/contract/endpoint';
import type { TradeCard } from '@/lib/exchange/trade-share';

/** The trade card on a post. 404 when there is none the viewer may see. */
export const postTradeApi = endpoint<{ res: TradeCard }>()({
  method: 'GET',
  path: '/api/rmharks/$id/trade',
});

/** The share page's card, by share id. `isPublic` says whether a stranger may read its post. 404 as above. */
export const tradePageApi = endpoint<{ res: { card: TradeCard; isPublic: boolean } }>()({
  method: 'GET',
  path: '/api/rmexchange/trade/$id',
});

/** The card the signed-in member would share, priced server-side from their own fills. */
export const sharePreviewApi = endpoint<{
  query: { kind: 'closed' | 'open'; symbol: string; orderId?: string | undefined };
  res: TradeCard;
}>()({
  method: 'GET',
  path: '/api/rmexchange/share/preview',
});
