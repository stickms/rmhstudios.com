import { describe, it, expect, vi, beforeEach, afterEach } from 'vitest';
import { SITEMAP_CHUNK_SIZE } from '@/lib/sitemap';
import { invalidateCachedPrefix } from '@/lib/cached.server';

/**
 * The section machinery, with Prisma stood in for.
 *
 * The behaviour worth pinning down here is what happens when the database is
 * *not* fine. `/sitemap.xml` is fetched by crawlers, not by users, so nobody
 * notices it failing — and a run of 5xx on a sitemap is read as a reason to
 * slow down crawling the whole site. So a section that can't reach Postgres has
 * to degrade to "absent" rather than take the index down with it.
 */

const prismaMock = {
  blogPost: { count: vi.fn(), findMany: vi.fn() },
  newsArticle: { count: vi.fn(), findMany: vi.fn() },
  libraryDocument: { count: vi.fn(), findMany: vi.fn() },
  album: { count: vi.fn(), findMany: vi.fn() },
  gameGuide: { count: vi.fn(), findMany: vi.fn() },
  communityPage: { count: vi.fn(), findMany: vi.fn() },
  userBuild: { count: vi.fn(), findMany: vi.fn() },
  vibePage: { count: vi.fn(), findMany: vi.fn() },
  user: { count: vi.fn(), findMany: vi.fn() },
  rMHark: { count: vi.fn(), findMany: vi.fn() },
  community: { count: vi.fn(), findMany: vi.fn() },
  aiPersona: { count: vi.fn(), findMany: vi.fn() },
  flashcardDeck: { count: vi.fn(), findMany: vi.fn() },
  tournament: { count: vi.fn(), findMany: vi.fn() },
  homeListing: { count: vi.fn(), findMany: vi.fn() },
  ladderJob: { count: vi.fn(), findMany: vi.fn() },
  medSchool: { count: vi.fn(), findMany: vi.fn() },
};

vi.mock('@/lib/prisma.server', () => ({ prisma: prismaMock }));
vi.mock('@/lib/redis.server', () => ({ redisEnabled: () => false }));
vi.mock('@tanstack/react-router', () => ({
  createFileRoute: () => (config: unknown) => ({ options: config }),
}));

/** Every model answers 0 / [] unless a test says otherwise. */
function resetToEmpty() {
  void invalidateCachedPrefix('sitemap:count:');
  for (const model of Object.values(prismaMock)) {
    model.count.mockReset().mockResolvedValue(0);
    model.findMany.mockReset().mockResolvedValue([]);
  }
}

beforeEach(resetToEmpty);
afterEach(() => {
  vi.useRealTimers();
  vi.restoreAllMocks();
});

