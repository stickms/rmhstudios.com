/**
 * What the Ladder's settings, alerts, companies, health and review pages read and write. The React routes' server
 * functions and the endpoints the Rust pages use (`lib/rmhladder/api/`) both call these; each caller does its own
 * session and admin check first.
 */
import { db } from "@/lib/db.server";
import { invalidateLadderCalendarFeed } from "@/lib/rmhladder/calendar-entries.server";
import {
  detectLadderHealthAlerts,
  resolveAlertThresholds,
} from "@/lib/rmhladder/health-alerts";
import { resumeSubsystemReadiness } from "@/lib/rmhladder/resume/readiness.server";
import {
  deleteKeyword,
  setCompanyEnabled,
  setCompanyPriority,
  toggleWatchlist,
  updatePrefs,
  upsertKeyword,
  type ActionsDb,
  type PrefsPatch,
} from "@/lib/rmhladder/server/actions";
import {
  getOverview,
  getSettings,
  listCompanies,
  listReviewTasks,
  listRuns,
  listStaleSources,
  listWatchlistCompanies,
  type QueriesDb,
} from "@/lib/rmhladder/server/queries";

const queriesDb = db as unknown as QueriesDb;
const actionsDb = db as unknown as ActionsDb;

type AnyRow = Record<string, unknown>;

export async function loadSettings(userId: string) {
  const [settings, companies, savedSearches] = await Promise.all([
    getSettings(queriesDb, userId),
    listWatchlistCompanies(queriesDb),
    db.ladderSavedSearch.findMany({
      where: { userId },
      select: {
        id: true,
        name: true,
        filters: true,
        alertsOn: true,
        updatedAt: true,
      },
      orderBy: { updatedAt: "desc" },
      take: 50,
    }),
  ]);
  return { ...settings, companies, savedSearches };
}

export async function savePrefs(userId: string, patch: PrefsPatch) {
  try {
    const prefs = await updatePrefs(actionsDb, userId, patch);
    // s13-09 — the switch or the zone changed what the private feed holds: drop its 60-second cache.
    if (patch.calendarInFeed !== undefined || patch.timezone !== undefined)
      await invalidateLadderCalendarFeed(userId);
    return { ok: true as const, prefs };
  } catch (err) {
    return {
      ok: false as const,
      error: err instanceof Error ? err.message : String(err),
    };
  }
}

export type KeywordChange =
  | { kind: "upsert"; keyword: string; type: "boost" | "block"; weight: number }
  | { kind: "delete"; keyword: string; type: "boost" | "block" }
  | { kind: "watchlist"; companyId: string; on: boolean };

export async function changeKeyword(userId: string, data: KeywordChange) {
  if (data.kind === "upsert") {
    return upsertKeyword(
      actionsDb,
      userId,
      data.keyword,
      data.type,
      data.weight,
    );
  }
  if (data.kind === "delete")
    return deleteKeyword(actionsDb, userId, data.keyword, data.type);
  return toggleWatchlist(actionsDb, userId, data.companyId, data.on);
}

export async function loadCompanies(userId: string, q?: string) {
  const [companies, settings] = await Promise.all([
    listCompanies(queriesDb, { q }),
    getSettings(queriesDb, userId),
  ]);
  return { companies, watchlistCompanyIds: settings.watchlistCompanyIds };
}

export type CompanyChange =
  | { kind: "enabled"; companyId: string; enabled: boolean }
  | { kind: "priority"; companyId: string; priorityLevel: number }
  | { kind: "watchlist"; companyId: string; on: boolean };

/** Admin only: the caller has checked. */
export async function changeCompany(userId: string, data: CompanyChange) {
  if (data.kind === "enabled")
    return setCompanyEnabled(actionsDb, data.companyId, data.enabled);
  if (data.kind === "priority")
    return setCompanyPriority(actionsDb, data.companyId, data.priorityLevel);
  return toggleWatchlist(actionsDb, userId, data.companyId, data.on);
}

/** Admin only: the caller has checked. */
export async function loadHealth(userId: string) {
  const resumeReadiness = resumeSubsystemReadiness();
  const [stale, runs, overview, openMassExpiryTasks] = await Promise.all([
    listStaleSources(queriesDb),
    listRuns(queriesDb, 20),
    getOverview(queriesDb, userId, { includeAdminStats: true }),
    db.ladderReviewTask.count({
      where: { reason: "mass_expiry_suspected", status: "open" },
    }),
  ]);

  // Derive last-completed-run signals from the already-fetched runs (sorted by startedAt desc).
  const lastCompletedRun =
    (runs as AnyRow[]).find((r) => r.finishedAt != null) ?? null;
  const lastCompletedRunAt = lastCompletedRun
    ? (lastCompletedRun.finishedAt as Date)
    : null;
  const latestRun = lastCompletedRun
    ? {
        errorCount: lastCompletedRun.errorCount as number,
        discoveredCount: lastCompletedRun.discoveredCount as number,
      }
    : null;

  const alerts = detectLadderHealthAlerts({
    now: new Date(),
    lastCompletedRunAt,
    latestRun,
    openMassExpiryTasks,
    resumeReady: resumeReadiness.ready,
    thresholds: resolveAlertThresholds(),
  });

  return {
    stale,
    runs,
    openReviewTasks: overview.openReviewTasks,
    resumeReadiness,
    alerts,
  };
}

/** Admin only: the caller has checked. */
export async function loadReviewTasks(tab: "open" | "resolved") {
  const tasks = await listReviewTasks(queriesDb, { status: tab });
  return { tasks: tab === "resolved" ? tasks.slice(0, 50) : tasks };
}
