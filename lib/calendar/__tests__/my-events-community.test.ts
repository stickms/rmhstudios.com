/**
 * An RSVP outlives membership. The member's calendar (the ICS feed and the "Yours" grid,
 * both `myEventInputs`) reads the live event row, so without the community rule a member
 * who left, or was removed or banned from, a private community would keep receiving its
 * events' titles, descriptions, venues and future dates. Every event read there carries
 * the same predicate `listEvents('mine')` uses.
 */
import { describe, it, expect, vi, beforeEach } from 'vitest';

const h = vi.hoisted(() => ({
  rsvpFindMany: vi.fn(),
  eventFindMany: vi.fn(),
  pollResponseFindMany: vi.fn(),
}));

vi.mock('@/lib/prisma.server', () => ({
  prisma: {
    rsvp: { findMany: h.rsvpFindMany },
    event: { findMany: h.eventFindMany },
    availabilityPollResponse: { findMany: h.pollResponseFindMany },
  },
}));
vi.mock('@/lib/events/updates.server', () => ({ latestUpdatesFor: async () => new Map() }));
vi.mock('@/lib/events/occurrences.server', () => ({ overridesForEvents: async () => new Map() }));
vi.mock('@/lib/calendar/people.server', () => ({ loadPeople: async () => new Map() }));

import { myEventInputs } from '@/lib/calendar/my-events.server';

const VISIBLE = {
  OR: [
    { communityId: null },
    { community: { isPrivate: false } },
    { community: { members: { some: { userId: 'u1' } } } },
  ],
};

beforeEach(() => {
  h.rsvpFindMany.mockReset().mockResolvedValue([]);
  h.eventFindMany.mockReset().mockResolvedValue([]);
  h.pollResponseFindMany.mockReset().mockResolvedValue([{ pollId: 'poll1' }]);
});

describe('myEventInputs and private communities', () => {
  const from = new Date('2026-12-01T00:00:00Z');
  const to = new Date('2027-01-01T00:00:00Z');

  it('reads RSVP’d events only where the member may still see the community', async () => {
    await myEventInputs('u1', from, to);
    expect(h.rsvpFindMany.mock.calls[0][0].where.event.AND).toContainEqual(VISIBLE);
  });

  it('applies the same rule to the events of polls they answered and the office hours they host', async () => {
    await myEventInputs('u1', from, to);
    const wheres = h.eventFindMany.mock.calls.map(([a]) => a.where);
    expect(wheres).toHaveLength(2);
    for (const where of wheres) expect(where.AND).toContainEqual(VISIBLE);
  });
});
