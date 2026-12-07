import { Prisma } from '@prisma/client';
import { prisma } from '@/lib/prisma.server';
import { discoverableCommunityWhere, discoverablePostWhere } from '@/lib/communities/discovery';
import { rmharkIncludeLite, mapRmharksWithBoundedReactions } from '@/lib/feed/map-feed-item.server';
import { userDisplaySelect, resolveUser } from '@/lib/user-display';
import { getHiddenAuthorIds } from '@/lib/moderation.server';
import { audienceWhereExact, communityVisibleWhere } from '@/lib/feed/audience.server';
import { getMutedWords, applyMutedWords } from '@/lib/feed/timeline';
import { cached } from '@/lib/cached.server';
import { DELETED_ACCOUNT_BAN_REASON } from '@/lib/account-lifecycle';
import { DELETED_USER_ID } from '@/lib/account/deleted-user';
import { QOTD_USER_ID } from '@/lib/posts-plus/qotd-thread';
import { NEWS_USER_ID } from '@/lib/news-wire/discussion';
import type { FeedItem } from '@/lib/feed-types';

export interface ExploreResult {
  trendingTags: { tag: string; count: number }[];
  hotPosts: FeedItem[];
  suggestedUsers: Array<
    ReturnType<typeof resolveUser> & {
      followerCount: number;
      /** Accounts the viewer follows that follow this one. Absent when signed out or when there are none. */
      mutuals?: SuggestedMutuals;
    }
  >;
  communities: Array<{
    id: string;
    slug: string;
    name: string;
    description: string | null;
    icon: string | null;
    color: string | null;
    memberCount: number;
  }>;
  /**
   * Books to open, for Explore's Library tab. Curated entries first, then the
   * newest community uploads — the same "Curated above Community" order `/library`
   * itself shelves them in, so the discovery panel is a preview of that page
   * rather than a differently-sorted second opinion.
   */
  libraryDocs: Array<{
    id: string;
    slug: string;
    title: string;
    description: string;
  }>;
}

/** Why an account is suggested: who, among the accounts the viewer follows, already follows it. */
export interface SuggestedMutuals {
  /** Display names of at most {@link MUTUAL_NAMES} of them, the most followed first. */
  names: string[];
  /** How many there are in all, the named ones included. */
  count: number;
}

/** Names shown in a "Followed by" line before it falls back to a count. */
const MUTUAL_NAMES = 2;

/**
 * For each suggested account, the accounts the viewer follows that follow it: a total and at most two names.
 *
 * ONE query for the whole page of suggestions (never one per row). It walks the viewer's own follows and probes the
 * unique `(followerId, followingId)` index once per suggestion, so its cost is the viewer's follow count times the
 * page size (eight), whatever the suggested accounts' own follower counts are. The window functions do the counting
 * and the cap in the database, so a suggestion with thousands of mutual followers still returns two rows.
 *
 * A line names a member only when the viewer could browse that member's following list (follow-list-privacy, #18):
 * the line says who they follow. The viewer already follows every named member, so `mutuals` needs only the follow
 * back. The total counts only those members, so a hidden one is not revealed by the count either.
 */
async function loadSuggestedMutuals(
  viewerId: string,
  suggestedIds: string[],
  hidden: string[],
): Promise<Map<string, SuggestedMutuals>> {
  const out = new Map<string, SuggestedMutuals>();
  if (!suggestedIds.length) return out;
  const rows = await prisma.$queryRaw<
    { followingId: string; total: number; name: string | null; handle: string | null }[]
  >(Prisma.sql`
    SELECT m."followingId", m.total, m.name, m.handle FROM (
      SELECT f."followingId",
             COALESCE(p."displayName", u.name) AS name,
             u.handle,
             COUNT(*) OVER (PARTITION BY f."followingId")::int AS total,
             ROW_NUMBER() OVER (PARTITION BY f."followingId" ORDER BY u."followerCount" DESC, u.id) AS rn
      FROM follow mine
      JOIN follow f ON f."followerId" = mine."followingId" AND f."followingId" = ANY(${suggestedIds}::text[])
      JOIN "user" u ON u.id = f."followerId"
      LEFT JOIN user_profile p ON p."userId" = u.id
      WHERE mine."followerId" = ${viewerId} AND NOT (f."followerId" = ANY(${hidden}::text[]))
        AND (
          COALESCE(p."followListVisibility", 'everyone') = 'everyone'
          OR (
            p."followListVisibility" = 'mutuals'
            AND EXISTS (SELECT 1 FROM follow back WHERE back."followerId" = u.id AND back."followingId" = ${viewerId})
          )
        )
    ) m
    WHERE m.rn <= ${MUTUAL_NAMES}
    ORDER BY m."followingId", m.rn`);
  for (const row of rows ?? []) {
    const entry = out.get(row.followingId) ?? { names: [], count: Number(row.total) };
    const name = row.name || (row.handle ? `@${row.handle}` : null);
    if (name) entry.names.push(name);
    out.set(row.followingId, entry);
  }
  return out;
}

