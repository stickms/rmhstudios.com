/** ISO 8601 durations (`P1Y2M3DT4H5M6S`, `PT90M`, `P2W`) and plain seconds. */

export interface DurationParts {
  years: number;
  months: number;
  weeks: number;
  days: number;
  hours: number;
  minutes: number;
  seconds: number;
}

const RE = /^P(?:(\d+(?:[.,]\d+)?)Y)?(?:(\d+(?:[.,]\d+)?)M)?(?:(\d+(?:[.,]\d+)?)W)?(?:(\d+(?:[.,]\d+)?)D)?(?:T(?:(\d+(?:[.,]\d+)?)H)?(?:(\d+(?:[.,]\d+)?)M)?(?:(\d+(?:[.,]\d+)?)S)?)?$/;

export function parseIsoDuration(input: string): DurationParts | null {
  const text = input.trim().toUpperCase();
  const m = RE.exec(text);
  if (!m || text === 'P' || text.endsWith('T')) return null;
  const n = (i: number) => (m[i] === undefined ? 0 : Number(m[i]?.replace(',', '.')));
  return { years: n(1), months: n(2), weeks: n(3), days: n(4), hours: n(5), minutes: n(6), seconds: n(7) };
}

export const SECONDS = { year: 31_556_952, month: 2_629_746, week: 604_800, day: 86_400, hour: 3_600, minute: 60 } as const;

/** Total seconds, counting a year as 365.2425 days and a month as a twelfth of that. */
export function totalSeconds(p: DurationParts): number {
  return (
    p.years * SECONDS.year +
    p.months * SECONDS.month +
    p.weeks * SECONDS.week +
    p.days * SECONDS.day +
    p.hours * SECONDS.hour +
    p.minutes * SECONDS.minute +
    p.seconds
  );
}

/** Whether the duration uses years or months, whose length in seconds is an average, not exact. */
export const isApproximate = (p: DurationParts): boolean => p.years > 0 || p.months > 0;

/** Split seconds into days, hours, minutes and seconds (no larger units, which vary in length). */
export function fromSeconds(total: number): DurationParts {
  let rest = Math.max(0, total);
  const days = Math.floor(rest / SECONDS.day);
  rest -= days * SECONDS.day;
  const hours = Math.floor(rest / SECONDS.hour);
  rest -= hours * SECONDS.hour;
  const minutes = Math.floor(rest / SECONDS.minute);
  rest -= minutes * SECONDS.minute;
  return { years: 0, months: 0, weeks: 0, days, hours, minutes, seconds: Number(rest.toFixed(3)) };
}

export function formatIsoDuration(p: DurationParts): string {
  const date = [
    p.years && `${p.years}Y`,
    p.months && `${p.months}M`,
    p.weeks && `${p.weeks}W`,
    p.days && `${p.days}D`,
  ].filter(Boolean);
  const time = [p.hours && `${p.hours}H`, p.minutes && `${p.minutes}M`, p.seconds && `${p.seconds}S`].filter(Boolean);
  if (date.length === 0 && time.length === 0) return 'PT0S';
  return `P${date.join('')}${time.length ? `T${time.join('')}` : ''}`;
}
