/**
 * The one-off `admit-profile-schema` job: ONE GraphQL introspection request for the profile type, so the owner can see
 * which profile fields exist before writing `MEDSCHOOLS_ADMIT_PROFILE_FIELDS`. The result (type name and every field
 * with whether it can be configured and why not) is stored on the run's `stats`; nothing else is written and no person
 * data is involved. The request goes through the Admit host: spacing, robots.txt, the daily budget and the three-strike
 * halt all apply. The worker runs it once at start when `MEDSCHOOLS_ADMIT_PROFILE_SCHEMA=1` and logs where to read it.
 *
 * Never throws. A reply without the profile type, or an introspection the server refuses, fails the run.
 */
import { AdmitResponseError, createAdmitClient } from './adapters/admit';
import { parseProfileFields } from './adapters/admit/profile-fields';
import type { ProfileIntrospection } from './adapters/admit/introspect';
import type { PoliteHost } from './http';
import { brief, closeStaleRuns } from './run-support';
import type { Logger, MedPrisma } from './types';

export const ADMIT_PROFILE_SCHEMA_JOB = 'admit-profile-schema';

/** True until one run of the job finished OK: the worker queues it at start while owed (and capture needs the list). */
export async function admitProfileSchemaOwed(prisma: MedPrisma): Promise<boolean> {
  const rows = await prisma.medSourceRun.findMany({ where: { source: 'ADMIT', job: ADMIT_PROFILE_SCHEMA_JOB } });
  return !rows.some((r) => r.status === 'OK');
}

/**
 * The profile fields the worker reads when the owner listed none: the `auto` fields of the newest OK schema run (plain
 * scalar or enum fields that are not identifying and not a sensitive category), re-checked against the identifier rules
 * here so a tampered row cannot widen the query. Empty until a run succeeded.
 */
export async function loadAutoProfileFields(prisma: MedPrisma): Promise<string[]> {
  const rows = (await prisma.medSourceRun.findMany({
    where: { source: 'ADMIT', job: ADMIT_PROFILE_SCHEMA_JOB, status: 'OK' },
  })) as Array<{ startedAt?: Date | string | null; stats?: unknown }>;
  const newest = [...rows].sort(
    (a, b) => new Date(b.startedAt ?? 0).getTime() - new Date(a.startedAt ?? 0).getTime(),
  )[0];
  const fields = (newest?.stats as { fields?: unknown } | undefined)?.fields;
  if (!Array.isArray(fields)) return [];
  const names = fields.flatMap((f) =>
    f &&
    typeof f === 'object' &&
    (f as { auto?: unknown }).auto === true &&
    typeof (f as { name?: unknown }).name === 'string'
      ? [(f as { name: string }).name]
      : [],
  );
  return parseProfileFields(names.join(','));
}

export interface AdmitProfileSchemaDeps {
  prisma: MedPrisma;
  host: PoliteHost;
  shouldStop(): boolean;
  log: Logger;
  now?: () => Date;
}

export interface AdmitProfileSchemaSummary {
  runId: string;
  status: 'OK' | 'FAILED';
  typeName: string | null;
  fields: number;
  configurable: number;
  requests: number;
}

export async function runAdmitProfileSchema(
  deps: AdmitProfileSchemaDeps,
  opts: { trigger: 'MANUAL' | 'BOOTSTRAP' },
): Promise<AdmitProfileSchemaSummary> {
  const { prisma, host, log } = deps;
  const now = deps.now ?? (() => new Date());
  const summary: AdmitProfileSchemaSummary = {
    runId: '',
    status: 'FAILED',
    typeName: null,
    fields: 0,
    configurable: 0,
    requests: 0,
  };
  await closeStaleRuns(prisma, 'ADMIT', ADMIT_PROFILE_SCHEMA_JOB, now, log);
  let run: { id: string };
  try {
    run = await prisma.medSourceRun.create({
      data: {
        source: 'ADMIT',
        job: ADMIT_PROFILE_SCHEMA_JOB,
        trigger: opts.trigger,
        status: 'RUNNING',
        startedAt: now(),
      },
    });
  } catch (e) {
    log.error(`admit-profile-schema: could not open run: ${brief(e)}`);
    return summary;
  }
  summary.runId = run.id;

  const session = host.session();
  let error: string | null = null;
  let found: ProfileIntrospection | null = null;
  try {
    if (!deps.shouldStop()) found = await createAdmitClient(session, { secret: '', now }).introspectProfile();
    else error = 'stopped before the request';
  } catch (e) {
    error = brief(e);
    if (!(e instanceof AdmitResponseError)) log.error(`admit-profile-schema: ${error}`);
  }
  summary.requests = session.requests;
  if (found) {
    summary.status = 'OK';
    summary.typeName = found.typeName;
    summary.fields = found.fields.length;
    summary.configurable = found.fields.filter((f) => f.keep).length;
  }
  try {
    await prisma.medSourceRun.update({
      where: { id: run.id },
      data: {
        status: summary.status,
        finishedAt: now(),
        stats: found
          ? { typeName: found.typeName, fields: found.fields, requests: summary.requests }
          : { requests: summary.requests },
        error,
      },
    });
  } catch (e) {
    log.error(`admit-profile-schema: could not close run: ${brief(e)}`);
  }
  log.info(
    `admit-profile-schema: ${summary.status} type=${summary.typeName ?? '-'} fields=${summary.fields} configurable=${summary.configurable} requests=${summary.requests}; the field list is on med_source_run [${summary.runId}] stats`,
  );
  return summary;
}
