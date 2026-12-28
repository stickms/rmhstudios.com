import { useQueryClient } from '@tanstack/react-query';
import { api } from '@/lib/contract/client';
import { checkInStreakApi, type StreakHistoryView, type StreakStateView } from '@/lib/streak.contract';
import { checkInReward } from '@/lib/streaks/reward';
import { refreshToday, streakQuery } from '@/lib/today.queries';

/** The streak once today's sheet is on it. */
export function withToday(before: StreakHistoryView, after: StreakStateView, day: string): StreakHistoryView {
  const coins = after.reward || checkInReward(after.current);
  return {
    ...after,
    days: before.days.some((d) => d.day === day) ? before.days : [...before.days, { day, coins }],
    nextReward: checkInReward(after.current + 1),
  };
}

/** `book` asks the server for the check-in; `show` puts its answer on the page, when the sheet has landed. */
export function useCheckIn(day: string, streak: StreakHistoryView | null) {
  const queryClient = useQueryClient();
  return {
    book: () => api(checkInStreakApi),
    show: (after: StreakStateView) => {
      queryClient.setQueryData(streakQuery().queryKey, (was: StreakHistoryView | undefined) => {
        const before = was ?? streak;
        return before ? withToday(before, after, day) : was;
      });
      void refreshToday(queryClient);
    },
  };
}
