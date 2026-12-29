/**
 * Unified feed timeline assembly (Phase 0 of docs/feed/plan.md).
 *
 * One function — `getTimeline()` — is the single read path for both feed
 * surfaces. Previously the "all"/global and "friends" branches in
 * lib/feed/api/rmharks.server.ts duplicated ~150 lines of mapping logic; folding
 * them here gives one place to add caching, ranking, and fan-out later.
 *
 * Twitter-shaped naming:
 *   - "following" = follow-graph home, strict reverse-chron.
 *   - "foryou"    = the global surface (chrono today; ranked via lib/feed/ranking).
 *
 * Counts come from the denormalized columns on RMHark (Phase 1), so the read
 * path no longer does `_count` aggregation per item.
 */

import { REMOVED_POST_TEXT } from '@/lib/moderation/removed-text';
import { Db } from '@/lib/db';
import { activeMutedWords, nextExpiry, parseExpiries } from '@/lib/feed/muted-expiry';
import { db } from '../db.server';
import type { FeedItem, FeedFilter, FeedPoll } from '../feed-types';
import type { ResolvedUser } from '../user-display';
import { getUserDisplayMap } from '../user-display.server';
import { getAllPosts } from '../blog';
import { decodeCursor, encodeCursor, keysetWhere } from './cursor';
import { rankCandidates, type RankContext } from './ranking';
import { buildInterestProfile } from './personalize.server';
import { getHiddenAuthorIds, getBlockedAuthorIds } from '../moderation.server';
import { getFollowingIds } from '../social/follow-graph.server';
import { audienceWhere, circleOwnerIds } from './audience.server';
import { mapQuotedOriginal } from './quoted-original';
import { redactCounts } from './quiet-counts';
import { getSignals } from './signals.server';
import { mutedTagWhere } from './signals';
import { applyLock, loadBookmarkedPostIds } from './map-feed-item.server';
import { deduplicateReposts } from './dedupe';
import type { ReactionSummary } from '../social/reactions';
import {
  cached,
  cachedSWR,
  invalidateCached,
  peekL1,
  putL1,
  VIEWER_FEED_PREFIX,
} from '../cached.server';
import { reconcileCachedPage } from './page-reconcile.server';
import { getRepostMutedIds } from './repost-mutes.server';
import { isExpired } from '../posts-plus/constants';
import { pollLifecycleView } from '@/lib/feed/poll-lifecycle';
import { quizRevealFor, viewerHasVoted } from '@/lib/feed/quiz-poll';
import { NEWS_POST_KIND } from '@/lib/news-wire/discussion';
import { QOTD_POST_KIND } from '@/lib/posts-plus/qotd-thread';

export { deduplicateReposts };

export type FeedSurface = 'following' | 'foryou';

export interface GetTimelineParams {
  /** Viewer id (for liked/reposted state and the follow graph); null = anon. */
  userId: string | null;
  /** Which surface to assemble. */
  surface: FeedSurface;
  /** Content-type tab (only meaningful on "foryou"). */
  filter: FeedFilter;
  /** Opaque keyset cursor token, or null for the first page. */
  cursor: string | null;
  /** Page size. */
  limit: number;
  /** Optional content search (RMHarks only). */
  search: string | null;
}

export interface TimelineResult {
  items: FeedItem[];
  nextCursor: string | null;
  hasMore: boolean;
  /** True when "following" has no candidates — lets the UI offer a cold-start. */
  empty?: boolean;
  /** The viewer's muted words (signed-in only), returned so the client can filter
   *  live SSE posts without a second round-trip to /api/preferences/muted-words. */
  mutedWords?: string[];
}

/**
 * The keyset cursor as a `where` fragment that cannot collide with the others.
 *
 * `keysetWhere` returns `{ OR: [...] }`, and so does `audienceWhere` for a
 * signed-in viewer. The queries below build their `where` by spreading both, so
 * on every cursored page the keyset's `OR` silently REPLACED the audience `OR`
 * and the audience filter vanished: page 2 and beyond of a signed-in For-You
 * feed returned other people's PRIVATE, FOLLOWERS and CIRCLE posts. Wrapping the
 * keyset in `AND` makes the two combine, whatever else the `where` carries.
 */
function keysetClause(cursor: ReturnType<typeof decodeCursor>): Record<string, unknown> {
  const k = keysetWhere(cursor);
  return Object.keys(k).length ? { AND: [k] } : {};
}

/* ------------------------------------------------------------------ */
/*  Content search (FTS id resolution)                                  */
/* ------------------------------------------------------------------ */

/** Cap on FTS-matched ids fed into the feed query's `id IN (...)` filter. */
const SEARCH_ID_CAP = 1000;

/**
 * Resolve the ids of posts whose content matches `search`, using the
 * `content_tsv` full-text index (rmheet_content_tsv_idx) instead of an
 * unindexed `content ILIKE '%…%'` full-table scan. Returns a bounded,
 * recency-ordered id set; the caller folds it into its database `where` as
 * `id: { in: [...] }`, so every audience / deleted / following / community
 * filter and the keyset cursor still apply on top — behaviour matches the old
 * `contains` filter, just index-backed. Mirrors lib/search/api/search.server.ts's
 * `searchPosts`; `content_tsv` is a raw-SQL migration column (not in
 * schema.db), hence `$queryRaw`. Fully parameterised — no interpolation.
 */
async function resolveSearchPostIds(search: string): Promise<string[]> {
  const rows = await db.$queryRaw<{ id: string }[]>(Db.sql`
    SELECT id
    FROM rmheet
    WHERE "deletedAt" IS NULL
      AND content_tsv @@ websearch_to_tsquery('simple', ${search})
    ORDER BY "createdAt" DESC, id DESC
    LIMIT ${SEARCH_ID_CAP}
  `);
  return rows.map((r) => r.id);
}

