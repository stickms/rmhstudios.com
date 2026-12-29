import { createRouter as createTanStackRouter, lazyRouteComponent, type ParsedLocation } from '@tanstack/react-router';
import type {} from '@/lib/route/arrival';
import { orbitTransitionTypes, orbitTransitionsSupported } from '@/lib/orbit-transition';
import { createIsomorphicFn } from '@tanstack/react-start';
import { dehydrate, hydrate, type DehydratedState } from '@tanstack/react-query';
import { makeQueryClient } from '@/lib/query/make-query-client';
import { routeTree } from './routeTree.gen';
import { preloadStudyPending } from '@/components/feed/study-pending-route';
import { heldBodyPending } from '@/components/ui/held-pending-route';
import { installNotFoundHeadGuard } from '@/lib/router/not-found-head';
import { installStyleTierPreload } from '@/lib/style-tier';
import { installWorlds } from '@/lib/worlds';
import { installHistoryTrail } from '@/lib/router/history-trail';
import { installChrome } from '@/lib/chrome/install';
import { installExplorePopGuard } from '@/lib/explore-pop-guard';
import appTierCss from '@/app/app-tier.css?url';
import { mintRequestCspNonce } from '@/lib/csp/nonce.server';
import { registerInternalReader } from '@/lib/route/route-query';
import { documentLocale } from '@/components/i18n/document-locale';

// The CSP nonce (redesign audit F5, docs/csp.md). On the server it is minted here,
// inside Start's request scope, by mintRequestCspNonce (which also sets the
// report-only header naming it, so header and markup agree); in the browser it is
// read back from the `<meta property="csp-nonce">` the router emits, so client-side
// tags carry the same value the server rendered. Browsers hide a script's nonce
// attribute after parsing, which is why the meta is the source of truth there.
//
// createIsomorphicFn, not a `typeof document` branch: Start's compiler drops the
// `.server()` half (and with it the `.server` import) from the client graph. A plain
// import of nonce.server here is denied by Start's import protection in `vite dev`,
// whose stub then fails to resolve, so the client router never loaded in dev (the
// production build masked it through stubServerFiles).
const cspNonce = createIsomorphicFn()
  .server((): string | undefined => mintRequestCspNonce())
  .client(
    (): string | undefined =>
      document.querySelector<HTMLMetaElement>('meta[property="csp-nonce"]')?.content || undefined,
  );

// A route loader's `contractQuery` runs the route's handler in-process on the server (lib/route/route-query.ts). The
// dispatcher imports the generated route table, so it is registered from here, the site, rather than imported by
// route-query, which is in the lib TypeScript project. The `.server()` half, and with it the import, is dropped from the
// client graph, as with the nonce above.
const registerServerReads = createIsomorphicFn()
  .server((): void =>
    registerInternalReader(async () => (await import('@/lib/api/internal-dispatch.server')).readInternal),
  )
  .client((): void => {});

// `getRouter()` runs once per client page load and once per SSR request. The
// style-tier preload is a browser-only, page-lifetime singleton, so it is
// installed here behind a latch rather than from a component effect.
let styleTierPreloadInstalled = false;
let historyTrailInstalled = false;
let chromeInstalled = false;
let orbitDepartureInstalled = false;
let routeAnnouncerInstalled = false;

// The default pending page, in its own chunk: it is drawn only after a navigation has waited 400ms (below), so it never
// needs to be in the entry every page parses before hydrating, where it and its skeleton primitives cost about 2.4 KB.
// The chunk is requested during hydration (getRouter, below), long before any navigation can have waited that long.
const RoutePending = lazyRouteComponent(() => import('@/components/ui/RoutePending'), 'RoutePending');
let routePendingRequested = false;

