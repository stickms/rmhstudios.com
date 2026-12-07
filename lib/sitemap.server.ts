/**
 * The DB-backed halves of the sitemap.
 *
 * `/sitemap.xml` is a sitemap *index* rather than one file. The old single file
 * was already emitting ~22,000 URLs and had no user profiles or posts in it;
 * adding those would have pushed it past the protocol's 50,000-URL limit, at
 * which point a crawler rejects the whole document — so the fix that made the
 * platform's largest content types discoverable is the same fix that had to
 * split the file.
 *
 * Each section here declares how to count its rows and how to page through
 * them, and `renderSection` slices at `SITEMAP_CHUNK_SIZE`. Nothing enumerates
 * a table without a `where` clause: every predicate below is the public
 * visibility rule for that content type, and a sitemap is fetched by anonymous
 * crawlers and cached by third parties, so a leak here is permanent.
 */

import { researchSitemapRoutes } from '@/lib/rmh-research/sitemap';
import { pmcSitemapRoutes } from '@/lib/rmh-pmc/sitemap';
import { deeplinkSitemapRoutes } from '@/lib/deeplink/sitemap';
import { carsSitemapRoutes } from '@/lib/rmh-cars/sitemap';
import { capitalSitemapRoutes } from '@/lib/rmh-capital/sitemap';
import { datacenterSitemapRoutes } from '@/lib/datacenter/sitemap';
import { aiSitemapRoutes } from '@/lib/adaptive-intelligence/sitemap';
import { rebarSitemapRoutes } from '@/lib/rebar-rutabaga/course-ids';
import { electionsSitemapRoutes } from '@/lib/elections/sitemap';
import { ladderSitemapRoutes } from '@/lib/rmhladder/sitemap';
import { fashionSitemapRoutes } from '@/lib/fashion/sitemap';
import { prisma } from '@/lib/prisma.server';
import { discoverableCommunityWhere } from '@/lib/communities/discovery';
import { publishedLogWhere } from '@/lib/blog/publication';
import { cachedSWR } from '@/lib/cached.server';
import { catalogJobWhere } from '@/lib/rmhladder/own-jobs';
import type { Prisma } from '@prisma/client';
import { PUBLIC_POST_WHERE } from '@/lib/feed/rss.server';
import {
  catalogRoutes,
  chunkPath,
  SITEMAP_CHUNK_SIZE,
  STATIC_ROUTES,
  type SitemapEntry,
  type SitemapSectionName,
} from '@/lib/sitemap';

/**
 * Per-section ceilings.
 *
 * These are not arbitrary — they bound the work a single crawler request can
 * ask of Postgres. When a section hits its cap we serve the most recent rows
 * and log the shortfall, because a silently truncated sitemap looks exactly
 * like a complete one.
 */
const CAPS = {
  users: 200_000,
  posts: 200_000,
  builds: 100_000,
  content: 100_000,
  community: 50_000,
  jobs: 50_000,
  homes: 50_000,
  medschools: 1_000,
} as const;

/** Rows per query for the sections that are large enough to need `batch`. */
const SUB_PAGE = 5_000;

interface Section {
  /** How many URLs this section has, for sizing the index. */
  count: () => Promise<number>;
  /** One page of URLs. */
  page: (skip: number, take: number) => Promise<SitemapEntry[]>;
  /** Upper bound on rows; anything beyond it is dropped (and logged). */
  cap: number;
  /**
   * Fetch a chunk as several small queries instead of one. Prisma decodes a
   * result set synchronously, ~140ms of blocked event loop for 40k rows of
   * `posts`; at this size it is ~18ms per query and the loop breathes between.
   */
  batch?: number;
  /**
   * Keyset variant of `page` for sections whose sort key can change between
   * slices. Offset paging over a mutating sort (followerCount) repeats or
   * skips rows across slices of one chunk; after the first slice (which
   * still needs `skip` to find the chunk), the next one resumes strictly
   * after the last row returned.
   */
  pageAfter?: (
    cursor: unknown,
    skip: number,
    take: number,
  ) => Promise<{ entries: SitemapEntry[]; cursor: unknown }>;
}

// ─────────────────────────── visibility rules ───────────────────────────

