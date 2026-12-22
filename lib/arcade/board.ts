/**
 * The day's Arcade board with nothing filled in: what a signed-out visitor sees, and what the page draws while a
 * member's own progress loads. Pure and client-safe: the three challenges are a function of the UTC day alone.
 */
import { arcadeDayKey, challengesForDay, type ArcadeState } from '@/lib/quests/arcade';

export type ArcadeBoard = Pick<ArcadeState, 'dayKey' | 'challenges'> & { streak: ArcadeState['streak'] | null };

export function openBoard(now: Date = new Date()): ArcadeBoard {
  const dayKey = arcadeDayKey(now);
  return {
    dayKey,
    challenges: challengesForDay(dayKey).map((c) => ({ ...c, progress: 0, completed: false, claimed: false })),
    streak: null,
  };
}
