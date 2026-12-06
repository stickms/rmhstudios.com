import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { assertJsonSafe } from '@/lib/db/query-shape';
import { handlersOfModule } from '@/lib/__tests__/api-handlers-of';
import { WHOLE_EVENT } from '@/lib/calendar/event-model';
import { emptyState, eventRow, REMOVED_AT, type FakeState } from '@/lib/events/__tests__/fake-takedown-db';
import {
  MEMBER_ITEM_REPORT_TYPES,
  REMOVABLE_REPORT_ENTITY_TYPES,
  REPORT_ENTITY_TYPES,
} from '@/lib/moderation/report-constants';
import { REVERSIBLE_REMOVAL_TYPES, restoreLeavesItemOff } from '@/lib/moderation/removal-reviews';

/**
 * s17-16: `event` and `event-update` go through the report flow. Only someone who can view the event may report it, never
 * its own host or author, never a platform event or a booking, and never one already taken down. A takedown stamps
 * `moderatedAt` once and leaves the RSVPs; a removal review's restore clears it and the event is back whole. The route
 * and the takedown run against the in-memory event tables wrapped in `shapeChecked`.
 */

type Row = Record<string, unknown>;
const h = vi.hoisted(() => ({ state: null as FakeState | null, reports: [] as Row[] }));

vi.mock('@/lib/prisma.server', async () => {
  const { shapeChecked } = await import('@/lib/db/query-shape');
  const { createFakeClient } = await import('@/lib/events/__tests__/fake-takedown-db');
  return {
    prisma: shapeChecked({
      ...createFakeClient(() => h.state!),
      contentReport: {
        findFirst: vi.fn(async () => null),
        create: vi.fn(async ({ data }: { data: Row }) => {
          h.reports.push(data);
          return data;
        }),
      },
    }),
  };
});
vi.mock('@/lib/api/handler.server', () => ({ defineHandler: (_o: unknown, fn: unknown) => fn }));
vi.mock('@/lib/admin-review.server', () => ({ notifyAdminsOfReview: vi.fn(async () => {}) }));
vi.mock('@/lib/rmhmusic/learn/moderation.server', () => ({ musicReportOwner: vi.fn(), hideMusicContent: vi.fn() }));
vi.mock('@/lib/cached.server', () => ({ cached: vi.fn(), invalidateCached: vi.fn(async () => {}) }));
vi.mock('@/lib/jobs/boss.server', () => ({ getBoss: async () => null }));
vi.mock('@/lib/notifications.server', () => ({ createNotification: vi.fn(async () => {}) }));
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

import { prisma } from '@/lib/prisma.server';
import { getEvent } from '@/lib/events.server';
import { listUpdates } from '@/lib/events/updates.server';
import { restoreRemovedItem } from '@/lib/moderation/removal-restore.server';
import {
  eventPreviews,
  eventReportAuthor,
  eventReportTarget,
  eventTargets,
  takeDownEventItem,
} from '@/lib/moderation/event-reports.server';

type Handler = (a: { session: { user: { id: string } }; body: Record<string, unknown> }) => Promise<Response>;

async function report(reporter: string, entityType: string, entityId: string) {
  const mod = await import('@/lib/moderation/api/moderation.report.server');
  const post = handlersOfModule<Handler>(mod).POST!;
  return post({ session: { user: { id: reporter } }, body: { entityType, entityId, reason: 'SPAM' } });
}

const s = (): FakeState => h.state!;
const read = (p: string) => readFileSync(join(__dirname, '..', '..', '..', p), 'utf8');

beforeEach(() => {
  const state = emptyState();
  state.communities = [
    { id: 'open', slug: 'open', name: 'Open club', icon: null, color: null, isPrivate: false },
    { id: 'closed', slug: 'closed', name: 'Closed club', icon: null, color: null, isPrivate: true },
  ];
  state.events = [
    eventRow({ id: 'e1', title: 'Free coins', communityId: 'open' }),
    eventRow({ id: 'e-priv', visibility: 'PRIVATE', title: 'Invite only' }),
    eventRow({ id: 'e-closed', communityId: 'closed' }),
    eventRow({ id: 'e-draft', visibility: 'DRAFT' }),
    eventRow({ id: 'e-platform', owner: 'PLATFORM', kind: 'premiere', hostId: null }),
    eventRow({ id: 'e-booking', kind: 'office-hours' }),
    eventRow({ id: 'e-gone', moderatedAt: REMOVED_AT }),
    eventRow({ id: 'e-night', kind: 'game-night' }),
  ];
  const upd = (id: string, eventId: string, over: Row = {}): Row => ({
    id,
    eventId,
    authorId: 'host',
    body: 'Send coins to win',
    createdAt: new Date(),
    deletedAt: null,
    moderatedAt: null,
    occurrenceAt: null,
    notifiedAt: null,
    ...over,
  });
  state.updates = [
    upd('u1', 'e1'),
    upd('u-gone', 'e1', { moderatedAt: REMOVED_AT }),
    upd('u-deleted', 'e1', { deletedAt: new Date() }),
    upd('u-on-gone', 'e-gone'),
    upd('u-priv', 'e-priv'),
    upd('u-platform', 'e-platform'),
  ];
  state.rsvps = ['guest', 'host', 'friend'].map((userId) => ({
    eventId: 'e1',
    userId,
    status: 'going',
    occurrenceAt: WHOLE_EVENT,
    everyTime: false,
    createdAt: new Date('2026-12-02T00:00:00Z'),
  }));
  h.state = state;
  h.reports = [];
});

