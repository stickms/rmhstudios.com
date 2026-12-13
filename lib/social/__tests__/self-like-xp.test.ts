/**
 * Liking your own post pays no XP and progresses no quest (`applyPostLike` in lib/social/engagement.server.ts).
 *
 * A self-like notifies nobody, so nothing else limits it: toggling likes on one's own posts was XP toward battle-pass
 * coin tiers that no other member had to take part in. Liking someone else's post still pays, once per post.
 */
import { beforeEach, describe, expect, it, vi } from 'vitest';

const h = vi.hoisted(() => ({
  enqueue: vi.fn(async (_job: unknown) => undefined),
  postAuthor: 'author',
}));

vi.mock('@/lib/social/engagement-effects.server', () => ({ enqueueProgression: h.enqueue }));
vi.mock('@/lib/notifications.server', () => ({
  createNotification: async () => undefined,
  removeNotification: async () => undefined,
}));
vi.mock('@/lib/feed-sse', () => ({ feedEventBus: { publishPostEngagement: () => undefined } }));
vi.mock('@/lib/feed/audience.server', () => ({ canReadThread: async () => true }));
vi.mock('@/lib/feed/conversation-controls.server', () => ({ postConversationKey: () => 'k' }));
vi.mock('@/lib/feed/notify-mentions.server', () => ({ notifyMentions: async () => undefined }));
vi.mock('@/lib/achievements/engine.server', () => ({ progressAchievement: async () => undefined }));
vi.mock('@/lib/media/attach.server', () => ({ resolveMediaForPost: async () => [] }));
vi.mock('@/lib/social/follow-graph.server', () => ({ invalidateFollowingIds: () => undefined }));
vi.mock('@/lib/social/follow-events.server', () => ({
  invalidateAudience: () => undefined,
  recordFollowEvent: () => Promise.resolve(),
}));
vi.mock('@/lib/prisma.server', () => ({
  prisma: {
    rMHark: {
      findUnique: async () => ({
        userId: h.postAuthor,
        threadRootId: null,
        content: 'hi',
        contentWarning: null,
        likeCount: 0,
        audience: 'PUBLIC',
        communityId: null,
        deletedAt: null,
        user: { handle: h.postAuthor, profile: null },
      }),
      update: () => Promise.resolve({ likeCount: 1 }),
    },
    rMHarkLike: { findUnique: async () => null, create: () => Promise.resolve({}) },
    $transaction: async (ops: Promise<unknown>[]) => Promise.all(ops),
  },
}));

const { setPostLike } = await import('@/lib/social/engagement.server');

beforeEach(() => {
  h.enqueue.mockClear();
});

describe('like XP', () => {
  it('a like of your own post enqueues no XP and no quest', async () => {
    h.postAuthor = 'me';
    await setPostLike('me', 'p1', true);
    expect(h.enqueue).toHaveBeenCalledTimes(1);
    const job = h.enqueue.mock.calls[0]![0] as Record<string, unknown>;
    expect(job.xp).toBeUndefined();
    expect(job.questKey).toBeUndefined();
  });

  it("a like of someone else's post pays once per post", async () => {
    h.postAuthor = 'author';
    await setPostLike('me', 'p2', true);
    expect(h.enqueue.mock.calls[0]![0]).toMatchObject({
      xp: 5,
      xpOnce: { kind: 'like', targetId: 'p2' },
      questKey: 'like_given',
    });
  });
});
