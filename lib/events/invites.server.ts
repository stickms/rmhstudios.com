/**
 * Invites to member events, the server half (s17-10; the rules are in `invites.ts`).
 *
 * The host or an accepted co-host invites up to 50 members to any member event. An invite makes a PRIVATE event
 * visible to its invitee (`canViewPrivateEvent` in `lib/events.server.ts` asks `eventInvite` directly: this module
 * imports that one, so the dependency runs one way) and puts the event on their calendar. The cap holds under
 * concurrency: the count and the insert run in one transaction after `lockKey(tx, 'event-invite:<eventId>')`. A repeat
 * invite is a no-op (`@@unique([eventId, inviteeId])`) and notifies nobody; declining deletes the row, and answering
 * with an RSVP keeps it.
 */
import type { Prisma } from '@prisma/client';
import { prisma } from '@/lib/prisma.server';
import { lockKey } from '@/lib/db/advisory-lock.server';
import { getRole } from '@/lib/communities/access.server';
import { createNotification } from '@/lib/notifications.server';
import { notice } from '@/lib/notifications/notice-keys';
import { userDisplaySelect, resolveUser } from '@/lib/user-display';
import { canViewCommunityEvents } from '@/lib/events.server';
import { canManageEvent } from '@/lib/events/cohosts.server';
import { EVENT_KIND, GAME_NIGHT_KIND } from '@/lib/calendar/event-model';
import { eventVisibleWhere } from '@/lib/events/takedown';
import type { ErrorCode } from '@/lib/errors/codes';
import {
  INVITED_EVENTS_HREF,
  MAX_EVENT_INVITES,
  hasInviteRoom,
  inviteIneligibility,
  inviteRefusalStatus,
  inviteeLabel,
  type EventInviteDTO,
  type InviteIneligibility,
  type MyInviteDTO,
} from '@/lib/events/invites';

export type InviteResult<T> =
  { ok: true; value: T } | { ok: false; code: ErrorCode; status: number; params?: { max: number } };

const refuse = (code: ErrorCode, status: number, params?: { max: number }) => ({
  ok: false as const,
  code,
  status,
  ...(params ? { params } : {}),
});

const INVITE_ENTITY = 'event_invite';

export const inviteLockName = (eventId: string): string => `event-invite:${eventId}`;

/**
 * The rows an invite can be to: a member's event or game night, never a platform slot, booking or draft, and never one a
 * moderator took down (s17-16): no new invite (whose notice carries the title) and no pending invite in anyone's list.
 */
const invitableEvent = {
  kind: { in: [EVENT_KIND, GAME_NIGHT_KIND] },
  owner: { in: ['COMMUNITY', 'USER'] },
  visibility: { not: 'DRAFT' },
  ...eventVisibleWhere,
} satisfies Prisma.EventWhereInput;

const inviteeSelect = { id: true, createdAt: true, invitee: { select: userDisplaySelect } } as const;
type InviteeRow = Prisma.EventInviteGetPayload<{ select: typeof inviteeSelect }>;

function toInviteeDTO(row: InviteeRow): EventInviteDTO {
  const u = resolveUser(row.invitee);
  return { id: u.id, name: u.name, handle: u.handle, image: u.image, invitedAt: row.createdAt.toISOString() };
}

/** How a member is named in a notification: their display name, else their @handle. */
const displayName = (u: Parameters<typeof resolveUser>[0] | null): string => {
  if (!u) return 'A member';
  const r = resolveUser(u);
  return inviteeLabel(r) ?? 'A member';
};

async function notifySafely(input: Parameters<typeof createNotification>[0]): Promise<void> {
  try {
    await createNotification(input);
  } catch (err) {
    console.error('[event-invites] notification failed:', err);
  }
}

interface EventFacts {
  id: string;
  title: string;
  hostId: string | null;
  communityId: string | null;
  canceledAt: Date | null;
}

function readEvent(eventId: string): Promise<EventFacts | null> {
  return prisma.event.findFirst({
    where: { id: eventId, ...invitableEvent },
    select: { id: true, title: true, hostId: true, communityId: true, canceledAt: true },
  });
}

/** Whether `userId` is the host or an accepted co-host of the event. */
async function mayInvite(event: EventFacts, userId: string): Promise<boolean> {
  return (await canManageEvent(event, userId)) !== null;
}

const REFUSAL: Record<InviteIneligibility, ErrorCode> = {
  self: 'INVALID_INPUT',
  'user-not-found': 'NOT_FOUND',
  banned: 'FORBIDDEN',
  blocked: 'FORBIDDEN',
  'not-connected': 'FORBIDDEN',
  'cannot-view': 'FORBIDDEN',
};

