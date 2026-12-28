/** The Today and Streaks tabs of /progress as route-seeded queries: the check-in, the coin wheel and the day's puzzles. */
import type { QueryClient } from '@tanstack/react-query';
import { contractQuery } from '@/lib/route/route-query';
import { getStreakApi } from '@/lib/streak.contract';
import { getTodayApi } from '@/lib/today.contract';
import { getWheelApi } from '@/lib/wheel/wheel.contract';

const STALE = 30_000;

/** Signed in only. */
export const streakQuery = () => contractQuery(['today', 'streak'], getStreakApi, undefined, { staleTime: STALE });
/** Public: a signed-out visitor reads the prizes and their odds. */
export const wheelQuery = () => contractQuery(['today', 'wheel'], getWheelApi, undefined, { staleTime: STALE });
/** Signed in only. */
export const todaySummaryQuery = () =>
  contractQuery(['today', 'summary'], getTodayApi, undefined, { staleTime: STALE });

/** After anything that counts toward the day: read it again here, on the Progress tab and in the shell's margin. */
export function refreshToday(queryClient: QueryClient): Promise<unknown> {
  return Promise.all(
    [['today'], ['progress'], ['shell-margin-today']].map((queryKey) => queryClient.invalidateQueries({ queryKey })),
  );
}
