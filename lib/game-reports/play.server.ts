/**
 * Industrial Messiah's play statistics. A session is added to the sums of its day and forgotten: no row is ever written
 * for one.
 *
 * Bounded, since anybody can post: a day takes at most `MAX_DAY_ROWS` rows of sums and `MAX_DAY_STEP_ROWS` of guide
 * steps (what is already there still counts up), and a day is deleted after 400 days.
 */
import { db } from '@/lib/db.server';
import type { GamePlayStats } from './game-reports.contract';
import type { GamePlay } from './schema';
import { scrubGameText } from './scrub.server';
import { bucketOf, medianSeconds } from './stats';
import { compareVersions } from './versions';

export const MAX_DAY_ROWS = 200;
export const MAX_DAY_STEP_ROWS = 3_000;
export const PLAY_RETENTION_DAYS = 400;
const LISTED = 100;

const dayOf = (time: number) => new Date(time).toISOString().slice(0, 10);

export async function recordGamePlay(play: GamePlay, now: Date = new Date()): Promise<void> {
  const day = dayOf(now.getTime());
  const { version, minutes, fps, slow, crew, planet } = play;
  const preset = scrubGameText(play.preset).slice(0, 20).toWellFormed();
  await db.$executeRaw`
    INSERT INTO "game_play_day" AS g
      ("day", "version", "preset", "sessions", "minutes", "fpsSum", "slowSum", "crewSum", "planetSum")
    SELECT ${day}::date, ${version}::text, ${preset}::text, 1, ${minutes}::bigint, ${fps}::bigint, ${slow}::bigint,
           ${crew}::bigint, ${planet}::bigint
    WHERE EXISTS (SELECT 1 FROM "game_play_day"
                  WHERE "day" = ${day}::date AND "version" = ${version} AND "preset" = ${preset})
       OR (SELECT count(*) FROM "game_play_day" WHERE "day" = ${day}::date) < ${MAX_DAY_ROWS}::int
    ON CONFLICT ("day", "version", "preset") DO UPDATE SET
      "sessions" = g."sessions" + 1,
      "minutes" = g."minutes" + EXCLUDED."minutes",
      "fpsSum" = g."fpsSum" + EXCLUDED."fpsSum",
      "slowSum" = g."slowSum" + EXCLUDED."slowSum",
      "crewSum" = g."crewSum" + EXCLUDED."crewSum",
      "planetSum" = g."planetSum" + EXCLUDED."planetSum"`;

  // A step counts once a session. In name order, so that two sessions lock the rows in the same order.
  const finished = new Map<string, number>();
  for (const { step, at } of play.guide) if (!finished.has(step)) finished.set(step, bucketOf(at));
  if (finished.size === 0) return;
  const steps = [...finished.keys()].sort();
  const buckets = steps.map((step) => finished.get(step)!);
  await db.$executeRaw`
    INSERT INTO "game_play_step" AS s ("day", "version", "step", "bucket", "finished")
    SELECT ${day}::date, ${version}::text, t."step", t."bucket", 1
    FROM unnest(${steps}::text[], ${buckets}::int[]) AS t("step", "bucket")
    WHERE EXISTS (SELECT 1 FROM "game_play_step" x
                  WHERE x."day" = ${day}::date AND x."version" = ${version}
                    AND x."step" = t."step" AND x."bucket" = t."bucket")
       OR (SELECT count(*) FROM "game_play_step" WHERE "day" = ${day}::date) < ${MAX_DAY_STEP_ROWS}::int
    ON CONFLICT ("day", "version", "step", "bucket") DO UPDATE SET "finished" = s."finished" + 1`;
}

export async function readPlayStats(version?: string): Promise<GamePlayStats> {
  const only = version ?? null;
  const versions = await db.$queryRaw<GamePlayStats['versions']>`
    SELECT "version", sum("sessions")::float8 AS "sessions", sum("minutes")::float8 AS "minutes"
    FROM "game_play_day" GROUP BY "version"`;
  const presets = await db.$queryRaw<GamePlayStats['presets']>`
    SELECT "preset", sum("sessions")::float8 AS "sessions",
           (sum("fpsSum") / sum("sessions"))::float8 AS "fps",
           (sum("slowSum") / sum("sessions"))::float8 AS "slow",
           (sum("crewSum") / sum("sessions"))::float8 AS "crew",
           (sum("planetSum") / sum("sessions"))::float8 AS "planet"
    FROM "game_play_day"
    WHERE ${only}::text IS NULL OR "version" = ${only}::text
    GROUP BY "preset"
    ORDER BY sum("sessions") DESC, "preset"
    LIMIT ${LISTED}::int`;
  const buckets = await db.$queryRaw<{ step: string; bucket: number; finished: number }[]>`
    SELECT "step", "bucket"::int AS "bucket", sum("finished")::float8 AS "finished"
    FROM "game_play_step"
    WHERE ${only}::text IS NULL OR "version" = ${only}::text
    GROUP BY "step", "bucket"`;
  const steps = new Map<string, Map<number, number>>();
  for (const { step, bucket, finished } of buckets) {
    if (!steps.has(step)) steps.set(step, new Map());
    steps.get(step)!.set(bucket, finished);
  }
  return {
    versions: versions.sort((a, b) => compareVersions(a.version, b.version)).slice(0, LISTED),
    presets,
    steps: [...steps]
      .map(([step, counts]) => ({
        step,
        finished: [...counts.values()].reduce((sum, n) => sum + n, 0),
        medianSeconds: medianSeconds(counts),
      }))
      .sort((a, b) => b.finished - a.finished)
      .slice(0, LISTED)
      .sort((a, b) => a.medianSeconds - b.medianSeconds || (a.step < b.step ? -1 : 1)),
  };
}

export async function prunePlayStats(now: number = Date.now()): Promise<number> {
  const before = new Date(dayOf(now - (PLAY_RETENTION_DAYS - 1) * 24 * 60 * 60_000));
  const where = { day: { lt: before } };
  const days = await db.gamePlayDay.deleteMany({ where });
  const steps = await db.gamePlayStep.deleteMany({ where });
  return days.count + steps.count;
}
