import { readdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { beforeEach, describe, expect, it, vi } from 'vitest';

/**
 * Unsend and moderator removal keep the row (a report must stay reviewable) and blank it on the way out through
 * `toMessageView` / `conversationPreview`. Two participant routes used to skip that and hand back the stored text:
 * the older conversation GET (`/api/messages/$conversationId`) and message search. These run both routes with the database
 * faked and check that an unsent message's text, picture and GIF appear nowhere in what a participant receives.
 */

const SECRET = 'zq-unsent-phone-555-0199';
const SECRET_IMAGE = 'https://cdn.example/zq-private-photo.webp';
const SECRET_GIF = 'https://gif.example/zq-gif.gif';

const h = vi.hoisted(() => ({
  messages: [] as Record<string, unknown>[],
  hidden: [] as string[],
  chats: [] as Record<string, unknown>[],
  sql: '',
  updateMany: vi.fn(async (_a: unknown) => ({ count: 0 })),
  chatFindMany: vi.fn(async (_a: unknown) => [] as unknown[]),
}));

vi.mock('@/lib/api/implement.server', () => ({ implement: (_c: unknown, _o: unknown, fn: unknown) => fn }));
vi.mock('@/lib/api/handler.server', () => ({ defineHandler: (_o: unknown, fn: unknown) => fn }));
vi.mock('@/lib/api/route.server', () => ({ apiRoute: (_p: string, handlers: unknown) => handlers }));
vi.mock('@/lib/db.server', () => ({
  db: {
    chat: {
      findFirst: async ({ where }: { where: { id: string } }) =>
        where.id === 'dm1'
          ? {
              id: 'dm1',
              disappearAfterSec: null,
              themeKey: null,
              lastMessageAt: new Date('2026-12-01T00:00:00Z'),
              createdAt: new Date('2026-11-01T00:00:00Z'),
              members: [
                { userId: 'me', slot: 1 },
                { userId: 'other', slot: 2 },
              ],
              messageRequest: null,
            }
          : null,
      findMany: h.chatFindMany,
    },
    chatMessage: {
      findMany: async () => h.messages,
      updateMany: h.updateMany,
    },
    directMessageHide: {
      findMany: async () => h.hidden.map((messageId) => ({ messageId })),
    },
    $queryRaw: async (strings: TemplateStringsArray) => {
      h.sql = strings.join('?');
      return [];
    },
  },
}));
vi.mock('@/lib/chat-plus/receipts.server', () => ({
  getPairPrivacy: async () => ({ receiptsHidden: false, typingHidden: false }),
  maskReceipts: <T>(rows: T[]) => rows,
  receiptsHiddenFor: async () => new Set<string>(),
}));
vi.mock('@/lib/chat-plus/polls.server', () => ({ loadDmPolls: async () => new Map() }));
vi.mock('@/lib/messages/requests.server', () => ({ requestGate: async () => ({ outcome: 'allowed' }) }));
vi.mock('@/lib/message-events', () => ({ notifyUser: vi.fn() }));
vi.mock('@/lib/messages/send.server', () => ({ guardDirect: vi.fn(), sendDirectMessage: vi.fn() }));
vi.mock('@/lib/rate-limit.server', () => ({ checkRateLimit: vi.fn(), getClientIp: () => '1.1.1.1' }));
vi.mock('@/lib/redis.server', () => ({ redisEnabled: () => false, redisGetJSON: vi.fn(), redisIncrBy: vi.fn() }));

type Handler = (ctx: unknown) => Promise<unknown>;
const legacy = (await import('@/lib/messages/api/messages.$conversationId.server')) as unknown as {
  route: { GET: Handler };
};
const search = (await import('@/lib/messages/api/messages.search.server')) as unknown as {
  route: { GET: Handler };
};

const session = { user: { id: 'me' } };
const at = (n: number) => new Date(Date.UTC(2026, 11, 1, 12, n));

function row(id: string, patch: Record<string, unknown> = {}) {
  return {
    id,
    senderId: 'other',
    content: `text of ${id}`,
    read: false,
    createdAt: at(Number(id.replace(/\D/g, '')) || 0),
    gifUrl: null,
    gifAlt: null,
    imageUrls: [],
    imageAlts: [],
    editedAt: null,
    deletedAt: null,
    deletedBy: null,
    audioUrl: null,
    audioDurationMs: null,
    audioPeaks: [],
    kind: 'text',
    meta: null,
    forwardCount: 0,
    expiresAt: null,
    reactions: [{ emoji: '👍', userId: 'me' }],
    ...patch,
  };
}

const tombstone = (id: string, deletedBy: 'sender' | 'moderator') =>
  row(id, {
    content: SECRET,
    imageUrls: [SECRET_IMAGE],
    imageAlts: ['a private photo'],
    gifUrl: SECRET_GIF,
    gifAlt: 'gif',
    deletedAt: at(30),
    deletedBy,
  });

beforeEach(() => {
  h.messages = [];
  h.hidden = [];
  h.chats = [];
  h.sql = '';
  h.updateMany.mockClear();
  h.chatFindMany.mockReset();
  h.chatFindMany.mockImplementation(async () => h.chats);
});

describe('GET /api/messages/$conversationId (the older conversation read)', () => {
  const get = (url = 'http://x/api/messages/dm1', conversationId = 'dm1') =>
    legacy.route.GET({ request: new Request(url), params: { conversationId }, session }) as Promise<Response>;

  it('never returns the text, pictures or GIF of a message unsent by its sender or removed by a moderator', async () => {
    // Newest first, as the query orders them.
    h.messages = [tombstone('m3', 'moderator'), tombstone('m2', 'sender'), row('m1')];
    const res = await get();
    expect(res.status).toBe(200);
    const raw = await res.text();
    expect(raw).not.toContain(SECRET);
    expect(raw).not.toContain(SECRET_IMAGE);
    expect(raw).not.toContain(SECRET_GIF);
    const body = JSON.parse(raw) as { messages: { id: string; content: string; deletedBy: string | null }[] };
    expect(body.messages.map((m) => m.id)).toEqual(['m1', 'm2', 'm3']);
    expect(body.messages[1]).toMatchObject({ content: '', deletedBy: 'sender' });
    expect(body.messages[2]).toMatchObject({ content: '', deletedBy: 'moderator' });
    expect(body.messages[0]).toMatchObject({ content: 'text of m1' });
  });

  it('leaves out what the viewer deleted for themselves', async () => {
    h.messages = [row('m2'), row('m1')];
    h.hidden = ['m2'];
    const body = (await (await get()).json()) as { messages: { id: string }[] };
    expect(body.messages.map((m) => m.id)).toEqual(['m1']);
  });

  it('answers a stranger exactly as a missing conversation', async () => {
    const stranger = (await legacy.route.GET({
      request: new Request('http://x/api/messages/dm1'),
      params: { conversationId: 'dm1' },
      session: { user: { id: 'mallory' } },
    })) as Response;
    const missing = await get('http://x/api/messages/nope', 'nope');
    expect(stranger.status).toBe(404);
    expect(missing.status).toBe(404);
    expect(await stranger.json()).toEqual(await missing.json());
  });

  it('still marks the other participant’s unread messages on the page read, and nothing of the viewer’s', async () => {
    h.messages = [row('m3', { senderId: 'me' }), row('m2'), row('m1', { read: true })];
    await get();
    expect(h.updateMany).toHaveBeenCalledTimes(1);
    const arg = h.updateMany.mock.calls[0]![0] as { where: { id: { in: string[] } } };
    expect(arg.where.id.in).toEqual(['m2']);
  });
});

describe('GET /api/messages/search', () => {
  const chat = (lastMessage: Record<string, unknown>) => ({
    id: 'dm1',
    disappearAfterSec: null,
    themeKey: null,
    lastMessageAt: at(40),
    createdAt: at(0),
    messageRequest: null,
    members: [
      {
        userId: 'me',
        slot: 1,
        user: { id: 'me', name: 'Me', image: null, username: 'me', isBot: false, profile: null },
      },
      {
        userId: 'other',
        slot: 2,
        user: { id: 'other', name: 'Other', image: null, username: 'other', isBot: false, profile: null },
      },
    ],
    messages: [lastMessage],
  });
  const run = (q: string) =>
    search.route.GET({
      request: new Request(`http://x/api/messages/search?q=${encodeURIComponent(q)}`),
      session,
    }) as Promise<{
      conversations: { lastMessage: Record<string, unknown> | null; matchSnippet: string | null }[];
    }>;

  it('does not let an unsent message make a conversation match, or supply its snippet', async () => {
    await run('555');
    const where = JSON.stringify((h.chatFindMany.mock.calls[0]![0] as { where: unknown }).where);
    // The content branch of the match carries the tombstone filter.
    expect(where).toMatch(/"content":\{"contains":"555","mode":"insensitive"\},"deletedAt":null/);
    h.chats = [chat(row('m1'))];
    await run('text');
    expect(h.sql).toContain('"deletedAt" IS NULL');
  });

  it('shows an unsent last message as a blank tombstone preview: no text, picture or GIF', async () => {
    h.chats = [chat(tombstone('m9', 'sender'))];
    const res = await run('Other');
    const raw = JSON.stringify(res);
    expect(raw).not.toContain(SECRET);
    expect(raw).not.toContain(SECRET_IMAGE);
    expect(raw).not.toContain(SECRET_GIF);
    expect(res.conversations[0]!.lastMessage).toMatchObject({ content: '', gifUrl: null, imageUrls: [] });
  });

  it('keeps a live last message as it was', async () => {
    h.chats = [chat(row('m9', { content: '  hello there ', imageUrls: ['https://cdn.example/ok.webp'] }))];
    const res = await run('Other');
    expect(res.conversations[0]!.lastMessage).toMatchObject({
      content: 'hello there',
      imageUrls: ['https://cdn.example/ok.webp'],
    });
  });
});

describe('participant-facing message routes', () => {
  it('select message content only where they redact it through toMessageView or conversationPreview', () => {
    const dir = join(__dirname, '..', 'api');
    const offenders = readdirSync(dir)
      .filter((f) => f.endsWith('.server.ts'))
      .filter((f) => {
        const src = readFileSync(join(dir, f), 'utf8');
        return /\bcontent: true\b/.test(src) && !/toMessageView\(|conversationPreview\(/.test(src);
      });
    expect(offenders).toEqual([]);
  });
});
