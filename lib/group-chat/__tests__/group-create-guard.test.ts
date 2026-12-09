import { beforeEach, describe, expect, it, vi } from 'vitest';

/**
 * Creating a group (`POST /api/group-chats`) is a group write like any other: a suspended account, or one a moderator
 * timed out of messages and chats, is refused before anything is read or written, exactly as sending, renaming,
 * adding and joining are (`guardGroupAccount`).
 */

const h = vi.hoisted(() => ({
  create: vi.fn(async (_a: unknown) => ({ id: 'g1' })),
  vet: vi.fn(async (_adder: string, ids: readonly string[]) => ({
    allowed: ids.map((id) => ({ id, name: id })),
    refused: 0,
  })),
  guard: vi.fn(async (_userId: string) => null as null | { response: Response }),
}));

vi.mock('@/lib/api/handler.server', () => ({ defineHandler: (_o: unknown, fn: unknown) => fn }));
vi.mock('@/lib/api/route.server', () => ({ apiRoute: (_p: string, handlers: unknown) => handlers }));
vi.mock('@/lib/messages/send.server', () => ({ guardGroupAccount: h.guard }));
vi.mock('@/lib/group-chat/manage.server', () => ({ refusedForGroup: h.vet }));
vi.mock('@/lib/group-chats.server', () => ({ listGroupChats: vi.fn() }));
vi.mock('@/lib/rate-limit', () => ({ rateLimit: () => ({ allowed: true }), getClientIp: () => '1.1.1.1' }));
vi.mock('@/lib/prisma.server', () => ({
  prisma: {
    chatMember: { count: async () => 0 },
    chat: { create: h.create },
  },
}));

const { route } = (await import('@/lib/group-chat/api/group-chats.server')) as unknown as {
  route: { POST: (ctx: unknown) => Promise<Response> };
};

const create = () =>
  route.POST({
    request: new Request('http://x/api/group-chats', { method: 'POST' }),
    session: { user: { id: 'u1' } },
    body: { name: 'Scam offers', members: ['victim1', 'victim2'] },
  });

beforeEach(() => {
  h.create.mockClear();
  h.vet.mockClear();
  h.guard.mockReset();
  h.guard.mockImplementation(async () => null);
});

describe('POST /api/group-chats', () => {
  it('refuses a suspended or timed-out creator before vetting members or writing the group', async () => {
    h.guard.mockImplementation(async () => ({ response: Response.json({ error: 'Restricted' }, { status: 403 }) }));
    const res = await create();
    expect(res.status).toBe(403);
    expect(h.guard).toHaveBeenCalledWith('u1');
    expect(h.vet).not.toHaveBeenCalled();
    expect(h.create).not.toHaveBeenCalled();
  });

  it('creates the group for an account in good standing', async () => {
    const res = await create();
    expect(res.status).toBe(201);
    expect(h.vet).toHaveBeenCalledWith('u1', ['victim1', 'victim2']);
    expect(h.create).toHaveBeenCalledTimes(1);
  });
});
