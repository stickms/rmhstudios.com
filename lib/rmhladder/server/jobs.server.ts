/**
 * What the public ladder pages read and the one thing they write, shared by the routes' server functions and the
 * endpoints the Rust pages are drawn from (/api/rmhladder/front, /api/rmhladder/jobs).
 */
import { db } from '@/lib/db.server';
import { getJobDetail, getOverview, listJobs, type ListJobsFilters, type QueriesDb } from './queries';
import { setJobAction, type ActionsDb, type JobActionValue } from './actions';

// The real client satisfies the structural interfaces at runtime; TypeScript's parameter variance does not allow a
// direct assignment.
const queriesDb = db as unknown as QueriesDb;
const actionsDb = db as unknown as ActionsDb;

/** The front page's counts and two quick lists. Admin counts only for an account the database says is one. */
export async function readFrontLedger(userId: string | null) {
  const adminRow = userId
    ? await db.user.findUnique({ where: { id: userId }, select: { isAdmin: true } })
    : null;
  const isAdmin = adminRow?.isAdmin === true;
  const [overview, top, expiring] = await Promise.all([
    getOverview(queriesDb, userId, { includeAdminStats: isAdmin }),
    listJobs(queriesDb, userId, { sort: 'relevance', take: 8 }),
    listJobs(queriesDb, userId, { preset: 'expiring', sort: 'deadline', take: 8 }),
  ]);
  return {
    overview,
    topRows: top.rows,
    expiringRows: expiring.rows,
    isAdmin,
    isAuthenticated: Boolean(userId),
  };
}

export async function readJobs(userId: string | null, filters: ListJobsFilters) {
  return listJobs(queriesDb, userId, filters);
}

/** One job as this viewer may see it, or null. */
export async function readJob(userId: string | null, jobId: string) {
  return getJobDetail(queriesDb, userId, jobId);
}

export async function trackJob(userId: string, jobId: string, action: JobActionValue) {
  return setJobAction(actionsDb, userId, jobId, action);
}
