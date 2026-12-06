import { describe, expect, it } from 'vitest';
import {
  ADVANCE_AFTER_MS,
  checkRepeat,
  dayInZone,
  endOfDayMs,
  nextOccurrence,
  occurrenceUid,
  occurrencesBetween,
  partyIcsEvents,
  planAdvance,
  plusOneWeek,
  type WeeklyRoom,
} from '@/lib/rmhtube/weekly';

/** Weekly watch parties (s17-11): the pure rules — next occurrence across daylight saving, when to advance, when to stop. */

const utc = (y: number, mo: number, d: number, h = 0, mi = 0) => Date.UTC(y, mo - 1, d, h, mi, 0);
const iso = (ms: number) => new Date(ms).toISOString();

describe('plusOneWeek: the same wall time in the host’s zone', () => {
  it('is exactly seven days in UTC', () => {
    expect(iso(plusOneWeek(utc(2027, 3, 13, 20), 'UTC'))).toBe('2027-03-20T20:00:00.000Z');
    expect(iso(plusOneWeek(utc(2027, 3, 13, 20), null))).toBe('2027-03-20T20:00:00.000Z');
    // A stored zone that no longer resolves falls back to UTC rather than throwing.
    expect(iso(plusOneWeek(utc(2027, 3, 13, 20), 'Not/AZone'))).toBe('2027-03-20T20:00:00.000Z');
  });

  it('New York: 8 pm stays 8 pm across spring forward (14 March 2027) and fall back (7 November 2027)', () => {
    // Saturday 13 March 20:00 EST (UTC-5) -> Saturday 20 March 20:00 EDT (UTC-4): seven days minus one hour in UTC.
    expect(iso(plusOneWeek(utc(2027, 3, 14, 1), 'America/New_York'))).toBe('2027-03-21T00:00:00.000Z');
    // Saturday 6 November 20:00 EDT -> Saturday 13 November 20:00 EST: seven days plus one hour.
    expect(iso(plusOneWeek(utc(2027, 11, 7, 0), 'America/New_York'))).toBe('2027-11-14T01:00:00.000Z');
  });

  it('London: 8 pm stays 8 pm across the clocks going forward (28 March 2027) and back (31 October 2027)', () => {
    expect(iso(plusOneWeek(utc(2027, 3, 27, 20), 'Europe/London'))).toBe('2027-04-03T19:00:00.000Z');
    expect(iso(plusOneWeek(utc(2027, 10, 30, 19), 'Europe/London'))).toBe('2027-11-06T20:00:00.000Z');
  });

  it('a week with no change in the clocks is exactly seven days in either zone', () => {
    const start = utc(2027, 6, 5, 18, 30);
    expect(plusOneWeek(start, 'America/New_York') - start).toBe(7 * 24 * 3_600_000);
    expect(plusOneWeek(start, 'Europe/London') - start).toBe(7 * 24 * 3_600_000);
  });

  it('Adelaide (southern hemisphere, half-hour zone): 8 pm stays 8 pm as the clocks go back (4 April) and forward (3 October 2027)', () => {
    // Thursday 1 April 20:00 ACDT (UTC+10:30) -> Thursday 8 April 20:00 ACST (UTC+9:30): seven days plus one hour.
    expect(iso(plusOneWeek(utc(2027, 4, 1, 9, 30), 'Australia/Adelaide'))).toBe('2027-04-08T10:30:00.000Z');
    // Thursday 30 September 20:00 ACST -> Thursday 7 October 20:00 ACDT: seven days minus one hour.
    expect(iso(plusOneWeek(utc(2027, 9, 30, 10, 30), 'Australia/Adelaide'))).toBe('2027-10-07T09:30:00.000Z');
  });

  it('a wall time the spring-forward skips starts just after the gap, in every zone, and later weeks keep it', () => {
    // Sunday 7 March 02:30 EST; 14 March 02:30 does not exist in New York (02:00 jumps to 03:00): 03:30 EDT.
    const ny = plusOneWeek(utc(2027, 3, 7, 7, 30), 'America/New_York');
    expect(iso(ny)).toBe('2027-03-14T07:30:00.000Z');
    // Only scheduledFor is stored, so the week after stays at 03:30 (documented on plusOneWeek).
    expect(iso(plusOneWeek(ny, 'America/New_York'))).toBe('2027-03-21T07:30:00.000Z');
    // London 01:30 on 28 March (01:00 jumps to 02:00): 02:30 BST. Adelaide 02:30 on 3 October: 03:30 ACDT.
    expect(iso(plusOneWeek(utc(2027, 3, 21, 1, 30), 'Europe/London'))).toBe('2027-03-28T01:30:00.000Z');
    expect(iso(plusOneWeek(utc(2027, 9, 25, 17), 'Australia/Adelaide'))).toBe('2027-10-02T17:00:00.000Z');
  });
});

