/**
 * Synapse Storm versus — the bound on a client's running score report.
 *
 * Versus scores are the client's (the puzzles are solved in the browser), so this cannot prove a score real; it keeps
 * a report inside what a person could have done in the time the match has run. Two holes it closes, both in
 * `features/synapse-storm/server/handlers.ts`:
 *
 * - The growth check only fired for reports under 5 seconds apart, so a client that went quiet for 5 seconds could
 *   jump to any score. The per-report allowance now scales with the time since the last accepted report.
 * - `ss:finishMatch` took the final score as `max(current, claimed)` with no check, and the solved/missed counts as
 *   sent. The finish now goes through the same check; a refused finish keeps the last accepted numbers.
 *
 * On top of the per-report rule, the whole score is capped by the time since the match started, at the catalog's
 * `maxScorePerSecond` for this game, with one report's allowance of slack for the first seconds.
 *
 * Pure and import-free: the socket server bundle imports it relatively.
 */

/** Most a score may grow per {@link SS_SCORE_UPDATE_INTERVAL_MS} between accepted reports. */
export const SS_SCORE_RATE_LIMIT = 5_000;
/** The window the growth allowance is counted in. */
export const SS_SCORE_UPDATE_INTERVAL_MS = 5_000;
/** Puzzles that may be solved per window between accepted reports. */
export const SS_MAX_SOLVED_PER_WINDOW = 10;
/** The game's catalog rate (`features/synapse-storm/catalog.ts` `scoring.maxScorePerSecond`). */
export const SS_MAX_SCORE_PER_SECOND = 3_000;
/** The game's catalog ceiling (`scoring.maxScore`). */
export const SS_MAX_SCORE = 5_000_000;
/** The catalog's ceiling on the combo (`scoring.maxProgress`). */
export const SS_MAX_COMBO = 10_000;

/** What the server last accepted for one player. */
export interface SSAcceptedReport {
  score: number;
  maxCombo: number;
  puzzlesSolved: number;
  puzzlesMissed: number;
  /** When the last report was accepted (ms). */
  lastUpdateAt: number;
  /** The score of the last accepted report. */
  lastScore: number;
}

/** A report as a client sends it: anything may be missing or wrong. */
export interface SSReportPayload {
  score?: unknown;
  maxCombo?: unknown;
  puzzlesSolved?: unknown;
  puzzlesMissed?: unknown;
}

export type SSReportVerdict =
  | { ok: true; score: number; maxCombo: number; puzzlesSolved: number; puzzlesMissed: number }
  | { ok: false; reason: 'invalid' | 'decrease' | 'rate' | 'puzzle_jump' | 'ceiling' };

/** A field as sent, or the current value when it was left out; null when it is not a non-negative integer. */
function field(value: unknown, current: number): number | null {
  if (value === undefined) return current;
  return typeof value === 'number' && Number.isInteger(value) && value >= 0 ? value : null;
}

/**
 * Check one report against the last accepted one. `matchStartAt` is when the match started (after the countdown), or
 * null when the lobby has none.
 */
export function checkVersusReport(
  accepted: SSAcceptedReport,
  payload: SSReportPayload | null | undefined,
  matchStartAt: number | null,
  now: number,
): SSReportVerdict {
  const score = field(payload?.score, accepted.score);
  const maxCombo = field(payload?.maxCombo, accepted.maxCombo);
  const puzzlesSolved = field(payload?.puzzlesSolved, accepted.puzzlesSolved);
  const puzzlesMissed = field(payload?.puzzlesMissed, accepted.puzzlesMissed);
  if (score === null || maxCombo === null || puzzlesSolved === null || puzzlesMissed === null) {
    return { ok: false, reason: 'invalid' };
  }

  if (score < accepted.score) return { ok: false, reason: 'decrease' };

  // The allowance grows with the time since the last accepted report, so silence buys no more than it took.
  const elapsed = Math.max(1, now - accepted.lastUpdateAt);
  const windows = Math.max(1, Math.ceil(elapsed / SS_SCORE_UPDATE_INTERVAL_MS));
  if (score - accepted.lastScore > SS_SCORE_RATE_LIMIT * windows) return { ok: false, reason: 'rate' };
  if (puzzlesSolved - accepted.puzzlesSolved > SS_MAX_SOLVED_PER_WINDOW * windows) {
    return { ok: false, reason: 'puzzle_jump' };
  }

  // The whole score, by the time the match has run.
  const sinceStart = matchStartAt === null ? Infinity : Math.max(0, now - matchStartAt);
  const ceiling = Math.min(SS_MAX_SCORE, SS_SCORE_RATE_LIMIT + (SS_MAX_SCORE_PER_SECOND * sinceStart) / 1000);
  if (score > ceiling) return { ok: false, reason: 'ceiling' };

  return {
    ok: true,
    score,
    maxCombo: Math.min(SS_MAX_COMBO, Math.max(accepted.maxCombo, maxCombo)),
    puzzlesSolved,
    puzzlesMissed,
  };
}
