/**
 * The wallet tabs' reads, as query options shared by each panel (which reads them) and the page (which warms them from
 * the tab strip's `prefetch`, so a tab switch finds its rows already there). Kept out of the panels themselves so the
 * page can warm a tab without loading its chunk. Client-safe.
 */
import { queryOptions, type QueryClient } from '@tanstack/react-query';
import type { SavingsGoalsPayload } from '@/lib/economy/savings-goal-schema';
import type { CommunityGoalView } from '@/lib/economy/community-goal';
import type { ScheduledGiftsPayload } from '@/lib/gifting/scheduled-gift';
import { recentMonths, type StatementSummary } from '@/lib/economy/statement';
import { apiJson } from './api';

export const SAVINGS_GOALS_KEY = ['economy-plus', 'savings-goals'] as const;
export const COMMUNITY_GOALS_KEY = ['economy-plus', 'community-goals'] as const;
export const SCHEDULED_GIFTS_KEY = ['economy-plus', 'scheduled-gifts'] as const;

export interface CommunityGoalsPayload {
  goals: CommunityGoalView[];
  viewerIsAdmin: boolean;
}

export const savingsGoalsQuery = () =>
  queryOptions({
    queryKey: SAVINGS_GOALS_KEY,
    queryFn: () => apiJson<SavingsGoalsPayload>('/api/economy/savings-goals'),
    staleTime: 30_000,
  });

export const statementQuery = (month: string) =>
  queryOptions({
    queryKey: ['economy-plus', 'statement', month] as const,
    queryFn: () => apiJson<StatementSummary>(`/api/coins/statement?month=${month}`),
    staleTime: 60_000,
  });

export const communityGoalsQuery = () =>
  queryOptions({
    queryKey: COMMUNITY_GOALS_KEY,
    queryFn: () => apiJson<CommunityGoalsPayload>('/api/community-goals'),
    staleTime: 15_000,
  });

export const scheduledGiftsQuery = () =>
  queryOptions({
    queryKey: SCHEDULED_GIFTS_KEY,
    queryFn: () => apiJson<ScheduledGiftsPayload>('/api/gifts/scheduled'),
    staleTime: 30_000,
  });

/** The query a wallet tab opens on, if it has one (the Earn tab reads nothing of its own). */
/** Warms a tab's rows (each case keeps its own query type, which one union could not). Tabs without rows do nothing. */
export function prefetchWalletTab(qc: QueryClient, tab: string): void {
  switch (tab) {
    case 'goals':
      void qc.prefetchQuery(savingsGoalsQuery());
      return;
    case 'statement':
      void qc.prefetchQuery(statementQuery(recentMonths(new Date(), 1)[0]!));
      return;
    case 'community':
      void qc.prefetchQuery(communityGoalsQuery());
      return;
    case 'gifts':
      void qc.prefetchQuery(scheduledGiftsQuery());
      return;
  }
}
