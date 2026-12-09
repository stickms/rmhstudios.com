import { beforeEach, describe, expect, it, vi } from 'vitest';

/**
 * A Space is a public room: it is listed in "Live now" (edge-cached, signed out), its page and transcript are readable
 * signed out, and anyone may join its socket room. So a private community cannot host one, and a titled room of a
 * private community that exists anyway (made earlier, or the community went private since) is never listed and reads
 * as not found to anyone but its members.
 */

const h = vi.hoisted(() => ({
  communities: new Map<string, { isPrivate: boolean }>(),
  roles: new Map<string, string>(),
  space: null as null | Record<string, unknown>,
  created: vi.fn(async (_a: unknown) => ({})),
  listWhere: null as unknown,
}));

vi.mock('@/lib/prisma.server', () => ({
  prisma: {
    community: {
      findUnique: async ({ where }: { where: { id: string } }) => h.communities.get(where.id) ?? null,
    },
    groupCall: {
      create: async (a: { data: Record<string, unknown> }) => {
        await h.created(a);
        return { ...baseRow(), ...a.data };
      },
      findFirst: async () => h.space,
      findMany: async (a: { where: unknown }) => {
        h.listWhere = a.where;
        return [];
      },
    },
    groupCallMessage: {
      findMany: async () => [
        { id: 'gm1', body: 'members-only plans', createdAt: new Date(), user: { id: 'u2', name: 'U2', image: null } },
      ],
    },
  },
}));
vi.mock('@/lib/communities/access.server', () => ({
  getRole: async (communityId: string, userId: string | null) =>
    (userId && h.roles.get(`${communityId}:${userId}`)) ?? null,
  canModerate: (role: string | null) => role === 'MOD' || role === 'ADMIN',
}));
vi.mock('@/lib/moderation/restrictions.server', () => ({ isRestricted: async () => false }));
vi.mock('@/lib/presence.server', () => ({ setActivity: vi.fn() }));
vi.mock('@/lib/user-display', () => ({
  userDisplaySelect: {},
  resolveUser: (u: unknown) => u,
  resolveUserDisplay: (u: { name: string | null; image: string | null }) => ({ name: u.name, image: u.image }),
}));

function baseRow(): Record<string, unknown> {
  return {
    id: 's1',
    hostId: 'host',
    communityId: null,
    title: 'Town hall',
    status: 'ENDED',
    scheduledAt: null,
    startedAt: null,
    endedAt: new Date(),
    pinned: null,
    recordChat: true,
    createdAt: new Date(),
    host: { id: 'host', name: 'Host', image: null },
    community: null,
  };
}

const { createSpace, getSpace, listLiveSpaces, SpaceError } = await import('@/lib/spaces.server');

beforeEach(() => {
  h.communities.clear();
  h.roles.clear();
  h.space = null;
  h.created.mockClear();
  h.listWhere = null;
  h.communities.set('pub', { isPrivate: false });
  h.communities.set('priv', { isPrivate: true });
});

describe('createSpace', () => {
  it('refuses a private community, even for its admin, and writes nothing', async () => {
    h.roles.set('priv:host', 'ADMIN');
    const err = await createSpace({ hostId: 'host', communityId: 'priv', title: 'Secret' }).catch((e: unknown) => e);
    expect(err).toBeInstanceOf(SpaceError);
    expect((err as InstanceType<typeof SpaceError>).status).toBe(403);
    expect(h.created).not.toHaveBeenCalled();
  });

  it('still lets a mod host in a public community', async () => {
    h.roles.set('pub:host', 'MOD');
    await createSpace({ hostId: 'host', communityId: 'pub', title: 'Open' });
    expect(h.created).toHaveBeenCalledTimes(1);
  });
});

describe('listLiveSpaces', () => {
  it('lists a titled room only when it has no community or a public one', async () => {
    await listLiveSpaces();
    const where = h.listWhere as { OR: Record<string, unknown>[] };
    expect(where.OR[0]).toEqual({
      title: { not: null },
      OR: [{ communityId: null }, { community: { isPrivate: false } }],
    });
  });
});

describe('getSpace', () => {
  beforeEach(() => {
    h.space = { ...baseRow(), communityId: 'priv' };
  });

  it('reads as not found, transcript and all, to a signed-out visitor or a non-member', async () => {
    expect(await getSpace('s1')).toBeNull();
    expect(await getSpace('s1', null)).toBeNull();
    expect(await getSpace('s1', 'stranger')).toBeNull();
  });

  it('is readable by a member of the private community', async () => {
    h.roles.set('priv:member', 'MEMBER');
    const view = await getSpace('s1', 'member');
    expect(view?.transcript?.map((m) => m.body)).toEqual(['members-only plans']);
  });

  it('stays public for a public community or a profile Space', async () => {
    h.space = { ...baseRow(), communityId: 'pub' };
    expect(await getSpace('s1')).not.toBeNull();
    h.space = baseRow();
    expect(await getSpace('s1')).not.toBeNull();
  });
});