describe('nextOccurrence', () => {
  it('is one week on for a room the job runs on time', () => {
    expect(iso(nextOccurrence(utc(2027, 1, 24, 20), 'UTC', utc(2027, 1, 30, 12)))).toBe('2027-01-31T20:00:00.000Z');
  });

  it('skips the weeks a stalled job missed and lands on the first date still ahead', () => {
    expect(iso(nextOccurrence(utc(2027, 1, 3, 20), 'UTC', utc(2027, 1, 30, 12)))).toBe('2027-01-31T20:00:00.000Z');
    expect(iso(nextOccurrence(utc(2027, 1, 3, 20), 'UTC', utc(2027, 2, 1, 12)))).toBe('2027-02-07T20:00:00.000Z');
  });
});

describe('planAdvance', () => {
  const room = (over: Partial<WeeklyRoom> = {}): WeeklyRoom => ({
    repeatWeekly: true,
    scheduledFor: new Date(utc(2027, 1, 24, 20)),
    repeatUntil: null,
    repeatTz: 'UTC',
    moderatedAt: null,
    ...over,
  });
  const at = (offsetMs: number) => new Date(utc(2027, 1, 24, 20) + offsetMs);

  it('waits until the occurrence is more than four hours past', () => {
    expect(planAdvance(room(), at(0)).kind).toBe('wait');
    expect(planAdvance(room(), at(ADVANCE_AFTER_MS)).kind).toBe('wait');
    expect(planAdvance(room(), at(ADVANCE_AFTER_MS + 1)).kind).toBe('advance');
  });

  it('moves a due room one week on', () => {
    const plan = planAdvance(room(), at(5 * 3_600_000));
    expect(plan.kind === 'advance' && plan.next.toISOString()).toBe('2027-01-31T20:00:00.000Z');
  });

  it('never moves a removed room, a one-off party or a room with no date', () => {
    const late = at(24 * 3_600_000);
    expect(planAdvance(room({ moderatedAt: new Date(utc(2027, 1, 25)) }), late).kind).toBe('wait');
    expect(planAdvance(room({ repeatWeekly: false }), late).kind).toBe('wait');
    expect(planAdvance(room({ scheduledFor: null }), late).kind).toBe('wait');
  });

  it('stops after repeatUntil: the date on repeatUntil still runs, the week after does not', () => {
    const until = new Date(utc(2027, 1, 31, 23, 59));
    const late = at(5 * 3_600_000);
    // 31 January 20:00 is on the last day: one more occurrence.
    expect(planAdvance(room({ repeatUntil: until }), late).kind).toBe('advance');
    // From 31 January, the next date is 7 February, after the end.
    const second = room({ repeatUntil: until, scheduledFor: new Date(utc(2027, 1, 31, 20)) });
    expect(planAdvance(second, new Date(utc(2027, 2, 1, 2))).kind).toBe('end');
  });
});

describe('checkRepeat', () => {
  const now = utc(2027, 1, 30, 12);
  const start = utc(2027, 2, 1, 20);

  it('needs a real zone', () => {
    expect(checkRepeat({ repeatTz: 'America/New_York', repeatUntil: null }, start, now)).toBe('ok');
    expect(checkRepeat({ repeatTz: null, repeatUntil: null }, start, now)).toBe('no-zone');
    expect(checkRepeat({ repeatTz: 'Mars/Olympus', repeatUntil: null }, start, now)).toBe('no-zone');
  });

  it('holds an end date between the first party and a year ahead', () => {
    const zone = 'UTC';
    expect(checkRepeat({ repeatTz: zone, repeatUntil: new Date(start - 1) }, start, now)).toBe('before-start');
    expect(checkRepeat({ repeatTz: zone, repeatUntil: new Date(start) }, start, now)).toBe('ok');
    expect(checkRepeat({ repeatTz: zone, repeatUntil: new Date(now + 366 * 86_400_000) }, start, now)).toBe('ok');
    expect(checkRepeat({ repeatTz: zone, repeatUntil: new Date(now + 367 * 86_400_000) }, start, now)).toBe('too-far');
  });
});