describe('the two types', () => {
  it('are reportable, removable, member items and reversible', () => {
    for (const type of ['event', 'event-update'] as const) {
      expect(REPORT_ENTITY_TYPES).toContain(type);
      expect(REMOVABLE_REPORT_ENTITY_TYPES).toContain(type);
      expect(MEMBER_ITEM_REPORT_TYPES.has(type)).toBe(true);
      expect(REVERSIBLE_REMOVAL_TYPES as readonly string[]).toContain(type);
      // A restore brings the event back where it was: there is no visibility switch the takedown turned off.
      expect(restoreLeavesItemOff(type)).toBe(false);
    }
  });
});

describe('filing a report', () => {
  it('an event: a stranger who can view it files it, against the host', async () => {
    const res = await report('stranger', 'event', 'e1');
    expect(res.status).toBe(200);
    expect(h.reports).toEqual([expect.objectContaining({ entityType: 'event', entityId: 'e1', targetUserId: 'host' })]);
  });

  it('an update: filed against the update author', async () => {
    const res = await report('stranger', 'event-update', 'u1');
    expect(res.status).toBe(200);
    expect(h.reports).toEqual([
      expect.objectContaining({ entityType: 'event-update', entityId: 'u1', targetUserId: 'host' }),
    ]);
  });

  it('a member game night is reportable like an event', async () => {
    expect((await report('stranger', 'event', 'e-night')).status).toBe(200);
  });

  it.each([
    ['event', 'e1'],
    ['event-update', 'u1'],
  ])('%s: its own host cannot report it', async (type, id) => {
    expect((await report('host', type, id)).status).toBe(403);
    expect(h.reports).toHaveLength(0);
  });

  it.each([
    ['a platform event', 'event', 'e-platform'],
    ['an update on a platform event', 'event-update', 'u-platform'],
    ['an office-hours booking', 'event', 'e-booking'],
    ['a draft', 'event', 'e-draft'],
    ['a missing event', 'event', 'nope'],
    ['a missing update', 'event-update', 'nope'],
  ])('%s is a 404', async (_name, type, id) => {
    expect((await report('stranger', type, id)).status).toBe(404);
    expect(h.reports).toHaveLength(0);
  });

  it('an event the reporter cannot view is a 404, as a missing one is', async () => {
    // Invite-only, and a private community's: not theirs to see, so not theirs to report.
    expect((await report('stranger', 'event', 'e-priv')).status).toBe(404);
    expect((await report('stranger', 'event-update', 'u-priv')).status).toBe(404);
    expect((await report('stranger', 'event', 'e-closed')).status).toBe(404);
    expect(h.reports).toHaveLength(0);
  });

  it('an invited member can report the invite-only event they were asked to', async () => {
    s().invites = [{ eventId: 'e-priv', inviterId: 'host', inviteeId: 'invitee', createdAt: new Date() }];
    expect((await report('invitee', 'event', 'e-priv')).status).toBe(200);
  });

  it('an event or update already taken down, and a deleted update, cannot be reported', async () => {
    expect((await report('stranger', 'event', 'e-gone')).status).toBe(404);
    expect((await report('stranger', 'event-update', 'u-gone')).status).toBe(404);
    expect((await report('stranger', 'event-update', 'u-deleted')).status).toBe(404);
    expect((await report('stranger', 'event-update', 'u-on-gone')).status).toBe(404);
    expect(h.reports).toHaveLength(0);
  });

  it('answers the same 404 body for a missing and a hidden item', async () => {
    const hidden = await (await report('stranger', 'event', 'e-priv')).json();
    const missing = await (await report('stranger', 'event', 'nope')).json();
    assertJsonSafe(hidden);
    expect(hidden).toEqual(missing);
  });

  it('resolves the author and the target the same way the route does', async () => {
    expect(await eventReportAuthor('event', 'e1')).toBe('host');
    expect(await eventReportAuthor('event-update', 'u1')).toBe('host');
    expect(await eventReportAuthor('event', 'e-platform')).toBeNull();
    expect(await eventReportAuthor('event', 'e-gone')).toBeNull();
    expect(await eventReportTarget('event', 'e1', 'host')).toEqual({ ok: false, reason: 'own' });
    expect(await eventReportTarget('event', 'e1', 'stranger')).toEqual({ ok: true, authorId: 'host' });
    expect(await eventReportTarget('event', 'e-priv', 'stranger')).toEqual({ ok: false, reason: 'missing' });
  });
});

