/**
 * What the med schools worker reads from its environment: which sources run, their budgets and their time limits.
 */
import { personSecretOf } from '../../features/medschools/scrape/person-secret';
import { parseProfileFields } from '../../features/medschools/scrape/adapters/admit/profile-fields';

// Operators can turn the hourly queue and the bootstrap backfill off with env.
export const CYCLETRACK_ENABLED = process.env.MEDSCHOOLS_CYCLETRACK_ENABLED !== 'false';

// R12-style flag for both Admit crons. Only an explicit manual runNow({ manual: true }) bypasses it.
export const ADMIT_ENABLED = process.env.MEDSCHOOLS_ADMIT_ENABLED !== 'false';

// R12-style flag for the three SDN crons, the live tick's backfill queueing and nothing else (bootstrap queues no SDN
// run). Only an explicit manual runNow({ manual: true }) bypasses it. Alias seeding is not gated by it.
export const SDN_ENABLED = process.env.MEDSCHOOLS_SDN_ENABLED !== 'false';

// Switches the secondaries cron off on its own. Each of its two passes is also behind its source's flag (ADMIT_ENABLED for the
// Admit page, SDN_ENABLED for the SDN page). Only a manual run bypasses these.
export const SECONDARIES_ENABLED = process.env.MEDSCHOOLS_SECONDARIES_ENABLED !== 'false';
// The forum secondary-prompt extractor (a second, off-peak model call inside the SDN live and backfill reads) has its own
// switch; it is on by default and only needs a DeepSeek key, like the event extraction it rides on.
export const SECONDARIES_FORUM_ENABLED = process.env.MEDSCHOOLS_SECONDARIES_FORUM_ENABLED !== 'false';

// Switches the Admit curriculum cron off on its own (it is also behind MEDSCHOOLS_ADMIT_ENABLED). Only a manual run bypasses it.
export const ADMIT_CURRICULUM_ENABLED = process.env.MEDSCHOOLS_ADMIT_CURRICULUM_ENABLED !== 'false';

// Switches the Admit forums cron off on its own (it is also behind MEDSCHOOLS_ADMIT_ENABLED). Only a manual run bypasses it.
export const ADMIT_FORUMS_ENABLED = process.env.MEDSCHOOLS_ADMIT_FORUMS_ENABLED !== 'false';

/** A positive integer from env, else the default. */
export function intEnv(name: string, dflt: number): number {
  const n = Number(process.env[name]);
  return Number.isInteger(n) && n > 0 ? n : dflt;
}
/** Queue expiries (seconds). A run in flight past its expiry is treated as hung (guard.ts); a run ends itself earlier. */
export const ADMIT_LIVE_EXPIRY_S = 20 * 60;
export const INTERVIEWS_EXPIRY_S = 3 * 60 * 60;
export const ADMIT_HISTORY_EXPIRY_S = 3 * 60 * 60;
export const ADMIT_SCHOOL_RESULTS_EXPIRY_S = 3 * 60 * 60;
export const INTERVIEWS_RUN_DEADLINE_MS = 150 * 60_000;
export const ADMIT_HISTORY_RUN_DEADLINE_MS = 150 * 60_000;
// The tick runs the daily pass and then, while owed, the one-time past pass: each ends itself at 80 min, so both fit the 3 h expiry.
export const ADMIT_SCHOOL_RESULTS_RUN_DEADLINE_MS = 80 * 60_000;
export const SDN_MAX_LLM_CALLS = intEnv('MEDSCHOOLS_SDN_MAX_LLM_CALLS', 40);
export const SDN_BACKFILL_MAX_LLM_CALLS = intEnv('MEDSCHOOLS_SDN_BACKFILL_MAX_LLM_CALLS', 150);
export const SDN_LIVE_EXPIRY_S = 25 * 60;
export const SDN_BACKFILL_EXPIRY_S = 3 * 60 * 60;
export const SDN_INTERVIEWS_EXPIRY_S = 60 * 60;
// Two passes of about 240 pages at 3-4 s each is under 35 min; the run ends itself a minute before this expires.
export const SECONDARIES_EXPIRY_S = 75 * 60;
export const RMH_PUBLISH_EXPIRY_S = 10 * 60;
export const FORECAST_EXPIRY_S = 20 * 60;
export const ADMIT_FORUMS_EXPIRY_S = 40 * 60;
// One request and a few hundred small writes; the run ends itself at ADMIT_CURRICULUM_MAX_RUNTIME_MS, long before this.
export const ADMIT_CURRICULUM_EXPIRY_S = 15 * 60;
export const ADMIT_FORUMS_RUN_DEADLINE_MS = 30 * 60_000;
export const ADMIT_FORUMS_MAX_REQUESTS = intEnv('MEDSCHOOLS_ADMIT_FORUMS_MAX_REQUESTS', 80);
export const ADMIT_FORUMS_MAX_LLM_CALLS = intEnv('MEDSCHOOLS_ADMIT_FORUMS_MAX_LLM_CALLS', 60);
export const ADMIT_HISTORY_MAX_PROFILES = intEnv('MEDSCHOOLS_ADMIT_HISTORY_MAX_PROFILES', 600);

/** The dedupe hashes are keyed with this; an Admit job without it would store unkeyed, guessable hashes. */
/** The member pseudonym's key: MEDSCHOOLS_PERSON_SECRET, else derived from the dedupe secret (nothing extra to set). */
export const PERSON_SECRET = personSecretOf(process.env);
/** Capture the configured Admit profile fields under the member pseudonym (on unless MEDSCHOOLS_PERSON_PROFILE_ENABLED=false). */
export const PERSON_PROFILE_ENABLED = process.env.MEDSCHOOLS_PERSON_PROFILE_ENABLED !== 'false';
/** Fields the owner listed by hand (`MEDSCHOOLS_ADMIT_PROFILE_FIELDS`); when empty the discovered list is used. */
export const EXPLICIT_PROFILE_FIELDS = parseProfileFields(process.env.MEDSCHOOLS_ADMIT_PROFILE_FIELDS);
export const secretOk = () => (process.env.MEDSCHOOLS_DEDUPE_SECRET ?? '').length >= 16;

/** Docker's default stop grace is 10s; give up waiting on a run well inside it. */
export const SHUTDOWN_DEADLINE_MS = (() => {
  const n = Number(process.env.MEDSCHOOLS_SHUTDOWN_DEADLINE_MS);
  return Number.isInteger(n) && n > 0 ? n : 8_000;
})();
