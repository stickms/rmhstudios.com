/** Hours worked from start and end times, with breaks, overtime and pay. */

export interface Shift {
  /** `HH:MM`, 24-hour. */
  start: string;
  end: string;
  breakMinutes: number;
}

const TIME = /^(\d{1,2}):(\d{2})$/;

export function parseTime(s: string): number | null {
  const m = TIME.exec(s.trim());
  if (!m) return null;
  const h = Number(m[1]);
  const min = Number(m[2]);
  return h > 23 || min > 59 ? null : h * 60 + min;
}

/** Minutes worked in a shift. An end before the start means the shift ran past midnight. Null when a time is missing or bad. */
export function shiftMinutes(shift: Shift): number | null {
  const start = parseTime(shift.start);
  const end = parseTime(shift.end);
  if (start === null || end === null) return null;
  const span = end >= start ? end - start : end + 24 * 60 - start;
  return Math.max(0, span - Math.max(0, shift.breakMinutes || 0));
}

export interface PayOptions {
  hourlyRate: number;
  /** Hours in a week beyond which pay is at the overtime multiplier. 0 turns overtime off. */
  overtimeAfterHours: number;
  overtimeMultiplier: number;
}

export interface Timecard {
  totalMinutes: number;
  regularMinutes: number;
  overtimeMinutes: number;
  pay: number;
  /** One entry per shift, in order; null where the shift is incomplete. */
  perShift: (number | null)[];
}

export function timecard(shifts: readonly Shift[], pay: PayOptions): Timecard {
  const perShift = shifts.map(shiftMinutes);
  const totalMinutes = perShift.reduce<number>((sum, m) => sum + (m ?? 0), 0);
  const limit = pay.overtimeAfterHours > 0 ? pay.overtimeAfterHours * 60 : Number.POSITIVE_INFINITY;
  const regularMinutes = Math.min(totalMinutes, limit);
  const overtimeMinutes = Math.max(0, totalMinutes - limit);
  const earned = (regularMinutes / 60) * pay.hourlyRate + (overtimeMinutes / 60) * pay.hourlyRate * pay.overtimeMultiplier;
  return { totalMinutes, regularMinutes, overtimeMinutes, pay: earned, perShift };
}

/** `7:30` for 450 minutes. */
export const formatHours = (minutes: number): string => `${Math.floor(minutes / 60)}:${String(Math.round(minutes % 60)).padStart(2, '0')}`;