/**
 * Build the content-search fragment of a feed `where`. Empty when not
 * searching; otherwise an `id: { in: [...] }` filter over the FTS-matched ids
 * (works identically as a top-level RMHark filter and nested under a repost's
 * `rmhark`). An empty match set yields `{ in: [] }`, i.e. no rows.
 */
async function searchContentWhere(search: string | null): Promise<Record<string, unknown>> {
  if (!search) return {};
  const ids = await resolveSearchPostIds(search);
  return { id: { in: ids } };
}

/* ------------------------------------------------------------------ */
/*  Poll helpers                                                       */
/* ------------------------------------------------------------------ */

function pollInclude(userId: string | null) {
  return {
    include: {
      options: {
        orderBy: { position: 'asc' as const },
        // `voteCount` is the denormalized per-option tally column (maintained
        // atomically by the vote route), so the feed read no longer aggregates
        // `_count.votes` per option on every render. The scalar column is
        // returned by default; only the viewer's own vote still needs a bounded
        // relation include.
        ...(userId
          ? { include: { votes: { where: { userId }, select: { id: true, optionId: true } } } }
          : {}),
      },
    },
  };
}

function mapPoll(
  poll: any,
  /** s07-19: who is reading and who wrote the post; a quiz's answer is theirs only when earned. */
  reader: { viewerId: string | null; authorId: string },
): FeedPoll | undefined {
  if (!poll) return undefined;
  const totalVotes = poll.options.reduce(
    (sum: number, o: { voteCount?: number }) => sum + (o.voteCount ?? 0),
    0,
  );
  return {
    id: poll.id,
    question: poll.question,
    multiSelect: poll.multiSelect,
    ...pollLifecycleView(poll),
    ...quizRevealFor(
      poll,
      reader,
      viewerHasVoted(poll.options),
    ),
    totalVotes,
    options: poll.options.map((o: any) => ({
      id: o.id,
      text: o.text,
      voteCount: o.voteCount ?? 0,
    })),
    myVotes: poll.options.filter((o: any) => o.votes?.length > 0).map((o: any) => o.id),
  };
}

/* ------------------------------------------------------------------ */
/*  the database → FeedItem mapping (counts from denormalized columns)        */
/* ------------------------------------------------------------------ */

function rmharkInclude(userId: string | null) {
  return {
    // Author display (profile + equipped cosmetics) is NOT joined per row. It is
    // viewer-independent and changes rarely, so it's resolved after the query via
    // getUserDisplayMap (batched + cached cross-viewer, keyed by the scalar
    // `userId` column) — see lib/user-display.server.ts. This drops ~40 profile+
    // inventory relation fan-outs per 20-item page off the hottest query.
    //
    // Emoji reactions are NOT included here either. Fetching every reaction row per
    // post is unbounded — a single viral post can carry thousands, ballooning the
    // feed query. The feed only needs per-emoji counts + whether the viewer
    // reacted, loaded as bounded aggregates after the query (loadReactionSummaries).
    ...(userId
      ? {
          likes: { where: { userId }, select: { id: true } },
          reposts: { where: { userId }, select: { id: true } },
          unlocks: { where: { userId }, select: { id: true } },
        }
      : {}),
    poll: pollInclude(userId),
    // Quoted original: scalar fields only (incl. its `userId`); its author is
    // resolved through the same display map. Its community's privacy rides along
    // because the quote card's visibility rule (quoted-original.ts) needs it.
    original: { include: { community: { select: { isPrivate: true } } } },
  } as const;
}

/** Minimal author-bearing shapes the id collector reads (structurally satisfied
 *  by the richer database rows). Typed rather than `any` to avoid lint noise. */
type AuthoredRow = { userId: string; original?: { userId: string } | null };
type RepostRow = { userId: string; rmhark?: AuthoredRow | null };

/**
 * Collect every distinct author id referenced by a fetched page — post authors,
 * quoted-original authors, and reposters — so their display objects can be
 * batch-resolved once (via getUserDisplayMap) instead of joined per row.
 */
function collectAuthorIds(rmharks: AuthoredRow[], repostRecords: RepostRow[]): string[] {
  const ids: string[] = [];
  for (const r of rmharks) {
    ids.push(r.userId);
    if (r.original?.userId) ids.push(r.original.userId);
  }
  for (const rp of repostRecords) {
    ids.push(rp.userId);
    if (rp.rmhark?.userId) ids.push(rp.rmhark.userId);
    if (rp.rmhark?.original?.userId) ids.push(rp.rmhark.original.userId);
  }
  return ids;
}

/** Look up a resolved author from the display map, with a safe fallback for the
 *  (practically impossible) case of an author missing from the batch. */
function displayUser(map: Map<string, ResolvedUser>, userId: string): ResolvedUser {
  return (
    map.get(userId) ?? {
      id: userId,
      name: null,
      image: null,
      username: null,
      handle: null,
      isVerified: false,
      isAdmin: false,
    }
  );
}

/**
 * Load per-post reaction summaries (emoji → count + whether the viewer reacted)
 * with two BOUNDED queries instead of fetching every reaction row per post:
 *   - a `groupBy` over (post, emoji) → counts (bounded by distinct emojis, tiny)
 *   - the viewer's own reactions on these posts (bounded — a viewer reacts to few)
 * The full "who reacted" roster is never needed for the feed; it stays a separate
 * on-demand read. Keyed by post id so callers can attach to both posts and reposts.
 */
