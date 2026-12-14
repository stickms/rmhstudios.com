/**
 * The daily shop's query, shared by the panel that reads it and the Store's tab strip that warms it before the Daily
 * tab is picked (`warmDailyTab`), so the tab opens on today's rows instead of their pending view.
 */
import type { QueryClient } from '@tanstack/react-query';
import type { DailyShopView } from '@/lib/shop/daily-shop';
import { apiJson } from './api';

export const DAILY_KEY = ['economy-plus', 'daily-shop'] as const;

export const dailyShopQuery = () => ({
  queryKey: DAILY_KEY,
  queryFn: () => apiJson<DailyShopView>('/api/shop/daily'),
  staleTime: 30_000,
});

/** Fetch the Daily tab's code and today's shop ahead of the tab, once the strip asks. */
export function warmDailyTab(queryClient: QueryClient): void {
  void import('./DailyShopPanel');
  void queryClient.prefetchQuery(dailyShopQuery());
}
