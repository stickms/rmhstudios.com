/**
 * Reports of an event or an event update (s17-16), server half. The takedown rules and the registry of readers are in
 * `lib/events/takedown.ts`.
 *
 * - `eventReportAuthor`: whose item a report is about (the host, or an update's author), `null` for anything a member
 *   may not report: missing, a draft, a platform event or an office-hours booking (the site's own), a deleted update, and
 *   anything a moderator already removed.
 * - `eventReportTarget`: whether this reporter may report it: they can view the event (`canViewEvent`, so a private
 *   event or a private community's is a 404 to them), it is not their own, and it is a member item. Everything else
 *   answers `missing`, so ids cannot be probed.
 * - `takeDownEventItem`: a moderator's removal. One `updateMany` that repeats the condition (`moderatedAt: null`), so a
 *   second decision never moves the stamp. RSVPs, invites and co-hosts are left alone: a restore brings the event back
 *   whole.
 * - `eventPreviews`: what a moderator reads in the queue, whatever the item's state.
 * - `eventTargets`: what the reporter sees of their own report in Your reports.
 */
import type { Prisma } from '@prisma/client';
import { prisma } from '@/lib/prisma.server';
import { canViewEvent } from '@/lib/events.server';
import { EVENT_KIND, GAME_NIGHT_KIND } from '@/lib/calendar/event-model';
import { resolveUser, userDisplaySelect } from '@/lib/user-display';
import { eventVisibleWhere, updateVisibleWhere, type EventReportType } from '@/lib/events/takedown';

export type EventReportTarget = { ok: true; authorId: string } | { ok: false; reason: 'missing' | 'own' };

const MEMBER_KINDS: string[] = [EVENT_KIND, GAME_NIGHT_KIND];

/** What makes an event a member's: not the platform's grid, not a booking, not a draft. */
const reportableEventWhere = {
  owner: { in: ['COMMUNITY', 'USER'] },
  kind: { in: MEMBER_KINDS },
  visibility: { not: 'DRAFT' },
  ...eventVisibleWhere,
} satisfies Prisma.EventWhereInput;

const viewSelect = {
  id: true,
  hostId: true,
  communityId: true,
  visibility: true,
  pollId: true,
  moderatedAt: true,
} as const;

/** The member whose item a report is about, or `null` when the item may not be reported. */
export async function eventReportAuthor(type: EventReportType, id: string): Promise<string | null> {
  if (type === 'event') {
    const row = await prisma.event.findFirst({ where: { id, ...reportableEventWhere }, select: { hostId: true } });
    return row?.hostId ?? null;
  }
  const update = await prisma.eventUpdate.findFirst({
    where: { id, deletedAt: null, ...updateVisibleWhere, event: reportableEventWhere },
    select: { authorId: true },
  });
  return update?.authorId ?? null;
}

/** Whether `reporterId` may report the item, and who it is about. */
export async function eventReportTarget(
  type: EventReportType,
  id: string,
  reporterId: string,
): Promise<EventReportTarget> {
  if (type === 'event') {
    const row = await prisma.event.findFirst({ where: { id, ...reportableEventWhere }, select: viewSelect });
    if (!row?.hostId) return { ok: false, reason: 'missing' };
    if (!(await canViewEvent(row, reporterId))) return { ok: false, reason: 'missing' };
    if (row.hostId === reporterId) return { ok: false, reason: 'own' };
    return { ok: true, authorId: row.hostId };
  }
  const update = await prisma.eventUpdate.findFirst({
    where: { id, deletedAt: null, ...updateVisibleWhere, event: reportableEventWhere },
    select: { authorId: true, event: { select: viewSelect } },
  });
  if (!update?.authorId) return { ok: false, reason: 'missing' };
  if (!(await canViewEvent(update.event, reporterId))) return { ok: false, reason: 'missing' };
  if (update.authorId === reporterId) return { ok: false, reason: 'own' };
  return { ok: true, authorId: update.authorId };
}

