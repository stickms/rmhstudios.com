/**
 * Invites to member events (s17-10), the pure half: the cap, who may be asked, and the shapes the panel and the
 * calendar read. Client-safe: no Prisma, no server imports.
 *
 * An invite makes a PRIVATE event visible to its invitee (`canViewPrivateEvent`) and puts it on their calendar. The
 * host or an accepted co-host sends one, to a member who follows them back (or whom they follow back) or who belongs to
 * the event's community. Blocks in either direction and banned members are refused.
 */

/** Where an invitee answers: the Events tab, opened on their own events (`EventsColumn` reads the hash). */
export const INVITED_EVENTS_HREF = '/communities?tab=events#events-mine';

/** At most this many invites per event (`EVENT_INVITE_LIMIT`). */
export const MAX_EVENT_INVITES = 50;

/** Why a member cannot be invited right now; `null` when they can. */
export type InviteIneligibility = 'self' | 'user-not-found' | 'banned' | 'blocked' | 'not-connected' | 'cannot-view';

export interface InviteFacts {
  /** The invitee is the inviter, or hosts the event. */
  isHostOrSelf: boolean;
  /** The invitee exists. */
  exists: boolean;
  /** The invitee is banned now. */
  banned: boolean;
  /** A block exists between the invitee and the inviter, or between the invitee and the host, in either direction. */
  blocked: boolean;
  /** Each follows the other. */
  mutualFollow: boolean;
  /** The event belongs to a community and the invitee is a member of it. */
  communityMember: boolean;
  /** The event can be seen by the invitee once invited (a private community's events need membership). */
  canView: boolean;
}

/** The first reason in force, in the order a member would want to hear it. */
export function inviteIneligibility(f: InviteFacts): InviteIneligibility | null {
  if (f.isHostOrSelf) return 'self';
  if (!f.exists) return 'user-not-found';
  if (f.banned) return 'banned';
  if (f.blocked) return 'blocked';
  if (!f.mutualFollow && !f.communityMember) return 'not-connected';
  if (!f.canView) return 'cannot-view';
  return null;
}

/** Whether another invite fits under the cap. */
export const hasInviteRoom = (rows: number): boolean => rows < MAX_EVENT_INVITES;

/** What a refused invite says to the client (the code is a taxonomy `ErrorCode`, picked by the route). */
export function inviteRefusalStatus(why: InviteIneligibility): 400 | 403 | 404 {
  if (why === 'self') return 400;
  if (why === 'user-not-found') return 404;
  return 403;
}

export interface EventInviteDTO {
  /** The invitee. */
  id: string;
  name: string | null;
  handle: string | null;
  image: string | null;
  invitedAt: string;
}

/** One pending invite as the invitee reads it. */
export interface MyInviteDTO {
  eventId: string;
  title: string;
  kind: string;
  startsAt: string;
  endsAt: string | null;
  invitedAt: string;
  inviter: { id: string; name: string | null; handle: string | null };
}

/** A person's label for a sentence: their name, else their @handle, else nothing. */
export function inviteeLabel(p: Pick<EventInviteDTO, 'name' | 'handle'>): string | null {
  const name = p.name?.trim();
  if (name) return name;
  return p.handle ? `@${p.handle}` : null;
}