async function loadReactionSummaries(
  postIds: string[],
  userId: string | null,
): Promise<Map<string, ReactionSummary[]>> {
  const result = new Map<string, ReactionSummary[]>();
  const ids = [...new Set(postIds)];
  if (ids.length === 0) return result;

  const [grouped, mine] = await Promise.all([
    db.rMHarkReaction.groupBy({
      by: ['rmheetId', 'emoji'],
      where: { rmheetId: { in: ids } },
      _count: { _all: true },
    }),
    userId
      ? db.rMHarkReaction.findMany({
          where: { rmheetId: { in: ids }, userId },
          select: { rmheetId: true, emoji: true },
        })
      : Promise.resolve([] as { rmheetId: string; emoji: string }[]),
  ]);

  const mineSet = new Set(mine.map((m) => `${m.rmheetId}import { Db } from '@/lib/db';
${m.emoji}`));
  for (const g of grouped) {
    const list = result.get(g.rmheetId) ?? [];
    list.push({
      emoji: g.emoji,
      count: g._count._all,
      reactedByMe: mineSet.has(`${g.rmheetId}import { Db } from '@/lib/db';
${g.emoji}`),
    });
    result.set(g.rmheetId, list);
  }
  // Match the previous ordering: most-used emoji first.
  for (const list of result.values()) list.sort((a, b) => b.count - a.count);
  return result;
}

/** Fill in each rmhark item's `reactions` from a pre-loaded summary map (mutates). */
function attachReactions(items: FeedItem[], summaries: Map<string, ReactionSummary[]>): void {
  for (const item of items) {
    if (item.type !== 'rmhark') continue;
    // For a repost, the reactions belong to the underlying post (actualId).
    item.reactions = summaries.get(item.actualId ?? item.id) ?? [];
  }
}

/**
 * Fill in each rmhark item's `bookmarked` bit from a pre-loaded id set (mutates).
 * Bookmarks are `SavedItem` rows, which have no relation on the post to include.
 */
function attachBookmarks(items: FeedItem[], bookmarked: Set<string>): void {
  for (const item of items) {
    if (item.type !== 'rmhark') continue;
    item.bookmarked = bookmarked.has(item.actualId ?? item.id);
  }
}

function deletedMessageFor(record: { deletedByAdmin?: boolean }): string {
  return record.deletedByAdmin
    ? REMOVED_POST_TEXT
    : '[This RMHark was deleted by the user]';
}

/** Who the quote cards are drawn for: the viewer and their block set (both directions). */
interface QuoteViewer {
  viewerId: string | null;
  blocked: readonly string[];
}

function mapOriginal(
  o: any,
  displayMap: Map<string, ResolvedUser>,
  qv: QuoteViewer,
): FeedItem | undefined {
  // One rule for what a quote card may show - see quoted-original.ts.
  return o
    ? mapQuotedOriginal(o, displayUser(displayMap, o.userId), qv.viewerId, qv.blocked)
    : undefined;
}

function mapOwn(
  r: any,
  userId: string | null,
  displayMap: Map<string, ResolvedUser>,
  qv: QuoteViewer,
): FeedItem {
  const isDeleted = !!r.deletedAt;
  const item: FeedItem = {
    id: r.id,
    type: 'rmhark',
    createdAt: r.createdAt.toISOString(),
    content: isDeleted ? deletedMessageFor(r) : r.content,
    user: displayUser(displayMap, r.userId),
    likeCount: r.likeCount,
    commentCount: r.commentCount,
    repostCount: r.repostCount,
    viewCount: r.viewCount,
    liked: userId ? r.likes?.length > 0 : false,
    reposted: userId ? r.reposts?.length > 0 : false,
    bookmarked: false, // filled in by attachBookmarks after the query
    edited: !!r.editedAt,
    original: mapOriginal(r.original, displayMap, qv),
    poll: isDeleted ? undefined : mapPoll(r.poll, { viewerId: userId, authorId: r.userId }),
    gifUrl: isDeleted ? undefined : (r.gifUrl ?? undefined),
    gifAlt: isDeleted ? undefined : (r.gifAlt ?? undefined),
    imageUrls: isDeleted ? undefined : r.imageUrls,
    imageAlts: isDeleted ? undefined : r.imageAlts,
    isSensitive: isDeleted ? false : (r.isSensitive ?? false),
    contentWarning: isDeleted ? undefined : (r.contentWarning ?? undefined),
    replyControl: r.replyControl ?? 'EVERYONE',
    isTake: r.isTake || undefined,
    hasNote: r.hasNote || undefined,
    hasEmbed: r.hasEmbed || undefined,
    hasVibe: r.hasVibe || undefined,
    hasTrade: r.hasTrade || undefined,
    seriesId: r.seriesId ?? undefined,
    expiresAt: r.expiresAt?.toISOString(),
    reactions: [], // filled in by loadReactionSummaries after the query
    threadReplyCount: r.threadReplyCount ?? 0,
    deletedAt: r.deletedAt?.toISOString() || null,
    deletedByAdmin: r.deletedByAdmin,
  };
  return isDeleted ? item : applyLock(item, r, userId);
}