/** A moderator's removal; idempotent (an item already removed keeps its first stamp). Returns whether this call did it. */
export async function takeDownEventItem(type: EventReportType, id: string, now: Date = new Date()): Promise<boolean> {
  if (type === 'event') {
    const done = await prisma.event.updateMany({ where: { id, moderatedAt: null }, data: { moderatedAt: now } });
    return done.count === 1;
  }
  const done = await prisma.eventUpdate.updateMany({ where: { id, moderatedAt: null }, data: { moderatedAt: now } });
  return done.count === 1;
}

const clip = (text: string, max: number): string => (text.length > max ? `${text.slice(0, max - 1)}…` : text);

/** The moderator's view of each reported item, keyed by id, whatever the item's state. */
export async function eventPreviews(type: EventReportType, ids: readonly string[]): Promise<Map<string, string>> {
  const out = new Map<string, string>();
  if (ids.length === 0) return out;
  if (type === 'event') {
    const rows = await prisma.event.findMany({
      where: { id: { in: [...ids] } },
      take: ids.length,
      select: {
        id: true,
        title: true,
        description: true,
        startsAt: true,
        visibility: true,
        community: { select: { name: true } },
        host: { select: userDisplaySelect },
      },
    });
    for (const r of rows) {
      const host = r.host ? resolveUser(r.host) : null;
      const where = r.community ? ` in ${r.community.name}` : '';
      const head = `Event "${r.title}" by ${host?.name ?? 'Unknown'}${where} (${r.visibility.toLowerCase()}, ${r.startsAt.toISOString().slice(0, 10)})`;
      out.set(r.id, r.description.trim() ? `${head}: ${clip(r.description.trim(), 300)}` : head);
    }
    return out;
  }
  const rows = await prisma.eventUpdate.findMany({
    where: { id: { in: [...ids] } },
    take: ids.length,
    select: { id: true, body: true, event: { select: { title: true } } },
  });
  for (const r of rows) out.set(r.id, `Update on "${r.event.title}": ${clip(r.body, 400)}`);
  return out;
}

export interface EventReportedTarget {
  type: EventReportType;
  id: string;
  title: string;
  href: string;
}

/**
 * What the reporter may still see of their reported items: only items that are not removed, that they can still view,
 * and whose author they have not blocked (either direction). Anything else reads as unavailable.
 */
export async function eventTargets(
  byType: Partial<Record<EventReportType, readonly string[]>>,
  viewerId: string,
  hiddenAuthorIds: readonly string[],
): Promise<EventReportedTarget[]> {
  const hidden = [...hiddenAuthorIds];
  const eventIds = byType.event ?? [];
  const updateIds = byType['event-update'] ?? [];
  const [events, updates] = await Promise.all([
    eventIds.length
      ? prisma.event.findMany({
          where: { id: { in: [...eventIds] }, ...reportableEventWhere, hostId: { notIn: hidden } },
          take: eventIds.length,
          select: { ...viewSelect, title: true },
        })
      : [],
    updateIds.length
      ? prisma.eventUpdate.findMany({
          where: {
            id: { in: [...updateIds] },
            deletedAt: null,
            ...updateVisibleWhere,
            event: reportableEventWhere,
            NOT: { authorId: { in: hidden } },
          },
          take: updateIds.length,
          select: { id: true, body: true, event: { select: { ...viewSelect, title: true } } },
        })
      : [],
  ]);
  const out: EventReportedTarget[] = [];
  for (const e of Array.isArray(events) ? events : []) {
    if (await canViewEvent(e, viewerId)) out.push({ type: 'event', id: e.id, title: e.title, href: '/calendar' });
  }
  for (const u of Array.isArray(updates) ? updates : []) {
    if (await canViewEvent(u.event, viewerId)) {
      out.push({ type: 'event-update', id: u.id, title: clip(u.body, 80), href: '/calendar' });
    }
  }
  return out;
}