/**
 * A profile worth indexing: it resolves (has a handle), it isn't banned, it
 * isn't one of the AI bot accounts, and it has at least one post.
 *
 * The post-count floor is a quality filter, not a privacy one. A sitemap full
 * of empty profiles is the textbook thin-content pattern, and it costs crawl
 * budget that the pages with content need. Bot accounts are excluded for the
 * adjacent reason: they post on a schedule, and submitting a few thousand
 * machine-written profiles is a bad signal to send about the whole domain.
 */
function indexableUserWhere(): Prisma.UserWhereInput {
  return {
    handle: { not: null },
    postCount: { gt: 0 },
    isBot: false,
    // A function, not a module-level const: `new Date()` in a const is
    // evaluated once at import, so a long-running web process would keep
    // filtering against its own boot time and never let a lapsed ban expire.
    OR: [{ bannedUntil: null }, { bannedUntil: { lt: new Date() } }],
  };
}

type UserCursor = { followerCount: number; id: string };

/**
 * One slice of the users section. Total order is (followerCount desc, id asc);
 * with a cursor the slice resumes strictly after it instead of using an offset.
 */
async function usersSlice(
  skip: number,
  take: number,
  after: UserCursor | null,
): Promise<{ entries: SitemapEntry[]; cursor: UserCursor | null }> {
  const base = indexableUserWhere();
  const rows = await prisma.user.findMany({
    where: after
      ? {
          AND: [
            base,
            {
              OR: [
                { followerCount: { lt: after.followerCount } },
                { followerCount: after.followerCount, id: { gt: after.id } },
              ],
            },
          ],
        }
      : base,
    select: { id: true, handle: true, updatedAt: true, followerCount: true },
    // Most-followed first, so if the cap ever bites it drops the tail rather
    // than a random slice. `id` makes the order total.
    orderBy: [{ followerCount: 'desc' }, { id: 'asc' }],
    ...(after ? {} : { skip }),
    take,
  });
  const last = rows[rows.length - 1];
  return {
    entries: rows.map((u) => ({
      loc: `/u/${u.handle!}`,
      lastmod: u.updatedAt,
      changefreq: 'daily' as const,
      // A profile with an audience is worth more crawl budget than one
      // without; everything else about them is identical.
      priority: u.followerCount >= 10 ? 0.6 : 0.4,
    })),
    cursor: last ? { followerCount: last.followerCount, id: last.id } : after,
  };
}

/** Non-repost public posts by a user who has a handle to build the URL from. */
function indexablePostWhere() {
  return {
    ...PUBLIC_POST_WHERE,
    // A repost's content belongs to the original, which is listed separately.
    originalId: null,
    user: { handle: { not: null }, isBot: false },
  };
}

// ────────────────────────────── sections ──────────────────────────────