describe('end of a day in a zone', () => {
  it('is the last millisecond of the day the host picked, in the host’s zone', () => {
    expect(iso(endOfDayMs('2027-03-14', 'UTC')!)).toBe('2027-03-14T23:59:59.999Z');
    // New York is on EDT after 14 March 02:00, so the day ends at 03:59:59.999 UTC the next day.
    expect(iso(endOfDayMs('2027-03-14', 'America/New_York')!)).toBe('2027-03-15T03:59:59.999Z');
    expect(endOfDayMs('not-a-day', 'UTC')).toBeNull();
  });

  it('round-trips with the day the dialog shows', () => {
    const end = endOfDayMs('2027-11-07', 'America/New_York')!;
    expect(dayInZone(end, 'America/New_York')).toBe('2027-11-07');
  });
});

describe('occurrencesBetween and the calendar entries', () => {
  const weekly = {
    repeatWeekly: true,
    scheduledFor: new Date(utc(2027, 3, 6, 20)),
    repeatUntil: null,
    repeatTz: 'UTC',
  };

  it('lists the current date and each week after it inside the window', () => {
    const out = occurrencesBetween(weekly, utc(2027, 3, 1), utc(2027, 4, 1));
    expect(out.map((d) => d.toISOString())).toEqual([
      '2027-03-06T20:00:00.000Z',
      '2027-03-13T20:00:00.000Z',
      '2027-03-20T20:00:00.000Z',
      '2027-03-27T20:00:00.000Z',
    ]);
  });

  it('stops at repeatUntil and never lists a date before the window', () => {
    const out = occurrencesBetween(
      { ...weekly, repeatUntil: new Date(utc(2027, 3, 20, 23, 59)) },
      utc(2027, 3, 10),
      utc(2027, 6, 1),
    );
    expect(out.map((d) => d.toISOString())).toEqual(['2027-03-13T20:00:00.000Z', '2027-03-20T20:00:00.000Z']);
  });

  it('lists a one-off party once, and nothing for a party with no date', () => {
    expect(occurrencesBetween({ ...weekly, repeatWeekly: false }, utc(2027, 3, 1), utc(2027, 9, 1))).toHaveLength(1);
    expect(occurrencesBetween({ ...weekly, scheduledFor: null }, 0, utc(2027, 9, 1))).toEqual([]);
  });

  it('gives each occurrence a stable UID that does not change when the party moves a week', () => {
    const party = {
      roomId: 'ABC123',
      name: 'Film club',
      description: null,
      scheduledFor: new Date(utc(2027, 3, 6, 20)),
      updatedAt: new Date(utc(2027, 3, 1)),
      closedAt: new Date(utc(2027, 3, 7)),
      repeatWeekly: true,
      repeatUntil: null,
      repeatTz: 'UTC',
    };
    const before = partyIcsEvents(party, 'https://x.test', 'Fallback', utc(2027, 3, 1), utc(2027, 4, 1));
    expect(before.map((e) => e.id)).toContain(occurrenceUid('ABC123', utc(2027, 3, 13, 20)));
    expect(before[0]!.id).toBe(`tube-ABC123-${utc(2027, 3, 6, 20)}`);
    // The job moved the date on a week: the dates it still lists keep their UIDs.
    const after = partyIcsEvents(
      { ...party, scheduledFor: new Date(utc(2027, 3, 13, 20)) },
      'https://x.test',
      'Fallback',
      utc(2027, 3, 8),
      utc(2027, 4, 1),
    );
    expect(after.map((e) => e.id)).toEqual(before.slice(1).map((e) => e.id));
    // The reminder job's closed stamp on a finished occurrence is not a cancellation.
    expect(before.every((e) => e.canceledAt == null)).toBe(true);
    expect(before[0]!.endsAt).toEqual(new Date(utc(2027, 3, 6, 22)));
  });

  it('a one-off party stays a single entry under its original UID', () => {
    const party = {
      roomId: 'ABC123',
      name: null,
      description: null,
      scheduledFor: new Date(utc(2027, 3, 6, 20)),
      updatedAt: new Date(utc(2027, 3, 1)),
      closedAt: null,
    };
    const events = partyIcsEvents(party, 'https://x.test', 'Fallback', 0, utc(2028, 1, 1));
    expect(events.map((e) => e.id)).toEqual(['rmhtube-party-ABC123']);
    expect(events[0]!.title).toBe('Fallback');
  });
});
