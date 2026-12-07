/** Contracts for Gabriel's Horn reads and the house-rule balancer (redesign audit C1, batch 7). Client-safe. */
import { endpoint } from '@/lib/contract/endpoint';
import type { HouseRules } from '@features/gabriels-horn/engine/house-rules';

export interface HornLeaderboardRow {
  username: string;
  wins: number;
  gamesPlayed: number;
  bestHand: number | null;
  hornsSounded: number;
  hornsWon: number;
}

export interface HouseRuleProposal {
  rules: HouseRules;
  changes: { key: string; from: string; to: string }[];
  reasoning: string;
  /** Which arm produced this — the model, or the deterministic balancer. */
  source: 'ai' | 'fallback';
}

export const hornLeaderboardApi = endpoint<{
  query: {
    limit?: number;
  };
  res: {
    rows: HornLeaderboardRow[];
  };
}>()({
  method: 'GET',
  path: '/api/gabriels-horn/leaderboard',
});

/** Ask the balancer (model, or the deterministic fallback) to propose rule changes. */
export const proposeHouseRuleApi = endpoint<{
  body: {
    prompt: string;
    current: unknown;
    state: unknown;
  };
  res: HouseRuleProposal;
}>()({
  method: 'POST',
  path: '/api/gabriels-horn/house-rule',
});

/** The signed-in player's career table-read (a guest gets 401). */
export const getTableReadApi = endpoint<{
  res: {
    career: Record<string, number> | null;
  };
}>()({
  method: 'GET',
  path: '/api/gabriels-horn/table-read',
});
