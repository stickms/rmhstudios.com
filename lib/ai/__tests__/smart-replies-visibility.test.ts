/**
 * POST /api/ai/smart-replies reads the DM transcript from the database and hands it to the model,
 * so it must only read what the viewer's own thread shows: never an unsent or moderator-removed
 * message (its text stays in the row), never an expired disappearing one, and never one the
 * viewer hid with "Delete for me". The chips the model writes would otherwise reveal them.
 */
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { handlersOf } from '@/lib/__tests__/api-handlers-of';

type Msg = {
  id: string;
  content: string;
  senderId: string;
  sender: { name: string | null; username: string | null };
  deletedAt: Date | null;
  expiresAt: Date | null;
};
type MessagesArgs = {
  where?: { deletedAt?: null; AND?: unknown[] };
  take?: number;
};

const h = vi.hoisted(() => ({
  messages: [] as Msg[],
  hides: [] as { userId: string; messageId: string }[],
  findFirstArgs: null as null | { select: { messages: MessagesArgs } },
  suggest: vi.fn(async () => ['ok']),
}));

vi.mock('@/lib/auth', () => ({
  auth: { api: { getSession: async () => ({ user: { id: 'me' }, session: {} }) } },
}));
vi.mock('@/lib/rate-limit.server', () => ({ withRateLimitAsync: async () => null }));
vi.mock('@/lib/chat/chat.server', () => ({ dmsOf: (userId: string) => ({ members: { some: { userId } } }) }));
vi.mock('@/lib/ai/text.server', () => ({
  isAITextConfigured: () => true,
  suggestSmartReplies: h.suggest,
}));
vi.mock('@/lib/prisma.server', () => ({
  prisma: {
    chat: {
      // Applies the two clauses the handler sends, the way Postgres would, newest first.
      findFirst: async (args: { select: { messages: MessagesArgs } }) => {
        h.findFirstArgs = args;
        const m = args.select.messages;
        const now = Date.now();
        const rows = h.messages
          .filter((r) => m.where?.deletedAt !== null || r.deletedAt === null)
          .filter((r) => !m.where?.AND || r.expiresAt === null || r.expiresAt.getTime() > now)
          .slice()
          .reverse()
          .slice(0, m.take ?? Infinity);
        return { id: 'c1', messages: rows };
      },
    },
    directMessageHide: {
      findMany: async ({ where }: { where: { userId: string; messageId: { in: string[] } } }) =>
        h.hides
          .filter((r) => r.userId === where.userId && where.messageId.in.includes(r.messageId))
          .map((r) => ({ messageId: r.messageId })),
    },
  },
}));

import { route } from '@/lib/ai/api/ai.smart-replies.server';

type Handler = (a: { request: Request; params: Record<string, string> }) => Promise<Response>;
const ask = () =>
  handlersOf<Handler>(route).POST({
    params: {},
    request: new Request('https://x.test/api/ai/smart-replies', {
      method: 'POST',
      headers: {
        'content-type': 'application/json',
        'cf-connecting-ip': '1.1.1.1',
        cookie: 'better-auth.session_token=t',
      },
      body: JSON.stringify({ conversationId: 'c1' }),
    }),
  });

let seq = 0;
const msg = (senderId: string, content: string, over: Partial<Msg> = {}): Msg => ({
  id: `m${++seq}`,
  content,
  senderId,
  sender: { name: senderId === 'me' ? 'Me' : 'Them', username: null },
  deletedAt: null,
  expiresAt: null,
  ...over,
});
const sentTranscript = () => JSON.stringify(h.suggest.mock.calls);

beforeEach(() => {
  seq = 0;
  h.messages = [];
  h.hides = [];
  h.findFirstArgs = null;
  h.suggest.mockClear();
});

describe('smart replies only read what the viewer sees', () => {
  it('asks the database for live, undeleted messages only', async () => {
    h.messages = [msg('them', 'hello')];
    await ask();
    const where = h.findFirstArgs?.select.messages.where;
    expect(where?.deletedAt).toBeNull();
    expect(JSON.stringify(where?.AND)).toContain('expiresAt');
  });

  it('suggests nothing when the only incoming message was unsent', async () => {
    h.messages = [msg('me', 'how did it go?'), msg('them', 'the diagnosis came back bad', { deletedAt: new Date() })];
    const res = await ask();
    expect(await res.json()).toEqual({ replies: [] });
    expect(h.suggest).not.toHaveBeenCalled();
  });

  it('never sends an unsent, expired or hidden message to the model', async () => {
    h.messages = [
      msg('them', 'unsent secret', { deletedAt: new Date() }),
      msg('them', 'expired secret', { expiresAt: new Date(Date.now() - 1000) }),
      msg('them', 'hidden line'),
      msg('them', 'see you at 6?'),
    ];
    h.hides = [{ userId: 'me', messageId: 'm3' }];
    const res = await ask();
    expect(res.status).toBe(200);
    expect(h.suggest).toHaveBeenCalledTimes(1);
    const sent = sentTranscript();
    expect(sent).toContain('see you at 6?');
    expect(sent).not.toMatch(/unsent secret|expired secret|hidden line/);
  });
});
