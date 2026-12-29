/**
 * The Store's Cards and Products tabs, as the Rust page asks for them. Client-safe: types only.
 */
import type { Tier } from '@/lib/entitlements/tiers';
import { endpoint } from '@/lib/contract/endpoint';
import type { MarketGroup } from '@/lib/cards/market-types';
import type { LatestProduct } from '@/lib/listings/views';

/** The cheapest offer per trading card. */
export const getStoreCardsApi = endpoint<{
  res: { groups: (MarketGroup & { cardTitle: string })[] };
}>()({
  method: 'GET',
  path: '/api/store/cards',
});

/** The newest products on sale across every storefront. */
export const getStoreProductsApi = endpoint<{
  res: { products: LatestProduct[] };
}>()({
  method: 'GET',
  path: '/api/store/products',
});

/** The viewer's plan; null when signed out. */
export const getStoreMembershipApi = endpoint<{
  res: { tier: Tier | null };
}>()({
  method: 'GET',
  path: '/api/store/membership',
});
