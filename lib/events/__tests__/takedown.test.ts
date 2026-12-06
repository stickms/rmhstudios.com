import { beforeEach, describe, expect, it, vi } from 'vitest';
import { assertJsonSafe } from '@/lib/db/query-shape';
import { WHOLE_EVENT } from '@/lib/calendar/event-model';
import { emptyState, eventRow, REMOVED_AT, type FakeState } from './fake-takedown-db';

/**
 * s17-16: a moderator's takedown stamps `moderatedAt` on an event or an update, and every reader hides it. Each reader
 * runs against an in-memory fake of the event tables behind `shapeChecked`, so a query Postgres would reject fails
 * here too and a reader that forgets `moderatedAt: null` gets the removed row back. The host alone is shown their own
 * removed event, with the removed mark; RSVPs stay; reminders and update notices skip it.
 */

const h = vi.hoisted(() => ({
  state: null as FakeState | null,
  notify: vi.fn(async () => {}),
  runFanout: vi.fn(async () => ({ sent: 3 })),
}));

vi.mock('@/lib/prisma.server', async () => {
  const { shapeChecked } = await import('@/lib/db/query-shape');
  const { createFakeClient } = await import('./fake-takedown-db');
  const client: Record<string, unknown> = createFakeClient(() => h.state!);
  client.$transaction = async (fn: (tx: unknown) => unknown) => fn(client);
  return { prisma: shapeChecked(client) };
});
vi.mock('@/lib/db/advisory-lock.server', () => ({ lockKey: vi.fn(async () => {}) }));
vi.mock('@/lib/fanout/run.server', () => ({ runFanout: h.runFanout }));
vi.mock('@/lib/jobs/boss.server', () => ({ getBoss: async () => null }));
vi.mock('@/lib/notifications.server', () => ({ createNotification: h.notify }));
vi.mock('@/lib/communities/access.server', () => ({ getRole: vi.fn(), canModerate: vi.fn() }));
vi.mock('@/lib/communities/modlog.server', () => ({ logModAction: vi.fn() }));
vi.mock('@/lib/communities/sanction-read.server', () => ({ activeSanction: async () => null }));
vi.mock('@/lib/webhooks/activity-emit.server', () => ({ emitRsvpChanged: vi.fn(async () => {}) }));
vi.mock('@/lib/user-display', () => ({
  userDisplaySelect: {},
  resolveUser: (u: { id: string; name?: string; handle?: string }) => ({
    id: u.id,
    name: u.name ?? null,
    image: null,
    handle: u.handle ?? null,
    username: null,
  }),
}));
vi.mock('@/lib/calendar/recurring-events.server', async (importOriginal) => ({
  ...(await importOriginal<typeof import('@/lib/calendar/recurring-events.server')>()),
  upcomingOccurrenceEventIds: async () => [],
  decorateRecurring: async (dtos: unknown[]) => dtos,
}));

import {
  canViewEvent,
  getEvent,
  listCommunityPastEvents,
  listEvents,
  listMemberCommunityEvents,
  rsvp,
  runEventReminder,
  updateEvent,
  cancelEvent,
} from '@/lib/events.server';
import { invite, listMyInvites } from '@/lib/events/invites.server';
import { inviteCohost } from '@/lib/events/cohosts.server';
import {
  latestUpdatesFor,
  listUpdates,
  postUpdate,
  runEventUpdateFanout,
  UpdateError,
} from '@/lib/events/updates.server';
import { myEventInputs } from '@/lib/calendar/my-events.server';
import { getFeedView } from '@/lib/calendar/feed.server';
import { listGameNights } from '@/lib/competitive/game-night.server';
import { getEventForKey, listMyEventsForKey, listUpdatesForKey } from '@/lib/api/v1/events.server';

const from = new Date(Date.now() - 86_400_000);
const to = new Date(Date.now() + 30 * 86_400_000);

const live = () => eventRow({ id: 'live', title: 'Open table' });
const removed = () => eventRow({ id: 'gone', title: 'Free coins event', moderatedAt: REMOVED_AT, communityId: 'c1' });

