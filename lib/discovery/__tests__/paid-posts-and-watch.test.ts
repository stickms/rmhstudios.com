/**
 * Discovery surfaces that quote post text: a priced post's text is what its buyers pay
 * for, so the public trending / today / surprise reads never pick one, and a community
 * watch notice carries no text of one. A community watch is checked only when it is
 * created, so who hears about a new post is decided at send time: nobody under an active
 * ban, and in a private community only its current members.
 */
import { describe, it, expect, vi, beforeEach } from 'vitest';

const h = vi.hoisted(() => ({
  rmharkFindMany: vi.fn(),
  rmharkFindFirst: vi.fn(),
  watchFindMany: vi.fn(),
  memberFindMany: vi.fn(),
  banFindMany: vi.fn(),
  communityFindUnique: vi.fn(),
  notify: vi.fn(),
}));

vi.mock('@/lib/prisma.server', () => {
  const none = async () => null;
  const empty = async () => [];
  return {
    prisma: {
      rMHark: { findMany: h.rmharkFindMany, findFirst: h.rmharkFindFirst },
      hashtag: { findUnique: async () => ({ id: 'h1', createdAt: new Date('2026-11-01T00:00:00Z') }), findMany: empty },
      postHashtag: { count: async () => 1, findMany: async () => [{ rmheetId: 'p1' }] },
      userBuild: { findMany: empty, findFirst: none },
      libraryDocument: { findMany: empty, findFirst: none },
      newsArticle: { findMany: empty },
      watch: { findMany: h.watchFindMany },
      communityMember: { findFirst: none, findMany: h.memberFindMany },
      communityBan: { findMany: h.banFindMany },
      community: { findUnique: h.communityFindUnique },
      userBlock: { findMany: empty },
      userMute: { findMany: empty },
    },
  };
});
vi.mock('@/lib/cached.server', () => ({ cached: (_k: string, _t: number, load: () => unknown) => load() }));
vi.mock('@/lib/moderation.server', () => ({ getHiddenAuthorIds: async () => [] }));
vi.mock('@/lib/catalog', () => ({ games: [], apps: [] }));
vi.mock('@/lib/notifications.server', () => ({ createNotification: h.notify }));
vi.mock('@/lib/listings/listings.server', () => ({ lowestCosmeticPrice: async () => null }));
vi.mock('@/lib/shop/catalog', () => ({ getShopItem: () => undefined }));

import { whyTrending } from '@/lib/discovery/trending.server';
import { buildDigest } from '@/lib/discovery/today.server';
import { surpriseMe } from '@/lib/discovery/surprise.server';
import { watchCommunityPost } from '@/lib/discovery/watch.server';

const FREE_ONLY = { OR: [{ unlockPrice: null }, { unlockPrice: 0 }] };
const SECRET = 'the paid walkthrough text';

const byIds =
  (ids: string[]) =>
  async ({ where }: { where: { userId: { in: string[] } } }) =>
    ids.filter((id) => where.userId.in.includes(id)).map((userId) => ({ userId }));

beforeEach(() => {
  h.rmharkFindMany.mockReset().mockResolvedValue([]);
  h.rmharkFindFirst.mockReset().mockResolvedValue({ createdAt: new Date('2026-11-01T00:00:00Z') });
  h.watchFindMany.mockReset().mockResolvedValue([]);
  h.memberFindMany.mockReset().mockImplementation(byIds([]));
  h.banFindMany.mockReset().mockImplementation(byIds([]));
  h.communityFindUnique.mockReset().mockResolvedValue({ isPrivate: false });
  h.notify.mockReset();
});

describe('public discovery reads leave priced posts out', () => {
  it('trending starters', async () => {
    await whyTrending('slice');
    expect(h.rmharkFindMany.mock.calls[0][0].where).toMatchObject(FREE_ONLY);
  });

  it("today's top posts", async () => {
    await buildDigest(new Date('2026-12-01T00:00:00Z'));
    expect(h.rmharkFindMany.mock.calls[0][0].where).toMatchObject(FREE_ONLY);
  });

  it('surprise me', async () => {
    await surpriseMe(null);
    expect(h.rmharkFindMany).toHaveBeenCalled();
    for (const [args] of h.rmharkFindMany.mock.calls) expect(args.where).toMatchObject(FREE_ONLY);
  });
});

describe('watchCommunityPost', () => {
  const post = { id: 'p1', userId: 'author', communityId: 'c1', content: SECRET, handle: 'author' };
  const watching = (ids: string[]) =>
    h.watchFindMany.mockResolvedValue(ids.map((userId) => ({ userId, level: 'all' })));
  const notified = () => h.notify.mock.calls.map(([n]) => n.userId);

  it('in a private community, tells only current members who are not banned', async () => {
    h.communityFindUnique.mockResolvedValue({ isPrivate: true });
    watching(['member', 'left', 'banned']);
    h.memberFindMany.mockImplementation(byIds(['member']));
    h.banFindMany.mockImplementation(byIds(['banned']));
    await watchCommunityPost(post);
    expect(notified()).toEqual(['member']);
    const banWhere = h.banFindMany.mock.calls[0][0].where;
    expect(banWhere).toMatchObject({ communityId: 'c1', kind: 'ban', liftedAt: null });
  });

  it('in a public community, still drops a banned watcher', async () => {
    watching(['outsider', 'banned']);
    h.banFindMany.mockImplementation(byIds(['banned']));
    await watchCommunityPost(post);
    expect(notified()).toEqual(['outsider']);
  });

  it('tells nobody when the community is gone', async () => {
    h.communityFindUnique.mockResolvedValue(null);
    watching(['member']);
    h.memberFindMany.mockImplementation(byIds(['member']));
    await watchCommunityPost(post);
    expect(h.notify).not.toHaveBeenCalled();
  });

  it('carries no text of a priced post', async () => {
    watching(['member']);
    await watchCommunityPost({ ...post, unlockPrice: 50 });
    expect(h.notify).toHaveBeenCalledTimes(1);
    expect(h.notify.mock.calls[0][0].preview).toBe('New post');
    expect(JSON.stringify(h.notify.mock.calls)).not.toContain(SECRET);
  });

  it('quotes a free post as before', async () => {
    watching(['member']);
    await watchCommunityPost(post);
    expect(h.notify.mock.calls[0][0].preview).toBe(SECRET);
  });
});
