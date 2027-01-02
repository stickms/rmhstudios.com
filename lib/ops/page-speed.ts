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
