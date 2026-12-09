/**
 * An account in its 30-day deletion grace period is "signed out and hidden
 * immediately" (lib/account/api/account.delete.server.ts). The developer API
 * already hid it, but the site kept serving its profile page and API, its Open
 * Graph and profile cards, people search and @-mention suggestions (the RSS feed is
 * pinned in lib/__tests__/feed-rss-visibility.test.ts). These pin the hiding on each.
 */
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { handlersOf } from '@/lib/__tests__/api-handlers-of';

const h = vi.hoisted(() => ({
  user: null as null | Record<string, unknown>,
  userFindManyWheres: [] as Record<string, unknown>[],
}));

vi.mock('@/lib/prisma.server', () => {
  const user = {
    findUnique: async () => h.user,
    findMany: async (a: { where: Record<string, unknown> }) => {
      h.userFindManyWheres.push(a.where);
      return [];
    },
  };
  const prisma = {
    user,
    rMHark: { count: async () => 0 },
    userMute: { findFirst: async () => null },
    userBlock: { findUnique: async () => null },
    follow: { findMany: async () => [], findFirst: async () => null },
    $queryRaw: async () => [{ id: 'u1', n: 0 }],
  };
  return { prisma, prismaRead: prisma };
});
vi.mock('@/lib/cached.server', async (orig) => ({
  ...(await orig<typeof import('@/lib/cached.server')>()),
  cachedMiss: async (_k: string, load: () => Promise<unknown>) => (await load()) ?? null,
}));
vi.mock('@/lib/shop/equipped.server', () => ({ getEquippedCosmetics: async () => ({}) }));
vi.mock('@/lib/memberships.server', () => ({
  getMembershipStatus: async () => ({ priceCoins: null, memberCount: 0, isMember: false }),
}));
vi.mock('@/lib/hot-counters.server', () => ({ filterOnlineUsers: async () => [] }));
vi.mock('@/lib/presence.server', () => ({ getActivity: async () => null }));
vi.mock('@/lib/social/follow-list-privacy.server', () => ({ canSeeFollowLists: async () => true }));
vi.mock('@/lib/og/profile-image.server', () => ({ renderProfileOgImage: async () => new Uint8Array([1]) }));
vi.mock('@/lib/og/profile-card.server', () => ({ renderProfileCard: async () => new Uint8Array([1]) }));
vi.mock('@/lib/rate-limit.server', () => ({ withRateLimitAsync: async () => null }));
vi.mock('@/lib/auth', () => ({ auth: { api: { getSession: async () => null } } }));

import { getProfile } from '@/lib/profile.server';
import { route as ogRoute } from '@/lib/og/api/og.profile.$id.server';
import { route as cardRoute } from '@/lib/profile/api/profile.$id.card.server';
import { searchMentionUsers } from '@/lib/feed/mention-search.server';
import { searchPeople } from '@/lib/search/people.server';

const account = (deletionScheduledAt: Date | null) => ({
  id: 'u1',
  name: 'Leaving',
  username: 'leaving',
  handle: 'leaving',
  handleChangedAt: null,
  image: null,
  isVerified: false,
  isAdmin: false,
  isBot: false,
  createdAt: new Date('2026-01-01T00:00:00Z'),
  lastSeenAt: null,
  deletionScheduledAt,
  birthday: null,
  profile: null,
  followerCount: 0,
  followingCount: 0,
  postCount: 0,
  profileLayout: null,
  profilePlus: null,
});

type Handler = (a: { request: Request; params: Record<string, string> }) => Promise<Response>;
const get = (route: unknown, url: string) =>
  handlersOf<Handler>(route).GET({
    request: new Request(url, { headers: { 'cf-connecting-ip': '1.1.1.1' } }),
    params: { id: 'leaving' },
  });

beforeEach(() => {
  h.user = null;
  h.userFindManyWheres = [];
});

describe('an account in its deletion grace period is hidden', () => {
  it('getProfile answers not found to a signed-out viewer and a stranger, but not to an admin', async () => {
    h.user = account(new Date('2027-01-08T00:00:00Z'));
    expect(await getProfile('leaving', { id: null, isAdmin: false })).toBeNull();
    expect(await getProfile('leaving', { id: 'stranger', isAdmin: false })).toBeNull();
    expect((await getProfile('leaving', { id: 'admin', isAdmin: true }))?.id).toBe('u1');
  });

  it('getProfile still serves an account with no deletion scheduled', async () => {
    h.user = account(null);
    expect((await getProfile('leaving', { id: null, isAdmin: false }))?.id).toBe('u1');
  });

  it('the Open Graph profile card and the profile card 404', async () => {
    h.user = account(new Date('2027-01-08T00:00:00Z'));
    expect((await get(ogRoute, 'https://x.test/api/og/profile/leaving')).status).toBe(404);
    expect((await get(cardRoute, 'https://x.test/api/profile/leaving/card')).status).toBe(404);
    h.user = account(null);
    expect((await get(ogRoute, 'https://x.test/api/og/profile/leaving')).status).toBe(200);
  });

  it('mention suggestions leave it out on every path', async () => {
    await searchMentionUsers('leav', 'viewer');
    await searchMentionUsers('', undefined);
    expect(h.userFindManyWheres.length).toBeGreaterThanOrEqual(2);
    for (const where of h.userFindManyWheres) expect(where).toMatchObject({ deletionScheduledAt: null });
  });

  it('people search does not hydrate it', async () => {
    await searchPeople('leaving', { floor: 0 });
    expect(h.userFindManyWheres.at(-1)).toMatchObject({ deletionScheduledAt: null });
  });
});