export function getRouter() {
  registerServerReads();
  const nonce = cspNonce();
  // One QueryClient per router: getRouter() runs per SSR request (so a request never
  // sees another's cache) and once per page load in the browser. Loaders seed it; the
  // router carries it across the wire (dehydrate/hydrate below).
  const queryClient = makeQueryClient();
  // Set when the address names the language (`/es/games`): the rewrite keeps the language out of the route tree, so
  // every route, link and redirect works in unprefixed paths (docs/translations.md).
  const localeDocument = documentLocale();
  // Explore's `~` modal answers Back and Forward across its own history entry before the router can hear them, and takes
  // `?explore` off an arriving address before the router reads it, so the page under it is never loaded again. Both
  // have to happen before the router exists (lib/explore-pop-guard.ts).
  if (typeof document !== 'undefined') installExplorePopGuard();
  // Read by the view transition's `types` below; set once the router exists (it cannot name itself in its own options).
  let ownEntrance: (to: ParsedLocation) => boolean = () => false;
  const router = createTanStackRouter({
    routeTree,
    context: { queryClient, localeDocument },
    rewrite: localeDocument?.rewrite,
    // `as never`: Start's serializability check reads `mutationKey: unknown[]` as possibly
    // unserializable. Query and mutation keys here are plain JSON arrays, and only queries are
    // dehydrated (paused mutations never exist during SSR), so the wire value is plain data.
    dehydrate: () => ({ queryState: dehydrate(queryClient) as never }),
    hydrate: (dehydrated: { queryState: DehydratedState }) => {
      hydrate(queryClient, dehydrated.queryState);
    },
    ...(nonce ? { ssr: { nonce } } : {}),
    scrollRestoration: true,
    // Jump, don't animate. globals.css sets `html { scroll-behavior: smooth }`
    // for in-page anchors, and with this option unset the router's reset
    // inherits it — so every navigation became an animated scroll to the top.
    // That animation is asynchronous: any touch/wheel input cancels it, and
    // content mounting mid-flight (skeleton → streamed loader data →
    // content-visibility feed cards) resizes the document under it, so slow
    // routes landed short of the top while fast ones looked fine. "instant"
    // makes the reset land in one frame, before paint.
    scrollRestorationBehavior: 'instant',
    // Preloads BOTH halves of a route on hover/focus, which is easy to miss:
    // the loader data *and* the route's JS chunk. TanStack Start compiles every
    // route's `component` to `lazyRouteComponent(() => import('./chunk'))`, and
    // `preloadRoute` → `loadMatches` → `loadRouteChunk` calls that component's
    // `.preload()`, which is the dynamic import — so Vite's own `__vitePreload`
    // emits the `<link rel="modulepreload">` for the chunk and its deps. A
    // hand-rolled modulepreload on the same intent signal (OPT-03 in
    // docs/archive/2026/optimization-ideas-2026-08-05.md) would duplicate this, so don't add
    // one without first re-checking that the compiled route options still use
    // `lazyRouteComponent`.
    // Orbit (lib/orbit-transition.ts): moving between the site's places turns the page round the planet, through a
    // typed view transition; `types` returns false (no transition) under Still, reduced motion, a rushing reader, or a
    // move that is not between two of the shell's places. Only where the browser has transition TYPES: without them
    // the router would run an untyped transition, a plain crossfade, on every navigation, games included.
    // A route that plays its own entrance (`staticData.ownEntrance`, lib/route/arrival.ts) is not swung in as well: the
    // page is swapped under a layer of its own colour instead (lib/orbit-dusk.ts).
    defaultViewTransition: orbitTransitionsSupported()
      ? {
          types: (info) => orbitTransitionTypes(info, ownEntrance(info.toLocation)),
        }
      : undefined,
    defaultPreload: 'intent',
    // Wait until a hover/focus is deliberate (50ms) before prefetching a route,
    // so brushing past links on a slow connection doesn't burn bandwidth.
    defaultPreloadDelay: 50,
    // Treat preloaded route data as fresh for 30s so an intent-preload followed
    // by the actual navigation doesn't fetch the same data twice.
    defaultPreloadStaleTime: 30_000,
    // When a route loader outruns the preload cache, fall back to a skeleton
    // instead of freezing the previous page. `defaultPendingMs` holds it back
    // long enough that fast navigations never flash the skeleton, and
    // `defaultPendingMinMs` keeps it up long enough to avoid a jarring blink
    // once it does show.
    //
    // The hold-back was 180ms, which is ONE round trip on a phone: a loader that
    // took 200ms put the skeleton up at 180 and then held it to 400 (the 220ms
    // minimum), so a page that was ready at 200ms appeared at 400. Measured on
    // `/explore` → a post (4× CPU, 100ms RTT) it fired on every open. Until
    // 400ms the click is already acknowledged — the press state, and
    // `NavigationProgress`'s bar from 90ms — so the old page stays put and the
    // new one replaces it directly, which is how a native app navigates; only a
    // genuinely slow load shows the skeleton (docs/archive/2026/performance-audit-2026-10-21.md
    // §Instant navigation).
    defaultPendingComponent: RoutePending,
    defaultPendingMs: 400,
    defaultPendingMinMs: 0,
  });

  // A 404 thrown by a nested loader: the server builds <head> only up to the
  // not-found boundary, the client's hydrate() builds it for every match, and a
  // <script> the server never sent fails hydration for the whole document —
  // wiping <html>'s pre-paint attributes. This applies the server's cut on the
  // client too. See lib/router/not-found-head.ts.
  installNotFoundHeadGuard(router.routesById);

  // A switch from a site page into a game or app needs the app-tier sheet;
  // start it alongside the route's chunk rather than after (lib/style-tier.ts).
  //
  // The viewport prefetcher (lib/viewport-prefetch) used to start here too. It
  // is started by the root route once the document has hydrated instead: armed
  // on `load` from here, it fired while the router was still in `hydrate()` on
  // a slow phone, and a preload issued before the server's matches are adopted
  // has nothing to reuse — it re-ran the root loader over the network, and
  // hydrate waited on those shared matches (+2.2s to interactive on slow 4G;
  // docs/archive/2026/performance-audit-2026-10-21.md §Home LCP).
  if (typeof document !== 'undefined' && !styleTierPreloadInstalled) {
    styleTierPreloadInstalled = true;
    installStyleTierPreload(router, appTierCss);
  }

  // Between the site and a game or app, a page load (lib/worlds.ts).
  if (typeof document !== 'undefined') installWorlds(router as unknown as Parameters<typeof installWorlds>[0]);

  // Which page each history entry holds, so a labelled back control can tell whether
  // stepping back reaches the page it names (lib/router/history-trail.ts): browser-only, once.
  if (typeof document !== 'undefined' && !historyTrailInstalled) {
    historyTrailInstalled = true;
    installHistoryTrail(router);
  }

  // After a navigation that changes the pathname: say the new page's name in the polite live region
  // and, after a keyboard-started one on the site tier, focus #main-content (lib/router/route-announce-client.ts).
  // Imported on demand, so its ~1.6 KB stays out of the entry every page parses before hydrating (B5): the chunk is
  // requested here, during hydration, and the first load is never announced anyway (the browser announces it), so
  // the only navigations it could miss are ones made before a small chunk arrives.
  if (typeof document !== 'undefined' && !routeAnnouncerInstalled) {
    routeAnnouncerInstalled = true;
    // A navigation resolved before the chunk arrives is remembered here (one function, no import) and announced once
    // on install; the recorder stops at that point and the announcer's own subscription takes over.
    let before: { fromLocation?: { pathname: string }; toLocation: { pathname: string } } | null = null;
    const stopRecording = router.subscribe('onResolved', (event) => {
      if (event.fromLocation?.pathname !== event.toLocation.pathname) before = event;
    });
    void import('@/lib/router/route-announce-client').then(({ installRouteAnnouncer }) => {
      stopRecording();
      installRouteAnnouncer(router, undefined, before);
    });
  }

  if (typeof document !== 'undefined' && !routePendingRequested) {
    routePendingRequested = true;
    void RoutePending.preload?.();
    // Route-level pending views are lazy too, and one that suspends falls through to the root's RoutePending, outside
    // the shell (a blank page and a ring). A link's hover, focus or touchstart loads its route's pending view, but
    // router.navigate from code, the palette and redirects do not, so they load here with the default one.
    // heldBodyPending is in RoutePending's own chunk; StudyPending is a small chunk of its own.
    void heldBodyPending.preload?.();
    void preloadStudyPending();
  }

  // The orbit turn starts at the click, not after the next page has loaded, and the next page renders under the turn's
  // snapshots rather than inside the transition's held frame (lib/orbit-turn.ts). Its own chunk, off the entry.
  if (typeof document !== 'undefined' && !orbitDepartureInstalled) {
    orbitDepartureInstalled = true;
    void import('@/lib/orbit-turn').then(({ installOrbitTurn }) =>
      installOrbitTurn(router as unknown as Parameters<typeof installOrbitTurn>[0], (to) =>
        ownEntrance(to as ParsedLocation),
      ),
    );
  }

  // Steel 4.3: chrome reflections load at idle, on pages that have a chrome element.
  if (typeof document !== 'undefined' && !chromeInstalled) {
    chromeInstalled = true;
    installChrome(router);
  }

  ownEntrance = (to) => router.matchRoutes(to).some((m) => m.staticData?.ownEntrance?.(m.search) === true);
  return router;
}

declare module '@tanstack/react-router' {
  interface Register {
    router: ReturnType<typeof getRouter>;
  }
}
