import { beforeEach, describe, expect, it, vi } from 'vitest';
import { assertJsonSafe, shapeChecked } from '@/lib/db/query-shape';
import { ERROR_CODES, refusalBody } from '@/lib/errors/codes';
import { noticeFallbackText } from '@/lib/notifications/notice-keys';

// Event invites (s17-10): who may be asked, the 50 cap under the lock, a private event visible to its invitee and
// to nobody else, declining, and the notice once. Prisma is an in-memory fake wrapped in `shapeChecked`.

interface Invite {
  id: string;
  eventId: string;
  inviterId: string;
  inviteeId: string;
  createdAt: Date;
}

const h = vi.hoisted(() => ({
  event: null as Record<string, unknown> | null,
  invites: [] as Array<{ id: string; eventId: string; inviterId: string; inviteeId: string; createdAt: Date }>,
  cohosts: [] as Array<{ eventId: string; userId: string; status: string }>,
  rsvps: [] as Array<{ eventId: string; userId: string }>,
  users: new Map<string, { id: string; name: string; handle: string; image: null; bannedUntil: Date | null }>(),
  blocks: [] as Array<{ blockerId: string; blockedId: string }>,
  follows: [] as Array<{ followerId: string; followingId: string }>,
  privateCommunity: false,
  members: new Set<string>(),
  locks: new Map<string, Promise<void>>(),
  log: [] as string[],
  seq: 0,
  notify: vi.fn(async (_n: Record<string, unknown>) => {}),
  role: vi.fn(async (_c: string, _u: string): Promise<string | null> => null),
  myInviteArgs: [] as unknown[],
}));

const tick = () => new Promise<void>((resolve) => setTimeout(resolve, 0));