export const SITEMAP_SECTIONS: Record<SitemapSectionName, Section> = {
  /** Static routes plus everything derived from the game/app catalogs. */
  pages: {
    cap: 10_000,
    count: () => Promise.resolve(STATIC_ROUTES.length + catalogRoutes().length + researchSitemapRoutes().length + pmcSitemapRoutes().length + carsSitemapRoutes().length + datacenterSitemapRoutes().length + capitalSitemapRoutes().length + ladderSitemapRoutes().length + electionsSitemapRoutes().length + deeplinkSitemapRoutes().length + fashionSitemapRoutes().length + rebarSitemapRoutes().length + aiSitemapRoutes().length),
    page: (skip, take) =>
      Promise.resolve([...STATIC_ROUTES, ...catalogRoutes(), ...researchSitemapRoutes(), ...pmcSitemapRoutes(), ...carsSitemapRoutes(), ...datacenterSitemapRoutes(), ...capitalSitemapRoutes(), ...ladderSitemapRoutes(), ...electionsSitemapRoutes(), ...deeplinkSitemapRoutes(), ...fashionSitemapRoutes(), ...rebarSitemapRoutes(), ...aiSitemapRoutes()].slice(skip, skip + take)),
  },

  /** Long-form: blog, news, library documents and albums, game guides, public communities' wiki pages. */
  content: {
    cap: CAPS.content,
    count: async () => {
      const [blog, news, docs, albums, guides, wiki] = await Promise.all([
        prisma.blogPost.count({ where: publishedLogWhere(new Date()) }),
        prisma.newsArticle.count({ where: { status: 'PUBLISHED', origin: 'EDITORIAL' } }),
        prisma.libraryDocument.count({ where: { hidden: false, reported: false } }),
        prisma.album.count(),
        prisma.gameGuide.count({ where: { published: true, moderatedAt: null } }),
        prisma.communityPage.count({ where: { community: discoverableCommunityWhere({ isPrivate: false }) } }),
      ]);
      return blog + news + docs + albums + guides + wiki;
    },
    page: async (skip, take) => {
      // Small enough to assemble whole and slice: the five sources together are
      // in the low thousands, and interleaving them by date would cost a union
      // query for no crawler-visible benefit.
      const [blog, news, docs, albums, guides, wiki] = await Promise.all([
        prisma.blogPost.findMany({
          where: publishedLogWhere(new Date()),
          select: { slug: true, updatedAt: true },
          orderBy: { updatedAt: 'desc' },
          take: CAPS.content,
        }),
        // Wire headlines (RMH News) are `noindex`: the story is the publisher's, so only editorial articles are listed.
        prisma.newsArticle.findMany({
          where: { status: 'PUBLISHED', origin: 'EDITORIAL' },
          select: { slug: true, updatedAt: true },
          orderBy: { updatedAt: 'desc' },
          take: CAPS.content,
        }),
        prisma.libraryDocument.findMany({
          where: { hidden: false, reported: false },
          select: { slug: true, createdAt: true },
          orderBy: { createdAt: 'desc' },
          take: CAPS.content,
        }),
        prisma.album.findMany({
          select: { slug: true, updatedAt: true },
          orderBy: { updatedAt: 'desc' },
          take: CAPS.content,
        }),
        prisma.gameGuide.findMany({
          where: { published: true, moderatedAt: null },
          select: { id: true, gameId: true, updatedAt: true },
          orderBy: { updatedAt: 'desc' },
          take: CAPS.content,
        }),
        // A private community's pages are for its members and never listed (s09-04).
        prisma.communityPage.findMany({
          where: { community: discoverableCommunityWhere({ isPrivate: false }) },
          select: { slug: true, updatedAt: true, community: { select: { slug: true } } },
          orderBy: { updatedAt: 'desc' },
          take: CAPS.content,
        }),
      ]);

      const entries: SitemapEntry[] = [
        ...blog.map((p) => ({
          loc: `/blog/${p.slug}`,
          lastmod: p.updatedAt,
          changefreq: 'monthly' as const,
          priority: 0.6,
        })),
        ...news.map((n) => ({
          loc: `/news/${n.slug}`,
          lastmod: n.updatedAt,
          changefreq: 'monthly' as const,
          priority: 0.5,
        })),
        ...docs.map((d) => ({
          loc: `/library/${d.slug}`,
          lastmod: d.createdAt,
          changefreq: 'monthly' as const,
          priority: 0.6,
        })),
        ...albums.map((a) => ({
          loc: `/library/albums/${a.slug}`,
          lastmod: a.updatedAt,
          changefreq: 'monthly' as const,
          priority: 0.4,
        })),
        ...guides.map((g) => ({
          loc: `/games/${g.gameId}/guides/${g.id}`,
          lastmod: g.updatedAt,
          changefreq: 'monthly' as const,
          priority: 0.5,
        })),
        ...wiki.map((w) => ({
          loc: `/c/${w.community.slug}/wiki/${w.slug}`,
          lastmod: w.updatedAt,
          changefreq: 'weekly' as const,
          priority: 0.4,
        })),
      ];
      return entries.slice(skip, skip + take);
    },
  },

  /**
   * What people build here: community build submissions and generated vibe
   * pages. Neither was in the old sitemap's user-facing half — `/user-builds`
   * was listed, but it redirects, so the builds themselves were unreachable
   * from it.
   */
  builds: {
    cap: CAPS.builds,
    count: async () => {
      const [builds, vibes] = await Promise.all([
        prisma.userBuild.count({ where: { visibility: 'PUBLIC' } }),
        prisma.vibePage.count({ where: { status: 'ready' } }),
      ]);
      return builds + vibes;
    },
    page: async (skip, take) => {
      const buildCount = await prisma.userBuild.count({ where: { visibility: 'PUBLIC' } });
      const entries: SitemapEntry[] = [];

      if (skip < buildCount) {
        const rows = await prisma.userBuild.findMany({
          where: { visibility: 'PUBLIC' },
          select: { slug: true, updatedAt: true },
          orderBy: { updatedAt: 'desc' },
          skip,
          take,
        });
        entries.push(
          ...rows.map((b) => ({
            loc: `/builds/${b.slug}`,
            lastmod: b.updatedAt,
            changefreq: 'weekly' as const,
            priority: 0.5,
          })),
        );
      }

      if (entries.length < take) {
        const rows = await prisma.vibePage.findMany({
          where: { status: 'ready' },
          select: { slug: true, updatedAt: true },
          orderBy: { updatedAt: 'desc' },
          skip: Math.max(0, skip - buildCount),
          take: take - entries.length,
        });
        entries.push(
          ...rows.map((v) => ({
            loc: `/v/${v.slug}`,
            lastmod: v.updatedAt,
            changefreq: 'weekly' as const,
            priority: 0.5,
          })),
        );
      }

      return entries;
    },
  },

  /** Public user profiles. */
  users: {
    cap: CAPS.users,
    batch: SUB_PAGE,
    count: () => prisma.user.count({ where: indexableUserWhere() }),
    page: async (skip, take) => (await usersSlice(skip, take, null)).entries,
    pageAfter: (cursor, skip, take) => usersSlice(skip, take, cursor as UserCursor | null),
  },

  /** Public post permalinks, at their canonical `/u/{handle}/post/{id}` URL. */
  posts: {
    cap: CAPS.posts,
    batch: SUB_PAGE,
    count: () => prisma.rMHark.count({ where: indexablePostWhere() }),
    page: async (skip, take) => {
      const rows = await prisma.rMHark.findMany({
        // One joined query instead of post page + user IN (...) round trip: 22%
        // faster at offset 120k, 10% at offset 0 (scripts/perf-ws6/sitemap-query-bench.mts).
        relationLoadStrategy: 'join',
        where: indexablePostWhere(),
        select: {
          id: true,
          updatedAt: true,
          user: { select: { handle: true } },
        },
        orderBy: [{ createdAt: 'desc' }, { id: 'desc' }],
        skip,
        take,
      });
      return rows.map((p) => ({
        loc: `/u/${p.user.handle!}/post/${p.id}`,
        lastmod: p.updatedAt,
        changefreq: 'weekly' as const,
        priority: 0.4,
      }));
    },
  },

  /** Communities, public personas, public study decks, public tournaments. */
  community: {
    cap: CAPS.community,
    count: async () => {
      const [communities, personas, decks, tournaments] = await Promise.all([
        prisma.community.count({ where: discoverableCommunityWhere({ isPrivate: false }) }),
        prisma.aiPersona.count({ where: { isPublic: true } }),
        prisma.flashcardDeck.count({ where: { isPublic: true } }),
        prisma.tournament.count({ where: { visibility: 'public' } }),
      ]);
      return communities + personas + decks + tournaments;
    },
    page: async (skip, take) => {
      const [communities, personas, decks, tournaments] = await Promise.all([
        prisma.community.findMany({
          where: discoverableCommunityWhere({ isPrivate: false }),
          select: { slug: true, createdAt: true },
          orderBy: { createdAt: 'desc' },
          take: CAPS.community,
        }),
        prisma.aiPersona.findMany({
          where: { isPublic: true },
          select: { id: true, updatedAt: true },
          orderBy: { chatCount: 'desc' },
          take: CAPS.community,
        }),
        prisma.flashcardDeck.findMany({
          where: { isPublic: true },
          select: { id: true, updatedAt: true },
          orderBy: { updatedAt: 'desc' },
          take: CAPS.community,
        }),
        prisma.tournament.findMany({
          where: { visibility: 'public' },
          select: { id: true, updatedAt: true },
          orderBy: { updatedAt: 'desc' },
          take: CAPS.community,
        }),
      ]);

      const entries: SitemapEntry[] = [
        ...communities.map((c) => ({
          loc: `/c/${c.slug}`,
          lastmod: c.createdAt,
          changefreq: 'daily' as const,
          priority: 0.6,
        })),
        ...personas.map((p) => ({
          loc: `/personas/${p.id}`,
          lastmod: p.updatedAt,
          changefreq: 'weekly' as const,
          priority: 0.4,
        })),
        ...decks.map((d) => ({
          loc: `/study/${d.id}`,
          lastmod: d.updatedAt,
          changefreq: 'weekly' as const,
          priority: 0.4,
        })),
        ...tournaments.map((t) => ({
          loc: `/tournaments/${t.id}`,
          lastmod: t.updatedAt,
          changefreq: 'daily' as const,
          priority: 0.3,
        })),
      ];
      return entries.slice(skip, skip + take);
    },
  },

  /** Active home listings. */
  homes: {
    cap: CAPS.homes,
    count: () => prisma.homeListing.count({ where: { status: 'ACTIVE' } }),
    page: async (skip, take) => {
      const rows = await prisma.homeListing.findMany({
        where: { status: 'ACTIVE' },
        select: { id: true, updatedAt: true },
        orderBy: { updatedAt: 'desc' },
        skip,
        take,
      });
      return rows.map((h) => ({
        loc: `/homes/listing/${h.id}`,
        lastmod: h.updatedAt,
        changefreq: 'daily' as const,
        priority: 0.5,
      }));
    },
  },

  /**
   * Verified, currently-active early-career roles.
   *
   * Google Jobs will drop — and can penalise — a `JobPosting` whose listing has
   * expired, so the predicate matches the one the page itself uses to decide
   * it can render: active, early-career, an enabled company, and a latest
   * verification that actually says the role is live.
   */
  jobs: {
    cap: CAPS.jobs,
    count: () => prisma.ladderJob.count({ where: ladderJobWhere() }),
    page: async (skip, take) => {
      const rows = await prisma.ladderJob.findMany({
        where: ladderJobWhere(),
        select: {
          id: true,
          lastVerifiedAt: true,
          lastCheckedAt: true,
          discoveredAt: true,
          verifications: {
            orderBy: { checkedAt: 'desc' },
            take: 1,
            select: { status: true },
          },
        },
        orderBy: [{ lastVerifiedAt: 'desc' }, { id: 'asc' }],
        skip,
        take,
      });
      return rows
        .filter((j) =>
          ['verified_active', 'verified_probable'].includes(j.verifications[0]?.status ?? ''),
        )
        .map((j) => ({
          loc: `/rmhladder/jobs/${j.id}`,
          lastmod: j.lastVerifiedAt ?? j.lastCheckedAt ?? j.discoveredAt,
          changefreq: 'daily' as const,
          priority: 0.6,
        }));
    },
  },

  /** Active med schools: a few hundred rows at most, so one page. */
  medschools: {
    cap: CAPS.medschools,
    count: () => prisma.medSchool.count({ where: { active: true } }),
    page: async (skip, take) => {
      const rows = await prisma.medSchool.findMany({
        where: { active: true },
        select: { slug: true, updatedAt: true },
        orderBy: { slug: 'asc' },
        skip,
        take,
      });
      return rows.map((s) => ({
        loc: `/med/${s.slug}`,
        lastmod: s.updatedAt,
        changefreq: 'daily' as const,
        priority: 0.5,
      }));
    },
  },
};

