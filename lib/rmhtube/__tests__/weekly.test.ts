import { beforeEach, describe, expect, it, vi } from 'vitest';
import { assertJsonSafe, shapeChecked } from '@/lib/db/query-shape';

/**
 * Weekly watch parties (s17-11): the hourly advance moves a finished weekly room one week on exactly once, keeps the
 * RSVPs and resets their reminder stamps, leaves removed and non-repeating rooms alone and ends a series at its
 * `repeatUntil`; a reminder goes out again the week after; the host's schedule, edit, stop and cancel; the personal
 * calendar feed reader. Prisma is a small in-memory fake wrapped in `shapeChecked`, so a query Postgres would reject
 * fails here too.
 */

interface Room {
  id: string;
  name: string | null;
  description: string | null;
  hostId: string;
  isPublic: boolean;
  password: string | null;
  maxMembers: number;
  scheduledFor: Date | null;
  createdAt: Date;
  updatedAt: Date;
  closedAt: Date | null;
  moderatedAt: Date | null;
  repeatWeekly: boolean;
  repeatUntil: Date | null;
  repeatTz: string | null;
}
interface Rsvp {
  roomId: string;
  userId: string;
  createdAt: Date;
  remindedAt: Date | null;
  startedNotifiedAt: Date | null;
}

const db = vi.hoisted(() => ({
  rooms: [] as Room[],
  rsvps: [] as Rsvp[],
  members: [] as { roomId: string }[],
  findManyArgs: [] as Record<string, unknown>[],
}));
const notifications = vi.hoisted(() => ({ sent: [] as Record<string, unknown>[] }));

type Where = Record<string, unknown>;

const ms = (x: unknown): number => (x instanceof Date ? x.getTime() : (x as number));

function test(value: unknown, cond: unknown): boolean {
  if (cond === null) return value === null || value === undefined;
  if (cond instanceof Date) return value instanceof Date && value.getTime() === cond.getTime();
  if (typeof cond === 'object') {
    const c = cond as Record<string, unknown>;
    if ('not' in c && c.not === null && (value === null || value === undefined)) return false;
    if ('gt' in c && !(ms(value) > ms(c.gt))) return false;
    if ('gte' in c && !(ms(value) >= ms(c.gte))) return false;
    if ('lt' in c && !(ms(value) < ms(c.lt))) return false;
    if ('lte' in c && !(ms(value) <= ms(c.lte))) return false;
    return true;
  }
  return value === cond;
}

function matchRoom(row: Room, where: Where): boolean {
  return Object.entries(where).every(([key, cond]) => {
    if (key === 'OR') return (cond as Where[]).some((w) => matchRoom(row, w));
    if (key === 'AND') return (cond as Where[]).every((w) => matchRoom(row, w));
    if (key === 'rsvps') {
      const some = (cond as { some: Where }).some;
      return db.rsvps.some((r) => r.roomId === row.id && r.userId === some.userId);
    }
    if (key === 'members') return !db.members.some((m) => m.roomId === row.id);
    return test((row as unknown as Record<string, unknown>)[key], cond);
  });
}
const matchRsvp = (row: Rsvp, where: Where): boolean =>
  Object.entries(where).every(([key, cond]) => test((row as unknown as Record<string, unknown>)[key], cond));

const person = (id: string) => ({
  id,
  name: `User ${id}`,
  image: null,
  username: id,
  handle: id,
  isVerified: false,
  isAdmin: false,
});

function decorate(row: Room) {
  const rsvps = db.rsvps.filter((r) => r.roomId === row.id);
  return {
    ...row,
    host: person(row.hostId),
    _count: { rsvps: rsvps.length },
    rsvps: rsvps.slice(0, 5).map((r) => ({ ...r, user: person(r.userId) })),
  };
}

