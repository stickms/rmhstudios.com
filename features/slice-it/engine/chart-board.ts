/**
 * A board for one chart (sprint 17 03): the pure half.
 *
 * ## Which runs count
 *
 * A chart board lists the best run per player on the chart's **current** `chartHash`: an edited chart is a new board
 * (its notes changed, so the old scores are not comparable), and the panel says how many runs were played on earlier
 * revisions. A run counts when it was cleared, played alone, filed in a pool that compares like with like, and is not
 * flagged: the review queue's own threshold (`REVIEW_SUSPICION`) is the one line the game already draws between a run
 * a moderator should look at and one nobody doubts. A run with no verdict (`null`) counts.
 *
 * Only the `none` pool counts. A pool is the part of the modifier set that changes what a score means
 * (`pools.ts`), and one row per player cannot say "best on the chart as written" while a run with its notes hidden
 * competes for it. The ranked-chart rule in the score route is the same cut: only the `none` pool ever feeds a rating.
 *
 * ## Order
 *
 * Score, then accuracy, then the earlier run (then the lower run id, so two runs saved in one instant still have one
 * order). Everything that ranks goes through {@link compareRuns}; the SQL in `chart-board.server.ts` writes the same
 * four keys and a test holds that the two agree.
 *
 * ## Places and the cached answer
 *
 * The public answer is the same for every viewer, so it cannot know who the viewer blocked. It carries each row's
 * `handle` and `userId`; the viewer's private answer names the rows to drop, and {@link dropAndRenumber} closes the
 * places up. The viewer's own place is counted on the server over the same exclusions.
 */
import { REVIEW_SUSPICION } from './sharing';

/** Rows the public board lists. */
export const CHART_BOARD_SIZE = 50;

/** The pools whose runs are compared on a chart board. */
export const CHART_BOARD_POOLS: readonly string[] = ['none'];

/** A run above this suspicion is left off (the review queue's threshold). */
export const CHART_BOARD_MAX_SUSPICION = REVIEW_SUSPICION;

/** What the order needs to know about a run. `id` is a `BigInt` column: it travels as a decimal string. */
export interface RankableRun {
  id: string;
  userId: string;
  score: number;
  accuracy: number;
  /** Milliseconds since the epoch. */
  createdAt: number;
}

/** Compare two decimal-string ids without a `BigInt` literal (the island's target may not have them). */
function compareIds(a: string, b: string): number {
  if (a.length !== b.length) return a.length < b.length ? -1 : 1;
  return a < b ? -1 : a > b ? 1 : 0;
}

/** Negative when `a` ranks above `b`: higher score, then higher accuracy, then the earlier run, then the lower id. */
export function compareRuns(a: RankableRun, b: RankableRun): number {
  if (a.score !== b.score) return b.score - a.score;
  if (a.accuracy !== b.accuracy) return b.accuracy - a.accuracy;
  if (a.createdAt !== b.createdAt) return a.createdAt - b.createdAt;
  return compareIds(a.id, b.id);
}

/** One run per player (their best by {@link compareRuns}), best first. */
export function bestPerPlayer<T extends RankableRun>(runs: readonly T[]): T[] {
  const best = new Map<string, T>();
  for (const run of runs) {
    const held = best.get(run.userId);
    if (!held || compareRuns(run, held) < 0) best.set(run.userId, run);
  }
  return [...best.values()].sort(compareRuns);
}

/**
 * The place `mine` takes among `others`: one more than the number of other players whose best beats it. Players in
 * `excluded` (hidden from boards, blocked either way) and the member themselves are not counted, which is what makes
 * "my place" agree with the list the member is shown.
 */
export function placeOf<T extends RankableRun>(
  mine: RankableRun,
  others: readonly T[],
  excluded: ReadonlySet<string>,
): number {
  const counted = others.filter((run) => run.userId !== mine.userId && !excluded.has(run.userId));
  let ahead = 0;
  for (const run of bestPerPlayer(counted)) if (compareRuns(run, mine) < 0) ahead += 1;
  return ahead + 1;
}

/** The list with hidden rows taken out and the places closed up, in the order the rows came. */
export function dropAndRenumber<T extends { place: number; userId: string; handle: string | null }>(
  entries: readonly T[],
  hidden: { handles: readonly string[]; userIds: readonly string[] },
): T[] {
  const handles = new Set(hidden.handles);
  const userIds = new Set(hidden.userIds);
  return entries
    .filter((entry) => !userIds.has(entry.userId) && !(entry.handle !== null && handles.has(entry.handle)))
    .map((entry, index) => ({ ...entry, place: index + 1 }));
}