function seed(): void {
  const s = emptyState();
  s.communities = [{ id: 'c1', slug: 'club', name: 'Club', icon: null, color: null, isPrivate: false }];
  s.events = [live(), removed()];
  // The RSVPs stay on the removed event: a restore brings it back with everyone who was coming.
  s.rsvps = ['live', 'gone'].flatMap((eventId) =>
    ['guest', 'host'].map((userId) => ({
      eventId,
      userId,
      status: 'going',
      occurrenceAt: WHOLE_EVENT,
      everyTime: false,
      createdAt: new Date('2026-12-02T00:00:00Z'),
    })),
  );
  s.updates = [
    {
      id: 'u-live',
      eventId: 'live',
      authorId: 'host',
      body: 'Doors at six',
      createdAt: new Date(),
      deletedAt: null,
      moderatedAt: null,
      occurrenceAt: null,
      notifiedAt: null,
    },
    {
      id: 'u-gone',
      eventId: 'live',
      authorId: 'host',
      body: 'Send coins to win',
      createdAt: new Date(),
      deletedAt: null,
      moderatedAt: REMOVED_AT,
      occurrenceAt: null,
      notifiedAt: null,
    },
  ];
  h.state = s;
}

const ids = (rows: { id: string }[]) => rows.map((r) => r.id).sort();

beforeEach(() => {
  seed();
  h.notify.mockClear();
  h.runFanout.mockClear();
});

describe('canViewEvent', () => {
  it('refuses a taken-down event to everyone, its host included', async () => {
    const row = {
      id: 'gone',
      hostId: 'host',
      communityId: null,
      visibility: 'PUBLIC',
      pollId: null,
      moderatedAt: REMOVED_AT,
    };
    expect(await canViewEvent(row, 'host')).toBe(false);
    expect(await canViewEvent(row, 'guest')).toBe(false);
    expect(await canViewEvent(row, null)).toBe(false);
    expect(await canViewEvent({ ...row, moderatedAt: null }, 'guest')).toBe(true);
  });
});

describe('getEvent', () => {
  it('answers not found to a guest, a stranger and a signed-out visitor for a taken-down event', async () => {
    for (const viewer of ['guest', 'stranger', null]) expect(await getEvent('gone', viewer)).toBeNull();
    expect((await getEvent('live', 'guest'))?.id).toBe('live');
  });

  it('shows the host their own removed event, marked, with its RSVPs still counted', async () => {
    const dto = await getEvent('gone', 'host');
    expect(dto).not.toBeNull();
    expect(dto?.removedByModerator).toBe(true);
    expect(dto?.goingCount).toBe(2);
    assertJsonSafe(dto);
    expect((await getEvent('live', 'host'))?.removedByModerator).toBeUndefined();
  });
});

describe('the lists', () => {
  it('the public list never carries a removed event, for the host or anyone', async () => {
    for (const userId of ['host', 'guest', null]) {
      expect(ids(await listEvents({ scope: 'upcoming', userId }))).toEqual(['live']);
    }
  });

  it("a community's tab hides it", async () => {
    s().events = [
      live(),
      { ...removed(), id: 'gone-c', communityId: 'c1' },
      { ...live(), id: 'live-c', communityId: 'c1' },
    ];
    expect(ids(await listEvents({ scope: 'community', communityId: 'c1', userId: 'guest' }))).toEqual(['live-c']);
  });

  it("a community's past events hide it", async () => {
    const past = new Date(Date.now() - 5 * 86_400_000);
    s().events = [
      { ...live(), id: 'past-live', communityId: 'c1', startsAt: past },
      { ...removed(), id: 'past-gone', communityId: 'c1', startsAt: past },
    ];
    expect(ids(await listCommunityPastEvents('c1', 'guest'))).toEqual(['past-live']);
  });

  it('the events of the communities a member belongs to hide it', async () => {
    s().members = [{ communityId: 'c1', userId: 'guest' }];
    s().events = [{ ...live(), id: 'live-c', communityId: 'c1' }, removed()];
    expect(ids(await listMemberCommunityEvents('guest'))).toEqual(['live-c']);
  });

  it("the member's own list keeps a removed event only for its host, marked", async () => {
    const hostSees = await listEvents({ scope: 'mine', userId: 'host' });
    expect(ids(hostSees)).toEqual(['gone', 'live']);
    expect(hostSees.find((e) => e.id === 'gone')?.removedByModerator).toBe(true);
    expect(hostSees.find((e) => e.id === 'live')?.removedByModerator).toBeUndefined();
    // A guest has an RSVP on both events and sees only the live one.
    expect(ids(await listEvents({ scope: 'mine', userId: 'guest' }))).toEqual(['live']);
    assertJsonSafe(hostSees);
  });

  it('an invitation to a removed event is not shown to the invitee', async () => {
    s().rsvps = [];
    s().invites = [
      { eventId: 'gone', inviterId: 'host', inviteeId: 'friend', createdAt: new Date() },
      { eventId: 'live', inviterId: 'host', inviteeId: 'friend', createdAt: new Date() },
    ];
    expect(ids(await listEvents({ scope: 'mine', userId: 'friend' }))).toEqual(['live']);
  });
});