/** The viewer-independent, shareable slice of the explore payload. */
type ExploreBase = {
  trendingTags: ExploreResult['trendingTags'];
  communities: ExploreResult['communities'];
  libraryDocs: ExploreResult['libraryDocs'];
  /** A pool of top candidates; per-viewer excludes are applied after. */
  userPool: ExploreResult['suggestedUsers'];
};

/** How many hot posts to show, and how big the suggested-user candidate pool is. */
const HOT_POSTS_TAKE = 15;
const SUGGESTED_TAKE = 8;
const USER_POOL_TAKE = 50;
/** The site's own accounts: they post, but nobody follows them as people. */
const SYSTEM_ACCOUNT_IDS = [DELETED_USER_ID, QOTD_USER_ID, NEWS_USER_ID];
/** Books shown on the Library tab before it hands off to `/library`. */
const LIBRARY_TAKE = 8;

/**
 * The parts of explore that don't depend on the viewer: trending tags (from the
 * denormalized `hashtag` table), public communities, library books, and a pool
 * of popular users to suggest. Shared across all viewers and cached ~120s so it
 * isn't recomputed per request. Per-viewer work (hot posts,
 * exclude-self/followed) is applied by the caller on top of this.
 */
async function loadExploreBase(): Promise<ExploreBase> {
  const [trending, communities, libraryDocs, userPool] = await Promise.all([
    // Trending: indexed order by the denormalized post count — no content scan.
    prisma.hashtag.findMany({
      orderBy: { postCount: 'desc' },
      take: 12,
      select: { tag: true, postCount: true },
    }),
    // Communities to discover: most members first, public only.
    prisma.community.findMany({
      where: discoverableCommunityWhere({ isPrivate: false }),
      orderBy: { memberCount: 'desc' },
      take: 6,
      select: {
        id: true,
        slug: true,
        name: true,
        description: true,
        icon: true,
        color: true,
        memberCount: true,
      },
    }),
    // Books to open. Hidden rows are excluded exactly as the library search
    // corpus excludes them (`lib/search/docs.server.ts`), so a book that cannot
    // be found also cannot be recommended.
    prisma.libraryDocument.findMany({
      where: { hidden: false },
      orderBy: [{ official: 'desc' }, { createdAt: 'desc' }],
      take: LIBRARY_TAKE,
      select: { id: true, slug: true, title: true, description: true },
    }),
    // Popular real users; the per-viewer exclude (self/followed/hidden) is a
    // small filter applied after, so we cache a slightly larger pool than we
    // ultimately show. "Real" leaves out the site's own accounts (the deleted-user
    // owner, Question of the Day, RMH News) and every deleted account's tombstone.
    prisma.user.findMany({
      where: {
        isBot: false,
        id: { notIn: SYSTEM_ACCOUNT_IDS },
        OR: [{ banReason: null }, { banReason: { not: DELETED_ACCOUNT_BAN_REASON } }],
      },
      select: { ...userDisplaySelect, followerCount: true },
      orderBy: { followerCount: 'desc' },
      take: USER_POOL_TAKE,
    }),
  ]);

  return {
    trendingTags: trending.map((t) => ({ tag: t.tag, count: t.postCount })),
    communities,
    libraryDocs,
    userPool: userPool.map((u) => ({ ...resolveUser(u), followerCount: u.followerCount })),
  };
}

/**
 * Explore payload: trending tags, hot posts, people to follow, and communities
 * to discover — scoped to `viewerId` (excludes self/followed/hidden).
 *
 * Shared by the `/api/explore` GET handler and the `/explore` route loader so
 * the page is server-rendered / prefetched instead of fetched client-side on
 * mount. FeedItem dates are already serialized to ISO strings by
 * `mapRmharkToFeedItem`.
 */
/**
 * Size of the viewer-independent hot-post candidate pool (perf audit §2.4).
 * We rank the top public posts of the last 7 days ONCE (cached, shared) into a
 * candidate id list, then each viewer hydrates just those ids. That moves the
 * expensive 7-day scan-and-sort-by-likeCount off the per-request path — it ran
 * per viewer per explore view before, sorting 10^5–10^6 rows each time.
 */
const HOT_CANDIDATE_POOL = 100;

/**
 * Viewer-independent hot-post candidates: ids of the most-liked PUBLIC posts in
 * the last 7 days. PUBLIC-only by design — explore is a discovery surface, and
 * scoping candidates to public content is what lets the pool be shared across
 * all viewers (each viewer's audience/hidden/mute filters still apply on top
 * during hydration below).
 */
