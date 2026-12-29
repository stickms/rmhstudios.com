import { beforeEach, describe, expect, it, vi } from 'vitest';

/**
 * A page of a direct thread is read newest first and handed out oldest first. The cursor for the page before it is the
 * OLDEST message it holds; with nothing hidden, reversing in place once handed back the newest, so "Load older" repeated
 * the page the reader already had.
 */

const h = vi.hoisted(() => ({ rows: [] as { id: string }[], hidden: [] as string[] }));

vi.mock('@/lib/db.server', () => ({
  db: {
    chatMessage: {
      findMany: async ({ take }: { take: number }) => h.rows.slice(0, take),
    },
    directMessageHide: { findMany: async () => h.hidden.map((messageId) => ({ messageId })) },
    user: {
      findUnique: async ({ where }: { where: { id: string } }) => ({
        id: where.id,
        name: 'Account Name',
        image: null,
        username: 'ada',
        isBot: false,
        profile: { displayName: 'Shown Name', customImage: null },
      }),
    },
  },
}));
vi.mock('@/lib/chat/chat.server', () => ({
  findDmFor: async () => ({ id: 'dm1', participantOneId: 'me', participantTwoId: 'other' }),
}));
vi.mock('@/lib/chat-plus/receipts.server', () => ({
  getPairPrivacy: async () => ({ receiptsHidden: false, typingHidden: false }),
  maskReceipts: <T>(rows: T[]) => rows,
}));
vi.mock('@/lib/chat-plus/polls.server', () => ({ loadDmPolls: async () => new Map() }));
vi.mock('@/lib/messages/requests.server', () => ({ requestGate: async () => ({ outcome: 'allowed' }) }));
vi.mock('@/lib/message-events', () => ({ notifyUser: vi.fn() }));

import { loadThreadPage, threadPeer } from '@/lib/messages/mutations.server';

/** Newest first, as the query orders them: m3, m2, m1. */
const row = (n: number) => ({
  id: `m${n}`,
  senderId: 'other',
  content: `message ${n}`,
  read: true,
  createdAt: new Date(Date.UTC(2026, 11, 1, 12, n)),
  deletedAt: null,
  editedAt: null,
  imageUrls: [],
  imageAlts: [],
  audioPeaks: [],
  reactions: [],
});
const page = () => loadThreadPage({ conversationId: 'dm1', userId: 'me', limit: 2 });

beforeEach(() => {
  h.rows = [row(3), row(2), row(1)];
  h.hidden = [];
});

describe('a page of a direct thread', () => {
  it('gives the oldest message as the cursor when nothing is hidden', async () => {
    const got = await page();
    expect(got?.messages.map((m) => m.id)).toEqual(['m2', 'm3']);
    expect(got?.nextCursor).toBe('m2');
    expect(got?.hasMore).toBe(true);
  });

  it('keeps that cursor when the oldest message is hidden from the reader', async () => {
    h.hidden = ['m2'];
    const got = await page();
    expect(got?.messages.map((m) => m.id)).toEqual(['m3']);
    expect(got?.nextCursor).toBe('m2');
  });
});

describe('the other side of a thread', () => {
  it('is named as the list names them', async () => {
    expect(await threadPeer('dm1', 'me')).toEqual({
      id: 'other',
      name: 'Shown Name',
      image: null,
      username: 'ada',
      isBot: false,
    });
  });
});