vi.mock('@/lib/prisma.server', async () => {
  const { shapeChecked: checked } = await import('@/lib/db/query-shape');
  const fake = {
    $transaction: async function (this: unknown, fn: (tx: unknown) => unknown) {
      return fn(this);
    },
    $executeRaw: async () => 0,
    user: { findUnique: async ({ where }: { where: { id: string } }) => person(where.id) },
    rmhTubeRoom: {
      count: async ({ where }: { where: Where }) => db.rooms.filter((r) => matchRoom(r, where)).length,
      create: async ({ data }: { data: Record<string, unknown> }) => {
        const { queue: _queue, ...rest } = data as { queue?: unknown } & Record<string, unknown>;
        const row = {
          description: null,
          name: null,
          closedAt: null,
          moderatedAt: null,
          repeatWeekly: false,
          repeatUntil: null,
          repeatTz: null,
          createdAt: new Date(),
          updatedAt: new Date(),
          ...rest,
        } as unknown as Room;
        db.rooms.push(row);
        return decorate(row);
      },
      findUnique: async ({ where }: { where: { id: string } }) => {
        const row = db.rooms.find((r) => r.id === where.id);
        return row ? decorate(row) : null;
      },
      findFirst: async ({ where }: { where: Where }) => {
        const row = db.rooms.find((r) => matchRoom(r, where));
        return row ? decorate(row) : null;
      },
      findMany: async (args: { where: Where; take?: number }) => {
        db.findManyArgs.push(args as Record<string, unknown>);
        const rows = db.rooms.filter((r) => matchRoom(r, args.where));
        rows.sort((a, b) => (a.scheduledFor?.getTime() ?? 0) - (b.scheduledFor?.getTime() ?? 0));
        return rows.slice(0, args.take ?? rows.length).map(decorate);
      },
      updateMany: async ({ where, data }: { where: Where; data: Partial<Room> }) => {
        const rows = db.rooms.filter((r) => matchRoom(r, where));
        for (const r of rows) Object.assign(r, data, { updatedAt: new Date(r.updatedAt.getTime() + 1000) });
        return { count: rows.length };
      },
    },
    rmhTubeRoomRsvp: {
      findMany: async ({ where }: { where: Where }) => db.rsvps.filter((r) => matchRsvp(r, where)),
      createMany: async ({ data }: { data: Partial<Rsvp>[] }) => {
        for (const d of data) {
          if (db.rsvps.some((r) => r.roomId === d.roomId && r.userId === d.userId)) continue;
          db.rsvps.push({
            createdAt: new Date(),
            remindedAt: null,
            startedNotifiedAt: null,
            ...(d as Record<string, unknown>),
          } as unknown as Rsvp);
        }
        return { count: data.length };
      },
      deleteMany: async ({ where }: { where: Where }) => {
        const before = db.rsvps.length;
        db.rsvps = db.rsvps.filter((r) => !matchRsvp(r, where));
        return { count: before - db.rsvps.length };
      },
      updateMany: async ({ where, data }: { where: Where; data: Partial<Rsvp> }) => {
        const rows = db.rsvps.filter((r) => matchRsvp(r, where));
        for (const r of rows) Object.assign(r, data);
        return { count: rows.length };
      },
    },
  };
  return { prisma: checked(fake) };
});
vi.mock('@/lib/notifications.server', () => ({
  createNotification: async (input: Record<string, unknown>) => {
    notifications.sent.push(input);
  },
}));

import { advanceWeeklyParties, watchPartiesFor } from '@/lib/rmhtube/weekly.server';
import {
  cancelParty,
  partyCalendarEvents,
  partyErasureOps,
  partyForCalendar,
  runPartyReminders,
  scheduleParty,
  setGoing,
  updateParty,
} from '@/lib/rmhtube/parties.server';
import { eventToICS } from '@/lib/events-ics';

const HOUR = 3_600_000;
const WEEK = 7 * 24 * HOUR;
const NOW = new Date(Date.UTC(2027, 0, 30, 12, 0, 0));

