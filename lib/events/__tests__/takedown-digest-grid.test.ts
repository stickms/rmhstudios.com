import { beforeEach, describe, expect, it, vi } from 'vitest';
import { WHOLE_EVENT } from '@/lib/calendar/event-model';
import { emptyState, eventRow, REMOVED_AT, type FakeState } from './fake-takedown-db';

/**
 * s17-16: the digest email and the public grid (`/calendar`) read events through their own queries, so each is held
 * on its own: a taken-down event is not in the digest's "upcoming events" and not on the grid.
 */

const h = vi.hoisted(() => ({ state: null as FakeState | null }));

vi.mock('@/lib/prisma.server', async () => {
  const { shapeChecked } = await import('@/lib/db/query-shape');
  const { createFakeClient } = await import('./fake-takedown-db');
  const events = createFakeClient(() => h.state!);
  return {
    prisma: shapeChecked({
      ...events,
      user: {
        findUnique: async () => ({
          id: 'guest',
          email: 'guest@example.test',
          name: 'Guest Person',
          handle: 'guest',
          lastSeenAt: null,
          createdAt: new Date('2026-01-01T00:00:00Z'),
        }),
        findMany: async () => [],
      },
      follow: { findMany: async () => [] },
      newsArticle: { findFirst: async () => null },
      blogPost: { findFirst: async () => null },
      tournament: { findMany: async () => [] },
    }),
  };
});
vi.mock('@/lib/streak.server', () => ({ getStreak: async () => ({ current: 0 }) }));
vi.mock('@/lib/quests/engine.server', () => ({ getActiveQuests: async () => [] }));
vi.mock('@/lib/email/unsubscribe', () => ({ signUnsubToken: () => 'test-token-1' }));
vi.mock('@/lib/rmhladder/calendar-entries.server', () => ({ ladderCalendarFor: async () => [] }));

import { assembleDigest } from '@/lib/digest/assemble.server';
import { getGrid } from '@/lib/schedule/grid.server';

const start = new Date(Date.now() + 2 * 86_400_000);

function seed(): void {
  const s = emptyState();
  s.events = [
    eventRow({ id: 'live', title: 'Open table', startsAt: start }),
    eventRow({ id: 'gone', title: 'Free coins event', startsAt: start, moderatedAt: REMOVED_AT }),
  ];
  s.rsvps = ['live', 'gone'].map((eventId) => ({
    eventId,
    userId: 'guest',
    status: 'going',
    occurrenceAt: WHOLE_EVENT,
    everyTime: false,
    createdAt: new Date('2026-12-02T00:00:00Z'),
  }));
  h.state = s;
}

beforeEach(seed);

describe('the digest email', () => {
  it('lists the live event and never the removed one', async () => {
    const digest = await assembleDigest('guest');
    expect(digest).not.toBeNull();
    expect(digest!.text).toContain('Open table');
    expect(digest!.text).not.toContain('Free coins event');
    expect(digest!.html).not.toContain('Free coins event');
  });

  it('sends nothing when the only event the member was going to has been removed', async () => {
    h.state!.events = h.state!.events.filter((e) => e.id === 'gone');
    expect(await assembleDigest('guest')).toBeNull();
  });
});

describe('the grid', () => {
  it('carries the live event and never the removed one', async () => {
    const grid = await getGrid(new Date(), 7);
    const titles = grid.byDay.flatMap((d) => d.occurrences.map((o) => o.title));
    expect(titles).toContain('Open table');
    expect(titles).not.toContain('Free coins event');
  });
});
