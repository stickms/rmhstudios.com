import { db } from '@/lib/db.server';
import { classifyRumRoute, getRumThreshold, type RumMetricName } from '@/lib/rum-slo';
import {
  PERCENTILE,
  percentileOf,
  speedBucket,
  type PageSpeed,
  type PageSpeeds,
  type PageVital,
  type PercentileRow,
} from './page-speed';
import { sitePages } from './site-pages';

/**
 * Visitors' Core Web Vitals, counted into `page_speed_day` by day, page, device and bucket. Samples wait in memory and
 * are written in one statement, so a beacon never waits on the database. A restart loses at most `FLUSH_AFTER_MS` of
 * them.
 */
const FLUSH_AFTER_MS = 30_000;
/** Distinct counters held between two writes; samples that would need another one are dropped. */
const MAX_COUNTERS = 5_000;

interface Counter {
  day: string;
  route: string;
  device: string;
  metric: RumMetricName;
  bucket: number;
  samples: number;
}

let counters = new Map<string, Counter>();
let waiting = false;

export function recordPageSpeed(sample: {
  route: string;
  device: string | undefined;
  metric: RumMetricName;
  value: number;
}): void {
  const day = new Date().toISOString().slice(0, 10);
  // Anything else a beacon names is one row, so their number stays bounded.
  const route = sitePages().has(sample.route) ? sample.route : '(other)';
  const device = sample.device ?? 'unknown';
  const bucket = speedBucket(sample.metric, sample.value);
  const key = `${day} ${route} ${device} ${sample.metric} ${bucket}`;
  const counter = counters.get(key);
  if (counter) counter.samples++;
  else if (counters.size < MAX_COUNTERS)
    counters.set(key, { day, route, device, metric: sample.metric, bucket, samples: 1 });
  if (!waiting) {
    waiting = true;
    setTimeout(() => void flushPageSpeed(), FLUSH_AFTER_MS).unref();
  }
}

export async function flushPageSpeed(): Promise<void> {
  waiting = false;
  if (counters.size === 0) return;
  // Every web process locks the rows in this one order, so two writing at once cannot deadlock.
  const rows = [...counters.entries()].sort(([a], [b]) => (a < b ? -1 : 1)).map(([, counter]) => counter);
  counters = new Map();
  try {
    await db.$executeRaw`
      INSERT INTO "page_speed_day" AS p ("day", "route", "device", "metric", "bucket", "samples")
      SELECT * FROM unnest(
        ${rows.map((r) => r.day)}::date[], ${rows.map((r) => r.route)}::text[], ${rows.map((r) => r.device)}::text[],
        ${rows.map((r) => r.metric)}::text[], ${rows.map((r) => r.bucket)}::smallint[],
        ${rows.map((r) => r.samples)}::int[])
      ON CONFLICT ("day", "route", "device", "metric", "bucket")
      DO UPDATE SET "samples" = p."samples" + EXCLUDED."samples"`;
  } catch (err) {
    console.warn('[page-speed] samples lost:', (err as Error)?.message ?? err);
  }
}

/** Every page's 75th percentiles over the last `days` UTC days, today included, for one device or `all`. */
export async function readPageSpeed(days: number, device: string): Promise<PageSpeeds> {
  const from = new Date(Date.now() - (days - 1) * 86_400_000).toISOString().slice(0, 10);
  const [rows, [first]] = await Promise.all([
    db.$queryRaw<(PercentileRow & { route: string })[]>`
      WITH counted AS (
        SELECT "route", "metric", "bucket", sum("samples") AS n FROM "page_speed_day"
        WHERE "day" >= ${from}::date AND (${device}::text = 'all' OR "device" = ${device}::text)
        GROUP BY 1, 2, 3
      ), ranked AS (
        SELECT *, sum(n) OVER (PARTITION BY "route", "metric" ORDER BY "bucket") AS upto,
          sum(n) OVER (PARTITION BY "route", "metric") AS total
        FROM counted
      )
      SELECT DISTINCT ON ("route", "metric") "route", "metric", "bucket"::int AS "bucket", n::int AS "samples",
        (upto - n)::int AS "below", total::int AS "total"
      FROM ranked WHERE upto >= total * ${PERCENTILE}::float8
      ORDER BY "route", "metric", "bucket"`,
    db.$queryRaw<{ since: string | null }[]>`SELECT min("day")::text AS "since" FROM "page_speed_day"`,
  ]);
  const pages = new Map<string, PageSpeed>();
  for (const row of rows) {
    const page = pages.get(row.route) ?? { route: row.route, loads: 0, lcp: null, inp: null, cls: null, ttfb: null };
    pages.set(row.route, page);
    const vital = vitalOf(row);
    if (row.metric === 'LCP') page.lcp = vital;
    else if (row.metric === 'INP') page.inp = vital;
    else if (row.metric === 'CLS') page.cls = vital;
    else if (row.metric === 'TTFB') {
      page.ttfb = vital;
      page.loads = row.total;
    }
  }
  return {
    since: first?.since ?? null,
    pages: [...pages.values()].sort((a, b) => b.loads - a.loads || (a.route < b.route ? -1 : 1)),
  };
}

function vitalOf(row: PercentileRow & { route: string }): PageVital | null {
  const budget = getRumThreshold(classifyRumRoute(row.route), row.metric);
  if (budget === null) return null;
  const p75 = percentileOf(row);
  return { p75, budget, slow: p75 > budget };
}
