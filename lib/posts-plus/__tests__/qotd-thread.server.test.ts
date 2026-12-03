/**
 * The day's question is one real post by the Question of the Day account. Pinned here: it is made once per day, public
 * and kept off the timelines by its kind; a day from before the change brings its old answers in as replies (oldest
 * first, under their authors, at their times); and a request that loses the race for a day reads the winner's post.
 */
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { Prisma } from '@prisma/client';

const db = vi.hoisted(() => {
  const tx = {
    rMHark: { create: vi.fn(), update: vi.fn() },
    qotdThread: { create: vi.fn() },
    qotdAnswer: { findMany: vi.fn() },
    rMHarkComment: { createMany: vi.fn() },
  };
  return {
    tx,
    prompt: { findUnique: vi.fn(), findFirst: vi.fn(), updateMany: vi.fn() },
    thread: { findUnique: vi.fn() },
    user: { findUnique: vi.fn(), create: vi.fn() },
    transaction: vi.fn(),
  };
});

vi.mock('@/lib/prisma.server', () => ({
  prisma: {
    qotdPrompt: db.prompt,
    qotdThread: db.thread,
    user: db.user,
    $transaction: db.transaction,
  },
}));
vi.mock('@/lib/cached.server', () => ({
  cached: (_key: string, _ttl: number, load: () => unknown) => load(),
  invalidateCachedPrefix: vi.fn(),
}));

import { ensureThread } from '../qotd.server';
import { builtinPromptFor } from '../qotd-builtin';
import { QOTD_POST_KIND, QOTD_USER_ID } from '../qotd-thread';
import { utcDayKey } from '../constants';

const PAST = '2020-01-02';

function row(postId: string, commentCount = 0) {
  return { postId, post: { commentCount, user: { handle: 'rmhqotd' } } };
}

beforeEach(() => {
  vi.clearAllMocks();
  db.prompt.findUnique.mockResolvedValue(null);
  db.prompt.findFirst.mockResolvedValue(null);
  db.user.findUnique.mockResolvedValue({ id: QOTD_USER_ID, handle: 'rmhqotd' });
  db.thread.findUnique.mockResolvedValue(null);
  db.transaction.mockImplementation((fn: (tx: typeof db.tx) => unknown) => fn(db.tx));
  db.tx.rMHark.create.mockResolvedValue({ id: 'p1' });
  db.tx.rMHark.update.mockResolvedValue({});
  db.tx.qotdThread.create.mockResolvedValue({});
  db.tx.qotdAnswer.findMany.mockResolvedValue([]);
  db.tx.rMHarkComment.createMany.mockResolvedValue({ count: 0 });
});

describe('ensureThread', () => {
  it("makes today's question one public qotd-kind post by the account, once", async () => {
    const today = utcDayKey();
    const view = await ensureThread(today);
    expect(db.tx.rMHark.create).toHaveBeenCalledTimes(1);
    const data = db.tx.rMHark.create.mock.calls[0]?.[0].data;
    expect(data).toMatchObject({
      userId: QOTD_USER_ID,
      kind: QOTD_POST_KIND,
      audience: 'PUBLIC',
      content: builtinPromptFor(today),
    });
    expect(data).not.toHaveProperty('createdAt');
    expect(db.tx.qotdThread.create).toHaveBeenCalledWith({ data: { dayKey: today, postId: 'p1' } });
    expect(db.tx.rMHarkComment.createMany).not.toHaveBeenCalled();
    expect(view).toMatchObject({ postId: 'p1', href: '/u/rmhqotd/post/p1', answerCount: 0 });
  });

  it('reuses a day that already has its post', async () => {
    db.thread.findUnique.mockResolvedValue(row('p-old', 7));
    const view = await ensureThread(PAST);
    expect(db.transaction).not.toHaveBeenCalled();
    expect(view).toMatchObject({ postId: 'p-old', answerCount: 7 });
  });

  it("copies a past day's old answers in as replies, with a link where they had media", async () => {
    db.tx.qotdAnswer.findMany.mockResolvedValue([
      {
        userId: 'u1',
        createdAt: new Date('2020-01-02T08:00:00Z'),
        post: { id: 'a1', content: ' Tea ', gifUrl: null, imageUrls: [], poll: null, user: { handle: 'ann' } },
      },
      {
        userId: 'u2',
        createdAt: new Date('2020-01-02T09:00:00Z'),
        post: { id: 'a2', content: 'Look', gifUrl: null, imageUrls: ['x.png'], poll: null, user: { handle: null } },
      },
    ]);
    const view = await ensureThread(PAST);

    // The post sits at its own day, so its replies read after it.
    expect(db.tx.rMHark.create.mock.calls[0]?.[0].data.createdAt).toEqual(new Date(`${PAST}T00:00:00Z`));
    const { data } = db.tx.rMHarkComment.createMany.mock.calls[0]?.[0] as {
      data: { rmheetId: string; userId: string; content: string; createdAt: Date }[];
    };
    expect(data).toHaveLength(2);
    expect(data[0]).toEqual({
      rmheetId: 'p1',
      userId: 'u1',
      content: 'Tea',
      createdAt: new Date('2020-01-02T08:00:00Z'),
    });
    expect(data[1]?.userId).toBe('u2');
    expect(data[1]?.content).toBe('Look\n\nhttps://rmhstudios.com/u/u2/post/a2');
    expect(db.tx.rMHark.update).toHaveBeenCalledWith({ where: { id: 'p1' }, data: { commentCount: 2 } });
    expect(view.answerCount).toBe(2);
  });

  it('reads only public, live, unexpired old answers', async () => {
    await ensureThread(PAST);
    const where = db.tx.qotdAnswer.findMany.mock.calls[0]?.[0].where;
    expect(where.dayKey).toBe(PAST);
    expect(where.post).toMatchObject({ deletedAt: null, audience: 'PUBLIC' });
  });

  it('reads the winner when another request claimed the day first', async () => {
    const dup = new Prisma.PrismaClientKnownRequestError('dup', { code: 'P2002', clientVersion: 'test' });
    db.transaction.mockRejectedValue(dup);
    db.thread.findUnique.mockResolvedValueOnce(null).mockResolvedValueOnce(row('p-winner', 3));
    await expect(ensureThread(PAST)).resolves.toMatchObject({ postId: 'p-winner', answerCount: 3 });
  });

  it('does not swallow other failures', async () => {
    db.transaction.mockRejectedValue(new Error('db down'));
    await expect(ensureThread(PAST)).rejects.toThrow('db down');
  });
});