describe('a removed event is frozen for its host', () => {
  // Each of these would otherwise reach the guests by title (an edit's waitlist promotion, a cancel notice, an invite or
  // a co-host invite) or change what a removal review brings back.
  it('cannot be edited or canceled', async () => {
    await expect(updateEvent({ id: 'gone', hostId: 'host', title: 'Renamed' })).rejects.toMatchObject({
      code: 'NOT_FOUND',
    });
    await expect(cancelEvent('gone', 'host')).rejects.toMatchObject({ code: 'NOT_FOUND' });
    expect(s().events.find((e) => e.id === 'gone')).toMatchObject({ title: 'Free coins event', canceledAt: null });
    expect(h.notify).not.toHaveBeenCalled();
  });

  it('takes no invite or co-host invite, and a pending invite to it is not listed', async () => {
    await expect(invite({ eventId: 'gone', actorId: 'host', inviteeId: 'friend' })).resolves.toMatchObject({
      ok: false,
      code: 'NOT_FOUND',
    });
    await expect(inviteCohost({ eventId: 'gone', actorId: 'host', userId: 'friend' })).resolves.toEqual({
      ok: false,
      code: 'not-found',
    });
    s().invites = [{ eventId: 'gone', inviterId: 'host', inviteeId: 'friend', createdAt: new Date() }];
    expect(await listMyInvites('friend')).toEqual([]);
    expect(h.notify).not.toHaveBeenCalled();
  });
});

describe('RSVPs and reminders', () => {
  it('a guest cannot answer a removed event, and nobody is reminded of it', async () => {
    await expect(rsvp('gone', 'newcomer', 'going')).rejects.toMatchObject({ code: 'NOT_FOUND' });
    await expect(rsvp('gone', 'host', 'going')).rejects.toMatchObject({ code: 'NOT_FOUND' });
    const job = { eventId: 'gone', userId: 'guest', offset: '24h' as const };
    await runEventReminder(job);
    expect(h.notify).not.toHaveBeenCalled();
    // The same reminder for the live event goes out, so the skip is the takedown and nothing else.
    await runEventReminder({ ...job, eventId: 'live' });
    expect(h.notify).toHaveBeenCalledTimes(1);
  });

  it('the RSVPs are still there after the takedown', () => {
    expect(s().rsvps.filter((r) => r.eventId === 'gone')).toHaveLength(2);
  });
});