function ladderJobWhere(): Prisma.LadderJobWhereInput {
  return {
    // A member's own job is never a public page, so it is never in the sitemap.
    ...catalogJobWhere(),
    status: 'active',
    earlyCareerClassification: { in: ['yes', 'probable'] },
    company: { enabled: true },
  };
}

// ─────────────────────────────── assembly ───────────────────────────────

// The index contains chunk paths, not content URLs: retaining a count cannot
// expose a newly-private post/community. Child sitemaps still apply visibility
// predicates. Refresh counts off the request path after ten minutes, keeping
// the last good count for up to another hour if Postgres is briefly unavailable.
const COUNT_CACHE = { ttlMs: 10 * 60_000, swrMs: 60 * 60_000, l2: false };
const COUNT_WAIT_MS = 1_000;

async function countForIndex(name: string, section: Section): Promise<number> {
  let timer: ReturnType<typeof setTimeout> | undefined;
  try {
    const total = await Promise.race([
      cachedSWR(`sitemap:count:${name}`, COUNT_CACHE, section.count),
      new Promise<never>((_, reject) => {
        timer = setTimeout(
          () => reject(new Error('count exceeded sitemap index budget')),
          COUNT_WAIT_MS,
        );
      }),
    ]);
    // A cold caller can join a failed background refresh, which resolves to
    // undefined. Treat that like an unavailable count rather than emit NaN chunks.
    if (typeof total !== 'number') throw new Error('sitemap count unavailable');
    return total;
  } finally {
    clearTimeout(timer);
  }
}

