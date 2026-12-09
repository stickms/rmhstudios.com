import { beforeEach, describe, expect, it, vi } from 'vitest';

/**
 * An availability poll sends each invitee a notice carrying the creator's own title, and posts a line in its group
 * chat. So a member timed out of messages cannot create (or lock in) one, the people it invites must be ones the
 * creator may reach (no block, ban or tombstone, and their DM privacy, unless they share the poll's group chat), and
 * the invitations one member sends in a day are capped.
 */

const h = vi.hoisted(() => ({
  users: [] as { id: string; handle: string | null; bannedUntil: Date | null }[],
  blocks: [] as { blockerId: string; blockedId: string }[],
  groupMembers: [] as { chatId: string; userId: string }[],
  closedDms: new Set<string>(),
  invitedToday: 0,
  created: [] as unknown[],
  notified: [] as string[],
  restricted: false,
}));

vi.mock('@/lib/prisma.server', () => ({
  prisma: {
    user: {
      findMany: async (args: { where: { OR: { id?: string; handle?: string }[] } }) =>
        h.users.filter((u) =>
          args.where.OR.some((c) => (c.id && c.id === u.id) || (c.handle && c.handle === u.handle)),
        ),
      findUnique: async () => ({ id: 'creator', name: 'Creator', handle: 'creator' }),
    },
    userBlock: {
      findMany: async () => h.blocks,
    },
    chatMember: {
      findMany: async (args: { where: { chatId: string; userId: { in: string[] } } }) =>
        h.groupMembers.filter((m) => m.chatId === args.where.chatId && args.where.userId.in.includes(m.userId)),
    },
    availabilityPollInvitee: { count: async () => h.invitedToday },
    availabilityPoll: {
      create: async (args: unknown) => {
        h.created.push(args);
        return { id: 'poll1' };
      },
    },
  },
}));
vi.mock('@/lib/chat-plus/dm-privacy.server', () => ({
  canDirectMessage: async (_from: string, to: string) => !h.closedDms.has(to),
}));
vi.mock('@/lib/notifications.server', () => ({
  createNotification: async (n: { userId: string }) => void h.notified.push(n.userId),
}));
vi.mock('@/lib/chat-plus/access.server', () => ({
  getChatAccess: async (_kind: string, chatId: string, userId: string) =>
    h.groupMembers.some((m) => m.chatId === chatId && m.userId === userId) ? { kind: 'group', chatId } : null,
  publishChatUpdate: vi.fn(),
}));
vi.mock('@/lib/chat-plus/post.server', () => ({ postChatMessage: vi.fn(async () => ({})), postSystemLine: vi.fn() }));
vi.mock('@/lib/communities/access.server', () => ({ getRole: async () => 'MEMBER', canModerate: () => false }));
vi.mock('@/lib/events.server', () => ({ createEvent: vi.fn(), rsvp: vi.fn(), EventError: class extends Error {} }));
vi.mock('@/lib/notify/dispatch.server', () => ({ dispatch: vi.fn() }));
vi.mock('@/lib/group-chat/invites-revoke.server', () => ({ revokeInvitesOf: vi.fn() }));
vi.mock('@/lib/db/advisory-lock.server', () => ({ lockKey: vi.fn() }));
vi.mock('@/lib/moderation/restrictions.server', () => ({
  restrictionResponse: async () =>
    h.restricted ? Response.json({ error: 'restricted', code: 'FEATURE_RESTRICTED' }, { status: 403 }) : null,
}));
vi.mock('@/lib/api/route.server', () => ({ apiRoute: (_p: string, handlers: unknown) => handlers }));
vi.mock('@/lib/api/handler.server', () => ({ defineHandler: (_o: unknown, fn: unknown) => fn }));

import { createPoll, POLL_DAILY_INVITES } from '@/lib/calendar/polls.server';
import type { CreatePollInput } from '@/lib/calendar/schema';

const { route } = (await import('@/lib/calendar/api/when.server')) as unknown as {
  route: { POST: (a: { userId: string; body: CreatePollInput }) => Promise<Response> };
};
const { route: lockRoute } = (await import('@/lib/calendar/api/when.$id.lock.server')) as unknown as {
  route: { POST: (a: unknown) => Promise<Response> };
};

