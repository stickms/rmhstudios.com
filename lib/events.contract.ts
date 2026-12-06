/**
 * Contracts for /api/events (redesign audit C1, batch 7). Client-safe: types
 * only, no zod. A refused call answers `{ error }` (409 full / canceled, 403
 * not a community mod) — read it with `serverError(e)`.
 */
import { endpoint } from '@/lib/contract/endpoint';
import type { z } from 'zod';
import type { eventRecurrenceSchema } from '@/lib/calendar/schema';
import type { EventDTO, EventVenueKindValue, RsvpRequest, RsvpResult } from '@/lib/events.server';

/** Wire shape of the create body: dates are ISO strings, parsed with `z.coerce.date()` server-side. */
export interface CreateEventBody {
  title: string;
  description?: string | undefined;
  communityId?: string | undefined;
  startsAt: string;
  endsAt?: string | undefined;
  venueKind: EventVenueKindValue;
  venueRef?: string | undefined;
  capacity?: number | undefined;
  recurrence?: z.input<typeof eventRecurrenceSchema> | undefined;
  /** s17-10 — `PRIVATE` shows the event only to its host, co-hosts, invitees and people with an RSVP. */
  visibility?: 'PUBLIC' | 'PRIVATE' | undefined;
  /** s17-10 — make it a weekly game night (the repeat rule must be weekly). */
  gameNight?: { games: string[]; minutesPerGame: number } | undefined;
}

/** Wire shape of the update body: only what changes is sent; `null` clears the end, venue reference or capacity. */
export interface UpdateEventBody {
  title?: string | undefined;
  description?: string | undefined;
  startsAt?: string | undefined;
  endsAt?: string | null | undefined;
  venueKind?: EventVenueKindValue | undefined;
  venueRef?: string | null | undefined;
  capacity?: number | null | undefined;
}

/**
 * Upcoming events by scope: `upcoming` (public), `community` (with `communityId`) or `mine` (RSVP'd to, invited to, and
 * the game nights the viewer hosts; signed in).
 */
export const listEventsApi = endpoint<{
  query: {
    scope?: 'upcoming' | 'community' | 'mine' | undefined;
    communityId?: string | undefined;
  };
  res: { events: EventDTO[] };
}>()({
  method: 'GET',
  path: '/api/events',
});

/** Host an event (community events need a mod/owner role). 201 with the new event. */
export const createEventApi = endpoint<{
  body: CreateEventBody;
  res: {
    event: EventDTO;
  };
}>()({
  method: 'POST',
  path: '/api/events',
});

/** RSVP going / maybe, or `waitlist` on a full one-off event. 409 when the event is full, canceled or its waitlist is closed. */
export const rsvpEventApi = endpoint<{
  body: {
    status: RsvpRequest;
    everyTime?: boolean | undefined;
    occurrenceAt?: string | undefined;
  };
  res: RsvpResult;
}>()({
  method: 'POST',
  path: '/api/events/$id/rsvp',
});

/** Withdraw an RSVP. */
export const withdrawRsvpApi = endpoint<{
  query: {
    scope?: 'occurrence' | 'all' | undefined;
    occurrenceAt?: string | undefined;
  };
  res: RsvpResult;
}>()({
  method: 'DELETE',
  path: '/api/events/$id/rsvp',
});

/** Edit an event: the host, or an accepted co-host (403 otherwise; a co-host may not change the repeat rule). */
export const updateEventApi = endpoint<{
  body: UpdateEventBody;
  res: { event: EventDTO };
}>()({
  method: 'PATCH',
  path: '/api/events/$id',
});
