/**
 * Discovery surfaces must not hand out what a reader has not paid for, or what a
 * former member may no longer read.
 *
 *  - The anonymous readers (why-trending snippets, the Today digest, Surprise me)
 *    picked posts with only PUBLIC / live / no-community, so a paid post's opening
 *    was served to anyone. They now share `PUBLIC_POST_WHERE` (no paid unlock).
 *  - The post-created job matched paid posts against keyword alerts and put their
 *    opening in community-watch notifications. A paid post is never matched now, and
 *    a watcher hears only that it was posted.
 *  - A watch on a private community was checked against membership only when it was
 *    set, so a kicked, banned or departed member kept receiving previews of
 *    members-only posts. Recipients are re-checked at send time, and the removal
 *    paths drop the watch.
 */
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { beforeEach, describe, expect, it, vi } from 'vitest';

const h = vi.hoisted(() => ({
  post: null as null | Record<string, unknown>,
  rmharkWheres: [] as Record<string, unknown>[],
  feedFindMany: vi.fn(),
  watchers: [] as { userId: string; level: string }[],
  community: { isPrivate: true } as null | { isPrivate: boolean },
  members: [] as string[],
  banned: [] as string[],
  banWheres: [] as Record<string, unknown>[],
  notify: vi.fn(),
  handlers: new Map<string, (jobs: { data: { postId: string } }[]) => Promise<void>>(),
}));

vi.mock('@/lib/prisma.server', () => ({
  prisma: {
    rMHark: {
      findUnique: async () => h.post,
      findMany: async (a: { where: Record<string, unknown> }) => {
        h.rmharkWheres.push(a.where);
        return [];
      },
    },
    hashtag: {
      findUnique: async () => ({ id: 'h1', createdAt: new Date('2026-12-01T00:00:00Z') }),
      findMany: async () => [],
    },
    postHashtag: {
      count: async () => 0,
      findMany: async () => [{ rmheetId: 'p1' }],
    },
    userBuild: { findMany: async () => [] },
    libraryDocument: { findMany: async () => [] },
    newsArticle: { findMany: async () => [] },
    customFeed: { findMany: h.feedFindMany },
    keywordAlertHit: {
      createManyAndReturn: async (a: { data: { userId: string }[] }) => a.data.map((d) => ({ userId: d.userId })),
    },
    watch: {
      findMany: async () => h.watchers,
    },
    userBlock: { findMany: async () => [] },
    userMute: { findMany: async () => [] },
    community: { findUnique: async () => h.community },
    communityMember: {
      findFirst: async () => null,
      findMany: async (a: { where: { userId: { in: string[] } } }) =>
        a.where.userId.in.filter((id) => h.members.includes(id)).map((userId) => ({ userId })),
    },
    communityBan: {
      findMany: async (a: { where: Record<string, unknown> & { userId: { in: string[] } } }) => {
        h.banWheres.push(a.where);
        return a.where.userId.in.filter((id) => h.banned.includes(id)).map((userId) => ({ userId }));
      },
    },
  },
}));
vi.mock('@/lib/notifications.server', () => ({ createNotification: h.notify }));
vi.mock('@/lib/moderation.server', () => ({ getHiddenAuthorIds: async () => [] }));
vi.mock('@/lib/feed/timeline', () => ({ getMutedWords: async () => [] }));
vi.mock('@/lib/listings/listings.server', () => ({ lowestCosmeticPrice: async () => null }));
vi.mock('@/lib/jobs/boss.server', () => ({ getBoss: async () => null }));
vi.mock('@/lib/discovery/memories.server', () => ({ runMemories: async () => undefined }));

import { PUBLIC_POST_WHERE } from '@/lib/feed/rss.server';
import { whyTrending } from '@/lib/discovery/trending.server';
import { buildDigest } from '@/lib/discovery/today.server';
import { fanOutKeywordAlerts } from '@/lib/discovery/alerts.server';
import { watchCommunityPost } from '@/lib/discovery/watch.server';
import { POST_CREATED_QUEUE, registerDiscoveryJobs } from '@/lib/discovery/jobs.server';

const expectStrangerReadable = (where: Record<string, unknown> | undefined, surface: string) => {
  expect(where, `${surface} never queried posts`).toBeDefined();
  for (const [key, value] of Object.entries(PUBLIC_POST_WHERE)) {
    expect(where![key], `${surface} dropped the '${key}' guard`).toEqual(value);
  }
};

const fakeBoss = {
  createQueue: async () => undefined,
  schedule: async () => undefined,
  work: async (queue: string, fn: (jobs: { data: { postId: string } }[]) => Promise<void>) => {
    h.handlers.set(queue, fn);
  },
};

