import { beforeEach, describe, expect, it, vi } from 'vitest';
import { assertJsonSafe } from '@/lib/db/query-shape';
import { refusalBody } from '@/lib/errors/codes';

// A member's weekly game night (s17-10): created through createEvent, a lobby code posted only by the host or a
// co-host and only during the slot of that game, and cleared (never shown) after the night.

const h = vi.hoisted(() => ({
  meta: null as Record<string, unknown> | null,
  row: null as Record<string, unknown> | null,
  managers: new Set<string>(),
  updates: [] as Array<Record<string, unknown>>,
  locks: [] as string[],
  created: [] as Array<Record<string, unknown>>,
}));

vi.mock('@/lib/prisma.server', async () => {
  const { shapeChecked } = await import('@/lib/db/query-shape');
  const event = {
    async findFirst() {
      return h.row ? { ...h.row } : null;
    },
    async findUnique() {
      return h.row ? { meta: h.meta } : null;
    },
    async update({ data }: { data: { meta: Record<string, unknown> } }) {
      h.updates.push(data);
      h.meta = data.meta;
      return { id: 'n1' };
    },
    async create({ data }: { data: Record<string, unknown> }) {
      h.created.push(data);
      return { id: 'new1' };
    },
  };
  const eventOccurrenceOverride = { findMany: async () => [] };
  const db = {
    event,
    eventOccurrenceOverride,
    async $transaction<T>(fn: (tx: unknown) => Promise<T>) {
      return fn({
        event,
        eventOccurrenceOverride,
        async $executeRaw(strings: TemplateStringsArray, ...values: unknown[]) {
          h.locks.push(String(values[0]));
          return 1;
        },
      });
    },
  };
  return { prisma: shapeChecked(db) };
});
vi.mock('@/lib/jobs/boss.server', () => ({ getBoss: async () => null }));
vi.mock('@/lib/events/cohosts.server', () => ({
  canManageEvent: async (_e: unknown, actor: string) => (h.managers.has(actor) ? 'host' : null),
}));
vi.mock('@/lib/communities/access.server', () => ({ getRole: async () => 'MODERATOR', canModerate: () => true }));
vi.mock('@/lib/calendar/recurring-events.server', () => ({
  OccurrenceError: class OccurrenceError extends Error {},
  activeSeriesWhere: () => ({}),
  checkRecurrence: vi.fn(async () => ({ ok: true, data: { recurrence: 'W', recurTz: 'UTC', rotatingHostIds: [] } })),
  decorateRecurring: vi.fn(),
  isGoingToOccurrence: vi.fn(),
  notifyRotation: vi.fn(),
  nextLiveOccurrenceAfter: vi.fn(),
  occurrenceAfter: vi.fn(),
  rsvpRecurring: vi.fn(),
  unrsvpRecurring: vi.fn(),
  upcomingOccurrenceEventIds: vi.fn(),
}));

import { createEvent, EventError } from '@/lib/events.server';
import { postLobbyCode } from '@/lib/events/game-night-lobby.server';
import { gameNightBody, lobbyBody } from '@/lib/events/game-night-schema';
import {
  gameNightView,
  gameSlotAt,
  lobbyCodeFor,
  liveOccurrence,
  memberNightMeta,
  withLobbyCode,
} from '@/lib/events/game-night';

// Thursday 2027-02-04 20:00 UTC, three 30-minute games, weekly.
const START = new Date('2027-02-04T20:00:00Z');
const END = new Date('2027-02-04T21:30:00Z');
const GAMES = ['csgo', 'kowloon-knockout', 'half-life-2'];
const at = (iso: string) => new Date(iso);

function night(over: Record<string, unknown> = {}) {
  h.row = {
    id: 'n1',
    hostId: 'host',
    canceledAt: null,
    startsAt: START,
    endsAt: END,
    recurrence: 'W',
    recurUntil: null,
    recurTz: 'UTC',
    ...over,
  };
  h.meta = { games: GAMES, minutesPerGame: 30, lobbyCodes: {}, lobbyOccurrence: null };
}

beforeEach(() => {
  h.updates.length = 0;
  h.locks.length = 0;
  h.created.length = 0;
  h.managers = new Set(['host', 'cohost']);
  night();
});

