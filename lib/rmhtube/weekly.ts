/**
 * Weekly RMHTube watch parties — the pure rules (client-safe, no Prisma).
 *
 * A weekly party is one `RmhTubeRoom` row that moves itself on: once an occurrence is more than four hours past,
 * the hourly `tube-weekly-advance` job gives it next week's `scheduledFor` (the same wall-clock time in the host's
 * zone, so 8 pm stays 8 pm across daylight saving). This file decides from numbers alone what the next occurrence
 * is, whether a room is due to move, whether the series is over, and which occurrences fall in a calendar window.
 * The database work is `weekly.server.ts`; the strings are the components' (this file returns data, never copy).
 */
import type { ICSEvent } from '@/lib/events-ics';
import { CALENDAR_DURATION_MS, partyToIcsEvent, type PartyCalendarInput } from '@/lib/rmhtube/parties';
import {
  addDays,
  dayOf,
  dayString,
  isValidTimeZone,
  parseDay,
  wallTimeOf,
  wallToUtcMs,
  zoneOffsetMs,
} from '@/lib/calendar/tz';

const HOUR = 60 * 60_000;
const DAY = 24 * HOUR;

/** An occurrence this far past its start has finished: the job moves the room on. */
export const ADVANCE_AFTER_MS = 4 * HOUR;
/** A series may be set to end at most this far ahead. */
export const MAX_REPEAT_AHEAD_MS = 366 * DAY;
/** The zone a weekly party falls back to when it has none stored (an exact seven days). */
export const FALLBACK_TZ = 'UTC';
/** Occurrences one calendar window may list for a single party (a year of weeks, with room to spare). */
export const MAX_OCCURRENCES_PER_PARTY = 60;
/** The hourly job moves at most this many public and this many private rooms per run. */
export const ADVANCE_BATCH = 200;

export interface WeeklyRoom {
  repeatWeekly: boolean;
  scheduledFor: Date | null;
  repeatUntil: Date | null;
  repeatTz: string | null;
  moderatedAt: Date | null;
}

/** The stored zone when it is a real one, else UTC. */
export function zoneOf(tz: string | null | undefined): string {
  return tz && isValidTimeZone(tz) ? tz : FALLBACK_TZ;
}

/**
 * `startMs` plus one week, at the same wall-clock time in `tz`.
 *
 * The one time that cannot be kept is a time the spring-forward skips (02:30 on the night New York's clocks jump from
 * 02:00 to 03:00): that week's party starts just after the gap, at 03:30, in every zone (`wallToUtcMs` alone lands
 * west-of-UTC zones before the gap, an hour early). Only `scheduledFor` is stored, so later weeks keep 03:30 until the
 * host edits the time back. An ambiguous fall-back time takes its first occurrence.
 */
export function plusOneWeek(startMs: number, tz: string | null | undefined): number {
  const zone = zoneOf(tz);
  const wall = wallTimeOf(startMs, zone);
  const day = addDays(dayString(wall.y, wall.mo, wall.d), 7);
  const parsed = parseDay(day);
  if (!parsed) return startMs + 7 * DAY;
  const target = { y: parsed.y, mo: parsed.mo, d: parsed.d, h: wall.h, mi: wall.mi };
  const at = wallToUtcMs(target, zone);
  const got = wallTimeOf(at, zone);
  if (got.d === target.d && got.h === target.h && got.mi === target.mi) return at;
  // In the gap: read the wall time with the offset from before the change, which lands just after it.
  const asUtc = Date.UTC(target.y, target.mo - 1, target.d, target.h, target.mi, 0);
  return asUtc - Math.min(zoneOffsetMs(at - 3 * HOUR, zone), zoneOffsetMs(at + 3 * HOUR, zone));
}

/**
 * The first weekly occurrence after `startMs` that is still ahead of `nowMs`. Normally that is exactly one week on;
 * a room the job missed for weeks skips the dates nobody could have joined rather than replaying them one hour apart.
 */
export function nextOccurrence(startMs: number, tz: string | null | undefined, nowMs: number): number {
  let next = plusOneWeek(startMs, tz);
  // A year of weeks is the most a series can span (see MAX_REPEAT_AHEAD_MS); the bound only guards a bad zone.
  for (let i = 0; i < 120 && next <= nowMs; i++) next = plusOneWeek(next, tz);
  return next;
}

export type AdvancePlan =
  | { kind: 'wait' }
  | { kind: 'advance'; next: Date }
  /** The next occurrence would fall after `repeatUntil`: the room stops repeating and stays a past party. */
  | { kind: 'end' };

