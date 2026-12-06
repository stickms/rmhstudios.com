/**
 * Contracts for event invites (client-safe; types by `import type`). A refused call answers a taxonomy refusal body
 * (`refusalBody`): read its `code` with `errorField(e, 'code')` or render it with `useRefusalText()`.
 */
import type { z } from 'zod';
import { endpoint } from '@/lib/contract/endpoint';
import type { EventInviteDTO, MyInviteDTO } from '@/lib/events/invites';
import type { declineQuery, inviteBody, uninviteQuery } from '@/lib/events/invites-schema';

/** The people the host or a co-host invited (at most 50), newest first. */
export const listInvitesApi = endpoint<{
  res: { invites: EventInviteDTO[]; max: number };
}>()({ method: 'GET', path: '/api/events/$id/invites' });

/** Invite a member (repeating an invite changes and notifies nothing). */
export const inviteApi = endpoint<{
  body: z.infer<typeof inviteBody>;
  res: { invite: EventInviteDTO; created: boolean };
}>()({ method: 'POST', path: '/api/events/$id/invites' });

/** Take an invite back; removing one that is already gone succeeds. */
export const uninviteApi = endpoint<{
  query: z.infer<typeof uninviteQuery>;
  res: { success: true };
}>()({ method: 'DELETE', path: '/api/events/$id/invites' });

/** The viewer's pending invites: events they were invited to and have not answered. */
export const myInvitesApi = endpoint<{
  res: { invites: MyInviteDTO[] };
}>()({ method: 'GET', path: '/api/events/invites/mine' });

/** Decline an invite: it is deleted and the event leaves the viewer's calendar. */
export const declineInviteApi = endpoint<{
  query: z.infer<typeof declineQuery>;
  res: { success: true };
}>()({ method: 'DELETE', path: '/api/events/invites/mine' });
