/** The two endpoints the game writes to and the admin page's reads (docs/game-reports.md). */
import type { z } from 'zod';
import { endpoint } from '@/lib/contract/endpoint';
import type {
  GamePlay,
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

export interface GamePlayStats {
  /** Sessions and minutes of each version, the newest first. Never filtered. */
  versions: { version: string; sessions: number; minutes: number }[];
  /** Averages over the sessions of each preset. */
  presets: {
    preset: string;
    sessions: number;
    fps: number;
    slow: number;
    crew: number;
    planet: number;
  }[];
  /** The guide as a funnel: the steps in the order of their median playing time. */
  steps: { step: string; finished: number; medianSeconds: number }[];
}

/** Answers 204, no body. */
export const sendGamePlay = endpoint<{ body: GamePlay; res: unknown }>()({
  method: 'POST',
  path: '/api/game/play',
});
export const readGamePlay = endpoint<{
  query: z.infer<typeof gameReportsQuery>;
  res: GamePlayStats;
}>()({
  method: 'GET',
  path: '/api/admin/game-reports/play',
});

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