/** Why `inviteeId` cannot be invited to this event by `actorId` right now, or null when they can. */
async function ineligibility(
  tx: Prisma.TransactionClient,
  event: EventFacts,
  actorId: string,
  inviteeId: string,
  now: Date,
): Promise<InviteIneligibility | null> {
  const user = await tx.user.findUnique({ where: { id: inviteeId }, select: { id: true, bannedUntil: true } });
  const sides = [actorId, ...(event.hostId && event.hostId !== actorId ? [event.hostId] : [])];
  const [blocks, follows, role, canView] = await Promise.all([
    tx.userBlock.findFirst({
      where: {
        OR: sides.flatMap((side) => [
          { blockerId: side, blockedId: inviteeId },
          { blockerId: inviteeId, blockedId: side },
        ]),
      },
      select: { id: true },
    }),
    tx.follow.findMany({
      where: {
        OR: [
          { followerId: actorId, followingId: inviteeId },
          { followerId: inviteeId, followingId: actorId },
        ],
      },
      select: { followerId: true },
      take: 2,
    }),
    event.communityId ? getRole(event.communityId, inviteeId) : Promise.resolve(null),
    canViewCommunityEvents(event.communityId, inviteeId),
  ]);
  return inviteIneligibility({
    isHostOrSelf: inviteeId === actorId || inviteeId === event.hostId,
    exists: !!user,
    banned: !!user?.bannedUntil && user.bannedUntil.getTime() > now.getTime(),
    blocked: !!blocks,
    mutualFollow: Array.isArray(follows) && new Set(follows.map((f) => f.followerId)).size === 2,
    communityMember: !!role,
    canView,
  });
}

/**
 * The host or an accepted co-host invites `inviteeId`. Repeating an invite changes and notifies nothing. The invitee
 * must follow the inviter back (or be followed by them) or belong to the event's community; blocks in either direction
 * and banned members are refused with `FORBIDDEN`, and a full list with `EVENT_INVITE_LIMIT`.
 */
export async function invite(input: {
  eventId: string;
  actorId: string;
  inviteeId: string;
  now?: Date;
}): Promise<InviteResult<{ invite: EventInviteDTO; created: boolean }>> {
  const now = input.now ?? new Date();
  const event = await readEvent(input.eventId);
  if (!event || !(await mayInvite(event, input.actorId))) return refuse('NOT_FOUND', 404);
  if (event.canceledAt) return refuse('GONE', 410);

  const outcome = await prisma.$transaction(async (tx) => {
    await lockKey(tx, inviteLockName(input.eventId));
    const existing = await tx.eventInvite.findUnique({
      where: { eventId_inviteeId: { eventId: input.eventId, inviteeId: input.inviteeId } },
      select: inviteeSelect,
    });
    if (existing) return { refusal: null, row: existing, created: false };
    const why = await ineligibility(tx, event, input.actorId, input.inviteeId, now);
    if (why) return { refusal: why, row: null, created: false };
    const rows = await tx.eventInvite.count({ where: { eventId: input.eventId } });
    if (!hasInviteRoom(rows)) return { refusal: 'full' as const, row: null, created: false };
    const row = await tx.eventInvite.create({
      data: { eventId: input.eventId, inviterId: input.actorId, inviteeId: input.inviteeId },
      select: inviteeSelect,
    });
    return { refusal: null, row, created: true };
  });
  if (outcome.refusal === 'full') return refuse('EVENT_INVITE_LIMIT', 409, { max: MAX_EVENT_INVITES });
  if (outcome.refusal) return refuse(REFUSAL[outcome.refusal], inviteRefusalStatus(outcome.refusal));
  if (!outcome.row) return refuse('NOT_FOUND', 404);

  if (outcome.created) {
    const actor = await prisma.user.findUnique({ where: { id: input.actorId }, select: userDisplaySelect });
    await notifySafely({
      userId: input.inviteeId,
      actorId: input.actorId,
      type: 'SYSTEM',
      entityType: INVITE_ENTITY,
      entityId: input.eventId,
      // The "Events" row of the settings grid governs it, as it does the other event notices a member opts into.
      category: 'events',
      preview: notice('event-invite', { name: displayName(actor), event: event.title }),
      link: INVITED_EVENTS_HREF,
    });
  }
  return { ok: true, value: { invite: toInviteeDTO(outcome.row), created: outcome.created } };
}

