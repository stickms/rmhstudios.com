/**
 * Favourite times on the page (owner 2026-12-04): a window's minutes of the day on the school's clock, shown on the
 * reader's own clock. Pure and client-safe; the caller passes the zones (the server never knows the reader's, so the
 * page renders the school's clock first and the reader's after hydration).
 */
import { deviceTimeZoneOrUtc, getZonedParts, zonedDateKey, zonedTimeToUtc } from '@/lib/core/zoned-time';
import { forward } from '../engine/release-times';
import type { MedReleaseWindowDto } from '../release-times.contract';

/** Times are shown to the nearest 5 minutes: reports are noisy, a minute would claim more than they know. */
export const SHOWN_STEP = 5;
/** A window this narrow (after rounding) is shown as one time, "Around 2:05 PM". */
export const AROUND_MAX = 15;

export interface ShownWindow {
  /** Minutes on the school's clock, rounded outward (start down, end up) and the peak to the nearest step. */
  start: number;
  /** Minutes from `start` to the end (it may cross midnight). */
  length: number;
  peak: number;
  around: boolean;
}

export function shownWindow(w: Pick<MedReleaseWindowDto, 'start' | 'end' | 'peak'>): ShownWindow {
  const start = Math.floor(w.start / SHOWN_STEP) * SHOWN_STEP;
  const length = Math.ceil((forward(w.start, w.end) + (w.start - start)) / SHOWN_STEP) * SHOWN_STEP;
  const peak = (Math.round(w.peak / SHOWN_STEP) * SHOWN_STEP) % 1440;
  return { start, length, peak, around: length <= AROUND_MAX };
}

/** The instant a minute of the day on `zone`'s clock falls on, on the day `now` is in that zone. */
export function instantOfMinute(minute: number, zone: string, now: Date): Date {
  const today = getZonedParts(now, zone);
  return zonedTimeToUtc(
    { year: today.year, month: today.month, day: today.day, hour: Math.floor(minute / 60), minute: minute % 60 },
    zone,
  );
}

const clock = (locale: string, timeZone: string | undefined) =>
  new Intl.DateTimeFormat(locale, { hour: 'numeric', minute: '2-digit', ...(timeZone ? { timeZone } : {}) });

/** One time of day, "2:05 PM", on `timeZone`'s clock (the device's when absent). */
export function formatClock(instant: Date, locale: string, timeZone?: string): string {
  return clock(locale, timeZone).format(instant);
}

/** A window as the reader's clock shows it: "2:00 – 2:40 PM"; across midnight "11:30 PM – 12:20 AM". */
export function formatClockRange(from: Date, to: Date, locale: string, timeZone?: string): string {
  const fmt = clock(locale, timeZone);
  const zone = timeZone ?? deviceTimeZoneOrUtc();
  const day = (d: Date) => zonedDateKey(d, zone);
  // `formatRange` prints the dates when the two ends fall on different days; a time of day never needs them.
  return day(from) === day(to) && typeof fmt.formatRange === 'function'
    ? fmt.formatRange(from, to)
    : `${fmt.format(from)} – ${fmt.format(to)}`;
}

/** The zone's short name in the reader's language ("PST", "GMT+1"). */
export function zoneShortName(instant: Date, locale: string, timeZone?: string): string {
  const parts = new Intl.DateTimeFormat(locale, {
    timeZoneName: 'short',
    hour: 'numeric',
    ...(timeZone ? { timeZone } : {}),
  }).formatToParts(instant);
  return parts.find((p) => p.type === 'timeZoneName')?.value ?? '';
}

export interface WindowText {
  /** "2:00 – 2:40 PM", or the single time when `around`. */
  main: string;
  /** The peak, "2:20 PM". */
  peak: string;
  around: boolean;
}

/** A window's words on a clock: the school's (`school` zone) for the server render, the reader's after hydration. */
export function windowText(
  w: Pick<MedReleaseWindowDto, 'start' | 'end' | 'peak'>,
  schoolZone: string,
  now: Date,
  locale: string,
  readerZone?: string,
): WindowText {
  const s = shownWindow(w);
  const from = instantOfMinute(s.start, schoolZone, now);
  const to = new Date(from.getTime() + s.length * 60_000);
  const peak = formatClock(instantOfMinute(s.peak, schoolZone, now), locale, readerZone);
  return {
    main: s.around ? peak : formatClockRange(from, to, locale, readerZone),
    peak,
    around: s.around,
  };
}