vi.mock('@/lib/prisma.server', async () => {
  const { shapeChecked: checked } = await import('@/lib/db/query-shape');
  const person = (id: string) => h.users.get(id) ?? { id, name: id, handle: id, image: null };
  const withInvitee = (r: Invite) => ({ id: r.id, createdAt: r.createdAt, invitee: person(r.inviteeId) });
  const eventInvite = {
    async findUnique({ where: w }: { where: { eventId_inviteeId: { eventId: string; inviteeId: string } } }) {
      await tick();
      const k = w.eventId_inviteeId;
      const r = h.invites.find((i) => i.eventId === k.eventId && i.inviteeId === k.inviteeId);
      return r ? withInvitee(r) : null;
    },
    async findMany(args: { where: { eventId?: string; inviteeId?: string } }) {
      await tick();
      h.myInviteArgs.push(args);
      const w = args.where;
      const rows = h.invites.filter(
        (i) => (!w.eventId || i.eventId === w.eventId) && (!w.inviteeId || i.inviteeId === w.inviteeId),
      );
      if (w.inviteeId) {
        return rows.map((r) => ({
          createdAt: r.createdAt,
          inviter: person(r.inviterId),
          event: {
            id: r.eventId,
            title: 'Thursday games',
            kind: 'game-night',
            startsAt: new Date('2027-02-04T20:00:00Z'),
            endsAt: new Date('2027-02-04T22:00:00Z'),
            communityId: null,
          },
        }));
      }
      return rows.map(withInvitee);
    },
    async count({ where: w }: { where: { eventId?: string; inviteeId?: string } }) {
      h.log.push('count');
      await tick();
      return h.invites.filter(
        (i) => (!w.eventId || i.eventId === w.eventId) && (!w.inviteeId || i.inviteeId === w.inviteeId),
      ).length;
    },
    async create({ data }: { data: { eventId: string; inviterId: string; inviteeId: string } }) {
      h.log.push('create');
      await tick();
      if (h.invites.some((i) => i.eventId === data.eventId && i.inviteeId === data.inviteeId)) {
        throw new Error('unique constraint');
      }
      const row: Invite = { id: `inv${++h.seq}`, ...data, createdAt: new Date() };
      h.invites.push(row);
      return withInvitee(row);
    },
    async deleteMany({ where: w }: { where: { eventId?: string; inviteeId?: string } }) {
      await tick();
      const hit = h.invites.filter(
        (i) => (!w.eventId || i.eventId === w.eventId) && (!w.inviteeId || i.inviteeId === w.inviteeId),
      );
      for (const r of hit) h.invites.splice(h.invites.indexOf(r), 1);
      return { count: hit.length };
    },
  };
  const eventCohost = {
    async findUnique({ where: w }: { where: { eventId_userId: { eventId: string; userId: string } } }) {
      await tick();
      const k = w.eventId_userId;
      return h.cohosts.find((c) => c.eventId === k.eventId && c.userId === k.userId) ?? null;
    },
    async count({ where: w }: { where: { eventId: string; userId: string } }) {
      await tick();
      return h.cohosts.filter((c) => c.eventId === w.eventId && c.userId === w.userId).length;
    },
  };
  const event = {
    async findFirst() {
      await tick();
      return h.event ? { ...h.event } : null;
    },
  };
  const user = {
    async findUnique({ where: w }: { where: { id: string } }) {
      await tick();
      return h.users.get(w.id) ?? null;
    },
  };
  const userBlock = {
    async findFirst({ where: w }: { where: { OR: Array<{ blockerId: string; blockedId: string }> } }) {
      await tick();
      return h.blocks.find((b) => w.OR.some((o) => o.blockerId === b.blockerId && o.blockedId === b.blockedId)) ?? null;
    },
  };
  const follow = {
    async findMany({ where: w }: { where: { OR: Array<{ followerId: string; followingId: string }> } }) {
      await tick();
      return h.follows.filter((f) =>
        w.OR.some((o) => o.followerId === f.followerId && o.followingId === f.followingId),
      );
    },
  };
  const rsvp = {
    async count({ where: w }: { where: { eventId: string; userId: string } }) {
      await tick();
      return h.rsvps.filter((r) => r.eventId === w.eventId && r.userId === w.userId).length;
    },
  };
  const community = {
    async findUnique() {
      await tick();
      return { isPrivate: h.privateCommunity, members: h.members.size ? [{ id: 'm' }] : [] };
    },
  };
  const models = { eventInvite, eventCohost, event, user, userBlock, follow, rsvp, community };
  const db = {
    ...models,
    async $transaction<T>(fn: (tx: unknown) => Promise<T>): Promise<T> {
      const held: (() => void)[] = [];
      const tx = {
        ...models,
        async $executeRaw(strings: TemplateStringsArray, ...values: unknown[]) {
          if (!strings.join('?').includes('pg_advisory_xact_lock')) return 0;
          const key = String(values[0]);
          h.log.push(`lock:${key}`);
          while (h.locks.has(key)) await h.locks.get(key);
          let release!: () => void;
          h.locks.set(key, new Promise<void>((resolve) => (release = resolve)));
          held.push(() => {
            h.locks.delete(key);
            release();
          });
          return 1;
        },
      };
      try {
        return await fn(tx);
      } finally {
        for (const release of held) release();
      }
    },
  };
  return { prisma: checked(db) };
});
vi.mock('@/lib/jobs/boss.server', () => ({ getBoss: async () => null }));
vi.mock('@/lib/notifications.server', () => ({ createNotification: h.notify }));
vi.mock('@/lib/communities/access.server', () => ({ getRole: h.role, canModerate: vi.fn() }));
vi.mock('@/lib/calendar/recurring-events.server', () => ({
  OccurrenceError: class OccurrenceError extends Error {},
  activeSeriesWhere: () => ({}),
  checkRecurrence: vi.fn(),
  decorateRecurring: vi.fn(),
  isGoingToOccurrence: vi.fn(),
  notifyRotation: vi.fn(),
  nextLiveOccurrenceAfter: vi.fn(),
  occurrenceAfter: vi.fn(),
  rsvpRecurring: vi.fn(),
  unrsvpRecurring: vi.fn(),
  upcomingOccurrenceEventIds: vi.fn(),
}));
vi.mock('@/lib/user-display', () => ({
  userDisplaySelect: {},
  resolveUser: (u: { id: string; name?: string }) => ({
    id: u.id,
    name: u.name ?? null,
    image: null,
    handle: u.name ?? null,
  }),
}));

