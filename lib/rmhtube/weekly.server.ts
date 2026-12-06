/**
 * Weekly RMHTube watch parties — the database side (server-only).
 *
 * `advanceWeeklyParties` is the hourly `tube-weekly-advance` job: it finds weekly rooms whose last occurrence ended
 * more than four hours ago and moves each one week on, exactly once. The room update is a compare-and-set on the
 * old `scheduledFor` and the RSVP reset runs in the same transaction, so two workers (or a re-run) advance a room
 * once and a going member keeps their answer and is reminded again. A moderated room never advances; a series whose
 * next date falls after `repeatUntil` stops repeating and stays a past party.
 *
 * `watchPartiesFor` is the personal calendar feed's reader: a one-off party's entry, or one per weekly occurrence.
 */
import type { PgBoss } from 'pg-boss';
import { prisma } from '@/lib/prisma.server';
import { SITE_URL } from '@/lib/seo';
import type { ICSEvent } from '@/lib/events-ics';
import { ADVANCE_AFTER_MS, ADVANCE_BATCH, partyIcsEvents, planAdvance } from '@/lib/rmhtube/weekly';

export const TUBE_WEEKLY_ADVANCE_QUEUE = 'rmhtube.weekly-advance';
/** Hourly, at minute 41 (off the hour and off the five-minute reminder sweep). */
export const TUBE_WEEKLY_ADVANCE_CRON = '41 * * * *';

export interface AdvanceResult {
  /** Rooms moved a week on by this call. */
  advanced: number;
  /** Rooms whose series ended (next date after `repeatUntil`): they stop repeating. */
  ended: number;
  /** Rooms another worker moved first (the compare-and-set found the date already changed). */
  lostRace: number;
}

const roomSelect = {
  id: true,
  scheduledFor: true,
  repeatWeekly: true,
  repeatUntil: true,
  repeatTz: true,
  moderatedAt: true,
} as const;

/** One pass of the hourly job. Idempotent: a second call right after finds nothing due. */
export async function advanceWeeklyParties(now: Date = new Date()): Promise<AdvanceResult> {
  const result: AdvanceResult = { advanced: 0, ended: 0, lostRace: 0 };
  const due = {
    repeatWeekly: true,
    moderatedAt: null,
    scheduledFor: { lt: new Date(now.getTime() - ADVANCE_AFTER_MS) },
  } as const;

  // Public rooms ride the (isPublic, scheduledFor) index; private ones are read separately so a long list of public
  // series cannot starve them. Each read is capped, and the next hourly run takes the rest.
  const publicRooms = await prisma.rmhTubeRoom.findMany({
    where: { ...due, isPublic: true },
    orderBy: { scheduledFor: 'asc' },
    take: ADVANCE_BATCH,
    select: roomSelect,
  });
  // bounded: ADVANCE_BATCH (200) private weekly rooms per run, oldest occurrence first; the rest wait for the next hour.
  const privateRooms = await prisma.rmhTubeRoom.findMany({
    where: { ...due, isPublic: false },
    orderBy: { scheduledFor: 'asc' },
    take: ADVANCE_BATCH,
    select: roomSelect,
  });

  for (const room of [...publicRooms, ...privateRooms]) {
    const old = room.scheduledFor;
    if (!old) continue;
    const plan = planAdvance(room, now);
    if (plan.kind === 'wait') continue;

    if (plan.kind === 'end') {
      // The series is over: stop repeating, but only if nobody moved the room since we read it.
      const stopped = await prisma.rmhTubeRoom.updateMany({
        where: { id: room.id, scheduledFor: old, repeatWeekly: true, moderatedAt: null },
        data: { repeatWeekly: false },
      });
      if (stopped.count > 0) result.ended++;
      continue;
    }

    const moved = await prisma.$transaction(async (tx) => {
      // The compare-and-set: only the call that still sees the old date moves the room (and clears the close the
      // reminder job stamped on the finished occurrence), so a second worker updates nothing and resets nothing.
      const claim = await tx.rmhTubeRoom.updateMany({
        where: { id: room.id, scheduledFor: old, repeatWeekly: true, moderatedAt: null },
        data: { scheduledFor: plan.next, closedAt: null },
      });
      if (claim.count === 0) return false;
      // Going carries over; only the stamps reset, so the reminders go out again for the new date.
      await tx.rmhTubeRoomRsvp.updateMany({
        where: { roomId: room.id },
        data: { remindedAt: null, startedNotifiedAt: null },
      });
      return true;
    });
    if (moved) result.advanced++;
    else result.lostRace++;
  }
  return result;
}

/** Register the hourly advance. Called once from the jobs worker (only it can schedule). */
export async function registerTubeWeeklyAdvanceCron(boss: PgBoss): Promise<void> {
  // exclusive: one sweep at a time however many workers run; the compare-and-set is what makes a repeat harmless.
  await boss.createQueue(TUBE_WEEKLY_ADVANCE_QUEUE, { policy: 'exclusive' });
  await boss.schedule(TUBE_WEEKLY_ADVANCE_QUEUE, TUBE_WEEKLY_ADVANCE_CRON, {}, { tz: 'UTC' });
  await boss.work(TUBE_WEEKLY_ADVANCE_QUEUE, async () => {
    await advanceWeeklyParties();
  });
}

/** The most watch parties one member's feed lists (hosting or going). */
const FEED_PARTY_LIMIT = 50;

/**
 * The watch parties a member hosts or is going to, as calendar entries. A one-off party starting in [from, to] is
 * its single entry under its usual UID (`rmhtube-party-<roomId>`, CANCELLED once closed, like the party's own file);
 * a weekly one is one entry per occurrence in the window, each with a stable UID (`tube-<roomId>-<ms>`). A removed
 * (moderated) room is left out. One-off parties are listed too, so a series the host stops repeating keeps its last
 * date in the member's calendar instead of vanishing from it.
 */
export async function watchPartiesFor(userId: string, from: Date, to: Date): Promise<ICSEvent[]> {
  const rooms = await prisma.rmhTubeRoom.findMany({
    where: {
      moderatedAt: null,
      scheduledFor: { not: null, lte: to },
      AND: [
        { OR: [{ hostId: userId }, { rsvps: { some: { userId } } }] },
        // A weekly room's stored date may sit just before the window while its later weeks fall inside it.
        { OR: [{ repeatWeekly: true }, { scheduledFor: { gte: from } }] },
      ],
    },
    orderBy: { scheduledFor: 'asc' },
    take: FEED_PARTY_LIMIT,
    select: {
      id: true,
      name: true,
      description: true,
      scheduledFor: true,
      closedAt: true,
      repeatWeekly: true,
      repeatUntil: true,
      repeatTz: true,
      updatedAt: true,
    },
  });
  const events: ICSEvent[] = [];
  for (const room of rooms) {
    if (!room.scheduledFor) continue;
    for (const event of partyIcsEvents(
      {
        roomId: room.id,
        name: room.name,
        description: room.description,
        scheduledFor: room.scheduledFor,
        updatedAt: room.updatedAt,
        closedAt: room.closedAt,
        repeatWeekly: room.repeatWeekly,
        repeatUntil: room.repeatUntil,
        repeatTz: room.repeatTz,
      },
      SITE_URL,
      'Watch party',
      from.getTime(),
      to.getTime(),
    )) {
      events.push({ ...event, categories: ['Watch party'] });
    }
  }
  return events;
}
