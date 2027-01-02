import type { RumMetricName } from '@/lib/rum-slo';

/**
 * The buckets `page_speed_day` counts visitors' timings in. Each is 10% wider than the one before, so a percentile read
 * from the counts is within 10% of the real one. Counts, unlike percentiles, can be added up across web processes,
 * days and devices.
 *
 * Stored rows hold these numbers: changing the first edge or the step makes every older row wrong.
 */
const FIRST_EDGE = 10;
const STEP = 1.1;

/** CLS has no unit and is good below 0.1, so it is counted in ten-thousandths. */
const scaleOf = (metric: RumMetricName) => (metric === 'CLS' ? 10_000 : 1);

/** 0 holds everything up to `FIRST_EDGE`; n holds what is above `FIRST_EDGE * STEP ** (n - 1)`, up to the next edge. */
export function speedBucket(metric: RumMetricName, value: number): number {
  const scaled = value * scaleOf(metric);
  // An edge itself belongs below; the subtraction keeps a rounding error from lifting it into the next bucket.
  return scaled <= FIRST_EDGE ? 0 : Math.ceil(Math.log(scaled / FIRST_EDGE) / Math.log(STEP) - 1e-9);
}

/**
 * The value at a place inside a bucket: `share` of the way from its lower edge to its upper one. Whole milliseconds, or
 * thousandths for CLS.
 */
function bucketValue(metric: RumMetricName, bucket: number, share: number): number {
  const low = bucket === 0 ? 0 : FIRST_EDGE * STEP ** (bucket - 1);
  const high = FIRST_EDGE * STEP ** bucket;
  const scaled = low + (high - low) * share;
  return metric === 'CLS' ? Math.round(scaled / 10) / 1000 : Math.round(scaled);
}

/** The bucket that holds a page's 75th percentile: its samples, those in the buckets below it, and the page's total. */
export interface PercentileRow {
  metric: RumMetricName;
  bucket: number;
  samples: number;
  below: number;
  total: number;
}

export const percentileOf = (row: PercentileRow): number =>
  bucketValue(row.metric, row.bucket, (row.total * PERCENTILE - row.below) / row.samples);

/** Google's measure of a page: three visits in four were this fast or faster. */
export const PERCENTILE = 0.75;

export const SPEED_DAYS = ['1', '7', '28', '90'] as const;
export const SPEED_DEVICES = ['all', 'mobile', 'tablet', 'desktop'] as const;

export interface PageVital {
  /** Milliseconds, or the bare score for CLS. */
  p75: number;
  budget: number;
  slow: boolean;
}

export interface PageSpeed {
  /** The page's first path segment, or `(other)` for addresses the site does not have. */
  route: string;
  /** Loads that reported a first byte: the others have fewer samples, since not every visit taps or paints late. */
  loads: number;
  lcp: PageVital | null;
  inp: PageVital | null;
  cls: PageVital | null;
  ttfb: PageVital | null;
}

export interface PageSpeeds {
  /** The first day with any sample (`YYYY-MM-DD`), or null. */
  since: string | null;
  /** The most visited first. */
  pages: PageSpeed[];
}
