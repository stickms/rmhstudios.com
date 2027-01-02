/**
 * The med schools worker's queues, and when each runs.
 */
import { ADMIT_CURRICULUM_CRON } from '../../features/medschools/scrape/run-admit-curriculum';
import { SECONDARIES_CRON } from '../../features/medschools/scrape/run-secondaries';
import { FORECAST_CRON } from '../../features/medschools/scrape/run-forecast';

// The crons live in pg-boss (evaluated in UTC); this process consumes them. Each queue is
// `exclusive`, so one run is queued or active at a time across processes.

export const CYCLETRACK_QUEUE = 'medschools.cycletrack';
export const BACKFILL_QUEUE = 'medschools.backfill';
export const cycletrackCron = process.env.MEDSCHOOLS_CYCLETRACK_CRON?.trim() || '20 * * * *';
export const ADMIT_LIVE_QUEUE = 'medschools.admit-live';
export const INTERVIEWS_QUEUE = 'medschools.interviews';
export const ADMIT_HISTORY_QUEUE = 'medschools.admit-history';
export const ADMIT_SCHOOL_RESULTS_QUEUE = 'medschools.admit-school-results';
export const admitLiveCron = process.env.MEDSCHOOLS_ADMIT_LIVE_CRON?.trim() || '*/5 * * * *';
export const interviewsCron = process.env.MEDSCHOOLS_INTERVIEWS_CRON?.trim() || '35 4 * * *';
// Daily, off-peak, ending (about 50 min for the 1500-profile cap) before the interviews walk at 04:35.
export const admitHistoryCron = process.env.MEDSCHOOLS_ADMIT_HISTORY_CRON?.trim() || '10 3 * * *';
// Daily, off-peak, after the history run (03:10, up to 150 min) and the interviews walk (04:35).
export const admitSchoolResultsCron = process.env.MEDSCHOOLS_ADMIT_SCHOOL_RESULTS_CRON?.trim() || '50 5 * * *';
export const ADMIT_FORUMS_QUEUE = 'medschools.admit-forums';
// Every 3 hours, UTC: 0 3 6 9 12 15 18 21. Fetching runs at any hour; the model reads only off-peak (the 03, 06 and 09
// weekday runs look and hold). Persisted minimum interval 2.5 h, so a deploy never fires an extra one.
export const admitForumsCron = process.env.MEDSCHOOLS_ADMIT_FORUMS_CRON?.trim() || '0 */3 * * *';
export const ADMIT_CURRICULUM_QUEUE = 'medschools.admit-curriculum';
// Saturday 02:25 UTC, off-peak; the persisted minimum interval is 6 days, so a deploy or a duplicate never spends the request twice.
export const admitCurriculumCron = process.env.MEDSCHOOLS_ADMIT_CURRICULUM_CRON?.trim() || ADMIT_CURRICULUM_CRON;
export const SDN_LIVE_QUEUE = 'medschools.sdn-live';
export const SDN_BACKFILL_QUEUE = 'medschools.sdn-backfill';
export const SDN_INTERVIEWS_QUEUE = 'medschools.sdn-interviews';
export const SECONDARIES_QUEUE = 'medschools.secondaries';
export const RMH_PUBLISH_QUEUE = 'medschools.rmh-publish';
export const FORECAST_QUEUE = 'medschools.forecast';
// Daily 06:40 UTC (spec section 8): after the 00:05 snapshot and the overnight Admit and SDN runs.
export const forecastCron = process.env.MEDSCHOOLS_FORECAST_CRON?.trim() || FORECAST_CRON;
export const sdnLiveCron = process.env.MEDSCHOOLS_SDN_LIVE_CRON?.trim() || '20 12 * * *';
// Monthly safety net: the live tick queues the real walk, this one covers a missed tick and the budget reset (1st, UTC).
export const sdnBackfillCron = process.env.MEDSCHOOLS_SDN_BACKFILL_CRON?.trim() || '15 0 1 * *';
// Monday just before DeepSeek's 06:00 UTC peak; the job uses no model anyway.
export const sdnInterviewsCron = process.env.MEDSCHOOLS_SDN_INTERVIEWS_CRON?.trim() || '50 5 * * 1';
// Sunday and Wednesday 05:35 UTC; the job uses no model, so DeepSeek's peak hours do not matter. Persisted minimum interval 60 h.
export const secondariesCron = process.env.MEDSCHOOLS_SECONDARIES_CRON?.trim() || SECONDARIES_CRON;
// Yearly no-op safety net: a finished backfill records an OK no-op, an unfinished one resumes.
export const BACKFILL_CRON = '0 0 1 1 *';
