/**
 * What a Daily Puzzles score can be, checked before it is stored.
 *
 * `POST /api/daily-puzzles/score` (and the Discord Activity's sync) still take the result from the client: replaying
 * a run needs every mode's client to send its log, and the AI modes serve their solution to the page anyway. These
 * bounds hold a claim to what an honest run of that day's puzzle could produce:
 *
 *  - the day is a real calendar day inside the window the puzzle read serves (no back-filling a year of boards);
 *  - a score-based mode's score is at most that mode's maximum (`compute*Score` in each mode's module);
 *  - a Lights Out solve takes at least the fewest presses that day's board needs (its seed is the date, so the server
 *    rebuilds the board and solves it exactly).
 */
import { lightsOutInitialGrid } from '@/lib/game/replay';
import { getOptimalMoves } from '@/lib/lights-out/lights-out';
import { puzzleDayOf } from '@/lib/daily-puzzles/reports';
import { addDays, parseDay } from '@/lib/calendar/tz';

/** How far back a score may be saved: the same window `/api/daily-puzzles/puzzle` serves puzzles for. */
export const SCORE_MAX_PAST_DAYS = 60;

/**
 * The most each score-based mode can award (see `computeAlibiScore`, `computeOutcastScore`, `computeSpectrumScore`,
 * `computeChainlinkScore`, `computeImpostorScore`).
 */
export const DAILY_MODE_MAX_SCORE: Readonly<Record<string, number>> = {
  alibi: 150, // 100 for a first-guess solve + a 50-point time bonus
  outcast: 175, // 10 + 20 + 30 + 40 + 50, + 25 for all five
  spectrum: 150, // a perfect ordering
  chainlink: 150, // a chain of three words or fewer
  impostor: 100, // both impostors on the first guess
};

/**
 * Why a day cannot take a score, or null when it can: a real day from {@link SCORE_MAX_PAST_DAYS} before the puzzle
 * day (New York) up to `aheadDays` after it. The site's own pages send New York days (`aheadDays` 0); the Discord
 * Activity sends the player's local day, which can be one ahead.
 */
export function scoreDayRefusal(
  dateKey: string,
  nowMs: number,
  aheadDays = 0,
): 'invalid' | 'future' | 'too-old' | null {
  // `parseDay` refuses a day that does not exist (`2026-02-31`), which would otherwise sort between real ones.
  if (!parseDay(dateKey)) return 'invalid';
  const today = puzzleDayOf(nowMs);
  if (dateKey > addDays(today, aheadDays)) return 'future';
  if (dateKey < addDays(today, -SCORE_MAX_PAST_DAYS)) return 'too-old';
  return null;
}

/**
 * The fewest presses that clear the daily Lights Out board of `dateKey`, or null when the day is not a real day.
 * The board's seed is the date (`getDateSeed`: y * 10000 + m * 100 + d), exactly as the game and the Discord Activity
 * build it.
 */
export function lightsOutMinimumMoves(dateKey: string): number | null {
  const p = parseDay(dateKey);
  if (!p) return null;
  const { grid, shape } = lightsOutInitialGrid(p.y * 10_000 + p.mo * 100 + p.d);
  return getOptimalMoves(grid, shape);
}