describe('the sitemap index survives a broken database', () => {
  it('coalesces concurrent counts and reuses them for subsequent checks', async () => {
    const { listSitemapChunks } = await import('@/lib/sitemap.server');
    const [first, second] = await Promise.all([listSitemapChunks(), listSitemapChunks()]);
    expect(await listSitemapChunks()).toEqual(first);
    expect(second).toEqual(first);
    for (const model of Object.values(prismaMock)) {
      expect(model.count).toHaveBeenCalledTimes(1);
    }
  });

  it('serves the previous chunk paths while a stale count refresh is pending or fails', async () => {
    const { getSitemapIndex } = await import('@/lib/sitemap.server');
    vi.useFakeTimers();
    vi.spyOn(console, 'error').mockImplementation(() => {});
    prismaMock.user.count.mockResolvedValue(SITEMAP_CHUNK_SIZE + 1);
    const original = await getSitemapIndex();
    let rejectCount!: (error: Error) => void;
    prismaMock.user.count.mockImplementationOnce(
      () =>
        new Promise((_, reject) => {
          rejectCount = reject;
        }),
    );
    await vi.advanceTimersByTimeAsync(10 * 60_000);
    expect(await getSitemapIndex()).toEqual(original);
    rejectCount(new Error('db down'));
    await vi.advanceTimersByTimeAsync(0);
    expect(await getSitemapIndex()).toEqual(original);
    expect(original.paths).toContain('/sitemaps/users-2.xml');
    expect(original.complete).toBe(true);

    // A successful background retry publishes the new count for the next check.
    prismaMock.user.count.mockResolvedValue(0);
    await vi.advanceTimersByTimeAsync(10 * 60_000);
    await getSitemapIndex();
    await vi.advanceTimersByTimeAsync(0);
    const refreshed = await getSitemapIndex();
    expect(refreshed.complete).toBe(true);
    expect(refreshed.paths).not.toContain('/sitemaps/users-2.xml');
  });

  it('bounds cold waits and reuses the pending query after a timeout', async () => {
    const { getSitemapIndex } = await import('@/lib/sitemap.server');
    vi.useFakeTimers();
    vi.spyOn(console, 'error').mockImplementation(() => {});
    let resolveCount!: (total: number) => void;
    prismaMock.user.count.mockReturnValueOnce(
      new Promise<number>((resolve) => {
        resolveCount = resolve;
      }),
    );
    const first = getSitemapIndex();
    await vi.advanceTimersByTimeAsync(1_000);
    const partial = await first;
    expect(partial.complete).toBe(false);
    expect(partial.paths).toContain('/sitemaps/pages.xml');
    expect(partial.paths).toContain('/sitemaps/posts.xml');
    expect(partial.paths).not.toContain('/sitemaps/users.xml');

    const retry = getSitemapIndex();
    resolveCount(SITEMAP_CHUNK_SIZE + 1);
    const recovered = await retry;
    expect(recovered.complete).toBe(true);
    expect(recovered.paths).toContain('/sitemaps/users-2.xml');
    expect(prismaMock.user.count).toHaveBeenCalledTimes(1);
  });

  it('stops serving old counts after the bounded stale window', async () => {
    const { getSitemapIndex } = await import('@/lib/sitemap.server');
    vi.useFakeTimers();
    vi.spyOn(console, 'error').mockImplementation(() => {});
    await getSitemapIndex();
    prismaMock.user.count.mockRejectedValue(new Error('db down'));
    await vi.advanceTimersByTimeAsync(70 * 60_000);
    const expired = await getSitemapIndex();
    expect(expired.complete).toBe(false);
    expect(expired.paths).not.toContain('/sitemaps/users.xml');
  });

  it.each([false, true])('uses a short HTTP cache only when partial=%s', async (partial) => {
    vi.spyOn(console, 'error').mockImplementation(() => {});
    if (partial) prismaMock.user.count.mockRejectedValue(new Error('db down'));
    const { Route } = await import('@/app/routes/sitemap[.]xml');
    const GET = (
      Route as unknown as {
        options: { server: { handlers: { GET: () => Promise<Response> } } };
      }
    ).options.server.handlers.GET;
    const response = await GET();
    expect(response.status).toBe(200);
    expect(response.headers.get('content-type')).toBe('application/xml; charset=utf-8');
    expect(response.headers.get('cache-control')).toBe(
      partial ? 'public, max-age=60' : 'public, max-age=3600, stale-while-revalidate=86400',
    );
    const xml = await response.text();
    expect(xml).toContain('<sitemapindex');
    expect(xml).toContain('/sitemaps/pages.xml');
    expect(xml.includes('/sitemaps/users.xml')).toBe(!partial);
  });

  it('omits a section whose count throws, and keeps the rest', async () => {
    const { listSitemapChunks } = await import('@/lib/sitemap.server');
    prismaMock.user.count.mockRejectedValue(new Error('connection refused'));
    const errors = vi.spyOn(console, 'error').mockImplementation(() => {});

    const chunks = await listSitemapChunks();

    expect(chunks).not.toContain('/sitemaps/users.xml');
    // `pages` is static, so it is always there — which is the point: a DB
    // outage costs the DB-backed sections, not the sitemap.
    expect(chunks).toContain('/sitemaps/pages.xml');
    expect(errors).toHaveBeenCalled();
  });

  it('still lists a section that is merely empty', async () => {
    // Zero rows is not an error: the section exists and is legitimately empty,
    // and dropping it would tell a crawler the URLs were withdrawn.
    const { listSitemapChunks } = await import('@/lib/sitemap.server');
    const chunks = await listSitemapChunks();
    expect(chunks).toContain('/sitemaps/users.xml');
    expect(chunks).toContain('/sitemaps/posts.xml');
  });

  it('returns a byte-stable index across calls', async () => {
    // The index is cached for an hour; the fan-out is concurrent, so without
    // the sort the order would vary per request and defeat the cache.
    const { listSitemapChunks } = await import('@/lib/sitemap.server');
    prismaMock.user.count.mockResolvedValue(5);
    expect(await listSitemapChunks()).toEqual(await listSitemapChunks());
  });
});