function room(over: Partial<Room> = {}): Room {
  return {
    id: 'WEEK01',
    name: 'Film club',
    description: null,
    hostId: 'host',
    isPublic: true,
    password: null,
    maxMembers: 20,
    // 20:00 UTC on the Sunday before NOW: finished more than four hours ago.
    scheduledFor: new Date(Date.UTC(2027, 0, 24, 20, 0, 0)),
    createdAt: new Date(Date.UTC(2027, 0, 1)),
    updatedAt: new Date(Date.UTC(2027, 0, 1)),
    closedAt: null,
    moderatedAt: null,
    repeatWeekly: true,
    repeatUntil: null,
    repeatTz: 'UTC',
    ...over,
  };
}
const rsvp = (roomId: string, userId: string, stamped: Date | null = null): Rsvp => ({
  roomId,
  userId,
  createdAt: new Date(Date.UTC(2027, 0, 2)),
  remindedAt: stamped,
  startedNotifiedAt: stamped,
});

beforeEach(() => {
  db.rooms = [];
  db.rsvps = [];
  db.members = [];
  db.findManyArgs = [];
  notifications.sent = [];
});

describe('advanceWeeklyParties', () => {
  it('moves a finished weekly room one week on and keeps who is going', async () => {
    db.rooms.push(room({ closedAt: new Date(Date.UTC(2027, 0, 24, 23, 0, 0)) }));
    db.rsvps.push(rsvp('WEEK01', 'a', NOW), rsvp('WEEK01', 'b', NOW));
    const result = await advanceWeeklyParties(NOW);
    expect(result).toEqual({ advanced: 1, ended: 0, lostRace: 0 });
    expect(db.rooms[0]!.scheduledFor?.toISOString()).toBe('2027-01-31T20:00:00.000Z');
    // The last occurrence's tidy-up closed the room; the new date reopens it for the hub.
    expect(db.rooms[0]!.closedAt).toBeNull();
    expect(db.rsvps.map((r) => r.userId).sort()).toEqual(['a', 'b']);
  });

  it('resets every RSVP stamp so the reminders go out again', async () => {
    db.rooms.push(room());
    db.rsvps.push(rsvp('WEEK01', 'a', NOW), rsvp('WEEK01', 'b', NOW));
    await advanceWeeklyParties(NOW);
    expect(db.rsvps.every((r) => r.remindedAt === null && r.startedNotifiedAt === null)).toBe(true);
  });

  it('advances once when two workers run at the same time (the compare-and-set)', async () => {
    db.rooms.push(room());
    db.rsvps.push(rsvp('WEEK01', 'a', NOW));
    const [first, second] = await Promise.all([advanceWeeklyParties(NOW), advanceWeeklyParties(NOW)]);
    expect(first.advanced + second.advanced).toBe(1);
    expect(first.lostRace + second.lostRace).toBe(1);
    // One week on, not two.
    expect(db.rooms[0]!.scheduledFor?.toISOString()).toBe('2027-01-31T20:00:00.000Z');
    // A stamp set after the first advance survives the loser: it must not reset again.
    db.rsvps[0]!.remindedAt = NOW;
    await advanceWeeklyParties(NOW);
    expect(db.rsvps[0]!.remindedAt).toEqual(NOW);
  });

  it('does not reset stamps when another worker already moved the date', async () => {
    db.rooms.push(room());
    db.rsvps.push(rsvp('WEEK01', 'a', null));
    await advanceWeeklyParties(NOW);
    db.rsvps[0]!.remindedAt = NOW;
    const again = await advanceWeeklyParties(NOW);
    expect(again).toEqual({ advanced: 0, ended: 0, lostRace: 0 });
    expect(db.rsvps[0]!.remindedAt).toEqual(NOW);
  });

  it('leaves a moderated room, a one-off party and an occurrence under four hours old alone', async () => {
    const stamp = new Date(Date.UTC(2027, 0, 25));
    db.rooms.push(
      room({ id: 'MODER1', moderatedAt: stamp, closedAt: stamp }),
      room({ id: 'ONEOFF', repeatWeekly: false, repeatTz: null }),
      room({ id: 'FRESH1', scheduledFor: new Date(NOW.getTime() - 3 * HOUR) }),
    );
    db.rsvps.push(rsvp('MODER1', 'a', NOW), rsvp('ONEOFF', 'a', NOW), rsvp('FRESH1', 'a', NOW));
    const before = db.rooms.map((r) => r.scheduledFor?.getTime());
    const result = await advanceWeeklyParties(NOW);
    expect(result).toEqual({ advanced: 0, ended: 0, lostRace: 0 });
    expect(db.rooms.map((r) => r.scheduledFor?.getTime())).toEqual(before);
    expect(db.rsvps.every((r) => r.remindedAt !== null)).toBe(true);
  });

  it('stops a series whose next date falls after repeatUntil and leaves the room a past party', async () => {
    // The next date would be 31 January 20:00; the series ended at the end of 30 January.
    db.rooms.push(room({ repeatUntil: new Date(Date.UTC(2027, 0, 30, 23, 59, 59, 999)) }));
    db.rsvps.push(rsvp('WEEK01', 'a', NOW));
    const result = await advanceWeeklyParties(NOW);
    expect(result).toEqual({ advanced: 0, ended: 1, lostRace: 0 });
    expect(db.rooms[0]!.repeatWeekly).toBe(false);
    expect(db.rooms[0]!.scheduledFor?.toISOString()).toBe('2027-01-24T20:00:00.000Z');
    expect(db.rsvps[0]!.remindedAt).toEqual(NOW);
    expect(await advanceWeeklyParties(NOW)).toEqual({ advanced: 0, ended: 0, lostRace: 0 });
  });

  it('keeps 8 pm at 8 pm across the spring-forward change in the host’s zone', async () => {
    // 13 March 2027, 20:00 in New York (EST, UTC-5) = 14 March 01:00 UTC. The next Saturday is in EDT (UTC-4).
    db.rooms.push(room({ scheduledFor: new Date(Date.UTC(2027, 2, 14, 1, 0, 0)), repeatTz: 'America/New_York' }));
    await advanceWeeklyParties(new Date(Date.UTC(2027, 2, 14, 12, 0, 0)));
    expect(db.rooms[0]!.scheduledFor?.toISOString()).toBe('2027-03-21T00:00:00.000Z');
  });

  it('reads public rooms and private rooms separately, each with a take', async () => {
    db.rooms.push(room({ id: 'PUBLIC', isPublic: true }), room({ id: 'PRIVAT', isPublic: false }));
    const result = await advanceWeeklyParties(NOW);
    expect(result.advanced).toBe(2);
    const reads = db.findManyArgs.filter((a) => (a.where as Where).repeatWeekly === true);
    expect(reads).toHaveLength(2);
    expect(reads.map((a) => (a.where as Where).isPublic).sort()).toEqual([false, true]);
    for (const read of reads) {
      expect(read.take).toBe(200);
      expect((read.where as Where).moderatedAt).toBeNull();
    }
  });

  it('skips the dates a stalled job missed instead of replaying them', async () => {
    db.rooms.push(room({ scheduledFor: new Date(Date.UTC(2027, 0, 3, 20, 0, 0)) }));
    await advanceWeeklyParties(NOW);
    // 3 Jan + n weeks: the first one after 30 Jan 12:00 is 31 Jan.
    expect(db.rooms[0]!.scheduledFor?.toISOString()).toBe('2027-01-31T20:00:00.000Z');
  });
});