import { canViewEvent } from '@/lib/events.server';
import { MAX_EVENT_INVITES, inviteIneligibility } from '@/lib/events/invites';
import { decline, invite, listInvites, listMyInvites, uninvite } from '@/lib/events/invites.server';

const FUTURE = new Date(Date.now() + 7 * 86_400_000);

function setupEvent(over: Record<string, unknown> = {}) {
  h.event = {
    id: 'e1',
    kind: 'game-night',
    owner: 'USER',
    visibility: 'PRIVATE',
    pollId: null,
    hostId: 'host',
    communityId: null,
    title: 'Thursday games',
    startsAt: FUTURE,
    canceledAt: null,
    ...over,
  };
}

const user = (id: string, over: Partial<{ bannedUntil: Date | null }> = {}) =>
  h.users.set(id, { id, name: id, handle: id, image: null, bannedUntil: null, ...over });

const follows = (a: string, b: string) => h.follows.push({ followerId: a, followingId: b });
const mutual = (a: string, b: string) => {
  follows(a, b);
  follows(b, a);
};
const row = (eventId: string, inviteeId: string) =>
  h.invites.push({ id: `seed${++h.seq}`, eventId, inviterId: 'host', inviteeId, createdAt: new Date() });

const viewable = (viewerId: string | null) =>
  canViewEvent({ id: 'e1', hostId: 'host', communityId: null, visibility: 'PRIVATE', pollId: null }, viewerId);

beforeEach(() => {
  h.invites.length = 0;
  h.cohosts.length = 0;
  h.rsvps.length = 0;
  h.users.clear();
  h.blocks.length = 0;
  h.follows.length = 0;
  h.members.clear();
  h.locks.clear();
  h.log.length = 0;
  h.myInviteArgs.length = 0;
  h.privateCommunity = false;
  h.seq = 0;
  h.notify.mockClear();
  h.role.mockReset();
  h.role.mockResolvedValue(null);
  setupEvent();
  for (const id of ['host', 'ann', 'bo', 'cy', 'dee', 'stranger']) user(id);
});