describe('batched sections', () => {
  it('reads posts in small queries that together cover the chunk', async () => {
    const { renderSectionBatches } = await import('@/lib/sitemap.server');
    const row = (i: number) => ({ id: `p${i}`, updatedAt: new Date(0), user: { handle: 'h' } });
    prismaMock.rMHark.findMany.mockImplementation(async ({ skip, take }) =>
      Array.from({ length: take }, (_, i) => row(skip + i)),
    );
    const sizes: number[] = [];
    const skips: number[] = [];
    for await (const slice of renderSectionBatches('posts', 2)!) sizes.push(slice.length);
    for (const c of prismaMock.rMHark.findMany.mock.calls) skips.push(c[0].skip);

    expect(sizes.reduce((a, b) => a + b, 0)).toBe(SITEMAP_CHUNK_SIZE);
    expect(Math.max(...sizes)).toBeLessThanOrEqual(5_000);
    expect(skips[0]).toBe(SITEMAP_CHUNK_SIZE);
    expect(skips[1]).toBe(SITEMAP_CHUNK_SIZE + 5_000);
  });

  it('pages users by keyset after the first slice, so concurrent writes cannot repeat or skip rows', async () => {
    const { renderSectionBatches } = await import('@/lib/sitemap.server');
    const row = (i: number) => ({
      id: `u${String(i).padStart(6, '0')}`,
      handle: `h${i}`,
      updatedAt: new Date(0),
      followerCount: 100 - Math.floor(i / 1000),
    });
    let n = 0;
    prismaMock.user.findMany.mockImplementation(async ({ take }) =>
      Array.from({ length: take }, () => row(n++)),
    );
    const sizes: number[] = [];
    for await (const slice of renderSectionBatches('users', 1)!) sizes.push(slice.length);
    expect(sizes.reduce((a, b) => a + b, 0)).toBe(SITEMAP_CHUNK_SIZE);
    const calls = prismaMock.user.findMany.mock.calls.map((c) => c[0]);
    expect(calls[0].skip).toBe(0);
    expect(calls[0].orderBy).toEqual([{ followerCount: 'desc' }, { id: 'asc' }]);
    for (const c of calls.slice(1)) {
      expect(c.skip).toBeUndefined();
      const keyset = c.where.AND[1].OR;
      expect(keyset[0]).toEqual({ followerCount: { lt: expect.any(Number) } });
      expect(keyset[1]).toEqual({
        followerCount: expect.any(Number),
        id: { gt: expect.any(String) },
      });
    }
  });

  it('stops at the first short page', async () => {
    const { renderSectionBatches } = await import('@/lib/sitemap.server');
    prismaMock.rMHark.findMany.mockResolvedValueOnce(
      Array.from({ length: 3 }, (_, i) => ({
        id: `p${i}`,
        updatedAt: new Date(0),
        user: { handle: 'h' },
      })),
    );
    const out: number[] = [];
    for await (const s of renderSectionBatches('posts', 1)!) out.push(s.length);
    expect(out).toEqual([3]);
    expect(prismaMock.rMHark.findMany).toHaveBeenCalledTimes(1);
  });
});