describe('reminders across the advance', () => {
  it('reminds a member who said going again the week after, without them answering again', async () => {
    db.rooms.push(room());
    db.rsvps.push(rsvp('WEEK01', 'a', NOW));
    // This week's reminder was already sent (stamped). After the advance, the next one is due 15 minutes before.
    await advanceWeeklyParties(NOW);
    const nextStart = db.rooms[0]!.scheduledFor!.getTime();
    notifications.sent = [];
    const early = await runPartyReminders(new Date(nextStart - 30 * 60_000));
    expect(early.soon).toBe(0);
    const due = await runPartyReminders(new Date(nextStart - 10 * 60_000));
    expect(due.soon).toBe(1);
    expect(notifications.sent).toHaveLength(1);
    expect(notifications.sent[0]).toMatchObject({ userId: 'a', entityId: 'WEEK01' });
    // Once only: a second sweep in the same window sends nothing.
    expect((await runPartyReminders(new Date(nextStart - 9 * 60_000))).soon).toBe(0);
  });

  it('the reminder job closes an unopened finished occurrence and the advance reopens it', async () => {
    db.rooms.push(room({ scheduledFor: new Date(NOW.getTime() - 3.5 * HOUR) }));
    expect((await runPartyReminders(NOW)).closed).toBe(1);
    expect(db.rooms[0]!.closedAt).not.toBeNull();
    await advanceWeeklyParties(new Date(NOW.getTime() + HOUR));
    expect(db.rooms[0]!.closedAt).toBeNull();
    expect(db.rooms[0]!.scheduledFor!.getTime()).toBe(Date.UTC(2027, 0, 30, 8, 30, 0) + WEEK);
  });
});