describe('the rotation', () => {
  it('names the game whose slot it is, each week, and ends the last slot with the night', () => {
    const meta = memberNightMeta(h.meta);
    const week1 = liveOccurrence(h.row as never, [], at('2027-02-04T20:40:00Z'))!;
    expect(week1.occurrenceAt.toISOString()).toBe(START.toISOString());
    expect(gameSlotAt(meta, week1, at('2027-02-04T20:40:00Z'))).toMatchObject({ gameId: 'kowloon-knockout', index: 1 });
    expect(gameSlotAt(meta, week1, at('2027-02-04T21:10:00Z'))).toMatchObject({ gameId: 'half-life-2', endsAt: END });
    const week2 = liveOccurrence(h.row as never, [], at('2027-02-11T20:05:00Z'))!;
    expect(week2.occurrenceAt.toISOString()).toBe('2027-02-11T20:00:00.000Z');
    expect(liveOccurrence(h.row as never, [], at('2027-02-05T20:05:00Z'))).toBeNull();
  });

  it('a code of one date is never shown on another', () => {
    const meta = withLobbyCode(memberNightMeta(h.meta), START, 'csgo', 'AB12CD');
    expect(lobbyCodeFor(meta, START, 'csgo')).toBe('AB12CD');
    expect(lobbyCodeFor(meta, at('2027-02-11T20:00:00Z'), 'csgo')).toBeNull();
    // Posting on the next date starts from an empty set.
    const next = withLobbyCode(meta, at('2027-02-11T20:00:00Z'), 'kowloon-knockout', 'ZZ99YY');
    expect(next.lobbyCodes).toEqual({ 'kowloon-knockout': 'ZZ99YY' });
    expect(withLobbyCode(next, at('2027-02-11T20:00:00Z'), 'kowloon-knockout', null)).toMatchObject({
      lobbyCodes: {},
      lobbyOccurrence: null,
    });
  });

  it('shows the live code to those who may see it, and never to anyone else', () => {
    const meta = withLobbyCode(memberNightMeta(h.meta), START, 'csgo', 'AB12CD');
    const row = { ...(h.row as never as Record<string, never>), meta } as never;
    const during = gameNightView(row, [], true, at('2027-02-04T20:10:00Z'));
    expect(during.live).toMatchObject({ gameId: 'csgo', lobbyCode: 'AB12CD' });
    assertJsonSafe(during);
    expect(gameNightView(row, [], false, at('2027-02-04T20:10:00Z')).live?.lobbyCode).toBeNull();
    // The next game has no code, and after the night nothing is live.
    expect(gameNightView(row, [], true, at('2027-02-04T20:40:00Z')).live?.lobbyCode).toBeNull();
    expect(gameNightView(row, [], true, at('2027-02-04T22:00:00Z')).live).toBeNull();
  });
});