describe('chunking', () => {
  it('splits a section into as many chunks as it needs', async () => {
    const { listSitemapChunks } = await import('@/lib/sitemap.server');
    prismaMock.user.count.mockResolvedValue(SITEMAP_CHUNK_SIZE * 2 + 1);
    const chunks = await listSitemapChunks();
    expect(chunks).toContain('/sitemaps/users.xml');
    expect(chunks).toContain('/sitemaps/users-2.xml');
    expect(chunks).toContain('/sitemaps/users-3.xml');
    expect(chunks).not.toContain('/sitemaps/users-4.xml');
  });

  it('warns rather than silently truncating when a section exceeds its cap', async () => {
    const { listSitemapChunks } = await import('@/lib/sitemap.server');
    const warn = vi.spyOn(console, 'warn').mockImplementation(() => {});
    prismaMock.user.count.mockResolvedValue(10_000_000);

    await listSitemapChunks();

    // A truncated sitemap is indistinguishable from a complete one, so the
    // shortfall has to say so somewhere.
    expect(warn).toHaveBeenCalledWith(expect.stringContaining('capped at'));
  });

  it('returns null for a section that does not exist', async () => {
    const { renderSection } = await import('@/lib/sitemap.server');
    expect(await renderSection('not-a-section', 1)).toBeNull();
  });

  it('returns empty past the end of a section rather than paging forever', async () => {
    const { renderSection } = await import('@/lib/sitemap.server');
    expect(await renderSection('users', 999)).toEqual([]);
  });
});