describe('the host’s controls', () => {
  const start = new Date(NOW.getTime() + 2 * HOUR);
  const weeklyInput = (over: Record<string, unknown> = {}) => ({
    name: 'Film club',
    startsAt: start.toISOString(),
    isPublic: true,
    maxMembers: 20,
    repeatWeekly: true,
    repeatTz: 'America/New_York',
    ...over,
  });

  it('schedules a weekly party with its zone and end day, and says so in the answer', async () => {
    const until = new Date(NOW.getTime() + 60 * 24 * HOUR).toISOString();
    const result = await scheduleParty('host', weeklyInput({ repeatUntil: until }) as never, NOW);
    if (!result.ok) throw new Error(result.reason);
    assertJsonSafe(result.value);
    expect(result.value).toMatchObject({ repeatWeekly: true, repeatUntil: until, repeatTz: 'America/New_York' });
    expect(db.rooms[0]).toMatchObject({ repeatWeekly: true, repeatTz: 'America/New_York' });
  });

  it('refuses a series with no real zone, an end before the first party or an end over a year ahead', async () => {
    const bad = [
      weeklyInput({ repeatTz: 'Not/AZone' }),
      weeklyInput({ repeatTz: undefined }),
      weeklyInput({ repeatUntil: new Date(NOW.getTime() - HOUR).toISOString() }),
      weeklyInput({ repeatUntil: new Date(NOW.getTime() + 400 * 24 * HOUR).toISOString() }),
    ];
    for (const body of bad) {
      expect(await scheduleParty('host', body as never, NOW)).toEqual({ ok: false, reason: 'INVALID_REPEAT' });
    }
    expect(db.rooms).toHaveLength(0);
  });

  it('a party that does not repeat is stored as before', async () => {
    const result = await scheduleParty(
      'host',
      { name: 'Once', startsAt: start.toISOString(), isPublic: true, maxMembers: 20 } as never,
      NOW,
    );
    if (!result.ok) throw new Error(result.reason);
    expect(result.value).toMatchObject({ repeatWeekly: false, repeatUntil: null, repeatTz: null });
  });

  it('"Stop repeating" is an update that clears the series and the advance then leaves the room alone', async () => {
    const made = await scheduleParty('host', weeklyInput() as never, NOW);
    if (!made.ok) throw new Error(made.reason);
    const stopped = await updateParty(made.value.roomId, 'host', { repeatWeekly: false }, NOW);
    if (!stopped.ok) throw new Error(stopped.reason);
    expect(stopped.value).toMatchObject({ repeatWeekly: false, repeatUntil: null, repeatTz: null });
    const later = new Date(NOW.getTime() + 3 * 24 * HOUR);
    expect(await advanceWeeklyParties(later)).toEqual({ advanced: 0, ended: 0, lostRace: 0 });
  });

  it('only the host may change the series', async () => {
    const made = await scheduleParty('host', weeklyInput() as never, NOW);
    if (!made.ok) throw new Error(made.reason);
    expect(await updateParty(made.value.roomId, 'stranger', { repeatWeekly: false }, NOW)).toEqual({
      ok: false,
      reason: 'FORBIDDEN',
    });
    expect(db.rooms[0]!.repeatWeekly).toBe(true);
  });

  it('cancelling cancels the series: the room stays closed and never advances', async () => {
    const made = await scheduleParty('host', weeklyInput() as never, NOW);
    if (!made.ok) throw new Error(made.reason);
    await setGoing(made.value.roomId, 'a', true, NOW);
    expect((await cancelParty(made.value.roomId, 'host', NOW)).ok).toBe(true);
    expect(db.rooms[0]).toMatchObject({ repeatWeekly: false, closedAt: NOW });
    const later = new Date(NOW.getTime() + 3 * 24 * HOUR);
    await advanceWeeklyParties(later);
    expect(db.rooms[0]!.closedAt).toEqual(NOW);
    expect(db.rooms[0]!.scheduledFor!.getTime()).toBe(start.getTime());
  });

  it('lets the host stop or cancel a weekly room the reminder job closed between occurrences', async () => {
    db.rooms.push(room({ closedAt: new Date(Date.UTC(2027, 0, 24, 23, 30, 0)) }));
    const stopped = await updateParty('WEEK01', 'host', { repeatWeekly: false }, NOW);
    expect(stopped.ok).toBe(true);
    expect(db.rooms[0]!.repeatWeekly).toBe(false);
  });

  it('erasing a host stops the weekly parties they host', async () => {
    db.rooms.push(room());
    const ops = partyErasureOps('host', NOW);
    expect(ops).toHaveLength(3);
    await Promise.all(ops);
    expect(db.rooms[0]!.repeatWeekly).toBe(false);
  });
});

