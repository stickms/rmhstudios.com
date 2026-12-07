/**
 * The fare meter on the tariff page: the reading, the receipt lines and the seven-segment digits, all derived from
 * `fareBreakdown` (lib/rideshare/geo), the sum the ride app and the server charge. Pure and client-safe so a test can
 * hold it equal to the app's own number over a grid of trips.
 */
import { FARE_RATES, fareBreakdown, type FareBreakdown } from '@/lib/rideshare/geo';

export const METER_DEFAULT = { km: 8, minutes: 18 } as const;
export const METER_LIMITS = { km: [1, 40], minutes: [1, 90] } as const;

export interface MeterReading {
  /** The app's own breakdown for the same trip. */
  breakdown: FareBreakdown;
  /** The three terms before the class multiplier, in cents. */
  flagCents: number;
  distanceCents: number;
  timeCents: number;
  subtotalCents: number;
  multiplier: number;
  /** What the rider pays: always `breakdown.totalCents`. */
  totalCents: number;
  /** True when the minimum fare, not the sum, set the total. */
  minimumApplied: boolean;
}

export function meterReading(km: number, minutes: number, classId: string): MeterReading {
  const breakdown = fareBreakdown(km * 1000, minutes * 60, classId);
  const flagCents = FARE_RATES.baseCents;
  const distanceCents = Math.round(FARE_RATES.perKmCents * km);
  const timeCents = Math.round(FARE_RATES.perMinCents * minutes);
  const subtotalCents = flagCents + distanceCents + timeCents;
  return {
    breakdown,
    flagCents,
    distanceCents,
    timeCents,
    subtotalCents,
    multiplier: breakdown.multiplier,
    totalCents: breakdown.totalCents,
    minimumApplied: Math.round(subtotalCents * breakdown.multiplier) < FARE_RATES.minimumCents,
  };
}

/** Lit segments of each digit on a seven-segment display (a top, b upper right, c lower right, d bottom, e lower left, f upper left, g middle). */
export const SEGMENTS: Record<string, string> = {
  '0': 'abcdef',
  '1': 'bc',
  '2': 'abged',
  '3': 'abgcd',
  '4': 'fgbc',
  '5': 'afgcd',
  '6': 'afgedc',
  '7': 'abc',
  '8': 'abcdefg',
  '9': 'abcdfg',
};

/**
 * The display's cells for a total: `places` digits with the decimal point before the last two. Leading zeros are
 * blank (`null`) but the dollars digit is always shown. A total too big for the display saturates at all nines.
 */
export function meterDigits(totalCents: number, places = 6): (string | null)[] {
  const cap = 10 ** places - 1;
  const s = String(Math.min(Math.max(0, Math.round(totalCents)), cap)).padStart(3, '0').padStart(places, '\0');
  return [...s].map((c, i) => (c === '\0' && i < places - 3 ? null : c));
}
