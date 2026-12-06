/**
 * The service levels RMH Datacenter signs, and the credit arithmetic behind them. Pure and client-safe: the SLA page's
 * calculator runs this in the browser, and `__tests__/sla.test.ts` holds the schedule to its own boundaries.
 *
 * Availability is measured per calendar month, per customer circuit or cabinet feed, from the facility's own metering.
 * A minute counts as down when BOTH the A and the B feed to a cabinet are out of tolerance at once, or when inlet air
 * leaves the contracted envelope for that minute; losing one side of a 2N pair is not an outage, because the cabinet
 * kept running, and that is the whole point of buying two.
 */

/** Power and cooling availability commitment, as a fraction. */
export const POWER_COOLING_SLA = 0.99999;
/** Blended IP transit availability on diverse ports, as a fraction. */
export const NETWORK_SLA = 1;

/** One row of the credit schedule: availability below `below` earns `credit` of the affected monthly charge. */
export interface CreditTier {
  /** Strict upper bound: this tier applies when monthly availability is below it. */
  below: number;
  /** Fraction of the affected service's monthly recurring charge credited. */
  credit: number;
}

/**
 * The schedule, worst tier last. The first tier starts below the commitment itself, so missing 99.999% by one minute
 * is a credit rather than an argument.
 */
export const CREDIT_TIERS: readonly CreditTier[] = [
  { below: 0.99999, credit: 0.1 },
  { below: 0.9999, credit: 0.25 },
  { below: 0.999, credit: 0.5 },
  { below: 0.995, credit: 1 },
];

/** Seconds in a month of `days` days. */
export function monthSeconds(days: number): number {
  return days * 24 * 60 * 60;
}

/** Availability for a month in which the service was down for `downSeconds`, clamped to 0…1. */
export function availability(downSeconds: number, days = 30): number {
  const total = monthSeconds(days);
  if (!(total > 0)) return 1;
  const down = Math.min(total, Math.max(0, Number.isFinite(downSeconds) ? downSeconds : 0));
  return 1 - down / total;
}

/** The credit, as a fraction of the affected monthly charge, for a month's availability. */
export function creditFor(avail: number): number {
  let credit = 0;
  for (const tier of CREDIT_TIERS) if (avail < tier.below) credit = tier.credit;
  return credit;
}

/** The downtime a month may hold before availability falls below `target`, in seconds. */
export function allowance(target: number, days = 30): number {
  return monthSeconds(days) * (1 - target);
}

/** Response commitments, minutes from the ticket or alarm to a named engineer working on it. */
export const RESPONSE_MINUTES = {
  p1: 15,
  p2: 60,
  noc: 15,
  emergencyNotice: 30,
} as const;