describe('who may be invited', () => {
  it('a member the inviter follows and who follows back', async () => {
    mutual('host', 'ann');
    const res = await invite({ eventId: 'e1', actorId: 'host', inviteeId: 'ann' });
    expect(res.ok).toBe(true);
    if (res.ok) expect(res.value).toMatchObject({ created: true, invite: { id: 'ann' } });
    expect(h.invites).toHaveLength(1);
  });

  it('refuses a one-way follow', async () => {
    follows('host', 'ann');
    const res = await invite({ eventId: 'e1', actorId: 'host', inviteeId: 'ann' });
    expect(res).toMatchObject({ ok: false, code: 'FORBIDDEN', status: 403 });
    expect(h.invites).toHaveLength(0);
    follows('ann', 'host');
    await expect(invite({ eventId: 'e1', actorId: 'host', inviteeId: 'ann' })).resolves.toMatchObject({ ok: true });
  });

  it('a member of the events community needs no follow', async () => {
    setupEvent({ owner: 'COMMUNITY', communityId: 'c1', visibility: 'PUBLIC' });
    h.role.mockImplementation(async (_c, u) => (u === 'bo' ? 'MEMBER' : null));
    await expect(invite({ eventId: 'e1', actorId: 'host', inviteeId: 'bo' })).resolves.toMatchObject({ ok: true });
    await expect(invite({ eventId: 'e1', actorId: 'host', inviteeId: 'cy' })).resolves.toMatchObject({
      ok: false,
      code: 'FORBIDDEN',
    });
  });

  it('refuses a block in either direction, and a block against the host', async () => {
    mutual('host', 'ann');
    mutual('host', 'bo');
    mutual('host', 'cy');
    h.blocks.push({ blockerId: 'host', blockedId: 'ann' }, { blockerId: 'bo', blockedId: 'host' });
    expect(await invite({ eventId: 'e1', actorId: 'host', inviteeId: 'ann' })).toMatchObject({ code: 'FORBIDDEN' });
    expect(await invite({ eventId: 'e1', actorId: 'host', inviteeId: 'bo' })).toMatchObject({ code: 'FORBIDDEN' });
    // A co-host's invitee who blocked the HOST is refused too.
    h.cohosts.push({ eventId: 'e1', userId: 'dee', status: 'accepted' });
    mutual('dee', 'cy');
    h.blocks.push({ blockerId: 'cy', blockedId: 'host' });
    expect(await invite({ eventId: 'e1', actorId: 'dee', inviteeId: 'cy' })).toMatchObject({ code: 'FORBIDDEN' });
    expect(h.invites).toHaveLength(0);
  });

  it('refuses a banned member, yourself and the host, and an unknown member', async () => {
    mutual('host', 'ann');
    user('ann', { bannedUntil: new Date(Date.now() + 86_400_000) });
    expect(await invite({ eventId: 'e1', actorId: 'host', inviteeId: 'ann' })).toMatchObject({ code: 'FORBIDDEN' });
    user('ann', { bannedUntil: new Date(Date.now() - 1000) });
    expect(await invite({ eventId: 'e1', actorId: 'host', inviteeId: 'ann' })).toMatchObject({ ok: true });
    expect(await invite({ eventId: 'e1', actorId: 'host', inviteeId: 'host' })).toMatchObject({
      code: 'INVALID_INPUT',
      status: 400,
    });
    expect(await invite({ eventId: 'e1', actorId: 'host', inviteeId: 'nobody' })).toMatchObject({
      code: 'NOT_FOUND',
      status: 404,
    });
  });

  it('a private community keeps its events from a member who is not in it', async () => {
    setupEvent({ owner: 'COMMUNITY', communityId: 'c1' });
    h.privateCommunity = true;
    mutual('host', 'ann');
    expect(await invite({ eventId: 'e1', actorId: 'host', inviteeId: 'ann' })).toMatchObject({ code: 'FORBIDDEN' });
  });

  it('is decided by the pure rule in this order', () => {
    const base = {
      isHostOrSelf: false,
      exists: true,
      banned: false,
      blocked: false,
      mutualFollow: true,
      communityMember: false,
      canView: true,
    };
    expect(inviteIneligibility(base)).toBeNull();
    expect(inviteIneligibility({ ...base, mutualFollow: false })).toBe('not-connected');
    expect(inviteIneligibility({ ...base, mutualFollow: false, communityMember: true })).toBeNull();
    expect(inviteIneligibility({ ...base, banned: true, blocked: true })).toBe('banned');
    expect(inviteIneligibility({ ...base, isHostOrSelf: true, banned: true })).toBe('self');
    expect(inviteIneligibility({ ...base, canView: false })).toBe('cannot-view');
  });
});