function mapRepost(
  rp: any,
  userId: string | null,
  displayMap: Map<string, ResolvedUser>,
  qv: QuoteViewer,
): FeedItem {
  const r = rp.rmhark;
  const isDeleted = !!r.deletedAt;
  const item: FeedItem = {
    id: `repost:${rp.id}`,
    type: 'rmhark',
    createdAt: rp.createdAt.toISOString(),
    actualId: r.id,
    content: isDeleted ? deletedMessageFor(r) : r.content,
    user: displayUser(displayMap, r.userId),
    likeCount: r.likeCount,
    commentCount: r.commentCount,
    repostCount: r.repostCount,
    viewCount: r.viewCount,
    liked: userId ? r.likes?.length > 0 : false,
    reposted: userId ? r.reposts?.length > 0 : false,
    bookmarked: false, // filled in by attachBookmarks after the query
    repostedBy: displayUser(displayMap, rp.userId),
    original: mapOriginal(r.original, displayMap, qv),
    poll: isDeleted ? undefined : mapPoll(r.poll, { viewerId: userId, authorId: r.userId }),
    gifUrl: isDeleted ? undefined : (r.gifUrl ?? undefined),
    gifAlt: isDeleted ? undefined : (r.gifAlt ?? undefined),
    imageUrls: isDeleted ? undefined : r.imageUrls,
    imageAlts: isDeleted ? undefined : r.imageAlts,
    isSensitive: isDeleted ? false : (r.isSensitive ?? false),
    contentWarning: isDeleted ? undefined : (r.contentWarning ?? undefined),
    replyControl: r.replyControl ?? 'EVERYONE',
    isTake: r.isTake || undefined,
    hasNote: r.hasNote || undefined,
    hasEmbed: r.hasEmbed || undefined,
    hasVibe: r.hasVibe || undefined,
    hasTrade: r.hasTrade || undefined,
    seriesId: r.seriesId ?? undefined,
    expiresAt: r.expiresAt?.toISOString(),
    reactions: [], // filled in by loadReactionSummaries after the query
    deletedAt: r.deletedAt?.toISOString() || null,
    deletedByAdmin: r.deletedByAdmin,
  };
  return isDeleted ? item : applyLock(item, r, userId);
}

/**
 * The raw `(createdAt, id)` keyset for an emitted item — the repost record id
 * for reposts, otherwise the post id. Used to build the next-page cursor.
 */
function keysetOf(item: FeedItem): { createdAt: string; id: string } {
  const id = item.id.startsWith('repost:') ? item.id.slice('repost:'.length) : item.id;
  return { createdAt: item.createdAt, id };
}

/* ------------------------------------------------------------------ */
/*  Announcements (virtual feed items from static data sources)         */
/* ------------------------------------------------------------------ */

/**
 * Announcements: the cached static/slow-moving ones, plus the live election card.
 * The election card is deliberately NOT inside the 60s cache below - its numbers
 * move every ~20s on election night - and is built in-process from the election
 * snapshot's own TTL cache, with a hard time budget so it can never slow the feed.
 */
async function getAnnouncementItems(filter: FeedFilter): Promise<FeedItem[]> {
  const base = await getStaticAnnouncementItems(filter);
  if (filter !== 'all' && filter !== 'news') return base;
  const { getElectionFeedItem } = await import('../elections/feed.server');
  const election = await getElectionFeedItem();
  return election ? [election, ...base] : base;
}

async function getStaticAnnouncementItems(filter: FeedFilter): Promise<FeedItem[]> {
  // Announcements are static (games/apps catalogs) or slow-moving (blog posts),
  // yet this runs on every feed read *and* every pagination. Cache per-filter for
  // a minute so the feed's hot path stops re-querying blog posts each time; a
  // freshly published blog post surfaces within the TTL.
  const cacheKey = `feed:announcements:${filter}`;
  return cached(cacheKey, 60_000, () => buildStaticAnnouncementItems(filter), { l2: false });
}

async function buildStaticAnnouncementItems(filter: FeedFilter): Promise<FeedItem[]> {
  const [{ games, apps }, { catalogIconPath }, { iconVariantUrl }] = await Promise.all([
    import('../catalog'),
    import('../catalog/icons'),
    import('../images/icon-variants.gen'),
  ]);
  // The icon is drawn at 56-72 CSS px, so the 160w file covers a 2x screen; a path with no variants passes through.
  const releaseIcon = (entry: { id: string; iconPath?: string }) => {
    const path = catalogIconPath(entry);
    return path ? iconVariantUrl(path, 160) : undefined;
  };
  const items: FeedItem[] = [];

  if (filter === 'all' || filter === 'app' || filter === 'game') {
    if (filter === 'all' || filter === 'game') {
      for (const g of games) {
        items.push({
          id: `build:${g.id}`,
          type: 'game_announcement',
          createdAt: '2025-01-01T00:00:00.000Z',
          title: g.title,
          description: g.description,
          href: g.href,
          imagePath: g.imagePath,
          bannerPath: g.bannerPath,
          iconPath: releaseIcon(g),
          tags: g.tags,
          gradient: g.gradient,
          iconName: g.iconName,
        });
      }
    }
    if (filter === 'all' || filter === 'app') {
      for (const a of apps) {
        if (a.hidden) continue;
        items.push({
          id: `build:${a.id}`,
          type: 'app_announcement',
          createdAt: '2025-01-01T00:00:00.000Z',
          title: a.title,
          description: a.description,
          href: a.href,
          imagePath: a.imagePath,
          bannerPath: a.bannerPath,
          iconPath: releaseIcon(a),
          tags: a.tags,
          gradient: a.gradient,
          iconName: a.iconName,
        });
      }
    }
  }

  if (filter === 'all' || filter === 'blog') {
    const posts = await getAllPosts(['title', 'date', 'slug', 'description', 'image', 'tags']);
    for (const p of posts) {
      items.push({
        id: `blog:${p.slug}`,
        type: 'blog',
        createdAt: p.date ? new Date(p.date).toISOString() : '2025-01-01T00:00:00.000Z',
        title: p.title,
        description: p.description,
        href: `/blog/${p.slug}`,
        imagePath: p.image,
        tags: p.tags as unknown as string[] | undefined,
      });
    }
  }

  return items;
}

/* ------------------------------------------------------------------ */
/*  Following surface (follow-graph home, strict reverse-chron)         */
/* ------------------------------------------------------------------ */