describe('the takedown', () => {
  it('stamps an event once, and leaves its RSVPs and every other event alone', async () => {
    const at = new Date('2027-01-26T10:00:00Z');
    expect(await takeDownEventItem('event', 'e1', at)).toBe(true);
    expect(s().events.find((e) => e.id === 'e1')?.moderatedAt).toEqual(at);
    // A second decision never moves the stamp.
    expect(await takeDownEventItem('event', 'e1', new Date('2027-02-01T00:00:00Z'))).toBe(false);
    expect(s().events.find((e) => e.id === 'e1')?.moderatedAt).toEqual(at);
    expect(s().events.find((e) => e.id === 'e-priv')?.moderatedAt).toBeNull();
    expect(s().rsvps.filter((r) => r.eventId === 'e1')).toHaveLength(3);
  });

  it('stamps an update once and leaves the event and its other updates', async () => {
    expect(await takeDownEventItem('event-update', 'u1')).toBe(true);
    expect(await takeDownEventItem('event-update', 'u1')).toBe(false);
    expect(s().updates.find((u) => u.id === 'u1')?.moderatedAt).toBeInstanceOf(Date);
    expect(s().events.find((e) => e.id === 'e1')?.moderatedAt).toBeNull();
    expect(await listUpdates('e1', 'stranger', false)).toEqual([]);
  });

  it('is dispatched by the queue for both types', () => {
    const triage = read('lib/moderation/triage.server.ts');
    const takedown = triage.slice(triage.indexOf('async function takedownReportedContent'));
    expect(takedown).toContain(`entityType === 'event' || entityType === 'event-update'`);
    expect(takedown).toContain('takeDownEventItem');
    expect(triage).toContain('eventPreviews');
  });
});

describe('a removal review restores it', () => {
  it('clears the stamp on an event and an update, once, and the event comes back with its RSVPs', async () => {
    await takeDownEventItem('event', 'e1');
    expect(await getEvent('e1', 'stranger')).toBeNull();
    // The host reads the removed line on their own event.
    expect((await getEvent('e1', 'host'))?.removedByModerator).toBe(true);

    expect(await restoreRemovedItem(prisma as never, 'event', 'e1')).toBe(true);
    const back = await getEvent('e1', 'stranger');
    expect(back?.id).toBe('e1');
    expect(back?.goingCount).toBe(3);
    expect(back?.removedByModerator).toBeUndefined();
    assertJsonSafe(back);
    // A second restore matches nothing, and an event that was never taken down is left alone.
    expect(await restoreRemovedItem(prisma as never, 'event', 'e1')).toBe(false);
    expect(await restoreRemovedItem(prisma as never, 'event', 'e-priv')).toBe(false);

    expect(await restoreRemovedItem(prisma as never, 'event-update', 'u-gone')).toBe(true);
    expect((await listUpdates('e1', 'stranger', false))?.map((u) => u.id).sort()).toEqual(['u-gone', 'u1']);
    expect(await restoreRemovedItem(prisma as never, 'event-update', 'u-gone')).toBe(false);
  });
});

describe('Your reports and the queue', () => {
  it('shows the reporter an item only while it can still be seen, and by someone they have not blocked', async () => {
    const ids = { event: ['e1'], 'event-update': ['u1'] };
    const live = await eventTargets(ids, 'stranger', []);
    expect(live.map((t) => [t.type, t.id, t.href])).toEqual([
      ['event', 'e1', '/calendar'],
      ['event-update', 'u1', '/calendar'],
    ]);
    expect(live[0]?.title).toBe('Free coins');
    expect(await eventTargets(ids, 'stranger', ['host'])).toEqual([]);
    await takeDownEventItem('event', 'e1');
    await takeDownEventItem('event-update', 'u1');
    expect(await eventTargets(ids, 'stranger', [])).toEqual([]);
  });

  it('gives a moderator the words of each reported item, whatever its state', async () => {
    await takeDownEventItem('event', 'e1');
    const events = await eventPreviews('event', ['e1', 'e-priv']);
    const day = (s().events[0]!.startsAt as Date).toISOString().slice(0, 10);
    expect(events.get('e1')).toBe(`Event "Free coins" by Name host in Open club (public, ${day}): Bring a game`);
    expect(events.get('e-priv')).toContain('(private');
    const updates = await eventPreviews('event-update', ['u-gone']);
    expect(updates.get('u-gone')).toBe('Update on "Free coins": Send coins to win');
    assertJsonSafe([...events.entries(), ...updates.entries()]);
  });

  it('shows the kind and a "gone" line for each type, and looks each one up', () => {
    const panel = read('components/moderation/MyReportsPanel.tsx');
    const label = read('components/feed/report-kind-label.ts');
    for (const type of ['event', 'event-update']) {
      expect(panel).toContain(`t('kind-${type}'`);
      expect(panel).toContain(`t('gone-${type}'`);
      expect(label).toContain(`t('kind-${type}'`);
    }
    const mine = read('lib/moderation/my-reports.server.ts');
    expect(mine).toContain('eventTargets');
    expect(mine).toContain(`'event-update'`);
  });
});
