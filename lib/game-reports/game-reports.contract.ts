/** The two endpoints the game writes to and the admin page's reads (docs/game-reports.md). */
import type { z } from 'zod';
import { endpoint } from '@/lib/contract/endpoint';
import type {
  GameReport,
  gameReportsQuery,
  resolveGameReportBody,
} from '@/lib/game-reports/schema';

export interface GameReportGroup {
  id: string;
  kind: string;
  message: string;
  topFrame: string;
  count: number;
  /** `[version, reports]`, the newest version first. */
  versionCounts: [string, number][];
  firstSeenAt: string;
  lastSeenAt: string;
  firstVersion: string;
  lastVersion: string;
  resolved: boolean;
  regressed: boolean;
  /** The newest report of the group, scrubbed. */
  sample: GameReport;
}

export interface GameReportList {
  /** Every version a kept group has, the newest first. */
  versions: string[];
  groups: GameReportGroup[];
}

/** Answers 204, no body. */
export const sendGameReport = endpoint<{ body: GameReport; res: unknown }>()({
  method: 'POST',
  path: '/api/game/reports',
});
export const listGameReports = endpoint<{
  query: z.infer<typeof gameReportsQuery>;
  res: GameReportList;
}>()({
  method: 'GET',
  path: '/api/admin/game-reports',
});
export const resolveGameReport = endpoint<{
  body: z.infer<typeof resolveGameReportBody>;
  res: { ok: boolean };
}>()({ method: 'PATCH', path: '/api/admin/game-reports' });