/** The host or a co-host takes an invite back. Removing one that is already gone succeeds; nobody is told. */
export async function uninvite(input: {
  eventId: string;
  actorId: string;
  inviteeId: string;
}): Promise<InviteResult<true>> {
  const event = await readEvent(input.eventId);
  if (!event || !(await mayInvite(event, input.actorId))) return refuse('NOT_FOUND', 404);
  await prisma.$transaction(async (tx) => {
    await lockKey(tx, inviteLockName(input.eventId));
    await tx.eventInvite.deleteMany({ where: { eventId: input.eventId, inviteeId: input.inviteeId } });
  });
  return { ok: true, value: true };
}

/** The invitee declines: the invite is deleted. Declining one that is already gone succeeds. */
export async function decline(eventId: string, userId: string): Promise<InviteResult<true>> {
  await prisma.eventInvite.deleteMany({ where: { eventId, inviteeId: userId } });
  return { ok: true, value: true };
}

/** The people invited, for the host or an accepted co-host. Everyone else is told the event does not exist. */
export async function listInvites(eventId: string, actorId: string): Promise<InviteResult<EventInviteDTO[]>> {
  const event = await readEvent(eventId);
  if (!event || !(await mayInvite(event, actorId))) return refuse('NOT_FOUND', 404);
  const rows = await prisma.eventInvite.findMany({
    where: { eventId },
    orderBy: [{ createdAt: 'desc' }, { id: 'asc' }],
    take: MAX_EVENT_INVITES,
    select: inviteeSelect,
  });
  return { ok: true, value: rows.map(toInviteeDTO) };
}

/** The ids of the events `userId` was invited to (at most `limit`), newest invite first. */
export async function invitedEventIds(userId: string, limit = 100): Promise<string[]> {
  const rows = await prisma.eventInvite.findMany({
    where: { inviteeId: userId },
    orderBy: { createdAt: 'desc' },
    take: Math.min(Math.max(1, limit), 200),
    select: { eventId: true },
  });
  return (Array.isArray(rows) ? rows : []).map((r) => r.eventId);
}

/**
 * The viewer's pending invites: to an event that is not canceled, has not finished, and that they can still see, with
 * no RSVP from them yet (an RSVP is the answer). At most 50.
 */
export async function listMyInvites(userId: string, now: Date = new Date()): Promise<MyInviteDTO[]> {
  const rows = await prisma.eventInvite.findMany({
    where: {
      inviteeId: userId,
      event: {
        ...invitableEvent,
        canceledAt: null,
        OR: [
          { startsAt: { gte: now } },
          { endsAt: { gte: now } },
          { recurrence: { not: null }, OR: [{ recurUntil: null }, { recurUntil: { gte: now } }] },
        ],
        rsvps: { none: { userId } },
      },
    },
    orderBy: { createdAt: 'desc' },
    take: MAX_EVENT_INVITES,
    select: {
      createdAt: true,
      inviter: { select: userDisplaySelect },
      event: { select: { id: true, title: true, kind: true, startsAt: true, endsAt: true, communityId: true } },
    },
  });
  const visible = await Promise.all(
    rows.map(async (r) => ((await canViewCommunityEvents(r.event.communityId, userId)) ? r : null)),
  );
  return visible
    .filter((r): r is NonNullable<typeof r> => r !== null)
    .map((r) => {
      const inviter = resolveUser(r.inviter);
      return {
        eventId: r.event.id,
        title: r.event.title,
        kind: r.event.kind,
        startsAt: r.event.startsAt.toISOString(),
        endsAt: r.event.endsAt ? r.event.endsAt.toISOString() : null,
        invitedAt: r.createdAt.toISOString(),
        inviter: { id: inviter.id, name: inviter.name, handle: inviter.handle },
      };
    });
}

/**
 * Account erasure operations (the cascade never fires on an anonymised account): every invite the member sent and
 * every invite they received.
 */
export function eventInviteErasureOps(userId: string) {
  return [prisma.eventInvite.deleteMany({ where: { OR: [{ inviterId: userId }, { inviteeId: userId }] } })] as const;
}

/** The data export: the invites the member sent and received, each with the event named. */
export async function exportEventInvites(userId: string) {
  const rows = await prisma.eventInvite.findMany({
    where: { OR: [{ inviterId: userId }, { inviteeId: userId }] },
    orderBy: { createdAt: 'asc' },
    take: 1000,
    select: {
      eventId: true,
      inviterId: true,
      inviteeId: true,
      createdAt: true,
      event: { select: { title: true, startsAt: true } },
    },
  });
  return (Array.isArray(rows) ? rows : []).map((r) => ({
    eventId: r.eventId,
    title: r.event.title,
    startsAt: r.event.startsAt.toISOString(),
    direction: r.inviterId === userId ? ('sent' as const) : ('received' as const),
    invitedAt: r.createdAt.toISOString(),
  }));
}