describe('calendars', () => {
  it('the party file lists one entry per coming week with a stable UID each', async () => {
    db.rooms.push(room({ scheduledFor: new Date(Date.UTC(2027, 1, 7, 20, 0, 0)) }));
    const party = await partyForCalendar('WEEK01');
    expect(party).toMatchObject({ repeatWeekly: true, repeatTz: 'UTC' });
    const events = partyCalendarEvents(party!, 'https://rmhstudios.com', 'Watch party', NOW);
    expect(events.length).toBeGreaterThan(10);
    expect(events[0]!.id).toBe(`tube-WEEK01-${Date.UTC(2027, 1, 7, 20, 0, 0)}`);
    expect(new Set(events.map((e) => e.id)).size).toBe(events.length);
    expect(events.every((e) => e.canceledAt == null)).toBe(true);
    const ics = eventToICS(events[1]!);
    expect(ics).toContain(`UID:tube-WEEK01-${Date.UTC(2027, 1, 14, 20, 0, 0)}@rmhstudios.com`);
  });

  it('stops listing at repeatUntil', async () => {
    db.rooms.push(
      room({
        scheduledFor: new Date(Date.UTC(2027, 1, 7, 20, 0, 0)),
        repeatUntil: new Date(Date.UTC(2027, 1, 21, 23, 59, 59, 999)),
      }),
    );
    const party = await partyForCalendar('WEEK01');
    expect(partyCalendarEvents(party!, 'https://rmhstudios.com', 'Watch party', NOW)).toHaveLength(3);
  });

  it('a one-off party keeps its single entry and its old UID', async () => {
    db.rooms.push(
      room({ repeatWeekly: false, repeatTz: null, scheduledFor: new Date(Date.UTC(2027, 1, 7, 20, 0, 0)) }),
    );
    const party = await partyForCalendar('WEEK01');
    const events = partyCalendarEvents(party!, 'https://rmhstudios.com', 'Watch party', NOW);
    expect(events.map((e) => e.id)).toEqual(['rmhtube-party-WEEK01']);
  });

  it('the personal feed lists a member’s parties in the window, hosted or going, never a removed one', async () => {
    db.rooms.push(
      room({ id: 'HOSTED', hostId: 'me', scheduledFor: new Date(Date.UTC(2027, 1, 7, 20, 0, 0)) }),
      room({ id: 'GOING1', scheduledFor: new Date(Date.UTC(2027, 1, 8, 20, 0, 0)) }),
      room({ id: 'OTHER1', scheduledFor: new Date(Date.UTC(2027, 1, 9, 20, 0, 0)) }),
      room({ id: 'MODER1', hostId: 'me', moderatedAt: NOW, scheduledFor: new Date(Date.UTC(2027, 1, 10, 20, 0, 0)) }),
      room({
        id: 'ONEOFF',
        hostId: 'me',
        repeatWeekly: false,
        scheduledFor: new Date(Date.UTC(2027, 1, 11, 20, 0, 0)),
      }),
      room({
        id: 'GONE01',
        repeatWeekly: false,
        closedAt: new Date(Date.UTC(2027, 1, 2)),
        scheduledFor: new Date(Date.UTC(2027, 1, 12, 20, 0, 0)),
      }),
      // A one-off before the window is not listed; a weekly room's stored date before it still yields later weeks.
      room({
        id: 'OLDONE',
        hostId: 'me',
        repeatWeekly: false,
        scheduledFor: new Date(Date.UTC(2027, 0, 20, 20, 0, 0)),
      }),
      room({ id: 'EARLY1', hostId: 'me', scheduledFor: new Date(Date.UTC(2027, 0, 31, 20, 0, 0)) }),
    );
    db.rsvps.push(rsvp('GOING1', 'me'), rsvp('GONE01', 'me'));
    const from = new Date(Date.UTC(2027, 1, 1));
    const to = new Date(Date.UTC(2027, 1, 22));
    const events = await watchPartiesFor('me', from, to);
    assertJsonSafe(events.map((e) => ({ ...e, startsAt: String(e.startsAt) })));
    const roomOf = (id: string) => (id.startsWith('rmhtube-party-') ? id.slice(14) : id.split('-')[1]);
    expect([...new Set(events.map((e) => roomOf(e.id)))].sort()).toEqual([
      'EARLY1',
      'GOING1',
      'GONE01',
      'HOSTED',
      'ONEOFF',
    ]);
    // Three weeks fit the window: each weekly room lists three occurrences.
    expect(events.filter((e) => e.id.startsWith('tube-HOSTED-'))).toHaveLength(3);
    expect(events.filter((e) => e.id.startsWith('tube-EARLY1-'))).toHaveLength(3);
    // A one-off party is its single entry under its usual UID; a cancelled one stays, marked cancelled.
    expect(events.filter((e) => e.id === 'rmhtube-party-ONEOFF')).toHaveLength(1);
    expect(events.find((e) => e.id === 'rmhtube-party-GONE01')?.canceledAt).toBeInstanceOf(Date);
    expect(events.every((e) => new Date(e.startsAt).getTime() <= to.getTime())).toBe(true);
    expect(events.every((e) => new Date(e.startsAt).getTime() >= from.getTime())).toBe(true);
    expect(events.every((e) => e.categories?.includes('Watch party'))).toBe(true);
  });

  it('a party the host stops repeating keeps its coming date in the member’s feed', async () => {
    db.rooms.push(
      room({
        id: 'STOPPD',
        repeatWeekly: false,
        repeatTz: null,
        scheduledFor: new Date(Date.UTC(2027, 1, 7, 20, 0, 0)),
      }),
    );
    db.rsvps.push(rsvp('STOPPD', 'me'));
    const events = await watchPartiesFor('me', new Date(Date.UTC(2027, 1, 1)), new Date(Date.UTC(2027, 1, 22)));
    expect(events.map((e) => e.id)).toEqual(['rmhtube-party-STOPPD']);
  });
});