describe('posting a lobby code', () => {
  const post = (actorId: string, gameId: string, code: string | null, now: string) =>
    postLobbyCode({ eventId: 'n1', actorId, gameId, code, now: at(now) });

  it('the host and a co-host may, for the game that is on, under the lobby lock', async () => {
    const a = await post('host', 'csgo', 'AB12CD', '2027-02-04T20:10:00Z');
    expect(a).toEqual({ ok: true, value: { gameId: 'csgo', code: 'AB12CD' } });
    expect(h.locks).toEqual(['event-lobby:n1']);
    const b = await post('cohost', 'kowloon-knockout', ' ZZ99YY ', '2027-02-04T20:40:00Z');
    expect(b).toEqual({ ok: true, value: { gameId: 'kowloon-knockout', code: 'ZZ99YY' } });
    expect(memberNightMeta(h.meta).lobbyCodes).toEqual({ csgo: 'AB12CD', 'kowloon-knockout': 'ZZ99YY' });
    assertJsonSafe(a);
  });

  it('a guest, an invitee and a stranger are told the night does not exist', async () => {
    for (const who of ['guest', 'invitee', 'stranger']) {
      expect(await post(who, 'csgo', 'AB12CD', '2027-02-04T20:10:00Z')).toEqual({
        ok: false,
        code: 'NOT_FOUND',
        status: 404,
      });
    }
    expect(h.updates).toHaveLength(0);
  });

  it('only for the game whose slot it is, and only while the night is on', async () => {
    expect(await post('host', 'half-life-2', 'AB12CD', '2027-02-04T20:10:00Z')).toEqual({
      ok: false,
      code: 'GAME_NIGHT_NOT_LIVE',
      status: 409,
    });
    expect(await post('host', 'csgo', 'AB12CD', '2027-02-05T20:10:00Z')).toMatchObject({ code: 'GAME_NIGHT_NOT_LIVE' });
    expect(h.updates).toHaveLength(0);
    const body = refusalBody('GAME_NIGHT_NOT_LIVE');
    assertJsonSafe(body);
  });

  it('refuses a game that is not in the rotation and a code that could join nothing', async () => {
    expect(await post('host', 'laundry-sort', 'AB12CD', '2027-02-04T20:10:00Z')).toMatchObject({
      code: 'INVALID_INPUT',
      status: 400,
    });
    expect(await post('host', 'csgo', 'no', '2027-02-04T20:10:00Z')).toMatchObject({ code: 'INVALID_INPUT' });
    expect(await post('host', 'csgo', 'has space', '2027-02-04T20:10:00Z')).toMatchObject({ code: 'INVALID_INPUT' });
  });

  it('a canceled night takes no code', async () => {
    night({ canceledAt: new Date() });
    expect(await post('host', 'csgo', 'AB12CD', '2027-02-04T20:10:00Z')).toMatchObject({ code: 'GONE', status: 410 });
  });

  it('clears a code, also after the night is over', async () => {
    await post('host', 'csgo', 'AB12CD', '2027-02-04T20:10:00Z');
    const live = await post('host', 'csgo', null, '2027-02-04T20:20:00Z');
    expect(live).toEqual({ ok: true, value: { gameId: 'csgo', code: null } });
    expect(memberNightMeta(h.meta).lobbyCodes).toEqual({});
    await post('host', 'csgo', 'AB12CD', '2027-02-04T20:25:00Z');
    expect(await post('host', 'csgo', null, '2027-02-06T12:00:00Z')).toMatchObject({ ok: true });
    expect(memberNightMeta(h.meta)).toMatchObject({ lobbyCodes: {}, lobbyOccurrence: null });
  });

  it('a platform night is not a member night: the lookup pins owner and kind', async () => {
    h.row = null;
    expect(await post('host', 'csgo', 'AB12CD', '2027-02-04T20:10:00Z')).toMatchObject({ code: 'NOT_FOUND' });
  });
});

describe('creating a member game night', () => {
  const base = {
    hostId: 'host',
    title: ' Thursday games ',
    startsAt: START.toISOString(),
    venueKind: 'ONLINE',
    visibility: 'PRIVATE' as const,
    recurrence: { rule: 'W' as const },
  };
  const make = (over: Record<string, unknown>) => createEvent({ ...base, ...over } as never);

  it('rejects an unknown or repeated game, too few or too many, and minutes out of range', async () => {
    const bad = [
      { games: ['csgo'], minutesPerGame: 30 },
      { games: ['csgo', 'csgo'], minutesPerGame: 30 },
      { games: ['csgo', 'not-a-game'], minutesPerGame: 30 },
      { games: GAMES, minutesPerGame: 4 },
      { games: GAMES, minutesPerGame: 121 },
      { games: GAMES, minutesPerGame: 30.5 },
    ];
    for (const gameNight of bad) {
      await expect(make({ gameNight })).rejects.toMatchObject({ code: 'INVALID_GAME_NIGHT' });
    }
    expect(h.created).toHaveLength(0);
  });

  it('is weekly only', async () => {
    await expect(
      make({ gameNight: { games: GAMES, minutesPerGame: 30 }, recurrence: undefined }),
    ).rejects.toBeInstanceOf(EventError);
    await expect(
      make({ gameNight: { games: GAMES, minutesPerGame: 30 }, recurrence: { rule: 'D' } }),
    ).rejects.toMatchObject({ code: 'INVALID_RECURRENCE' });
  });

  it('the request schemas accept the rotation and a lobby post, and refuse the rest', () => {
    expect(gameNightBody.safeParse({ games: GAMES, minutesPerGame: 30 }).success).toBe(true);
    expect(gameNightBody.safeParse({ games: ['csgo'], minutesPerGame: 30 }).success).toBe(false);
    expect(gameNightBody.safeParse({ games: ['csgo', 'zzz'], minutesPerGame: 30 }).success).toBe(false);
    expect(lobbyBody.safeParse({ gameId: 'csgo', code: null }).success).toBe(true);
    expect(lobbyBody.safeParse({ gameId: 'csgo', code: '' }).success).toBe(false);
  });
});
