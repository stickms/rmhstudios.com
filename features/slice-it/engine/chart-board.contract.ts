/**
 * Contracts for a chart's board (sprint 17 03). Client-safe: types only.
 *
 * Two endpoints so the public answer can be cached: the top rows are the same for everyone, and what depends on the
 * viewer (their own row and place, the rows they must not see) is the second, private one.
 */
import { endpoint } from '@/lib/contract/endpoint';

/** One row of a chart's board. `runId` is a `BigInt` column sent as a string. */
export interface ChartBoardEntry {
  place: number;
  userId: string;
  name: string;
  /** Null for an account with no handle; the row then has no link. */
  handle: string | null;
  image: string | null;
  runId: string;
  score: number;
  accuracy: number;
  maxCombo: number;
  achievedAt: string;
  /** A public replay of this player's on this chart, when one exists. */
  replayId: string | null;
}

export interface ChartBoardDto {
  chartId: string;
  /** The top rows, at most 50, one per player, best first. Hidden and banned players are not in them. */
  entries: ChartBoardEntry[];
  /** Cleared single-player runs played on earlier revisions of the chart (the board starts again on an edit). */
  earlierRuns: number;
}

export interface MyChartBoardDto {
  chartId: string;
  /** The viewer's own best row and place, or null when they have no counting run on the current revision. */
  me: ChartBoardEntry | null;
  /** Handles among the public rows that the viewer blocked or is blocked by: the client drops them. */
  hiddenHandles: string[];
  /** The same rows by account id, for a row whose player has no handle. */
  hiddenUserIds: string[];
}

export const getChartBoardApi = endpoint<{
  res: ChartBoardDto;
}>()({
  method: 'GET',
  path: '/api/slice-it/charts/$id/board',
});

export const getMyChartBoardApi = endpoint<{
  res: MyChartBoardDto;
}>()({
  method: 'GET',
  path: '/api/slice-it/charts/$id/board/me',
});