/** What the job does with a room right now. */
export function planAdvance(room: WeeklyRoom, now: Date): AdvancePlan {
  if (!room.repeatWeekly || room.moderatedAt !== null || room.scheduledFor === null) return { kind: 'wait' };
  const start = room.scheduledFor.getTime();
  if (now.getTime() <= start + ADVANCE_AFTER_MS) return { kind: 'wait' };
  const next = nextOccurrence(start, room.repeatTz, now.getTime());
  if (room.repeatUntil !== null && next > room.repeatUntil.getTime()) return { kind: 'end' };
  return { kind: 'advance', next: new Date(next) };
}

export type RepeatCheck = 'ok' | 'before-start' | 'too-far' | 'no-zone';

/**
 * Whether a series' settings are allowed: a real zone, and an end date that is not before the first occurrence and
 * at most a year from now.
 */
export function checkRepeat(
  input: { repeatTz: string | null | undefined; repeatUntil: Date | null | undefined },
  startMs: number,
  nowMs: number,
): RepeatCheck {
  if (!input.repeatTz || !isValidTimeZone(input.repeatTz)) return 'no-zone';
  if (input.repeatUntil) {
    const until = input.repeatUntil.getTime();
    if (!Number.isFinite(until) || until < startMs) return 'before-start';
    if (until > nowMs + MAX_REPEAT_AHEAD_MS) return 'too-far';
  }
  return 'ok';
}

/** The last instant of the calendar day `day` (`YYYY-MM-DD`) in `tz`: what "until" means when a host picks a date. */
export function endOfDayMs(day: string, tz: string | null | undefined): number | null {
  const parsed = parseDay(day);
  if (!parsed) return null;
  const nextDay = parseDay(addDays(day, 1));
  if (!nextDay) return null;
  return wallToUtcMs({ y: nextDay.y, mo: nextDay.mo, d: nextDay.d, h: 0, mi: 0 }, zoneOf(tz)) - 1;
}

/** The calendar day `ms` falls on in `tz` (`YYYY-MM-DD`), for a date input. */
export function dayInZone(ms: number, tz: string | null | undefined): string {
  return dayOf(ms, zoneOf(tz));
}

/**
 * The starts of a weekly party inside [fromMs, toMs]: its current `scheduledFor` and each week after it, up to
 * `repeatUntil`. A calendar feed writes no RRULE, so each start is its own entry.
 */
export function occurrencesBetween(
  room: Pick<WeeklyRoom, 'repeatWeekly' | 'scheduledFor' | 'repeatUntil' | 'repeatTz'>,
  fromMs: number,
  toMs: number,
): Date[] {
  if (room.scheduledFor === null) return [];
  const out: Date[] = [];
  let at = room.scheduledFor.getTime();
  const until = room.repeatUntil?.getTime() ?? Number.POSITIVE_INFINITY;
  for (let i = 0; i < MAX_OCCURRENCES_PER_PARTY && at <= toMs; i++) {
    if (at > until) break;
    if (at >= fromMs) out.push(new Date(at));
    if (!room.repeatWeekly) break;
    at = plusOneWeek(at, room.repeatTz);
  }
  return out;
}

/** The stable calendar UID of one occurrence of a weekly party. */
export const occurrenceUid = (roomId: string, startMs: number): string => `tube-${roomId}-${startMs}`;

/**
 * The calendar entries for a party. A one-off party is the single entry it always was (`partyToIcsEvent`); a weekly
 * one is one entry per occurrence in [fromMs, toMs] under `tube-<roomId>-<ms>`, because the feed writes no RRULE. A
 * weekly party's closed stamp is the reminder job's tidy-up of a finished occurrence, not a cancellation (cancelling
 * the series turns `repeatWeekly` off), so its entries are never marked cancelled.
 */
export function partyIcsEvents(
  party: PartyCalendarInput,
  origin: string,
  fallbackName: string,
  fromMs: number,
  toMs: number,
): ICSEvent[] {
  if (!party.repeatWeekly) return [partyToIcsEvent(party, origin, fallbackName)];
  const base = partyToIcsEvent({ ...party, closedAt: null }, origin, fallbackName);
  return occurrencesBetween(
    {
      repeatWeekly: true,
      scheduledFor: party.scheduledFor,
      repeatUntil: party.repeatUntil ?? null,
      repeatTz: party.repeatTz ?? null,
    },
    fromMs,
    toMs,
  ).map((startsAt) => ({
    ...base,
    id: occurrenceUid(party.roomId, startsAt.getTime()),
    startsAt,
    endsAt: new Date(startsAt.getTime() + CALENDAR_DURATION_MS),
  }));
}
