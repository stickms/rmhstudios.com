import { db } from '@/lib/db.server';
import { DYNAMIC_ROUTES, EXCLUDED_ROUTES, STATIC_ROUTES, catalogRoutes } from '@/lib/sitemap';
import { getRumRouteLabel, type RumMetricName } from '@/lib/rum-slo';
import { speedBucket } from './page-speed';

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

let pages: Set<string> | null = null;
/** The first segment of every page the site has. Anything else a beacon names is `(other)`, so rows stay bounded. */
function sitePages(): Set<string> {
  return (pages ??= new Set(
    [
      ...[...STATIC_ROUTES, ...catalogRoutes()].map((entry) => entry.loc),
      ...Object.keys(EXCLUDED_ROUTES),
      ...Object.keys(DYNAMIC_ROUTES),
    ].map(getRumRouteLabel),
  ));
}

export function recordPageSpeed(sample: {
  route: string;
  device: string | undefined;
  metric: RumMetricName;
  value: number;
}): void {
  const day = new Date().toISOString().slice(0, 10);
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
