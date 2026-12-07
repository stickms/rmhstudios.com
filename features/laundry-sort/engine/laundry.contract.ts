/** Contract for the solo Laundry Sort score submit (redesign audit C1, batch 10). Client-safe. */
import type { z } from 'zod';
import { endpoint } from '@/lib/contract/endpoint';
import type { laundryScoreBody } from './score-schema';

export interface LeaderboardRow {
  username: string;
  highScore: number;
  gamesPlayed: number;
  versusWins: number;
  versusPlayed: number;
  versusBest: number;
  bestCombo: number;
  totalSorted: number;
}

export const submitLaundryScoreApi = endpoint<{
  body: z.infer<typeof laundryScoreBody>;
  res: {
    ok: true;
    personalBest: boolean;
    /** False when the run was assisted and so kept off the board. */
    ranked: boolean;
  };
}>()({
  method: 'POST',
  path: '/api/laundry-sort/score',
});

export const laundryLeaderboardApi = endpoint<{
  query: {
    mode?: 'solo' | 'versus';
    limit?: number;
  };
  res: LeaderboardRow[];
}>()({
  method: 'GET',
  path: '/api/laundry-sort/leaderboard',
});
