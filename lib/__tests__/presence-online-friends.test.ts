/**
 * The "Friends online" list (`getOnlineFriends`, POST /api/pulse want:['friends']) honours each person's presence
 * audience: following is open, so `mutuals` (the default, and what a user with no profile row gets) needs the
 * person to follow the viewer back; `followers` admits any follower; `nobody` no one. Presence detail off hides the
 * RMHTube room. The database is a small in-memory fake that evaluates the where-clause the function builds.
 */
import { beforeEach, describe, expect, it, vi } from 'vitest';

type Profile = {
  presenceVisibility: string;
  presenceDetail: boolean;
  displayName: string | null;
  customImage: string | null;
  hideCountsOnMine: boolean;
} | null;
interface Row {
  id: string;
  name: string;
  image: string | null;
  username: string | null;
  handle: string | null;
  isVerified: boolean;
  isAdmin: boolean;
  isBot: boolean;
  lastSeenAt: Date;
  profile: Profile;
  inventory: never[];
}

const db = vi.hoisted(() => ({
  users: [] as unknown[],
  follows: [] as { followerId: string; followingId: string }[],
  tube: [] as { userId: string; roomId: string }[],
}));

vi.mock('@/lib/db.server', () => {
  type Where = Record<string, unknown>;
  const matches = (where: Where | undefined, row: Record<string, unknown> | null): boolean => {
    if (!where) return true;
    if (row === null) return false;
    return Object.entries(where).every(([key, cond]) => {
      if (key === 'AND') return (cond as Where[]).every((w) => matches(w, row));
      if (key === 'OR') return (cond as Where[]).some((w) => matches(w, row));
      const value = row[key];
      if (cond === null) return value === null || value === undefined;
      if (cond instanceof Date || typeof cond !== 'object') return value === cond;
      const c = cond as Record<string, unknown>;
      if ('in' in c) return (c.in as unknown[]).includes(value);
      if ('not' in c) return value !== c.not;
      if ('gte' in c) return (value as Date) >= (c.gte as Date);
      return matches(c, (value as Record<string, unknown> | null) ?? null);
    });
  };
  return {
    db: {
      follow: {
        findMany: async ({ where }: { where: Where }) =>
          db.follows.filter((f) => matches(where, f as unknown as Record<string, unknown>)),
      },
      user: {
        findMany: async ({ where, take }: { where: Where; take: number }) =>
          (db.users as Record<string, unknown>[]).filter((u) => matches(where, u)).slice(0, take),
      },
      rmhTubeRoomMember: {
        findMany: async ({ where }: { where: { userId: { in: string[] } } }) =>
          db.tube.filter((m) => where.userId.in.includes(m.userId)),
      },
    },
  };
});
vi.mock('@/lib/cached.server', () => ({
  cached: (_key: string, _ttl: number, loader: () => unknown) => loader(),
}));
vi.mock('@/lib/social/follow-graph.server', () => ({
  getFollowingIds: async (viewerId: string) =>
    db.follows.filter((f) => f.followerId === viewerId).map((f) => f.followingId),
}));
vi.mock('@/lib/hot-counters.server', () => ({ filterOnlineUsers: async (ids: string[]) => ids }));
vi.mock('@/lib/redis.server', () => ({
  redisEnabled: () => false,
  redisGetJSON: vi.fn(),
  redisMGetJSON: vi.fn(),
  redisSetJSON: vi.fn(),
  redisDel: vi.fn(),
}));

import { getOnlineFriends } from '@/lib/presence.server';

function person(id: string, profile: Partial<NonNullable<Profile>> | null = {}): Row {
  return {
    id,
    name: id,
    image: null,
    username: null,
    handle: id,
    isVerified: false,
    isAdmin: false,
    isBot: false,
    lastSeenAt: new Date(),
    profile:
      profile === null
        ? null
        : {
            presenceVisibility: 'mutuals',
            presenceDetail: true,
            displayName: null,
            customImage: null,
            hideCountsOnMine: false,
            ...profile,
          },
    inventory: [],
  };
}

const follow = (followerId: string, followingId: string) => db.follows.push({ followerId, followingId });
const ids = async (viewer: string) => (await getOnlineFriends(viewer)).map((f) => f.user.id);

beforeEach(() => {
  db.users = [];
  db.follows = [];
  db.tube = [];
});

describe('getOnlineFriends', () => {
  it("does not show a 'mutuals' user to a follower they do not follow back", async () => {
    db.users = [person('victim', { presenceVisibility: 'mutuals' })];
    follow('stalker', 'victim');
    expect(await ids('stalker')).toEqual([]);
  });

  it('a user with no profile row takes the mutuals default', async () => {
    db.users = [person('fresh', null)];
    follow('stranger', 'fresh');
    expect(await ids('stranger')).toEqual([]);

    follow('fresh', 'stranger');
    expect(await ids('stranger')).toEqual(['fresh']);
  });

  it("shows a 'mutuals' user to a mutual, a 'followers' user to any follower, a 'nobody' user to no one", async () => {
    db.users = [
      person('mutual', { presenceVisibility: 'mutuals' }),
      person('open', { presenceVisibility: 'followers' }),
      person('hidden', { presenceVisibility: 'nobody' }),
    ];
    for (const target of ['mutual', 'open', 'hidden']) follow('viewer', target);
    follow('mutual', 'viewer');
    follow('hidden', 'viewer');
    expect((await ids('viewer')).sort()).toEqual(['mutual', 'open']);
  });

  it('an unknown stored visibility admits no one', async () => {
    db.users = [person('odd', { presenceVisibility: 'everyone-ish' })];
    follow('viewer', 'odd');
    follow('odd', 'viewer');
    expect(await ids('viewer')).toEqual([]);
  });

  it('presence detail off hides the room, not the person', async () => {
    db.users = [
      person('quiet', { presenceVisibility: 'followers', presenceDetail: false }),
      person('loud', { presenceVisibility: 'followers' }),
    ];
    follow('viewer', 'quiet');
    follow('viewer', 'loud');
    db.tube = [
      { userId: 'quiet', roomId: 'ROOM1' },
      { userId: 'loud', roomId: 'ROOM2' },
    ];
    const byId = new Map((await getOnlineFriends('viewer')).map((f) => [f.user.id, f.activity]));
    expect(byId.get('quiet')).toBeNull();
    expect(byId.get('loud')).toMatchObject({ href: '/rmhtube/ROOM2' });
  });
});