async function getFollowingTimeline(params: GetTimelineParams): Promise<TimelineResult> {
  const { userId, cursor, limit, search } = params;
  if (!userId) {
    return { items: [], nextCursor: null, hasMore: false, empty: true };
  }

  const [followingAll, hiddenIds, viewerCircleOwnerIds, blockedIds, repostMutedIds] = await Promise.all([
    getFollowingIds(userId),
    getHiddenAuthorIds(userId),
    circleOwnerIds(userId),
    getBlockedAuthorIds(userId),
    getRepostMutedIds(userId),
  ]);
  const qv: QuoteViewer = { viewerId: userId, blocked: blockedIds };
  // Exclude muted/blocked authors even if still followed.
  const hiddenSet = new Set(hiddenIds);
  const followingIds = followingAll.filter((id) => !hiddenSet.has(id));

  if (followingIds.length === 0) {
    return { items: [], nextCursor: null, hasMore: false, empty: true };
  }

  const decoded = decodeCursor(cursor);
  const keyset = keysetClause(decoded);
  // Content search now resolves matching ids via the FTS index (not a `content
  // ILIKE` scan); the resulting `id: { in: [...] }` filter combines with every
  // other WHERE clause below exactly as the old `contains` fragment did.
  const contentWhere = await searchContentWhere(search);
  const include = rmharkInclude(userId);

  const [rmharks, repostRecords] = await Promise.all([
    db.rMHark.findMany({
      where: {
        userId: { in: followingIds },
        deletedAt: null,
        // Every author here is followed, so PUBLIC and FOLLOWERS posts are
        // visible by construction; CIRCLE (close friends) and SUPPORTERS posts
        // are NOT - they need circle membership / a supporter membership, which
        // following alone does not grant. `not: 'PRIVATE'` used to be the whole
        // filter, which served followers' CIRCLE and SUPPORTERS posts to every
        // follower. Supporter-only posts stay hidden here (the supporter set is
        // not resolved on this surface - the safe default audience.server documents).
        OR: [
          { audience: { in: ['PUBLIC', 'FOLLOWERS'] } },
          { audience: 'CIRCLE', userId: { in: viewerCircleOwnerIds } },
        ],
        communityId: null,
        // Only thread roots + standalone posts in the feed; follow-up segments
        // (threadRootId set) are read on the thread page.
        threadRootId: null,
        // RMH News discussion posts reach a timeline only as a repost (lib/news-wire/discussion.ts); the day's
        // question post is reached from its card and /qotd (lib/posts-plus/qotd-thread.ts).
        kind: { notIn: [NEWS_POST_KIND, QOTD_POST_KIND] },
        ...contentWhere,
        ...keyset,
      },
      orderBy: [{ createdAt: 'desc' }, { id: 'desc' }],
      take: limit,
      include,
    }),
    db.rMHarkRepost.findMany({
      where: {
        userId: { in: followingIds, ...(repostMutedIds.length ? { notIn: repostMutedIds } : {}) },
        // The reposted post's author is not necessarily followed, so its
        // audience is checked in full (same fragment the For-You repost query
        // uses). Previously only `deletedAt` was checked, so a repost of a
        // FOLLOWERS / CIRCLE / PRIVATE post surfaced to the reposter's followers.
        rmhark: {
          deletedAt: null,
          // Same as the main post query: a post in a community (private ones above
          // all) never reaches a timeline through a repost either.
          communityId: null,
          ...contentWhere,
          ...(hiddenIds.length ? { userId: { notIn: hiddenIds } } : {}),
          ...audienceWhere(userId, followingAll, [], viewerCircleOwnerIds),
        },
        ...keyset,
      },
      orderBy: [{ createdAt: 'desc' }, { id: 'desc' }],
      take: limit,
      include: {
        rmhark: { include },
      },
    }),
  ]);

  // Batch-resolve author display objects (post authors, quoted originals,
  // reposters) once instead of joining them per row.
  const displayMap = await getUserDisplayMap(collectAuthorIds(rmharks, repostRecords));

  const merged = sortByKeysetDesc([
    ...rmharks.map((r) => mapOwn(r, userId, displayMap, qv)),
    ...repostRecords.map((rp) => mapRepost(rp, userId, displayMap, qv)),
  ]);

  // Quiet counts: an author who hides their numbers shows them to nobody else (after any ordering).
  const items = deduplicateReposts(merged)
    .slice(0, limit)
    .map((i) => redactCounts(i, userId));

  const pagePostIds = items.map((i) => i.actualId ?? i.id);
  const [summaries, bookmarked] = await Promise.all([
    loadReactionSummaries(pagePostIds, userId),
    loadBookmarkedPostIds(pagePostIds, userId),
  ]);
  attachReactions(items, summaries);
  attachBookmarks(items, bookmarked);

  const nextCursor =
    items.length === limit
      ? (() => {
          const k = keysetOf(items[items.length - 1]);
          return encodeCursor(k.createdAt, k.id);
        })()
      : null;

  return { items, nextCursor, hasMore: nextCursor !== null };
}

/* ------------------------------------------------------------------ */
/*  For-You surface (global; chrono + announcements, ranking seam)      */
/* ------------------------------------------------------------------ */

