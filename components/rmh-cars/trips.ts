/**
 * The three reference trips the model pages and the tariff board price with the
 * live tariff (`fareBreakdown`), and their labels.
 */
import type { TFunction } from 'i18next';

/** Distance in metres, driving time in seconds. */
export const SAMPLE_TRIPS = [
  { id: 'short', meters: 3000, seconds: 8 * 60 },
  { id: 'cross-town', meters: 8000, seconds: 18 * 60 },
  { id: 'airport', meters: 20000, seconds: 35 * 60 },
] as const;

export type SampleTripId = (typeof SAMPLE_TRIPS)[number]['id'];

/** A literal switch, so each label's default reaches `locales/en/`. */
export function tripLabel(t: TFunction | ((key: string, o: { defaultValue: string }) => string), id: SampleTripId): string {
  const tt = t as (key: string, o: { defaultValue: string }) => string;
  return id === 'short'
    ? tt('trip-short', { defaultValue: '3 km, 8 min' })
    : id === 'cross-town'
      ? tt('trip-cross-town', { defaultValue: '8 km, 18 min' })
      : tt('trip-airport', { defaultValue: '20 km, 35 min' });
}
