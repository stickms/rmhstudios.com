/**
 * What the card pages are drawn from: the community market, one card's market, the inventory and trade offers. The
 * React loaders call the same server functions; the Rust pages ask these. Client-safe: types only.
 */
import { endpoint } from '@/lib/contract/endpoint';
import type { CardMarketData } from '@/lib/cards/market-types';
import type { TradeInventories } from '@/lib/cards/trade-types';
import type { InventoryData } from '@/lib/cards/types';
import type { PersonRef } from '@/lib/games/community-types';

export const getCardMarketApi = endpoint<{
  query: { foil?: string };
  res: CardMarketData;
}>()({
  method: 'GET',
  path: '/api/games/market/card/$gameId/$cardIndex',
});

export const getInventoryApi = endpoint<{ res: InventoryData }>()({
  method: 'GET',
  path: '/api/games/inventory',
});

export const getTradeComposerApi = endpoint<{
  res: { partner: PersonRef; inventories: TradeInventories };
}>()({
  method: 'GET',
  path: '/api/games/trades/composer/$id',
});