async function getForYouTimeline(params: GetTimelineParams): Promise<TimelineResult> {
  const { userId, cursor, limit, search, filter } = params;
  const decoded = decodeCursor(cursor);
  const keyset = keysetClause(decoded);
  // Content search resolves matching ids via the FTS index (see
  // searchContentWhere) rather than a `content ILIKE` full scan; the resulting
  // `id: { in: [...] }` filter drops into the WHERE like the old fragment.
  const contentWhere = await searchContentWhere(search);
  const include = rmharkInclude(userId);

  const shouldFetchRmharks = filter === 'all' || filter === 'rmhark' || !!search;

  // Everything that shapes the main feed query's WHERE resolves in ONE batch:
  // the hidden-author set, the follow graph, the viewer's close-friend circles,
  // and their muted tags. All four are independent per-viewer reads, so they go
  // out together — the circle and signal reads used to be awaited one after the
  // other below, adding two serial round-trips before the feed query could even
  // start. Everything else is NOT an input to the query — the interest profile
  // only reorders the returned page, and announcements are interleaved afterward
  // — so those stay off this batch and run alongside the query instead.
  const [hiddenIds, viewerFollowingIds, viewerCircleOwnerIds, viewerSignals, blockedIds, repostMutedIds] =
    await Promise.all([
      getHiddenAuthorIds(userId),
      userId ? getFollowingIds(userId) : Promise.resolve([] as string[]),
      circleOwnerIds(userId),
      getSignals(userId),
      getBlockedAuthorIds(userId),
      getRepostMutedIds(userId),
    ]);
  const qv: QuoteViewer = { viewerId: userId, blocked: blockedIds };

  // In-flight alongside the main query below (neither gates it).
  const interestPromise =
    shouldFetchRmharks && userId && !cursor ? buildInterestProfile(userId) : Promise.resolve(null);
  // Announcements are a first-page-only garnish. Game/app cards carry a static
  // 2025 date, so on every paginated page (2026 cursor dates) they'd all pass a
  // date filter and get re-interleaved — re-sending duplicate JSON and forcing
  // real posts to be sliced off the page. Skip them entirely once paginating.
  const announcementsPromise: Promise<FeedItem[]> =
    search || cursor ? Promise.resolve([]) : getAnnouncementItems(filter);

  const authorWhere = hiddenIds.length ? { userId: { notIn: hiddenIds } } : {};
  const audWhere = audienceWhere(userId, viewerFollowingIds, [], viewerCircleOwnerIds);
  // Feed controls (§17): hide posts carrying a muted hashtag.
  const tagWhere = mutedTagWhere(viewerSignals.mutedTags);

  let dbItems: FeedItem[] = [];

  if (shouldFetchRmharks) {
    const [rmharks, repostRecords] = await Promise.all([
      db.rMHark.findMany({
        // threadRootId:null keeps only thread roots + standalone posts in the
        // feed; follow-up segments are read on the thread page.
        where: {
          deletedAt: null,
          communityId: null,
          threadRootId: null,
          // RMH News discussion posts reach the feed only as a repost: by a reader, or by the RMH News account when
          // the feed pick features one (a few a day; lib/news-wire/feed-pick.server.ts).
          kind: { notIn: [NEWS_POST_KIND, QOTD_POST_KIND] },
          ...contentWhere,
          ...authorWhere,
          ...audWhere,
          ...tagWhere,
          ...keyset,
        },
        orderBy: [{ createdAt: 'desc' }, { id: 'desc' }],
        take: limit,
        include,
      }),
      db.rMHarkRepost.findMany({
        where: {
          rmhark: {
            deletedAt: null,
            // Same as the main post query: community posts never ride a repost into the feed.
            communityId: null,
            ...contentWhere,
            ...authorWhere,
            ...audWhere,
            ...tagWhere,
          },
          // Reposts by someone the viewer turned reposts off for go too; their own posts stay (the query above).
          ...(hiddenIds.length || repostMutedIds.length
            ? { userId: { notIn: [...hiddenIds, ...repostMutedIds] } }
            : {}),
          ...keyset,
        },
        orderBy: [{ createdAt: 'desc' }, { id: 'desc' }],
        take: limit,
        include: {
          rmhark: { include },
        },
      }),
    ]);

    // Reaction summaries and author-display resolution both depend only on the
    // returned rows — kick both off concurrently (each its own query, or a cache
    // hit) so neither serializes behind the in-memory mapping.
    const candidatePostIds = [
      ...rmharks.map((r) => r.id),
      ...repostRecords.map((rp) => rp.rmhark.id),
    ];
    const reactionsPromise = loadReactionSummaries(candidatePostIds, userId);
    const bookmarksPromise = loadBookmarkedPostIds(candidatePostIds, userId);
    const displayMap = await getUserDisplayMap(collectAuthorIds(rmharks, repostRecords));

    dbItems = deduplicateReposts(
      sortByKeysetDesc([
        ...rmharks.map((r) => mapOwn(r, userId, displayMap, qv)),
        ...repostRecords.map((rp) => mapRepost(rp, userId, displayMap, qv)),
      ]),
    ).slice(0, limit);

    const interest = await interestPromise;
    const rankCtx: RankContext = {
      followingIds: new Set(viewerFollowingIds),
      authorAffinity: interest?.authorAffinity,
      topicInterest: interest?.topicInterest,
    };
    // Ranking seam (Phase 5) — personalized For-You ordering (#11).
    dbItems = rankCandidates(dbItems, rankCtx);
    // Ranked on the real numbers; only then are an author's hidden counts withheld (lib/feed/quiet-counts).
    dbItems = dbItems.map((i) => redactCounts(i, userId));

    attachReactions(dbItems, await reactionsPromise);
    attachBookmarks(dbItems, await bookmarksPromise);
  }

  // Announcements were kicked off before the feed query (skipped when searching
  // or paginating — only RMHarks have content and only the first page garnishes);
  // await them now for interleaving. Empty on any page past the first.
  const announcements = await announcementsPromise;

  let paginatedItems: FeedItem[];

  if (filter === 'all') {
    // Interleave: 3 RMHarks per 1 announcement to prioritize user content.
    // Copy before sorting — `announcements` may be a shared cached array.
    const sortedAnnouncements = sortByCreatedAtDesc([...announcements]);
    const result: FeedItem[] = [];
    let ri = 0;
    let ai = 0;
    while (result.length < limit && (ri < dbItems.length || ai < sortedAnnouncements.length)) {
      for (let i = 0; i < 3 && ri < dbItems.length && result.length < limit; i++) {
        result.push(dbItems[ri++]);
      }
      if (ai < sortedAnnouncements.length && result.length < limit) {
        result.push(sortedAnnouncements[ai++]);
      }
    }
    paginatedItems = result;
  } else {
    paginatedItems = sortByCreatedAtDesc([...dbItems, ...announcements]).slice(0, limit);
  }

  // Cursor is anchored to the last real DB item (RMHark) — announcements have
  // static dates that would break keyset pagination.
  const lastDbItem = [...paginatedItems].reverse().find((i) => i.type === 'rmhark');
  const nextCursor =
    paginatedItems.length === limit && lastDbItem
      ? (() => {
          const k = keysetOf(lastDbItem);
          return encodeCursor(k.createdAt, k.id);
        })()
      : null;

  return {
    items: paginatedItems,
    nextCursor,
    // A full page of announcements over no posts has no place to go on from: it is the end.
    hasMore: nextCursor !== null,
  };
}