const post = (over: Record<string, unknown> = {}) => ({
  id: 'p1',
  userId: 'author',
  content: 'the secret opening of a paid post',
  contentWarning: null,
  audience: 'PUBLIC',
  deletedAt: null,
  communityId: 'c1',
  unlockPrice: 300,
  community: { isPrivate: false },
  user: { handle: 'author' },
  ...over,
});

beforeEach(() => {
  h.rmharkWheres = [];
  h.banWheres = [];
  h.feedFindMany.mockReset();
  h.feedFindMany.mockResolvedValue([{ ownerId: 'reader', query: 'secret' }]);
  h.notify.mockReset();
  h.watchers = [];
  h.community = { isPrivate: true };
  h.members = [];
  h.banned = [];
  h.post = null;
});

describe('anonymous discovery readers leave paid posts out', () => {
  it('why-trending picks its starters with the shared predicate', async () => {
    await whyTrending('paidtag');
    expectStrangerReadable(h.rmharkWheres.at(-1), 'why-trending');
  });

  it('the Today digest picks its top posts with the shared predicate', async () => {
    await buildDigest(new Date('2026-12-09T00:00:00Z'));
    expectStrangerReadable(h.rmharkWheres.at(-1), 'today digest');
  });

  it('Surprise me spreads the shared predicate into its post pick', () => {
    const src = readFileSync(join(process.cwd(), 'lib/discovery/surprise.server.ts'), 'utf8');
    expect(src).toMatch(/const where = \{\s*(\/\/[^\n]*\n\s*)*\.\.\.PUBLIC_POST_WHERE/);
  });
});

describe('keyword alerts never see a paid post', () => {
  it('fanOutKeywordAlerts refuses a priced post before matching', async () => {
    const n = await fanOutKeywordAlerts({
      id: 'p1',
      userId: 'author',
      content: 'the secret opening',
      handle: 'author',
      unlockPrice: 300,
    });
    expect(n).toBe(0);
    expect(h.feedFindMany).not.toHaveBeenCalled();
    expect(h.notify).not.toHaveBeenCalled();
  });

  it('still matches a free post', async () => {
    const n = await fanOutKeywordAlerts({ id: 'p2', userId: 'author', content: 'a secret', handle: 'author' });
    expect(n).toBe(1);
  });

  it('the post-created job skips the alert fan-out for a paid post and keeps its text out of watch previews', async () => {
    await registerDiscoveryJobs(fakeBoss as never);
    const run = h.handlers.get(POST_CREATED_QUEUE)!;
    h.post = post();
    h.community = { isPrivate: false };
    h.watchers = [{ userId: 'watcher', level: 'all' }];
    await run([{ data: { postId: 'p1' } }]);
    expect(h.feedFindMany).not.toHaveBeenCalled();
    expect(h.notify).toHaveBeenCalledTimes(1);
    const sent = h.notify.mock.calls[0][0] as { userId: string; preview: unknown };
    expect(sent.userId).toBe('watcher');
    expect(JSON.stringify(sent.preview)).not.toContain('secret');
  });
});

describe('community watches follow membership and bans at send time', () => {
  const send = (over: Record<string, unknown> = {}) =>
    watchCommunityPost({
      id: 'p9',
      userId: 'author',
      communityId: 'c1',
      content: 'members-only news',
      handle: 'author',
      ...over,
    });

  it('a private community notifies current members only', async () => {
    h.watchers = [
      { userId: 'member', level: 'all' },
      { userId: 'kicked', level: 'all' },
    ];
    h.members = ['member'];
    await send();
    expect(h.notify.mock.calls.map((c) => (c[0] as { userId: string }).userId)).toEqual(['member']);
  });

  it('a member under an active ban is skipped in any community', async () => {
    h.community = { isPrivate: false };
    h.watchers = [
      { userId: 'outsider', level: 'all' },
      { userId: 'banned', level: 'all' },
    ];
    h.banned = ['banned'];
    await send();
    expect(h.notify.mock.calls.map((c) => (c[0] as { userId: string }).userId)).toEqual(['outsider']);
    expect(h.banWheres.at(-1)).toMatchObject({ communityId: 'c1', kind: 'ban', liftedAt: null });
  });

  it('a community that no longer exists notifies nobody', async () => {
    h.community = null;
    h.watchers = [{ userId: 'member', level: 'all' }];
    h.members = ['member'];
    await send();
    expect(h.notify).not.toHaveBeenCalled();
  });

  it('a paid post tells a member it was posted, not what it says', async () => {
    h.watchers = [{ userId: 'member', level: 'all' }];
    h.members = ['member'];
    await send({ unlockPrice: 50 });
    expect(h.notify).toHaveBeenCalledWith(expect.objectContaining({ userId: 'member', preview: 'New post' }));
  });
});