const tomorrow = new Date(Date.now() + 86_400_000).toISOString().slice(0, 10);
const input = (over: Partial<CreatePollInput> = {}): CreatePollInput => ({
  title: 'Team sync',
  description: '',
  tz: 'UTC',
  firstDay: tomorrow,
  days: 3,
  dayStartHour: 9,
  dayEndHour: 17,
  slotMin: 30,
  requiredUserIds: [],
  ...over,
});

beforeEach(() => {
  h.users = [
    { id: 'creator', handle: 'creator', bannedUntil: null },
    { id: 'friend', handle: 'friend', bannedUntil: null },
    { id: 'other', handle: 'other', bannedUntil: null },
  ];
  h.blocks = [];
  h.groupMembers = [];
  h.closedDms = new Set();
  h.invitedToday = 0;
  h.created = [];
  h.notified = [];
  h.restricted = false;
});

const settle = () => new Promise((r) => setTimeout(r, 0));

describe('POST /api/when under a messaging timeout', () => {
  it('refuses a timed-out creator before anything is written or sent', async () => {
    h.restricted = true;
    const res = await route.POST({ userId: 'creator', body: input({ requiredUserIds: ['friend'] }) });
    expect(res.status).toBe(403);
    await settle();
    expect(h.created).toEqual([]);
    expect(h.notified).toEqual([]);
  });

  it('refuses a timed-out organiser locking a poll in', async () => {
    h.restricted = true;
    const res = await lockRoute.POST({ userId: 'creator', params: { id: 'poll1' }, body: { startMin: 0, endMin: 30 } });
    expect(res.status).toBe(403);
  });

  it('creates the poll for a creator who is not timed out', async () => {
    const res = await route.POST({ userId: 'creator', body: input({ requiredUserIds: ['friend'] }) });
    expect(res.status).toBe(201);
    await settle();
    expect(h.notified).toEqual(['friend']);
  });
});

describe('createPoll invitees', () => {
  it('refuses an invitee in a block with the creator, and notifies nobody', async () => {
    h.blocks = [{ blockerId: 'other', blockedId: 'creator' }];
    const result = await createPoll('creator', input({ requiredUserIds: ['friend', 'other'] }));
    expect(result).toMatchObject({ ok: false, status: 400 });
    await settle();
    expect(h.created).toEqual([]);
    expect(h.notified).toEqual([]);
  });

  it('refuses a banned or unknown invitee', async () => {
    h.users[2].bannedUntil = new Date(Date.now() + 86_400_000);
    expect(await createPoll('creator', input({ requiredUserIds: ['other'] }))).toMatchObject({
      ok: false,
      status: 400,
    });
    expect(await createPoll('creator', input({ requiredUserIds: ['nobody'] }))).toMatchObject({
      ok: false,
      status: 400,
    });
    expect(h.created).toEqual([]);
  });

  it('refuses an invitee whose DM privacy closes them to the creator', async () => {
    h.closedDms.add('other');
    const result = await createPoll('creator', input({ requiredUserIds: ['other'] }));
    expect(result).toMatchObject({ ok: false, status: 400 });
    expect(h.created).toEqual([]);
  });

  it('lets the creator invite someone with closed DMs who shares the poll group chat', async () => {
    h.closedDms.add('other');
    h.groupMembers = [
      { chatId: 'g1', userId: 'creator' },
      { chatId: 'g1', userId: 'other' },
    ];
    const result = await createPoll('creator', input({ requiredUserIds: ['other'], groupChatId: 'g1' }));
    expect(result).toEqual({ ok: true, value: { id: 'poll1' } });
    await settle();
    expect(h.notified).toEqual(['other']);
  });

  it('does not count a group the creator is not in', async () => {
    h.closedDms.add('other');
    h.groupMembers = [{ chatId: 'g1', userId: 'other' }];
    const result = await createPoll('creator', input({ requiredUserIds: ['other'], groupChatId: 'g1' }));
    expect(result).toMatchObject({ ok: false, status: 403 });
  });

  it('caps the invitations one creator sends in a day', async () => {
    h.invitedToday = POLL_DAILY_INVITES - 1;
    expect(await createPoll('creator', input({ requiredUserIds: ['friend'] }))).toMatchObject({ ok: true });
    expect(await createPoll('creator', input({ requiredUserIds: ['friend', 'other'] }))).toMatchObject({
      ok: false,
      status: 429,
    });
  });

  it('still creates a poll with no invitees', async () => {
    h.invitedToday = POLL_DAILY_INVITES;
    expect(await createPoll('creator', input())).toEqual({ ok: true, value: { id: 'poll1' } });
  });
});
