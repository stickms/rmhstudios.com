import { beforeEach, describe, expect, it, vi } from 'vitest';

/**
 * The mod hierarchy on `PATCH /api/communities/$slug/members/$userId`: mods may promote a member, but only the admin
 * may demote a mod. Removing or sanctioning a mod is already admin-only; without this a mod could demote another mod
 * and then remove or ban them as a plain member.
 */

const h = vi.hoisted(() => ({
  actorRole: 'MOD' as 'MEMBER' | 'MOD' | 'ADMIN' | null,
  target: null as null | { id: string; role: string },
  update: vi.fn(async (_a: unknown) => ({})),
  cohostDelete: vi.fn(async (_a: unknown) => ({ count: 1 })),
  log: vi.fn(async (_tx: unknown, _a: unknown) => {}),
}));

vi.mock('@/lib/api/implement.server', () => ({ implement: (_c: unknown, _o: unknown, fn: unknown) => fn }));
vi.mock('@/lib/api/route.server', () => ({ apiRoute: (_p: string, handlers: unknown) => handlers }));
vi.mock('@/lib/communities/access.server', () => ({
  getCommunityBySlug: async () => ({ id: 'c1', createdById: 'owner', isPrivate: false }),
  getRole: async () => h.actorRole,
  canModerate: (role: string | null) => role === 'MOD' || role === 'ADMIN',
}));
vi.mock('@/lib/communities/modlog.server', () => ({ logModAction: h.log }));
vi.mock('@/lib/communities/join-requests.server', () => ({ markRemoved: vi.fn() }));
vi.mock('@/lib/communities/member-events.server', () => ({ recordMemberEvent: vi.fn() }));
vi.mock('@/lib/prisma.server', () => {
  const tx = {
    communityMember: { update: h.update, delete: async () => ({}) },
    community: { update: async () => ({}) },
    watch: { deleteMany: async () => ({ count: 0 }) },
    eventCohost: { deleteMany: h.cohostDelete },
  };
  return {
    prisma: {
      communityMember: { findUnique: async () => h.target },
      $transaction: async (fn: (t: unknown) => unknown) => fn(tx),
    },
  };
});

const { route } = (await import('@/lib/communities/api/communities.$slug.members.$userId.server')) as unknown as {
  route: { PATCH: (ctx: unknown) => Promise<Response>; DELETE: (ctx: unknown) => Promise<Response> };
};

const patch = (role: 'MEMBER' | 'MOD', actor = 'mod1') =>
  route.PATCH({
    request: new Request('http://x', { method: 'PATCH', body: JSON.stringify({ role }) }),
    params: { slug: 'club', userId: 'u9' },
    session: { user: { id: actor } },
  });

beforeEach(() => {
  h.update.mockClear();
  h.cohostDelete.mockClear();
  h.log.mockClear();
});

describe('removing a member', () => {
  it("takes away their co-hosting of the community's events in the same transaction", async () => {
    h.actorRole = 'MOD';
    h.target = { id: 'm9', role: 'MEMBER' };
    const res = await route.DELETE({ params: { slug: 'club', userId: 'u9' }, session: { user: { id: 'mod1' } } });
    expect(res.status).toBe(200);
    expect(h.cohostDelete).toHaveBeenCalledWith({ where: { userId: 'u9', event: { communityId: 'c1' } } });
  });
});

describe('changing a member’s role', () => {
  it('refuses a mod demoting another mod, and writes nothing', async () => {
    h.actorRole = 'MOD';
    h.target = { id: 'm9', role: 'MOD' };
    const res = await patch('MEMBER');
    expect(res.status).toBe(403);
    expect((await res.json()).code).toBe('COMMUNITY_MOD_REMOVE_OWNER_ONLY');
    expect(h.update).not.toHaveBeenCalled();
    expect(h.log).not.toHaveBeenCalled();
  });

  it('lets the admin demote a mod', async () => {
    h.actorRole = 'ADMIN';
    h.target = { id: 'm9', role: 'MOD' };
    const res = await patch('MEMBER', 'owner');
    expect(res.status).toBe(200);
    expect(h.update).toHaveBeenCalledWith({ where: { id: 'm9' }, data: { role: 'MEMBER' } });
  });

  it('still lets a mod promote a member', async () => {
    h.actorRole = 'MOD';
    h.target = { id: 'm9', role: 'MEMBER' };
    const res = await patch('MOD');
    expect(res.status).toBe(200);
    expect(h.update).toHaveBeenCalledWith({ where: { id: 'm9' }, data: { role: 'MOD' } });
  });
});
