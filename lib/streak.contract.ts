/**
 * Contracts for /api/streak (redesign audit C1, batch 4). Client-safe: the
 * shape mirrors `StreakState` in `lib/streak.server.ts`, which the routes return.
 */
import { endpoint } from '@/lib/contract/endpoint';

export interface StreakStateView {
  current: number;
  longest: number;
  totalCheckIns: number;
  checkedInToday: boolean;
  /** Coins granted by this call (0 if already checked in). */
  reward: number;
  freezeTokens: number;
  /** Freeze tokens consumed by this check-in to bridge missed days. */
  freezeUsed: number;
}

/** One day the member checked in ("YYYY-MM-DD", UTC) and the coins it paid. */
export interface StreakDay {
  day: string;
  coins: number;
}

export interface StreakHistoryView extends StreakStateView {
  /** The last year of check-ins, oldest first. */
  days: StreakDay[];
  /** Coins the next check-in pays: today's, or tomorrow's once today is done. */
  nextReward: number;
}

export const getStreakApi = endpoint<{
  res: StreakHistoryView;
}>()({
  method: 'GET',
  path: '/api/streak',
});

/** Today's check-in (idempotent per day). */
export const checkInStreakApi = endpoint<{
  res: StreakStateView;
}>()({
  method: 'POST',
  path: '/api/streak',
});