describe('who may invite', () => {
  it('the host and an accepted co-host; an invited co-host, a guest and a stranger are told it does not exist', async () => {
    mutual('host', 'ann');
    mutual('dee', 'ann');
    h.cohosts.push(
      { eventId: 'e1', userId: 'dee', status: 'accepted' },
      { eventId: 'e1', userId: 'cy', status: 'invited' },
    );
    h.rsvps.push({ eventId: 'e1', userId: 'bo' });
    expect(await invite({ eventId: 'e1', actorId: 'dee', inviteeId: 'ann' })).toMatchObject({ ok: true });
    for (const actor of ['cy', 'bo', 'stranger']) {
      expect(await invite({ eventId: 'e1', actorId: actor, inviteeId: 'ann' })).toMatchObject({
        ok: false,
        code: 'NOT_FOUND',
        status: 404,
      });
      expect(await listInvites('e1', actor)).toMatchObject({ ok: false, code: 'NOT_FOUND' });
      expect(await uninvite({ eventId: 'e1', actorId: actor, inviteeId: 'ann' })).toMatchObject({ ok: false });
    }
    expect(h.invites).toHaveLength(1);
  });

  it('a canceled event takes no new invites', async () => {
    mutual('host', 'ann');
    setupEvent({ canceledAt: new Date() });
    expect(await invite({ eventId: 'e1', actorId: 'host', inviteeId: 'ann' })).toMatchObject({
      ok: false,
      code: 'GONE',
    });
  });

  it('a platform slot or a draft is not a member event', async () => {
    mutual('host', 'ann');
    h.event = null;
    expect(await invite({ eventId: 'e1', actorId: 'host', inviteeId: 'ann' })).toMatchObject({ code: 'NOT_FOUND' });
  });
});

describe('the cap', () => {
  it('refuses the 51st with EVENT_INVITE_LIMIT and its max, under the event lock', async () => {
    for (let i = 0; i < MAX_EVENT_INVITES; i++) row('e1', `seed-user-${i}`);
    mutual('host', 'ann');
    const res = await invite({ eventId: 'e1', actorId: 'host', inviteeId: 'ann' });
    expect(res).toMatchObject({ ok: false, code: 'EVENT_INVITE_LIMIT', status: 409, params: { max: 50 } });
    expect(h.log).toContain('lock:event-invite:e1');
    expect(h.invites).toHaveLength(MAX_EVENT_INVITES);
    if (!res.ok) {
      const body = refusalBody(res.code, res.params);
      assertJsonSafe(body);
      expect(body).toEqual({
        error: 'This event has invited as many people as it can.',
        code: 'EVENT_INVITE_LIMIT',
        max: 50,
      });
      expect(ERROR_CODES.EVENT_INVITE_LIMIT.http).toBe(409);
    }
  });

  it('two racing invites for the last place: one wins, 50 remain', async () => {
    for (let i = 0; i < MAX_EVENT_INVITES - 1; i++) row('e1', `seed-user-${i}`);
    mutual('host', 'ann');
    mutual('host', 'bo');
    const [a, b] = await Promise.all([
      invite({ eventId: 'e1', actorId: 'host', inviteeId: 'ann' }),
      invite({ eventId: 'e1', actorId: 'host', inviteeId: 'bo' }),
    ]);
    expect([a.ok, b.ok].filter(Boolean)).toHaveLength(1);
    expect(h.invites).toHaveLength(MAX_EVENT_INVITES);
    expect(h.notify).toHaveBeenCalledTimes(1);
  });

  it('a repeat invite at the cap is still a no-op, not a refusal', async () => {
    for (let i = 0; i < MAX_EVENT_INVITES - 1; i++) row('e1', `seed-user-${i}`);
    mutual('host', 'ann');
    await invite({ eventId: 'e1', actorId: 'host', inviteeId: 'ann' });
    const again = await invite({ eventId: 'e1', actorId: 'host', inviteeId: 'ann' });
    expect(again).toMatchObject({ ok: true, value: { created: false } });
  });
});

describe('a private event', () => {
  it('is visible to its invitee and not to a stranger; declining takes it away again', async () => {
    mutual('host', 'ann');
    expect(await viewable('ann')).toBe(false);
    expect(await viewable('stranger')).toBe(false);
    expect(await viewable(null)).toBe(false);
    await invite({ eventId: 'e1', actorId: 'host', inviteeId: 'ann' });
    expect(await viewable('ann')).toBe(true);
    expect(await viewable('stranger')).toBe(false);
    expect(await viewable('host')).toBe(true);
    await decline('e1', 'ann');
    expect(await viewable('ann')).toBe(false);
  });

  it('stays visible to an invitee who RSVPed, even after the host takes the invite back', async () => {
    mutual('host', 'ann');
    await invite({ eventId: 'e1', actorId: 'host', inviteeId: 'ann' });
    h.rsvps.push({ eventId: 'e1', userId: 'ann' });
    await uninvite({ eventId: 'e1', actorId: 'host', inviteeId: 'ann' });
    expect(h.invites).toHaveLength(0);
    expect(await viewable('ann')).toBe(true);
  });

  it('an invited co-host and a co-host see it (the existing rule stays)', async () => {
    h.cohosts.push({ eventId: 'e1', userId: 'cy', status: 'invited' });
    expect(await viewable('cy')).toBe(true);
  });
});

