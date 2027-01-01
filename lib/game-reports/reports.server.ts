/**
 * Industrial Messiah's crash reports, grouped like the site's own error inbox (`lib/ops/error-inbox.server.ts`).
 *
 * Bounded: at most `MAX_REPORT_GROUPS` rows, each with one sample (the newest, no larger than the body limit) and counts
 * for at most `MAX_GROUP_VERSIONS` versions. A group not seen for 90 days is deleted, and its sample with it.
 */
import { createHash } from 'node:crypto';
import { db } from '@/lib/db.server';
import { normalizeMessage } from '@/lib/ops/schema';
import type { GameReportGroup, GameReportList } from './game-reports.contract';
import type { GameReport } from './schema';
import { scrubGameReport } from './scrub.server';
import { compareVersions } from './versions';

export const MAX_REPORT_GROUPS = 1_000;
export const MAX_GROUP_VERSIONS = 20;
export const REPORT_RETENTION_DAYS = 90;
/** Groups the admin page is given, newest first. Each may carry a sample of up to 32 KB. */
export const LISTED_GROUPS = 50;

const DAY = 24 * 60 * 60_000;

/** The kind, the first error with its numbers blurred, and where it happened first: line numbers move, the place does not. */
export function reportFingerprint(report: GameReport): string {
  const first = report.errors[0];
  return createHash('sha1')
    .update(
      `${report.kind}\n${normalizeMessage(first?.text ?? '')}\n${normalizeMessage(first?.at[0] ?? '')}`,
    )
    .digest('hex');
}

/**
 * Keep one report. In one statement: a new group only while there is room, a known one counted up, its version's count
 * added (the version with the fewest reports makes room), and a resolved one opened again as regressed.
 */
export async function recordGameReport(
  received: GameReport,
  now: Date = new Date(),
): Promise<void> {
  const report = scrubGameReport(received);
  const fingerprint = reportFingerprint(report);
  const at = now.toISOString();
  const version = report.version;
  const message = report.errors[0]?.text ?? '';
  const topFrame = report.errors[0]?.at[0] ?? '';
  await db.$executeRaw`
    INSERT INTO "game_report_group" AS g
      ("id", "fingerprint", "kind", "message", "topFrame", "firstSeenAt", "lastSeenAt",
       "firstVersion", "lastVersion", "versions", "sample")
    SELECT ${crypto.randomUUID()}::text, ${fingerprint}::text, ${report.kind}::text, ${message}::text, ${topFrame}::text,
           ${at}::timestamp, ${at}::timestamp, ${version}::text, ${version}::text,
           jsonb_build_object(${version}::text, 1), ${JSON.stringify(report)}::jsonb
    WHERE EXISTS (SELECT 1 FROM "game_report_group" WHERE "fingerprint" = ${fingerprint})
       OR (SELECT count(*) FROM "game_report_group") < ${MAX_REPORT_GROUPS}::int
    ON CONFLICT ("fingerprint") DO UPDATE SET
      "count" = LEAST(g."count"::bigint + 1, 2147483647)::int,
      "message" = EXCLUDED."message",
      "topFrame" = EXCLUDED."topFrame",
      "lastSeenAt" = EXCLUDED."lastSeenAt",
      "lastVersion" = EXCLUDED."lastVersion",
      "sample" = EXCLUDED."sample",
      "versions" = CASE
        WHEN jsonb_exists(g."versions", ${version}::text)
          THEN jsonb_set(g."versions", ARRAY[${version}::text], to_jsonb((g."versions" ->> ${version}::text)::bigint + 1))
        WHEN (SELECT count(*) FROM jsonb_object_keys(g."versions")) < ${MAX_GROUP_VERSIONS}::int
          THEN g."versions" || EXCLUDED."versions"
        ELSE (g."versions" - (SELECT "key" FROM jsonb_each_text(g."versions") ORDER BY "value"::bigint, "key" LIMIT 1))
             || EXCLUDED."versions"
      END,
      "regressedAt" = CASE WHEN g."resolvedAt" IS NOT NULL THEN EXCLUDED."lastSeenAt" ELSE g."regressedAt" END,
      "resolvedAt" = NULL`;
}

export async function listReportGroups(version?: string): Promise<GameReportList> {
  const only = version ?? null;
  const rows = await db.$queryRaw<
    (Omit<
      GameReportGroup,
      'versionCounts' | 'firstSeenAt' | 'lastSeenAt' | 'resolved' | 'regressed'
    > & {
      versions: Record<string, number>;
      firstSeenAt: Date;
      lastSeenAt: Date;
      resolvedAt: Date | null;
      regressedAt: Date | null;
    })[]
  >`
    SELECT "id", "kind", "message", "topFrame", "count", "versions", "firstSeenAt", "lastSeenAt", "firstVersion",
           "lastVersion", "resolvedAt", "regressedAt", "sample"
    FROM "game_report_group"
    WHERE ${only}::text IS NULL OR jsonb_exists("versions", ${only}::text)
    ORDER BY "lastSeenAt" DESC, "id"
    LIMIT ${LISTED_GROUPS}::int`;
  const known = await db.$queryRaw<{ version: string }[]>`
    SELECT DISTINCT jsonb_object_keys("versions") AS "version" FROM "game_report_group"`;
  return {
    versions: known.map((row) => row.version).sort(compareVersions),
    groups: rows.map(({ versions, resolvedAt, regressedAt, firstSeenAt, lastSeenAt, ...row }) => ({
      ...row,
      versionCounts: Object.entries(versions).sort(([a], [b]) => compareVersions(a, b)),
      firstSeenAt: firstSeenAt.toISOString(),
      lastSeenAt: lastSeenAt.toISOString(),
      resolved: resolvedAt !== null,
      regressed: regressedAt !== null && resolvedAt === null,
    })),
  };
}

/** Resolve (or reopen) a group; a resolved group that is reported again is flagged regressed. */
export async function setReportResolved(id: string, resolved: boolean): Promise<boolean> {
  const res = await db.gameReportGroup.updateMany({
    where: { id },
    data: resolved ? { resolvedAt: new Date(), regressedAt: null } : { resolvedAt: null },
  });
  return res.count > 0;
}

/** Runs once a day, so a day less than the promise: no sample is ever older than 90 days. */
export async function pruneReportGroups(now: number = Date.now()): Promise<number> {
  const res = await db.gameReportGroup.deleteMany({
    where: {
      lastSeenAt: { lt: new Date(now - (REPORT_RETENTION_DAYS - 1) * DAY) },
    },
  });
  return res.count;
}