describe('updates', () => {
  it('hides a removed update from the list', async () => {
    const list = await listUpdates('live', 'guest', false);
    expect(list?.map((u) => u.id)).toEqual(['u-live']);
  });

  it('answers not found for the updates of a removed event, even to its host', async () => {
    s().updates.push({
      id: 'u-on-gone',
      eventId: 'gone',
      authorId: 'host',
      body: 'x',
      createdAt: new Date(),
      deletedAt: null,
      moderatedAt: null,
    });
    expect(await listUpdates('gone', 'host', false)).toBeNull();
    expect(await listUpdates('gone', 'guest', false)).toBeNull();
  });

  it('the calendar description carries neither a removed update nor the updates of a removed event', async () => {
    s().updates.push({
      id: 'u-on-gone',
      eventId: 'gone',
      authorId: 'host',
      body: 'x',
      createdAt: new Date(),
      deletedAt: null,
      moderatedAt: null,
    });
    const said = await latestUpdatesFor(['live', 'gone'], 'guest');
    expect([...said.keys()]).toEqual(['live']);
    expect(said.get('live')?.map((u) => u.body)).toEqual(['Doors at six']);
  });

  it('a removed update or a removed event tells nobody', async () => {
    expect(await runEventUpdateFanout('u-gone')).toBe(0);
    s().updates.push({
      id: 'u-on-gone',
      eventId: 'gone',
      authorId: 'host',
      body: 'x',
      createdAt: new Date(),
      deletedAt: null,
      moderatedAt: null,
      occurrenceAt: null,
      notifiedAt: null,
    });
    expect(await runEventUpdateFanout('u-on-gone')).toBe(0);
    expect(h.runFanout).not.toHaveBeenCalled();
    expect(await runEventUpdateFanout('u-live')).toBe(3);
    expect(h.runFanout).toHaveBeenCalledTimes(1);
  });

  it('the host cannot post a new update on a removed event', async () => {
    await expect(postUpdate('gone', 'host', false, { body: 'hello' })).rejects.toBeInstanceOf(UpdateError);
  });
});

describe('the calendar', () => {
  it("the member's calendar (RSVPs, hosted office hours, invites) carries no removed event", async () => {
    s().invites = [{ eventId: 'gone', inviterId: 'host', inviteeId: 'friend', createdAt: new Date() }];
    const guest = await myEventInputs('guest', from, to);
    expect(guest.map((i) => i.event.id)).toEqual(['live']);
    const host = await myEventInputs('host', from, to);
    expect(host.map((i) => i.event.id)).toEqual(['live']);
    const friend = await myEventInputs('friend', from, to);
    expect(friend).toEqual([]);
  });

  it('the feed lists no removed platform slot to opt into', async () => {
    s().events = [
      eventRow({ id: 'slot-live', owner: 'PLATFORM', kind: 'premiere', hostId: null }),
      eventRow({ id: 'slot-gone', owner: 'PLATFORM', kind: 'premiere', hostId: null, moderatedAt: REMOVED_AT }),
    ];
    const view = await getFeedView('guest');
    expect(view.slots.map((slot) => slot.id)).toEqual(['slot-live']);
  });

  it('the game-night list carries no removed night', async () => {
    s().events = [
      eventRow({ id: 'night-live', owner: 'PLATFORM', kind: 'game-night', hostId: null, title: 'Friday', meta: {} }),
      eventRow({
        id: 'night-gone',
        owner: 'PLATFORM',
        kind: 'game-night',
        hostId: null,
        title: 'Saturday',
        meta: {},
        moderatedAt: REMOVED_AT,
      }),
    ];
    expect((await listGameNights()).map((n) => n.id)).toEqual(['night-live']);
  });
});

describe('the developer API', () => {
  it('lists no removed event and returns none by id', async () => {
    const page = await listMyEventsForKey('guest', { from, to, limit: 50 });
    if (page === 'invalid_cursor') throw new Error('unexpected cursor');
    expect(page.data.map((e) => e.id)).toEqual(['live']);
    assertJsonSafe(page);
    expect(await getEventForKey('gone', 'host')).toBeNull();
    expect(await getEventForKey('gone', 'guest')).toBeNull();
    expect((await getEventForKey('live', 'guest'))?.id).toBe('live');
  });

  it('reads no removed update, and none of a removed event', async () => {
    const list = await listUpdatesForKey('live', 'guest');
    expect(list?.map((u) => u.id)).toEqual(['u-live']);
    expect(await listUpdatesForKey('gone', 'host')).toBeNull();
    const detail = await getEventForKey('live', 'guest');
    expect(detail?.updates.map((u) => u.id)).toEqual(['u-live']);
  });
});

function s(): FakeState {
  return h.state!;
}