describe('visibility predicates', () => {
  it('asks only for users with a handle, posts, and no active ban', async () => {
    const { SITEMAP_SECTIONS } = await import('@/lib/sitemap.server');
    await SITEMAP_SECTIONS.users.page(0, 10);

    const where = prismaMock.user.findMany.mock.calls[0][0].where;
    expect(where.handle).toEqual({ not: null });
    expect(where.postCount).toEqual({ gt: 0 });
    expect(where.isBot).toBe(false);
    expect(where.OR).toEqual([{ bannedUntil: null }, { bannedUntil: { lt: expect.any(Date) } }]);
  });

  it('re-evaluates the ban cutoff per call', async () => {
    // A module-level `new Date()` would freeze this at process start, so a ban
    // that lapsed after boot would keep the profile out of the sitemap forever.
    const { SITEMAP_SECTIONS } = await import('@/lib/sitemap.server');
    vi.useFakeTimers();
    vi.setSystemTime(new Date('2026-01-01T00:00:00Z'));
    await SITEMAP_SECTIONS.users.page(0, 10);
    vi.setSystemTime(new Date('2026-06-01T00:00:00Z'));
    await SITEMAP_SECTIONS.users.page(0, 10);
    vi.useRealTimers();

    const first = prismaMock.user.findMany.mock.calls[0][0].where.OR[1].bannedUntil.lt;
    const second = prismaMock.user.findMany.mock.calls[1][0].where.OR[1].bannedUntil.lt;
    expect(second.getTime()).toBeGreaterThan(first.getTime());
  });

  it('reuses the shared public-post predicate, and excludes reposts', async () => {
    const { SITEMAP_SECTIONS } = await import('@/lib/sitemap.server');
    const { PUBLIC_POST_WHERE } = await import('@/lib/feed/rss.server');
    await SITEMAP_SECTIONS.posts.page(0, 10);

    const where = prismaMock.rMHark.findMany.mock.calls[0][0].where;
    // The RSS feeds and the sitemap must agree on what "public" means; this is
    // the one place that rule is written down.
    for (const [key, value] of Object.entries(PUBLIC_POST_WHERE)) {
      expect(where[key]).toEqual(value);
    }
    expect(where.originalId).toBeNull();
    expect(where.user).toEqual({ handle: { not: null }, isBot: false });
  });

  it('keeps community posts and private communities out, in both count and page', async () => {
    const { SITEMAP_SECTIONS } = await import('@/lib/sitemap.server');
    await SITEMAP_SECTIONS.posts.count();
    await SITEMAP_SECTIONS.posts.page(0, 10);
    for (const call of [
      prismaMock.rMHark.count.mock.calls[0][0],
      prismaMock.rMHark.findMany.mock.calls[0][0],
    ]) {
      expect(call.where.communityId).toBeNull();
      expect(call.where.audience).toBe('PUBLIC');
    }

    await SITEMAP_SECTIONS.community.count();
    expect(prismaMock.community.count.mock.calls[0][0]).toEqual({ where: { isPrivate: false, delistedAt: null } });
  });

  it('builds post URLs from the author handle, not the post author id', async () => {
    const { SITEMAP_SECTIONS } = await import('@/lib/sitemap.server');
    prismaMock.rMHark.findMany.mockResolvedValue([
      { id: 'abc', updatedAt: new Date(0), user: { handle: 'someone' } },
    ]);
    const entries = await SITEMAP_SECTIONS.posts.page(0, 10);
    // The handle form is what the permalink canonicalises to.
    expect(entries[0].loc).toBe('/u/someone/post/abc');
  });

  it('lists only public communities, personas, decks and tournaments', async () => {
    const { SITEMAP_SECTIONS } = await import('@/lib/sitemap.server');
    await SITEMAP_SECTIONS.community.page(0, 10);

    expect(prismaMock.community.findMany.mock.calls[0][0].where).toEqual({ isPrivate: false, delistedAt: null });
    expect(prismaMock.aiPersona.findMany.mock.calls[0][0].where).toEqual({ isPublic: true });
    expect(prismaMock.flashcardDeck.findMany.mock.calls[0][0].where).toEqual({ isPublic: true });
    expect(prismaMock.tournament.findMany.mock.calls[0][0].where).toEqual({
      visibility: 'public',
    });
  });

  it('lists only PUBLIC builds and finished vibe pages', async () => {
    const { SITEMAP_SECTIONS } = await import('@/lib/sitemap.server');
    // The section skips the build query entirely when the count is 0, so give
    // it something to page through.
    prismaMock.userBuild.count.mockResolvedValue(3);
    await SITEMAP_SECTIONS.builds.page(0, 10);

    expect(prismaMock.userBuild.findMany.mock.calls[0][0].where).toEqual({ visibility: 'PUBLIC' });
    // A page still generating has no screenshot and no final copy — the route
    // marks those `noindex`, so listing them would contradict the page.
    expect(prismaMock.vibePage.findMany.mock.calls[0][0].where).toEqual({ status: 'ready' });
  });

  it('pages builds and vibe pages as one continuous run', async () => {
    const { SITEMAP_SECTIONS } = await import('@/lib/sitemap.server');
    prismaMock.userBuild.count.mockResolvedValue(20);
    prismaMock.userBuild.findMany.mockResolvedValue([
      { slug: 'a', updatedAt: new Date(0) },
      { slug: 'b', updatedAt: new Date(0) },
    ]);

    // A chunk that starts inside the builds and runs past their end must pick
    // vibe pages up from their own offset 0, not from the chunk's offset.
    await SITEMAP_SECTIONS.builds.page(18, 10);

    expect(prismaMock.userBuild.findMany.mock.calls[0][0]).toMatchObject({ skip: 18, take: 10 });
    expect(prismaMock.vibePage.findMany.mock.calls[0][0]).toMatchObject({ skip: 0, take: 8 });
  });

  it('drops a job whose latest verification does not say it is live', async () => {
    // Google Jobs penalises a JobPosting whose listing has expired, so an
    // unverified row must not reach the sitemap even though it is `active`.
    const { SITEMAP_SECTIONS } = await import('@/lib/sitemap.server');
    prismaMock.ladderJob.findMany.mockResolvedValue([
      {
        id: 'live',
        lastVerifiedAt: new Date(0),
        lastCheckedAt: null,
        discoveredAt: new Date(0),
        verifications: [{ status: 'verified_active' }],
      },
      {
        id: 'stale',
        lastVerifiedAt: null,
        lastCheckedAt: null,
        discoveredAt: new Date(0),
        verifications: [{ status: 'dead' }],
      },
      {
        id: 'unchecked',
        lastVerifiedAt: null,
        lastCheckedAt: null,
        discoveredAt: new Date(0),
        verifications: [],
      },
    ]);

    const entries = await SITEMAP_SECTIONS.jobs.page(0, 10);
    expect(entries.map((e) => e.loc)).toEqual(['/rmhladder/jobs/live']);
  });

  it('lists only active home listings', async () => {
    const { SITEMAP_SECTIONS } = await import('@/lib/sitemap.server');
    await SITEMAP_SECTIONS.homes.page(0, 10);
    expect(prismaMock.homeListing.findMany.mock.calls[0][0].where).toEqual({ status: 'ACTIVE' });
  });

  it('lists only active med schools', async () => {
    const { SITEMAP_SECTIONS } = await import('@/lib/sitemap.server');
    await SITEMAP_SECTIONS.medschools.page(0, 10);
    expect(prismaMock.medSchool.findMany.mock.calls[0][0].where).toEqual({ active: true });
  });

  it('never queries a table without a visibility filter', async () => {
    const { SITEMAP_SECTIONS } = await import('@/lib/sitemap.server');
    for (const section of Object.values(SITEMAP_SECTIONS)) await section.page(0, 10);

    // `blogPost` and `album` are wholly public, so they are the only two
    // allowed to enumerate unfiltered.
    const unfiltered = Object.entries(prismaMock)
      .filter(([name]) => !['blogPost', 'album'].includes(name))
      .filter(([, model]) =>
        model.findMany.mock.calls.some((call) => !call[0] || call[0].where === undefined),
      )
      .map(([name]) => name);
    expect(unfiltered).toEqual([]);
  });
});

