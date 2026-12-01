/** Age and birthdays on plain calendar dates (no time zone or clock involved). */

import { calendarDifference, daysInMonth, formatPlainDate, fromDayNumber, toDayNumber, weekday, type PlainDate } from '@/lib/toolbox/date-calc';

export interface AgeResult {
  years: number;
  months: number;
  days: number;
  totalDays: number;
  totalWeeks: number;
  totalMonths: number;
  /** The weekday the person was born on, 0 = Sunday. */
  bornWeekday: number;
}

/** Age on `on`, or null if the birth date is after it. */
export function ageOn(birth: PlainDate, on: PlainDate): AgeResult | null {
  const totalDays = toDayNumber(on) - toDayNumber(birth);
  if (totalDays < 0) return null;
  const { years, months, days } = calendarDifference(birth, on);
  return {
    years,
    months,
    days,
    totalDays,
    totalWeeks: Math.floor(totalDays / 7),
    totalMonths: years * 12 + months,
    bornWeekday: weekday(birth),
  };
}

/** The date of a birthday in `year`. A 29 February birthday falls on 1 March in a year with no 29 February. */
export function birthdayIn(birth: PlainDate, year: number): PlainDate {
  if (birth.month === 2 && birth.day === 29 && daysInMonth(year, 2) < 29) return { year, month: 3, day: 1 };
  return { year, month: birth.month, day: birth.day };
}

/** The next birthday on or after `from`, with how many days away it is and the age it marks. */
export function nextBirthday(birth: PlainDate, from: PlainDate): { date: PlainDate; inDays: number; turning: number } {
  let date = birthdayIn(birth, from.year);
  if (toDayNumber(date) < toDayNumber(from)) date = birthdayIn(birth, from.year + 1);
  return { date, inDays: toDayNumber(date) - toDayNumber(from), turning: date.year - birth.year };
}

/** Today as a plain date in the given UTC offset in minutes (the browser's `getTimezoneOffset()` negated). */
export function todayFrom(nowMs: number, offsetMinutes: number): PlainDate {
  return fromDayNumber(Math.floor((nowMs + offsetMinutes * 60_000) / 86_400_000));
}

export { formatPlainDate };
