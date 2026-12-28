/** Coins for the check-in that brings a streak to `streak` days: 5, and 2 more for each full week, up to 25. */
export function checkInReward(streak: number): number {
  return Math.min(25, 5 + Math.floor((Math.max(1, streak) - 1) / 7) * 2);
}

/** Coins to buy one streak freeze, and the most a member can hold at once. */
export const FREEZE_COST = 150;
export const MAX_FREEZE_TOKENS = 3;