describe('pages with a URL per language', () => {
  it('lists every version as its own URL, each with the same hreflang links, and counts them all', async () => {
    const { SITEMAP_SECTIONS } = await import('@/lib/sitemap.server');
    const { alternatesFor, localizedPaths } = await import('@/lib/i18n/localized-paths');
    const { URL_LOCALES, withUrlLocale } = await import('@/lib/i18n/url-locale');
    const count = await SITEMAP_SECTIONS.pages.count();
    const entries = await SITEMAP_SECTIONS.pages.page(0, SITEMAP_CHUNK_SIZE);
    expect(entries).toHaveLength(count);
    expect(new Set(entries.map((e) => e.loc)).size).toBe(count);

    const byLoc = new Map(entries.map((e) => [e.loc, e]));
    for (const path of localizedPaths()) {
      for (const loc of [path, ...URL_LOCALES.map((l) => withUrlLocale(l, path))]) {
        expect(byLoc.get(loc)?.alternates, loc).toEqual(alternatesFor(path));
      }
    }
    expect(entries.filter((e) => e.alternates)).toHaveLength(localizedPaths().length * (URL_LOCALES.length + 1));
    // Paged in slices, nothing is lost or repeated.
    const half = Math.ceil(count / 2);
    const paged = [
      ...(await SITEMAP_SECTIONS.pages.page(0, half)),
      ...(await SITEMAP_SECTIONS.pages.page(half, half)),
    ];
    expect(paged).toEqual(entries);
  });

  it('writes the links in the xhtml namespace the urlset declares', async () => {
    const { renderUrlset, withLocalizedUrls } = await import('@/lib/sitemap');
    const xml = renderUrlset(withLocalizedUrls([{ loc: '/games' }, { loc: '/wallet' }]), 'https://rmhstudios.com');
    expect(xml).toContain('xmlns:xhtml="http://www.w3.org/1999/xhtml"');
    expect(xml).toContain('<loc>https://rmhstudios.com/es/games</loc>');
    expect(xml).toContain('<xhtml:link rel="alternate" hreflang="es" href="https://rmhstudios.com/es/games"/>');
    expect(xml).toContain('<xhtml:link rel="alternate" hreflang="x-default" href="https://rmhstudios.com/games"/>');
    expect(xml.split('<url>').at(-1)).toContain('/wallet</loc>\n  </url>');
  });
});