describe('the notice', () => {
  it('goes out once per invite, to the invitee, as a keyed notice', async () => {
    mutual('host', 'ann');
    await invite({ eventId: 'e1', actorId: 'host', inviteeId: 'ann' });
    await invite({ eventId: 'e1', actorId: 'host', inviteeId: 'ann' });
    expect(h.notify).toHaveBeenCalledTimes(1);
    const sent = h.notify.mock.calls[0]![0] as {
      userId: string;
      actorId: string;
      type: string;
      entityType: string;
      entityId: string;
      link: string;
      preview: Parameters<typeof noticeFallbackText>[0];
    };
    expect(sent).toMatchObject({
      userId: 'ann',
      actorId: 'host',
      type: 'SYSTEM',
      entityType: 'event_invite',
      entityId: 'e1',
    });
    expect(noticeFallbackText(sent.preview)).toBe('host invited you to Thursday games');
  });

  it('a refused invite sends nothing', async () => {
    follows('host', 'ann');
    await invite({ eventId: 'e1', actorId: 'host', inviteeId: 'ann' });
    expect(h.notify).not.toHaveBeenCalled();
  });

  it('a notice that fails does not undo the invite', async () => {
    mutual('host', 'ann');
    h.notify.mockRejectedValueOnce(new Error('push down'));
    const spy = vi.spyOn(console, 'error').mockImplementation(() => {});
    const res = await invite({ eventId: 'e1', actorId: 'host', inviteeId: 'ann' });
    spy.mockRestore();
    expect(res).toMatchObject({ ok: true });
    expect(h.invites).toHaveLength(1);
  });
});

describe('lists', () => {
  it('the host reads the invited people, never more than the cap', async () => {
    row('e1', 'ann');
    row('e1', 'bo');
    const res = await listInvites('e1', 'host');
    expect(res.ok).toBe(true);
    if (res.ok) {
      expect(res.value.map((i) => i.id).sort()).toEqual(['ann', 'bo']);
      assertJsonSafe({ invites: res.value, max: MAX_EVENT_INVITES });
    }
  });

  it('the invitee reads their pending invites: not canceled, not finished, not answered', async () => {
    row('e1', 'ann');
    const mine = await listMyInvites('ann', new Date('2027-02-01T00:00:00Z'));
    assertJsonSafe({ invites: mine });
    expect(mine).toEqual([
      expect.objectContaining({
        eventId: 'e1',
        title: 'Thursday games',
        kind: 'game-night',
        inviter: expect.objectContaining({ id: 'host' }),
      }),
    ]);
    const where = (h.myInviteArgs[0] as { where: { inviteeId: string; event: Record<string, unknown> } }).where;
    expect(where.inviteeId).toBe('ann');
    expect(where.event).toMatchObject({
      canceledAt: null,
      rsvps: { none: { userId: 'ann' } },
      visibility: { not: 'DRAFT' },
    });
  });

  it('a stranger has no invites', async () => {
    row('e1', 'ann');
    expect(await listMyInvites('stranger')).toEqual([]);
  });
});

describe('shapeChecked', () => {
  it('is what guards the fake: a query for a column the model lacks throws', () => {
    const guarded = shapeChecked({ eventInvite: { findMany: async () => [] } });
    expect(() => (guarded.eventInvite.findMany as (a: unknown) => unknown)({ where: { nope: 1 } })).toThrow(
      /no field "nope"/,
    );
  });
});