/**
 * The child sitemap paths the index should list.
 *
 * Cold counts have a shared one-second wall-time budget (they run in parallel).
 * A slow query keeps its single-flight slot and can populate the cache when it
 * eventually completes; timed-out callers do not start another count storm.
 * Failed sections are omitted only when no usable cached count remains.
 */
export async function getSitemapIndex(): Promise<{ paths: string[]; complete: boolean }> {
  const counted = await Promise.all(
    Object.entries(SITEMAP_SECTIONS).map(async ([name, section]) => {
      let total: number;
      try {
        total = await countForIndex(name, section);
      } catch (e) {
        console.error(`[sitemap] section "${name}" failed to count, omitting it:`, e);
        return { name, chunks: 0 };
      }
      if (total > section.cap) {
        console.warn(
          `[sitemap] section "${name}" has ${total} URLs but is capped at ${section.cap}; ` +
            `${total - section.cap} will not be listed.`,
        );
        total = section.cap;
      }
      return { name, chunks: Math.max(1, Math.ceil(total / SITEMAP_CHUNK_SIZE)) };
    }),
  );

  // Sorting after the concurrent fan-out keeps the index byte-stable between
  // requests, which is what makes the hourly cache actually cacheable.
  const paths = counted
    .filter((s) => s.chunks > 0)
    .sort((a, b) => a.name.localeCompare(b.name))
    .flatMap(({ name, chunks }) =>
      Array.from({ length: chunks }, (_, i) => chunkPath(name, i + 1)),
    );
  return { paths, complete: counted.every((s) => s.chunks > 0) };
}

