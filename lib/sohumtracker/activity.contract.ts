/** Contracts for the Sohum tracker (redesign audit C1, batch 7). Client-safe. */
import { endpoint } from '@/lib/contract/endpoint';
import type {
  PunchCard,
  SleepPattern,
  Projection,
  WatchRecord,
  WeekComparison,
} from '@/lib/sohumtracker/analytics';
import type {
  WatchDayDTO,
  WatchStateDTO,
  WatchSummaryDTO,
  WatchTotalsDTO,
} from '@/lib/sohumtracker/types';

export const getWatchActivityApi = endpoint<{
  query: {
    days: number;
  };
  res: WatchStateDTO;
}>()({
  method: 'GET',
  path: '/api/sohumtracker/activity',
});

/** The dossier with the figures derived from its days: what the server-drawn page is made from. */
export const getWatchViewApi = endpoint<{
  res: {
    state: WatchStateDTO;
    description: string;
    projection: Projection;
    records: WatchRecord[];
    comparison: WeekComparison;
    sleep: SleepPattern;
    punch: PunchCard;
  };
}>()({
  method: 'GET',
  path: '/api/sohumtracker/view',
});

export const getWatchDayApi = endpoint<{
  query: { date: string };
  res: {
    day: WatchDayDTO;
    week: WatchSummaryDTO | null;
    month: WatchSummaryDTO | null;
    prevKey: string | null;
    nextKey: string | null;
    description: string;
  };
}>()({
  method: 'GET',
  path: '/api/sohumtracker/day',
});

export const getWatchPeriodApi = endpoint<{
  query: { kind: 'week' | 'month'; key: string };
  res: {
    periodKey: string;
    days: WatchDayDTO[];
    totals: WatchTotalsDTO;
    summary: WatchSummaryDTO | null;
    prevKey: string | null;
    nextKey: string | null;
    description: string;
  };
}>()({
  method: 'GET',
  path: '/api/sohumtracker/period',
});