/**
 * Sort emitted items by their `(createdAt, id)` keyset, descending.
 *
 * Decorate-sort-undecorate: each item's timestamp and keyset id are derived
 * ONCE up front rather than inside the comparator. A comparator runs O(n log n)
 * times, so parsing both dates and rebuilding both keyset objects per
 * comparison meant ~200 `new Date` parses and ~200 object allocations to order
 * a 40-item page — all of it recomputing the same handful of values.
 */
function sortByKeysetDesc<T extends FeedItem>(items: T[]): T[] {
  const decorated = items.map((item) => ({
    item,
    time: new Date(item.createdAt).getTime(),
    id: keysetOf(item).id,
  }));
  decorated.sort((a, b) => (b.time !== a.time ? b.time - a.time : b.id.localeCompare(a.id)));
  return decorated.map((d) => d.item);
}

/** Sort by `createdAt` descending, parsing each timestamp once. */
function sortByCreatedAtDesc<T extends FeedItem>(items: T[]): T[] {
  const decorated = items.map((item) => ({ item, time: new Date(item.createdAt).getTime() }));
  decorated.sort((a, b) => b.time - a.time);
  return decorated.map((d) => d.item);
}

/* ------------------------------------------------------------------ */
/*  Reader-level muted words (per-viewer content control)               */
/* ------------------------------------------------------------------ */

const MUTED_WORDS_TTL_MS = 60_000;
const mutedWordsKey = (userId: string) => `muted-words:${userId}`;

/** The viewer's muted words (already lowercased on write). Empty when none.
 *  Cached ~60s and invalidated when the list is saved, so it stops re-querying
 *  the profile row on every feed read. */
export async function getMutedWords(userId: string): Promise<string[]> {
  // peek/put: the TTL depends on the loaded value (a timed mute must lift on time), which cached() cannot express.
  const hit = peekL1<string[]>(mutedWordsKey(userId));
  if (hit) return hit;
  const profile = await db.userProfile.findUnique({
    where: { userId },
    select: { mutedWords: true, mutedWordExpiries: true },
  });
  const now = Date.now();
  const expiries = parseExpiries(profile?.mutedWordExpiries);
  const words = activeMutedWords(profile?.mutedWords ?? [], expiries, now);
  // Never cache past the next deadline, so a timed mute lifts on time.
  const next = nextExpiry(words, expiries);
  const ttl =
    next === null ? MUTED_WORDS_TTL_MS : Math.max(1_000, Math.min(MUTED_WORDS_TTL_MS, next - now));
  putL1(mutedWordsKey(userId), words, ttl);
  return words;
}

/** Drop the cached muted-words list for a user (call after they save the list). */
export function invalidateMutedWords(userId: string): void {
  void invalidateCached(mutedWordsKey(userId));
}

/** True when `text` contains any muted word (case-insensitive substring). */
function contentIsMuted(text: string | undefined, muted: string[]): boolean {
  if (!text) return false;
  const lower = text.toLowerCase();
  return muted.some((w) => w.length > 0 && lower.includes(w));
}

/**
 * Drop RMHark items whose text (or quoted original) matches a muted word.
 * Post-filter only — the keyset cursor is anchored independently, so a slightly
 * shorter page just streams the rest on the next fetch (no gap/overlap).
 */
export function applyMutedWords(items: FeedItem[], muted: string[]): FeedItem[] {
  if (!muted.length) return items;
  return items.filter(
    (it) =>
      it.type !== 'rmhark' ||
      !(contentIsMuted(it.content, muted) || contentIsMuted(it.original?.content, muted)),
  );
}

/* ------------------------------------------------------------------ */
/*  Public entry point                                                 */
/* ------------------------------------------------------------------ */

const ANON_FIRST_PAGE_TTL_MS = 30_000;
/** Stale-while-revalidate window after the anon TTL: within this the stale page
 *  is served instantly while a single background refresh reassembles it, so a
 *  burst of visitors on TTL expiry no longer each run a cold assemble. */
const ANON_FIRST_PAGE_SWR_MS = 120_000;
/** Cache key for the signed-out For-You first page. Keyed by page size so anon
 *  requests with a non-default `limit` don't collide with the 20-item page.
 *  `v2` namespaces the SWR wrapper shape apart from the pre-SWR raw value. */
const anonFirstPageKey = (limit: number) => `timeline:anon:v2:first:${limit}`;

/** Short TTL for the signed-in first-page cache (Phase 2). Deliberately tiny so
 *  viewer-specific state (liked/reposted/bookmarked/myVotes) is at most this
 *  stale; the SSE stream + optimistic client updates cover the gap in between. */
const SIGNED_IN_FIRST_PAGE_TTL_MS = 15_000;
/** SWR window after the signed-in TTL: the returning viewer gets the last page
 *  instantly (~1ms) while the ~32-query assemble runs in the background, so the
 *  feed skeleton no longer blocks on a cold assemble every 15s under load. */