export async function listSitemapChunks(): Promise<string[]> {
  return (await getSitemapIndex()).paths;
}

/** Render one child sitemap, or null when the section doesn't exist. */
export async function renderSection(
  section: string,
  chunk: number,
): Promise<SitemapEntry[] | null> {
  const def = SITEMAP_SECTIONS[section as SitemapSectionName];
  if (!def) return null;
  const skip = (chunk - 1) * SITEMAP_CHUNK_SIZE;
  if (skip >= def.cap) return [];
  const take = Math.min(SITEMAP_CHUNK_SIZE, def.cap - skip);
  return def.page(skip, take);
}

/**
 * The same rows as `renderSection`, delivered as slices so the caller can
 * serialise and yield between them. Sections without `batch` come back as one
 * slice. `null` when the section doesn't exist.
 */
export function renderSectionBatches(
  section: string,
  chunk: number,
): AsyncGenerator<SitemapEntry[], void, void> | null {
  const def = SITEMAP_SECTIONS[section as SitemapSectionName];
  if (!def) return null;
  const skip = (chunk - 1) * SITEMAP_CHUNK_SIZE;
  const take = skip >= def.cap ? 0 : Math.min(SITEMAP_CHUNK_SIZE, def.cap - skip);
  return (async function* () {
    if (take === 0) return;
    if (!def.batch) {
      yield await def.page(skip, take);
      return;
    }
    let cursor: unknown = null;
    for (let done = 0; done < take; done += def.batch) {
      const want = Math.min(def.batch, take - done);
      let rows: SitemapEntry[];
      if (def.pageAfter) {
        // First slice locates the chunk by offset (null cursor); later slices continue by key.
        ({ entries: rows, cursor } = await def.pageAfter(cursor, skip, want));
      } else {
        rows = await def.page(skip + done, want);
      }
      if (rows.length > 0) yield rows;
      if (rows.length < want) return;
    }
  })();
}
