// Nitro startup plugin — warms each web worker's hot path so the FIRST request
// after a (re)deploy or restart doesn't pay every cold cost at once.
//
// WHY PER-WORKER: production runs NITRO_PRESET=node-cluster with
// NITRO_CLUSTER_WORKERS>1, and every worker has its OWN heap, connection pool,
// and in-process caches. The blue/green deploy health-gate curls `/` once
// (deploy/hotswap-web.sh), which only warms whichever worker answered — the
// others stay cold, so the first user routed to them re-pays the full cold cost.
// This plugin runs in every worker, priming them all.
//
// SAFETY: everything here is best-effort and fire-and-forget. It must never block
// the worker from accepting connections, and any failure (e.g. the DB isn't
// reachable yet) simply leaves that cache cold — exactly the pre-warmup behavior,
// no worse. Imports are RELATIVE (not `@/` aliased) because Nitro plugin modules
// don't reliably resolve the tsconfig path aliases; they still resolve to the
// same absolute files as the request handlers, so the warmed singletons
// (the cached() L1, the Prisma pool) are the ones requests read.

/**
 * The pages rendered once at boot (anonymous, in-process). `/` is the one that matters: it loads the router, the route
 * table, the shell and the i18n runtime, which is where a cold first render spends its time. The rest are the other
 * heavily entered public pages, cheap once `/` has run; each is a different lazy route module to load and compile.
 */
export const WARM_PAGES = ['/', '/games', '/news', '/terms'] as const;

type AppFetch = (request: Request) => Response | Promise<Response>;

/**
 * Render `paths` through the app's own handler, one at a time, and drop the bodies.
 *
 * Why: the data warm-up below primes the caches, but the FIRST render in a fresh process still has to load and JIT the
 * server bundle (about 8 MB of route code), and nothing paid for that before a visitor did. Measured on a production
 * build, first request after boot: `/` 1.0 s with the data warmed and 2.0 s racing it, against 19 ms for the second.
 * Every worker has its own heap, so the deploy's single health probe only ever warmed one of them.
 *
 * Best-effort like the rest of this file: a failing page (DB not up yet, a route error) is skipped, never thrown, and
 * leaves that page exactly as cold as before. Sequential on purpose, so boot never runs more than one render at a time.
 * Returns how many pages answered, for the tests.
 */
export async function warmPages(fetchApp: AppFetch, paths: readonly string[] = WARM_PAGES): Promise<number> {
  let ok = 0;
  for (const path of paths) {
    try {
      const res = await fetchApp(
        new Request(`http://localhost${path}`, { headers: { accept: 'text/html', host: 'localhost' } }),
      );
      // Read the whole body: the document streams, and the work is not done until the last chunk.
      await res.arrayBuffer();
      if (res.status < 500) ok++;
    } catch {
      // Leave this page cold.
    }
  }
  return ok;
}

export default function warmupPlugin(nitroApp?: { fetch?: AppFetch }) {
  // Do NOT await — let the worker start serving immediately. Warming races the
  // first request and usually wins; even when it loses, it is opening the same
  // pool / evaluating the same modules that request would anyway.
  void warm(nitroApp?.fetch ? nitroApp.fetch.bind(nitroApp) : undefined);
}

async function warm(fetchApp?: AppFetch): Promise<void> {
  // 1. Open the Prisma pg pool now, so the first DB-touching request doesn't pay
  //    the TCP + TLS + auth handshake (the pool otherwise connects lazily).
  try {
    const { prisma } = await import('../../lib/prisma.server');
    await prisma.$connect();
  } catch {
    // The pool still opens lazily on the first real query.
  }

  // 2. Prime the anonymous homepage assembly. getTimeline (anon For-You first
  //    page) and getSidebarData populate the exact L1(+L2) cache keys the landing
  //    page reads (see app/routes/_site/index.tsx), so the first anon visitor —
  //    and the deploy's `/` health probe — hit warm caches instead of running the
  //    full ~32-query timeline assembly + sidebar scans cold.
  try {
    const [{ getTimeline }, { getSidebarData }] = await Promise.all([
      import('../../lib/feed/timeline'),
      import('../../lib/sidebar-data'),
    ]);
    await Promise.all([
      // Same params (and therefore same cache key) as the anon homepage: For-You,
      // filter all, first page, limit 15, no viewer.
      //
      // `limit` IS part of the cache key (lib/feed/timeline.ts keys on it and
      // neither path clamps or normalises it), so this number is not cosmetic:
      // while it said 20 and app/routes/_site/index.tsx asked for 15, warmup
      // primed `timeline:anon:v2:first:20` and the landing page read
      // `timeline:anon:v2:first:15` — a key nothing had written. The warmup ran,
      // reported success, and the first anon visitor still paid the full cold
      // timeline assembly. Keep the two in step; there is no alias between them.
      getTimeline({
        userId: null,
        surface: 'foryou',
        filter: 'all',
        cursor: null,
        limit: 15,
        search: null,
      }).catch(() => {}),
      // getRequestSession() returns null with no active request, so this resolves
      // the anonymous sidebar (the global-keyed userBuilds/blogPosts/recommendPool
      // caches), which is what a signed-out landing gets.
      getSidebarData().catch(() => {}),
    ]);
  } catch {
    // Best-effort — leave the caches cold on failure.
  }

  // 3. Render the hottest public pages once, so the server bundle is loaded and compiled before the first visitor.
  //    Production only: in dev every page is compiled on demand anyway and this would only slow startup.
  if (fetchApp && process.env.NODE_ENV === 'production' && process.env.WARMUP_RENDER !== '0') {
    await warmPages(fetchApp);
  }
}