const SIGNED_IN_FIRST_PAGE_SWR_MS = 45_000;

/**
 * Assemble a timeline page (surface dispatch + reader-level muted-word filter).
 * Pulled out of `getTimeline` so both the cache paths and the uncached path
 * share one implementation and the FeedItem shape stays identical everywhere.
 */
async function assembleTimeline(params: GetTimelineParams): Promise<TimelineResult> {
  // The muted-words read (reader-level content control) only needs the viewer
  // id, so run it alongside the timeline assembly rather than after it — one
  // fewer serial round-trip on the hot path. Skipped for signed-out viewers.
  const [result, muted] = await Promise.all([
    params.surface === 'following' ? getFollowingTimeline(params) : getForYouTimeline(params),
    params.userId ? getMutedWords(params.userId) : Promise.resolve([] as string[]),
  ]);

  // Return the muted words with the page so the client can filter live SSE posts
  // without separately hitting /api/preferences/muted-words at hydration.
  return muted.length
    ? { ...result, items: applyMutedWords(result.items, muted), mutedWords: muted }
    : { ...result, mutedWords: muted };
}

/** Cache key of a viewer's first page. `v3`: the value is the page BEFORE the
 *  muted-word filter (applied at serve time), unlike `v2`. */
const feedPageKey = (
  p: { surface: FeedSurface; filter: FeedFilter; limit: number },
  userId: string,
) => `${VIEWER_FEED_PREFIX}${p.surface}:${p.filter}:${userId}:${p.limit}`;

/** Drop a viewer's cached first pages for the sizes the app requests (homepage 15,
 *  feed column 20). Only needed for UX freshness (e.g. just added to a circle):
 *  anything permission-shaped is reconciled at serve time and never depends on it. */
export async function invalidateViewerFeedPages(userId: string): Promise<void> {
  const keys: string[] = [];
  for (const surface of ['foryou', 'following'] as const)
    for (const limit of [15, 20]) keys.push(feedPageKey({ surface, filter: 'all', limit }, userId));
  await Promise.all(keys.map((k) => invalidateCached(k)));
}

async function serveSignedInFirstPage(
  params: GetTimelineParams,
  userId: string,
  retried: boolean,
): Promise<TimelineResult> {
  const key = feedPageKey(params, userId);
  let assembledNow = false;
  const page = await cachedSWR(
    key,
    { ttlMs: SIGNED_IN_FIRST_PAGE_TTL_MS, swrMs: SIGNED_IN_FIRST_PAGE_SWR_MS },
    async () => {
      const fresh = await (params.surface === 'following'
        ? getFollowingTimeline(params)
        : getForYouTimeline(params));
      assembledNow = true;
      return fresh;
    },
  );
  // A page assembled by THIS call is already current; only a cached one needs the check.
  const [reconciled, muted] = await Promise.all([
    assembledNow
      ? Promise.resolve({ items: page.items, needsRefresh: false })
      : reconcileCachedPage(page.items, userId, params.surface),
    getMutedWords(userId),
  ]);
  if (reconciled.needsRefresh && !retried) {
    await invalidateCached(key);
    return serveSignedInFirstPage(params, userId, true);
  }
  const items = muted.length ? applyMutedWords(reconciled.items, muted) : reconciled.items;
  return { ...page, items, mutedWords: muted };
}

export async function getTimeline(params: GetTimelineParams): Promise<TimelineResult> {
  // posts-plus X8: a post past its TTL is hidden at read time - on cache hits
  // too, since a cached first page can be minutes old - whether or not the sweep
  // job has soft-deleted it yet.
  const page = await getTimelineUnfiltered(params);
  const nowMs = Date.now();
  return page.items.some((i) => isExpired(i.expiresAt, nowMs))
    ? { ...page, items: page.items.filter((i) => !isExpired(i.expiresAt, nowMs)) }
    : page;
}

async function getTimelineUnfiltered(params: GetTimelineParams): Promise<TimelineResult> {
  // The signed-out For-You first page is identical for every visitor, so serve
  // it from a short stale-while-revalidate cache — landing/logged-out traffic
  // never runs full timeline assembly on the hot path. 30s staleness is
  // invisible (the SSE stream still delivers new posts live); the SWR window
  // then keeps the page served instantly while a single background refresh
  // reassembles it, and `cachedSWR`'s single-flight collapses a TTL-expiry
  // burst of visitors into ONE assemble instead of one-per-request.
  const anonCacheable =
    !params.userId &&
    params.surface === 'foryou' &&
    params.filter === 'all' &&
    !params.cursor &&
    !params.search;
  if (anonCacheable) {
    return cachedSWR(
      anonFirstPageKey(params.limit),
      { ttlMs: ANON_FIRST_PAGE_TTL_MS, swrMs: ANON_FIRST_PAGE_SWR_MS },
      () => assembleTimeline(params),
    );
  }

  // Signed-in first page (no cursor / no search): a short Redis-backed
  // stale-while-revalidate cache per (surface, filter, viewer) so the common
  // "open the app" request returns instantly. The page carries this viewer's
  // liked/reposted/bookmarked/myVotes bits, which is why the key is the viewer.
  //
  // Staleness, stated: counts, like/repost/bookmark bits, new posts and rank order
  // may lag by up to TTL + SWR = 60s (the SSE stream and optimistic client updates
  // cover the gap). PERMISSIONS and MODERATION may not lag at all (03-rules 1.3),
  // and no single writer owns them, so every serve re-checks the cached page
  // against the database - see page-reconcile.server.ts. The muted-word filter is
  // likewise applied at serve time, so the cached value is the unfiltered page.
  const signedInFirstPage = !!params.userId && !params.cursor && !params.search;
  if (signedInFirstPage) return serveSignedInFirstPage(params, params.userId!, false);

  return assembleTimeline(params);
}
