/**
 * POST /api/ai/smart-replies builds its context from what the caller's own thread shows: a message the sender
 * unsent, one a moderator removed, an expired disappearing message and one the caller hid for themselves never
 * reach the model (or shape a suggestion), the same rule `loadThreadPage` reads the thread by.
 */
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { handlersOf } from '@/lib/__tests__/api-handlers-of';
import { evalWhere, type Row } from '../../feed/__tests__/where-eval';

type Msg = {
  id: string;
  content: string;
  senderId: string;
  createdAt: Date;
  deletedAt: Date | null;
  deletedBy: string | null;
  expiresAt: Date | null;
  sender: { name: string | null; username: string | null };
};

const h = vi.hoisted(() => ({
  messages: [] as Msg[],
  hidden: [] as string[],
  member: true,
  context: null as null | { author: string; content: string }[],
}));

vi.mock('@/lib/auth', () => ({
  auth: { api: { getSession: async () => ({ user: { id: 'me' }, session: {} }) } },
}));
vi.mock('@/lib/rate-limit.server', () => ({ withRateLimitAsync: async () => null }));
vi.mock('@/lib/ai/text.server', () => ({
  isAITextConfigured: () => true,
  suggestSmartReplies: async (context: { author: string; content: string }[]) => {
    h.context = context;
    return ['ok'];
  },
}));
vi.mock('@/lib/prisma.server', () => ({
  prisma: {
    chat: {
      // The nested `messages` relation answered the way the database would: filtered by its `where`, newest first.
      findFirst: async (args: { select: { messages: { where?: Row; take: number } } }) => {
        if (!h.member) return null;
        const m = args.select.messages;
        const rows = h.messages
          .filter((r) => evalWhere(r as unknown as Row, m.where))
          .sort((a, b) => b.createdAt.getTime() - a.createdAt.getTime())
          .slice(0, m.take);
        return { id: 'chat1', messages: rows };
      },
    },
    directMessageHide: {
      findMany: async (args: { where: { userId: string; messageId: { in: string[] } } }) =>
        args.where.userId === 'me'
          ? h.hidden.filter((id) => args.where.messageId.in.includes(id)).map((messageId) => ({ messageId }))
          : [],
    },
  },
}));

import { route } from '@/lib/ai/api/ai.smart-replies.server';

type Handler = (a: { request: Request; params: Record<string, string> }) => Promise<Response>;
const ask = () =>
  handlersOf<Handler>(route).POST!({
    request: new Request('https://x.test/api/ai/smart-replies', {
      method: 'POST',
      headers: {
        'content-type': 'application/json',
        'cf-connecting-ip': '1.1.1.1',
        cookie: 'better-auth.session_token=t',
      },
      body: JSON.stringify({ conversationId: 'chat1' }),
    }),
    params: {},
  });

let minute = 0;
const msg = (id: string, senderId: string, content: string, extra: Partial<Msg> = {}): Msg => ({
  id,
  content,
  senderId,
  createdAt: new Date(Date.UTC(2026, 11, 9, 10, minute++)),
  deletedAt: null,
  deletedBy: null,
  expiresAt: null,
  sender: { name: senderId === 'me' ? 'Me Myself' : 'Bea', username: null },
  ...extra,
});

beforeEach(() => {
  minute = 0;
  h.hidden = [];
  h.member = true;
  h.context = null;
  h.messages = [
    msg('m1', 'them', 'are we still on for friday?'),
    msg('m2', 'me', 'yes!'),
    msg('m3', 'them', 'an unsent confession', { deletedAt: new Date(), deletedBy: 'sender' }),
    msg('m4', 'them', 'a removed slur', { deletedAt: new Date(), deletedBy: 'moderator' }),
    msg('m5', 'them', 'a vanished secret', { expiresAt: new Date(Date.now() - 60_000) }),
    msg('m6', 'them', 'something I hid', {}),
    msg('m7', 'them', 'see you at 8', { expiresAt: new Date(Date.now() + 3_600_000) }),
  ];
});

describe('POST /api/ai/smart-replies', () => {
  it('sends only the messages the caller’s thread still shows', async () => {
    h.hidden = ['m6'];
    const res = await ask();
    expect(res.status).toBe(200);
    expect(h.context?.map((c) => c.content)).toEqual(['are we still on for friday?', 'yes!', 'see you at 8']);
  });

  it('asks for nothing when the only incoming message after the caller’s was retracted', async () => {
    h.messages = [msg('a', 'them', 'hi'), msg('b', 'me', 'hey'), msg('c', 'them', 'oops', { deletedAt: new Date() })];
    const res = await ask();
    expect(await res.json()).toEqual({ replies: [] });
    expect(h.context).toBeNull();
  });

  it('404s for a conversation the caller is not in', async () => {
    h.member = false;
    expect((await ask()).status).toBe(404);
  });
});