async function loadHotPostCandidateIds(): Promise<{ ids: string[]; fallback: boolean }> {
  const since = new Date(Date.now() - 7 * 24 * 60 * 60 * 1000);
  const rows = await prisma.rMHark.findMany({
    where: {
      deletedAt: null,
      createdAt: { gte: since },
      audience: 'PUBLIC',
      likeCount: { gt: 0 },
      ...discoverablePostWhere(),
    },
    orderBy: [{ likeCount: 'desc' }, { createdAt: 'desc' }],
    take: HOT_CANDIDATE_POOL,
    select: { id: true },
  });
  if (rows.length) return { ids: rows.map((r) => r.id), fallback: false };

  // Nothing liked in the window. "Most-liked" is the right ranking for a busy
  // week and the wrong one for a quiet site: with `likeCount > 0` as a hard
  // gate, a site whose posts simply have not been liked yet has no hot posts —
  // ever — and Explore's Posts tab renders literally nothing, because every
  // section on it is guarded by a `length > 0`. Recency is the honest fallback:
  // it keeps the tab populated while engagement is thin, and stops applying the
  // moment a single post is liked.
  const recent = await prisma.rMHark.findMany({
    where: { deletedAt: null, audience: 'PUBLIC', ...discoverablePostWhere() },
    orderBy: { createdAt: 'desc' },
    take: HOT_CANDIDATE_POOL,
    select: { id: true },
  });
  return { ids: recent.map((r) => r.id), fallback: true };
}

export async function listExplore(viewerId: string | null): Promise<ExploreResult> {
  // Viewer-independent slices — cached and shared across all viewers.
  const [base, hotCandidates] = await Promise.all([
    cached('explore:list', 120_000, loadExploreBase),
    cached('explore:hot-candidates', 60_000, loadHotPostCandidateIds),
  ]);
  const hotCandidateIds = hotCandidates.ids;

  // Per-viewer inputs for hot posts (audience/mute) and the suggested-user
  // exclude set. These are cheap indexed reads.
  const [hidden, muted] = await Promise.all([
    getHiddenAuthorIds(viewerId),
    viewerId ? getMutedWords(viewerId) : Promise.resolve([] as string[]),
  ]);

  const notHidden = hidden.length ? { userId: { notIn: hidden } } : {};
  // Exact audience rule (no capped follow list): see audienceWhereExact.
  const aud = { ...audienceWhereExact(viewerId), ...communityVisibleWhere(viewerId) };

  // Hydrate the shared candidate pool with this viewer's state (likes/reposts/
  // bookmarks via the include) and apply the viewer's hidden-author filter. The
  // candidates are already PUBLIC, so `aud` is a no-op guard here — kept for
  // defense in depth. This is a bounded primary-key `IN` lookup, not a 7-day
  // scan. Order isn't guaranteed by an `IN` query, so re-sort by likeCount.
  const hotRows = hotCandidateIds.length
    ? await prisma.rMHark.findMany({
        where: { id: { in: hotCandidateIds }, deletedAt: null, ...notHidden, ...aud, ...discoverablePostWhere() },
        include: rmharkIncludeLite(viewerId),
      })
    : [];
  hotRows.sort(
    (a, b) =>
      (b.likeCount ?? 0) - (a.likeCount ?? 0) || b.createdAt.getTime() - a.createdAt.getTime(),
  );

  // Apply the viewer's muted words to hot posts too (the timeline already does;
  // explore would otherwise be a mute-filter bypass), then take the display slice.
  // Reactions load as bounded aggregates for the whole slice (perf audit §2.3).
  // The like re-check guards the CACHED pool: a post can lose its last like in
  // the two minutes a pool is held, and it should drop out rather than sit on a
  // "hot" shelf with zero likes. It must not run against the recency fallback,
  // which is by definition made of unliked posts — that would filter the
  // fallback back down to the empty list it exists to replace.
  const displayRows = (
    hotCandidates.fallback ? hotRows : hotRows.filter((r) => (r.likeCount ?? 0) > 0)
  ).slice(0, HOT_POSTS_TAKE);
  const hotPosts = applyMutedWords(
    await mapRmharksWithBoundedReactions(displayRows, viewerId),
    muted,
  );

  // People to follow: the cached pool minus self/followed/hidden. "Followed" is
  // looked up exactly for the pool's ids (a bounded probe on the unique index),
  // not read from the capped follow list, which forgets a heavy follower's oldest
  // follows and then suggests accounts they already follow.
  const followedInPool = viewerId
    ? await prisma.follow.findMany({
        where: { followerId: viewerId, followingId: { in: base.userPool.map((u) => u.id) } },
        select: { followingId: true },
        take: base.userPool.length,
      })
    : [];
  const excludeIds = new Set<string>([
    ...(viewerId ? [viewerId] : []),
    ...followedInPool.map((f) => f.followingId),
    ...hidden,
  ]);
  const suggestions = base.userPool.filter((u) => !excludeIds.has(u.id)).slice(0, SUGGESTED_TAKE);
  // "Followed by …": one grouped query for the page. A failure costs the reason line, never the suggestions.
  const mutuals = viewerId
    ? await loadSuggestedMutuals(
        viewerId,
        suggestions.map((u) => u.id),
        hidden,
      ).catch(() => new Map<string, SuggestedMutuals>())
    : new Map<string, SuggestedMutuals>();
  const suggestedUsers = suggestions.map((u) => {
    const m = mutuals.get(u.id);
    return m && m.names.length ? { ...u, mutuals: m } : u;
  });

  return {
    trendingTags: base.trendingTags,
    hotPosts,
    suggestedUsers,
    communities: base.communities,
    libraryDocs: base.libraryDocs,
  };
}
