/**
 * A like, follow or repost redone after an undo writes its inbox row again but does not push again
 * (`firstPushInWindow` in lib/notifications.server.ts).
 *
 * The undo deletes the unread row (`removeNotification`), so `dedupeUnread` has nothing to refresh on the redo and a
 * fresh row is written. Without a second key that row pushed too, and a script toggling one like or follow sent the
 * target a push per cycle. Redis is absent here, so the in-process limiter answers, as it does in dev.
 */
import { beforeEach, describe, expect, it, vi } from 'vitest';

const createRow = vi.hoisted(() => vi.fn(async (_args: unknown) => ({ id: 'n1' })));
const sendPushToUser = vi.hoisted(() => vi.fn());

vi.mock('@/lib/prisma.server', () => ({
  prisma: {
    notificationPreference: { findUnique: vi.fn(async () => null) },
    notification: {
      // The undo deleted the row, so the dedupe lookup never finds one.
      findFirst: vi.fn(async () => null),
      create: createRow,
      update: vi.fn(async () => ({})),
    },
  },
}));
vi.mock('@/lib/cached.server', () => ({
  cachedNullable: (_key: string, _ttl: number, load: () => Promise<unknown>) => load(),
  invalidateCached: vi.fn(),
}));
vi.mock('@/lib/redis.server', () => ({
  redisEnabled: () => false,
  redisGetJSON: vi.fn(),
  redisSetJSON: vi.fn(),
  redisIncrBy: vi.fn(),
  redisRateLimit: async () => null,
}));
vi.mock('@/lib/push/send.server', () => ({
  sendPushToUser,
  pushTitleFor: () => 'title',
  pushActionsFor: () => undefined,
}));
vi.mock('@/lib/notify/held.server', () => ({ holdNotification: vi.fn(async () => {}) }));
vi.mock('@/lib/moderation.server', () => ({ getBlockedAuthorIds: async () => [] }));

const { createNotification } = await import('@/lib/notifications.server');

beforeEach(() => {
  createRow.mockClear();
  sendPushToUser.mockClear();
});

const like = (userId: string, actorId: string, entityId: string) =>
  createNotification({ userId, actorId, type: 'LIKE', entityType: 'rmhark', entityId, dedupeUnread: true });

describe('re-push throttle for undoable notices', () => {
  it('a like, unlike, like cycle writes the row each time but pushes once', async () => {
    for (let i = 0; i < 5; i++) await like('target-1', 'actor-1', 'post-1');
    expect(createRow).toHaveBeenCalledTimes(5);
    expect(sendPushToUser).toHaveBeenCalledTimes(1);
  });

  it('a follow cycle pushes once', async () => {
    for (let i = 0; i < 3; i++) {
      await createNotification({
        userId: 'target-2',
        actorId: 'actor-2',
        type: 'FOLLOW',
        entityType: 'user',
        entityId: 'actor-2',
        dedupeUnread: true,
      });
    }
    expect(sendPushToUser).toHaveBeenCalledTimes(1);
  });

  it('another post, another actor or another recipient still pushes', async () => {
    await like('target-3', 'actor-3', 'post-a');
    await like('target-3', 'actor-3', 'post-b');
    await like('target-3', 'actor-4', 'post-a');
    await like('target-4', 'actor-3', 'post-a');
    expect(sendPushToUser).toHaveBeenCalledTimes(4);
  });

  it('leaves notices that are not undoable alone', async () => {
    for (let i = 0; i < 3; i++) {
      await createNotification({
        userId: 'target-5',
        actorId: 'actor-5',
        type: 'COMMENT',
        entityType: 'rmhark',
        entityId: 'post-c',
        dedupeUnread: true,
      });
    }
    expect(sendPushToUser).toHaveBeenCalledTimes(3);
  });
});
