/**
 * Rebar & Rutabaga: when the doors are open, computed in the restaurant's own time (Europe/Stockholm), whatever clock
 * the guest's device keeps. Pure: `statusAt(now)` takes a Date and returns a plain description; the Visit page turns it
 * into words. The rules are the ones the copy states: doors at 17:15 and 20:30 from Wednesday to Saturday, the seatings
 * at 17:30 and 20:45 (two hours fifty minutes at the table), Tuesdays given to private dining, Sunday and Monday shut,
 * all of July, the week of midsummer and 22 December to 7 January closed.
 */
import { RESTAURANT_TZ } from './booking';

/** Doors, in minutes after midnight: first and second seating. */
export const DOORS_MIN = [17 * 60 + 15, 20 * 60 + 30] as const;
/** Seatings start 15 minutes after the doors. */
export const SEATING_START_MIN = [17 * 60 + 30, 20 * 60 + 45] as const;
/** A seating's length at the table, minutes. */
export const SEATING_LENGTH_MIN = 170;
/** Service days: Wednesday to Saturday (0 is Sunday). */
export const SERVICE_DOW: readonly number[] = [3, 4, 5, 6];

export interface Ymd {
  y: number;
  m: number;
  d: number;
}

export interface Local extends Ymd {
  /** Day of week, 0 Sunday to 6 Saturday. */
  dow: number;
  /** Minutes after midnight. */
  min: number;
}

/** The wall-clock date and time in Stockholm for an instant. Digits are read from a fixed locale, never shown. */
export function stockholmNow(now: Date): Local {
  const parts = new Intl.DateTimeFormat('en-GB', {
    timeZone: RESTAURANT_TZ,
    year: 'numeric',
    month: 'numeric',
    day: 'numeric',
    hour: 'numeric',
    minute: 'numeric',
    hourCycle: 'h23',
    weekday: 'short',
  }).formatToParts(now);
  const get = (type: string) => parts.find((p) => p.type === type)?.value ?? '';
  const dow = ['Sun', 'Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat'].indexOf(get('weekday'));
  return {
    y: Number(get('year')),
    m: Number(get('month')),
    d: Number(get('day')),
    dow,
    min: Number(get('hour')) * 60 + Number(get('minute')),
  };
}

const utcDay = (a: Ymd) => Date.UTC(a.y, a.m - 1, a.d);

/** The date `days` after `a` (calendar arithmetic, so no time zone can move it). */
export function addDays(a: Ymd, days: number): Ymd {
  const t = new Date(utcDay(a) + days * 86_400_000);
  return { y: t.getUTCFullYear(), m: t.getUTCMonth() + 1, d: t.getUTCDate() };
}

export const dayOfWeek = (a: Ymd): number => new Date(utcDay(a)).getUTCDay();

/** Midsummer Eve: the Friday from 19 to 25 June. */
export function midsummerEve(year: number): Ymd {
  for (let d = 19; d <= 25; d++) if (dayOfWeek({ y: year, m: 6, d }) === 5) return { y: year, m: 6, d };
  return { y: year, m: 6, d: 19 };
}

export type Closure = 'july' | 'midsummer' | 'winter';

/** Why the house is shut on a date for the whole day, or null if it is not. */
export function closureOn(a: Ymd): Closure | null {
  if (a.m === 7) return 'july';
  if ((a.m === 12 && a.d >= 22) || (a.m === 1 && a.d <= 7)) return 'winter';
  const eve = midsummerEve(a.y);
  // The week of midsummer: Monday to Sunday round the Eve.
  const monday = addDays(eve, -4);
  const sunday = addDays(eve, 2);
  const t = utcDay(a);
  if (t >= utcDay(monday) && t <= utcDay(sunday)) return 'midsummer';
  return null;
}

/** The next date, from `from` inclusive, on which doors open. */
export function nextServiceDay(from: Ymd): Ymd {
  let a = from;
  for (let i = 0; i < 400; i++) {
    if (SERVICE_DOW.includes(dayOfWeek(a)) && !closureOn(a)) return a;
    a = addDays(a, 1);
  }
  return a;
}

export type Status =
  /** Before the first doors on a service day. */
  | { kind: 'before'; doors: number }
  /** Doors are open, the seating `seating` (0 or 1) has not begun. */
  | { kind: 'doors'; seating: 0 | 1; start: number }
  /** A seating is under way; `next` is the start of the second seating when the first is on. */
  | { kind: 'seating'; seating: 0 | 1; next: number | null }
  /** A service day, all done: the next doors are on `next`. */
  | { kind: 'done'; next: Ymd; doors: number }
  /** Tuesday: the house is open to private dining only. */
  | { kind: 'private'; next: Ymd; doors: number }
  /** Closed for the day (Sunday or Monday), or all day by a closure. */
  | { kind: 'closed'; reason: Closure | null; next: Ymd; doors: number };

/** The status of the house at an instant. */
export function statusAt(now: Date): Status {
  const l = stockholmNow(now);
  const today: Ymd = { y: l.y, m: l.m, d: l.d };
  const nextFrom = (a: Ymd) => nextServiceDay(a);
  const closure = closureOn(today);
  if (closure) return { kind: 'closed', reason: closure, next: nextFrom(addDays(today, 1)), doors: DOORS_MIN[0] };
  if (l.dow === 2) return { kind: 'private', next: nextFrom(addDays(today, 1)), doors: DOORS_MIN[0] };
  if (!SERVICE_DOW.includes(l.dow))
    return { kind: 'closed', reason: null, next: nextFrom(addDays(today, 1)), doors: DOORS_MIN[0] };
  const [d1, d2] = DOORS_MIN;
  const [s1, s2] = SEATING_START_MIN;
  if (l.min < d1) return { kind: 'before', doors: d1 };
  if (l.min < s1) return { kind: 'doors', seating: 0, start: s1 };
  if (l.min < d2) return { kind: 'seating', seating: 0, next: s2 };
  if (l.min < s2) return { kind: 'doors', seating: 1, start: s2 };
  if (l.min < s2 + SEATING_LENGTH_MIN) return { kind: 'seating', seating: 1, next: null };
  return { kind: 'done', next: nextFrom(addDays(today, 1)), doors: d1 };
}

/** "17:15" for minutes after midnight. Latin digits on purpose: a clock face, like the sign on the door. */
export const clockText = (min: number): string =>
  `${String(Math.floor(min / 60)).padStart(2, '0')}:${String(min % 60).padStart(2, '0')}`;
