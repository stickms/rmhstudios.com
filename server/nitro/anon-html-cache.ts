// Nitro startup plugin — makes ANONYMOUS, default-locale HTML edge-cacheable so
// Cloudflare can serve signed-out traffic without a full origin SSR render each
// time (perf audit §1.2 / §5.4, optimization ideas OPT-43), and keeps
// AUTHENTICATED HTML out of every shared cache without costing those visitors
// the back/forward cache (OPT-30). Registered in vite.config.ts under
// nitro({ plugins: [...] }), same mechanism as security-headers.ts.
//
// SAFETY MODEL — this plugin only sets response headers; it never caches
// anything by itself:
//   * Cloudflare does NOT cache text/html by default, so these headers are
//     INERT until the matching Cache Rule is created (deploy/apply-cloudflare-
//     cache-rules.sh). Shipping the plugin alone changes nothing observable —
//     and that script's HTML rule is currently scoped to `/`, so widening the
//     allowlist here is a no-op at the edge until the rule is widened to match.
//     The origin is still the final gate on what may be stored, so the two lists
//     failing open (edge narrower than origin) is the safe direction.
//   * It marks a response `public` (shared-cacheable) ONLY when the request is
//     unambiguously an anonymous, default-locale document GET for an allowlisted
//     path — no session cookie AND no locale-preference cookie. Everything else
//     that could be personalized is force-marked private (when authenticated) or
//     simply left untouched (origin-rendered every time).
//   * `max-age=0` keeps BROWSERS from caching it (so a user who signs in never
//     sees their own stale anon copy); only `s-maxage` (shared caches = the CF
//     edge) applies. The client's live SSE stream backfills new posts, so a few
//     seconds of edge staleness is invisible.
//
// The Cloudflare rule (see the deploy script) must ALSO bypass cache when a
// session or `rmh-lang` cookie is present and RESPECT the origin's Cache-Control
// — so the narrow gate below is what actually decides what the edge stores.
//
// LANGUAGE: a cookie-less request renders in the locale its Accept-Language
// resolves to (app/routes/__root.tsx), and the edge cache key does not carry that
// header (an Enterprise custom cache key would). So only a request that resolves
// to the DEFAULT locale may produce the shared copy: any other one is rendered
// privately and never stored, or one scripted `Accept-Language: ar` request per
// TTL would serve every signed-out visitor at that PoP an Arabic page (security
// audit 2026-12). The remaining tradeoff is the harmless direction: a non-English
// visitor can be HANDED the cached English copy on a HIT until choosing a
// language sets `rmh-lang`, which bypasses the cache thereafter.
//
// LANGUAGE IN THE ADDRESS: `/es/games` is the Spanish page for everyone (docs/translations.md), so there
// the request's language does not matter and the edge key needs nothing: the language is in the URL. What must hold is
// that the stored copy IS Spanish. The render says which language it came out in (`Content-Language`, set by
// app/routes/__root.tsx), and a page is shared only when that is the language its address promises: a `/es` page whose
// catalog failed to load rendered in English, and is not kept. The same test holds an unprefixed page to English.
//
// NON-HTML: a JSON / API / server-function response that may carry a viewer's
// data and names no `Cache-Control` gets `private, no-store` here (see
// `privateFallbackCacheControl`), so no CDN rule can store it under a URL an
// attacker chose (web cache deception).

/**
 * AUTHENTICATED HTML — never shared, never stale, still bfcache-eligible.
 *
 * This used to be `private, no-store`, which was correct about privacy and
 * catastrophic for navigation. `no-store` and `no-cache` sound like synonyms and
 * are not:
 *
 *   * `no-store` — "do not write this response to ANY storage." Chrome and
 *     Firefox additionally treat it, on a MAIN DOCUMENT response, as an opt-out
 *     of the back/forward cache: the whole live page (DOM + JS heap + scroll
 *     position) is thrown away on navigation, so every Back press by a signed-in
 *     user pays a full round trip and a full re-render. It is the single most
 *     cited bfcache disqualifier.
 *   * `no-cache` — "you may store it, but you must REVALIDATE with the origin
 *     before reusing it." Nothing is served without the origin agreeing to it.
 *
 * So `private, no-cache, max-age=0, must-revalidate` keeps every privacy
 * property the old header had:
 *   * `private` — a SHARED cache (the Cloudflare edge, any corporate proxy) is
 *     forbidden from storing the response at all. That is the property that
 *     actually protects one user's personalized shell from another user, and it
 *     is untouched.
 *   * `no-cache` + `max-age=0` — the browser's own HTTP cache may hold a copy but
 *     may never reuse it without revalidating, so a signed-out (or signed-in-as-
 *     someone-else) request can't be answered from a previous user's document.
 *   * `must-revalidate` — belt and braces: forbids serving a stale entry even if
 *     the origin is unreachable.
 *
 * What it gives back is bfcache eligibility. bfcache is not an HTTP cache: it is
 * an in-memory snapshot of the live page, scoped to one tab's session history,
 * torn down on same-tab logout navigation and never shared with another origin,
 * user, or process. Nothing here is written to disk for a shared cache to find,
 * so the exposure surface is the same one the tab already has while the page is
 * simply open in it.
 *
 * Verify with DevTools → Application → Back/forward cache → "Test back/forward
 * cache" while signed in; it must report the page was restored, and a `curl -I`
 * on an authenticated document must show this string and no `no-store`.
 */
const AUTHENTICATED_CACHE_CONTROL = 'private, no-cache, max-age=0, must-revalidate';

// Shared with security-headers.ts: both plugins hook `response`, and both need
// the headers of the response that is actually being sent.
import { responseHeaders } from './security-headers';
import { dataSaverFromRequest } from '../../lib/data-saver-request';
import { resolveLocale } from '../../lib/i18n/resolve';
import { DEFAULT_LOCALE } from '../../lib/i18n/config';
import { stripUrlLocale, urlLocaleOf, withUrlLocale } from '../../lib/i18n/url-locale';

/**
 * Exact paths whose HTML is byte-identical for every signed-out, default-locale
 * visitor and therefore safe to share at the edge. Keep this list audited —
 * never add a path you have not read the route file for, and never add one that
 * varies per anon visitor.
 *
 * Each entry below, with the route file that justifies it:
 *
 *   `/`             app/routes/_site/index.tsx — the shared For-You feed for
 *                   anon (the origin already caches that assembly).
 *   `/games`        app/routes/games.tsx + games/_library/index.tsx — the library
 *                   shell and its Home. The layout loader (`fetchRecents`) DOES
 *                   read the session, but only to list the viewer's recents: it
 *                   returns `[]` for anyone without one, so the anonymous render
 *                   is the same bytes for everyone (the rail is the pure
 *                   `listCuratedBuilds()` catalog, Home's shelf the first eight
 *                   titles A-Z; no randomness, no per-viewer branch). Re-audit if
 *                   either loader ever returns anything for a signed-out visitor.
 *   `/news`         app/routes/_site/news/index.tsx — its loader is
 *                   `getNewsFront()` (one page of RMH News headlines for the URL's
 *                   category, search and page), viewer-independent: it takes no
 *                   session. A summary is fetched by the browser after paint, so a
 *                   cached article page never pins a missing one.
 *   `/library`      app/routes/_site/library/index.tsx — five parallel loaders,
 *                   three of which DO resolve a session. Every one collapses to
 *                   the public variant when there isn't one: `listAllBooks()`
 *                   filters `hidden: false` (the admin view is a separate
 *                   `listAllBooksForAdmin()` fetched client-side),
 *                   `listCollectionsView(null)` filters `hidden: false` and
 *                   resolves no per-viewer edit rights, and `fetchPlaylists`
 *                   returns `null` outright for a signed-out visitor. This is
 *                   the entry to re-audit first if this list ever goes wrong.
 *   `/rmh-research/reports/optimization` app/routes/rmh-research/reports/optimization.tsx — static `OptimizationPage`.
 *   `/security`     app/routes/_site/security.tsx — static `SecurityPage`.
 *   `/privacy`      app/routes/_site/privacy.tsx ┐ all four are `LegalLayout` +
 *   `/terms`        app/routes/_site/terms.tsx   │ literal `t()` strings, no
 *   `/cookies`      app/routes/_site/cookies.tsx │ loader and no session.
 *   `/copyright`    app/routes/_site/copyright.tsx ┘
 *
 * Deliberately NOT here:
 *   `/apps`  — app/routes/_site/apps/index.tsx throws `redirect({ to: '/games',
 *              search: { kind: 'app' } })` in `beforeLoad`: a 3xx, and apps now
 *              live in the `/games` library.
 *   `/blog`  — app/routes/_site/blog/index.tsx throws `redirect({ to:
 *              '/library' })` in `beforeLoad`. It is a 3xx with no HTML body, so
 *              the content-type gate below would skip it anyway.
 *   `/about` — no such route exists.
 *
 * Ad units are not a hazard here even though several of these pages mount one:
 * `hooks/useAdsEnabled` returns `enabled: false` on the server and on the first
 * client render by design, so an `<AdSlot>` contributes nothing to the SSR HTML.
 *
 * Exported so `lib/__tests__/anon-html-cache.test.ts` can hold every entry to a
 * real, non-redirect route file — the `/blog` trap above, caught automatically.
 */
export const CACHEABLE_ANON_PATHS = new Set<string>([
  '/',
  '/games',
  '/news',
  '/library',
  '/rmh-research/reports/optimization',
  '/security',
  '/privacy',
  '/terms',
  '/cookies',
  '/copyright',
]);

/**
 * Prefixes whose CONTENT pages are equally invariant. Kept separate from the
 * exact set because a prefix match is a much bigger promise: every current AND
 * FUTURE path under it must be anon-invariant, and nobody adding a route thinks
 * about this file. Only add a prefix whose entire route subtree you have read.
 *
 *   `/blog/` subtree, in full:
 *     app/routes/_site/blog/$slug.tsx     — `getPostBySlug()`; the session is read
 *                                           only to let an ADMIN see a draft, and
 *                                           that needs a session cookie, which
 *                                           this cache bypasses (an admin's draft
 *                                           view also sets `private, no-store`;
 *                                           an anonymous request sees live Logs
 *                                           only). The only client-side fetch is
 *                                           `<ArticleTakeaways>`, which is not
 *                                           part of the SSR HTML.
 *     app/routes/blog.rss[.]xml.ts        — `/blog/rss.xml`, served as XML, so
 *                                           the text/html gate skips it.
 *
 *   `/news/` subtree, in full:
 *     app/routes/news.$slug.tsx           — `getNewsArticleBySlug()`, no session
 *                                           read anywhere in the route.
 *     app/routes/news.rss[.]xml.ts        — `/news/rss.xml`, XML, skipped.
 *
 * Deliberately NOT here: `/games/`. Its subtree (`games/_library/$gameId.tsx` and
 * `games/_library/$gameId_.guides.$guideId.tsx`) IS anon-invariant today — every
 * query takes a `viewerId` that is `null` for anon, and `listGuides`/`getGuide`
 * then return published rows only. But the pages are built out of live
 * user-generated reviews and guides rather than article content, so the long
 * article TTL below is the wrong shape for them, and `/games/$gameId/guides/new`
 * is a session-gated editor sitting inside the same prefix. Cache those only
 * with a deliberate, separately-tuned rule.
 */
export const CACHEABLE_ANON_PREFIXES: readonly string[] = ['/blog/', '/news/'];

/**
 * The pages above that also have a URL per language (`/es/games`). Named one by one, like the list they come from:
 * a page added to `lib/i18n/localized-paths.ts` is not cached until someone has read it. A `/es` page renders from the
 * same loaders as the English one, so an entry needs no audit beyond its own above, but it must be in both lists, and
 * the Cloudflare rule names each address (lib/__tests__/anon-html-cache.test.ts holds all three).
 */
export const CACHEABLE_LOCALIZED_PATHS: ReadonlySet<string> = new Set([
  '/',
  '/games',
  '/library',
  '/privacy',
  '/terms',
  '/cookies',
  '/copyright',
]);

/** Shared-cache freshness (s) — matches the anon feed assembly TTL. */
const S_MAXAGE = 30;
/** Serve-stale-while-revalidating window (s) at the shared cache. */
const SWR = 120;

/**
 * Article-type content changes on publish, not on a timer, so it gets a much
 * longer edge TTL — and a full day of `stale-while-revalidate` so a cold PoP
 * still answers instantly and refreshes in the background.
 *
 * The cost of the longer window is that publishing a post can take up to
 * `ARTICLE_S_MAXAGE` to appear for signed-out readers at an already-warm PoP;
 * a purge-by-URL on publish is the fix (OPT-43 gotcha 3), not a shorter TTL.
 */
const ARTICLE_S_MAXAGE = 300;
const ARTICLE_SWR = 86_400;

/**
 * True if the Cookie header carries a Better Auth session. Better Auth names its
 * cookies `better-auth.session_token` / `better-auth.session_data` (plus
 * `__Secure-`/`__Host-` prefixes under HTTPS), so a `session_token` /
 * `session_data` substring is a reliable "this request may be authenticated"
 * signal. When in doubt we treat the request as authenticated (never cache).
 */
function isAuthenticated(cookieHeader: string | null | undefined): boolean {
  if (!cookieHeader) return false;
  return cookieHeader.includes('session_token') || cookieHeader.includes('session_data');
}

/**
 * True if the visitor has an explicit locale preference cookie (`rmh-lang`).
 * These pages SSR in that locale, so a locale-preference request must NOT share
 * the default-locale edge entry.
 */
function hasLocalePreference(cookieHeader: string | null | undefined): boolean {
  if (!cookieHeader) return false;
  return cookieHeader.includes('rmh-lang=');
}

/** True if the visitor's page is rendered with their own fonts (`rmh-fonts`): the HTML is theirs, like a locale. */
function hasAppearancePreference(cookieHeader: string | null | undefined): boolean {
  if (!cookieHeader) return false;
  return cookieHeader.includes('rmh-fonts=');
}

/**
 * True if the visitor holds the first-visit CSS cookie (`rmh-css`, lib/critical-css): their page is the one with plain
 * stylesheet links, while a cookie-less visitor's is the one with the CSS inline. Two renders of one URL, so the edge must
 * not hold the returning visitor's and hand it to a first-time one (or the reverse). A custom cache key on the cookie is
 * Enterprise-only, so, like a locale or fonts cookie, holding it bypasses the shared cache instead.
 */
function hasCssCookie(cookieHeader: string | null | undefined): boolean {
  if (!cookieHeader) return false;
  return cookieHeader.includes('rmh-css=');
}

/**
 * The shared-cache policy for an allowlisted anonymous path, or `null` when the
 * path is not allowlisted at all. Exact matches win; prefixes are the fallback,
 * so a future exact entry can always override a prefix's TTL.
 */
export function anonCachePolicy(pathname: string): string | null {
  const urlLocale = urlLocaleOf(pathname);
  if (urlLocale) {
    const page = stripUrlLocale(pathname);
    // Only the one spelling: `/es/`, `/es//games` and the like redirect or 404, and are nobody's cache entry.
    return CACHEABLE_LOCALIZED_PATHS.has(page) && withUrlLocale(urlLocale, page) === pathname
      ? anonCachePolicy(page)
      : null;
  }
  if (CACHEABLE_ANON_PATHS.has(pathname)) {
    return `public, max-age=0, s-maxage=${S_MAXAGE}, stale-while-revalidate=${SWR}`;
  }
  if (CACHEABLE_ANON_PREFIXES.some((prefix) => pathname.startsWith(prefix))) {
    return `public, max-age=0, s-maxage=${ARTICLE_S_MAXAGE}, stale-while-revalidate=${ARTICLE_SWR}`;
  }
  return null;
}

export interface CacheDecision {
  /** The `Cache-Control` value to apply. */
  value: string;
  /**
   * `true` when the value opens the response to a SHARED cache. Only a shared
   * decision defers to a policy a route already set for itself; the private one
   * always overwrites, because nothing downstream may weaken it.
   */
  shared: boolean;
}

/**
 * The full header decision for one document response, exported so the safety
 * model is testable without a Nitro app (lib/__tests__/anon-html-cache.test.ts).
 * `null` means "leave the response alone" — origin-rendered every time.
 */
export function decideCacheControl(
  pathname: string,
  cookieHeader: string | null | undefined,
  saveDataHeader?: string | null,
  acceptLanguage?: string | null,
  contentLanguage?: string | null,
): CacheDecision | null {
  // Authenticated → guarantee no shared cache ever stores this personalized
  // HTML. Defense-in-depth beneath the edge rule's cookie bypass. Checked first
  // so no allowlist entry can ever be reached with a session present.
  if (isAuthenticated(cookieHeader))
    return {
      value: AUTHENTICATED_CACHE_CONTROL,
      shared: false,
    };
  // A data-saver render (the visitor's setting, or the browser's `Save-Data`)
  // carries smaller images than the default page, so it must never be the copy a
  // shared cache hands to everyone else. Private, like a signed-in document, on
  // every path: the edge rule bypasses these requests too, but the origin is the
  // gate that holds even before that rule is applied (lib/data-saver-request.ts).
  if (dataSaverFromRequest(cookieHeader, saveDataHeader))
    return {
      value: AUTHENTICATED_CACHE_CONTROL,
      shared: false,
    };
  // A locale-preference anon visitor is left origin-rendered so they get their
  // language rather than the default-locale edge entry.
  if (hasLocalePreference(cookieHeader)) return null;
  // Likewise a reader's chosen fonts: the server renders them into the page (lib/appearance/fonts.ts), so that reader
  // gets their own render, never the shared default (owner, 2026-11-23). The appearance sync switch is not here: a
  // signed-out page never reads it, and a signed-in one is already private.
  if (hasAppearancePreference(cookieHeader)) return null;
  // And a returning visitor's plain-link render (see hasCssCookie).
  if (hasCssCookie(cookieHeader)) return null;
  const policy = anonCachePolicy(pathname);
  if (!policy) return null;
  // A cookie-less page renders in the locale its Accept-Language resolves to
  // (same resolver as app/routes/__root.tsx), and the edge key does not carry the
  // header. Only the default-locale render may be the shared copy. Any other one is
  // marked private EXPLICITLY rather than left alone: the edge HTML rule still
  // matches this request, and a response with no Cache-Control would fall back to
  // the CDN's default TTL there.
  //
  // Where the address names the language, the header decides nothing. Either way the render itself has the last word:
  // `contentLanguage` is what the document says it was rendered in. An unprefixed document that does not say (the
  // island pages build their own) is held to the header alone; a prefixed one that does not say is never shared.
  const urlLocale = urlLocaleOf(pathname);
  const rightLanguage = urlLocale
    ? contentLanguage === urlLocale
    : resolveLocale({ cookie: null, acceptLanguage }) === DEFAULT_LOCALE &&
      (!contentLanguage || contentLanguage === DEFAULT_LOCALE);
  if (!rightLanguage)
    return {
      value: AUTHENTICATED_CACHE_CONTROL,
      shared: false,
    };
  return {
    value: policy,
    shared: true,
  };
}

/**
 * The `Cache-Control` for a NON-HTML response that named none of its own, or `null`
 * to leave it alone.
 *
 * A response with no `Cache-Control` is not uncacheable: a CDN rule that makes its
 * URL cache-eligible stores it for the CDN's default TTL. So anything that may carry
 * a viewer's data (any request with a session cookie, and every API or server
 * function response, whose callers may authenticate some other way) is marked
 * `private` here, as a backstop beneath `defineHandler`'s own default. Covers what
 * the wrapper does not: Better Auth's `/api/auth/*` (list-sessions returns raw
 * session tokens with no header), TanStack server functions and raw route files.
 *
 * `private, no-cache` instead of `no-store` when the response carries an `ETag`, so
 * the browser keeps the copy it revalidates. Build assets are never touched: their
 * route rule always sets the immutable header, and their errors are handled above.
 */
export function privateFallbackCacheControl(
  pathname: string,
  cookieHeader: string | null | undefined,
  responseHeaders: Pick<Headers, 'get'>,
): string | null {
  if (responseHeaders.get('Cache-Control')) return null;
  if (pathname.startsWith('/assets/')) return null;
  const mayBePersonal =
    isAuthenticated(cookieHeader) || pathname.startsWith('/api/') || pathname.startsWith('/_serverFn/');
  if (!mayBePersonal) return null;
  return responseHeaders.get('ETag') ? 'private, no-cache' : 'private, no-store';
}

/**
 * A hashed build asset that was NOT served (404, or any other error status)
 * must never be cached.
 *
 * Nitro stamps the `/assets/**` route rule's `public, max-age=31536000,
 * immutable` onto the response BEFORE it knows whether the file exists, so a
 * missing chunk answers 404 (an HTML page on the nitro beta, a small JSON body
 * since the RC) carrying a one-year immutable header.
 * Cloudflare's `/assets/` cache rule uses `respect_origin`, so it stores that
 * 404 (observed in production: `cf-cache-status: MISS` then `HIT` with a rising
 * `Age` on a deleted chunk), and browsers keep it too. One request that lands
 * on a container that lacks the chunk — the old build after a blue/green flip,
 * a stale tab, a rollout race — then pins a "this chunk does not exist" answer
 * for that URL at that edge for a year, and every later lazy import of it fails
 * with "Expected a JavaScript module script" -> the "Something went wrong" page.
 */
/**
 * True when the response's ENFORCED Content-Security-Policy authorises scripts by nonce.
 *
 * A nonce is only worth anything if it cannot be known before the response is sent. A
 * shared cache replays one response, nonce and all, to every visitor for the whole
 * `s-maxage` + `stale-while-revalidate` window (150 s for the index pages, a day for
 * articles), and anyone can read it by fetching the page. So such a response must be
 * rendered per request: the plugin leaves it without a shared policy.
 *
 * Today the nonce policy ships Report-Only (lib/csp/nonce.server.ts, docs/csp.md) and the
 * enforced policy carries no nonce, so this returns false and anonymous pages stay
 * cacheable. It exists so that turning enforcement on cannot quietly ship a shared nonce:
 * the edge cache stops, visibly (synthetic-perf and the cache hit rate), until cacheable
 * documents move to a hash-only policy (third-pass audit, RT3).
 */
export function carriesEnforcedNonce(headers: Pick<Headers, 'get'>): boolean {
  return /'nonce-/.test(headers.get('Content-Security-Policy') ?? '');
}

export function isUncacheableAssetError(pathname: string, status: number | undefined): boolean {
  return pathname.startsWith('/assets/') && typeof status === 'number' && status >= 400;
}

export default function anonHtmlCachePlugin(nitroApp: {
  hooks: {
    hook: (name: string, fn: (res: unknown, event: unknown) => void) => void;
  };
}): void {
  nitroApp.hooks.hook('response', (res: unknown, event: unknown) => {
    try {
      const req = (
        event as {
          req?: {
            url?: string;
            method?: string;
            headers?: Headers;
          };
        }
      )?.req;
      // Must read the headers off `res`, not `event.res` — see the note on
      // `responseHeaders`. Reading `event.res` inside a `response` hook builds a
      // brand-new detached response object, so every header set on it was
      // silently dropped and this plugin never marked anything cacheable.
      const headers = responseHeaders(res, event);
      if (!req || !headers || typeof headers.set !== 'function' || typeof headers.get !== 'function') {
        return;
      }

      // Failed asset lookups first: they are `text/html` 404s, so they would
      // otherwise fall to the content-type gate below and keep the immutable
      // header the `/assets/**` route rule gave them.
      try {
        const assetPath = new URL(req.url ?? '/', 'http://localhost').pathname;
        if (
          isUncacheableAssetError(
            assetPath,
            (
              res as {
                status?: number;
              }
            )?.status,
          )
        ) {
          headers.set('Cache-Control', 'no-store');
          return;
        }
      } catch {
        /* fall through to the document gate */
      }

      let pathname = '';
      try {
        pathname = new URL(req.url ?? '/', 'http://localhost').pathname;
      } catch {
        return;
      }
      const cookie = req.headers?.get?.('cookie') ?? null;

      // The shared policy below only ever touches document (HTML) responses —
      // never assets/API/JSON. This is also what keeps the RSS feeds under the
      // `/blog/` and `/news/` prefixes out of the allowlist. A non-HTML response
      // only ever gains the private backstop, and only when it named no policy.
      const contentType = headers.get('content-type') || '';
      if (!contentType.includes('text/html')) {
        const fallback = privateFallbackCacheControl(pathname, cookie, headers);
        if (fallback) headers.set('Cache-Control', fallback);
        return;
      }

      // Document renders are GETs; treat a missing method as GET, never cache
      // non-GET/HEAD.
      const method = (req.method || 'GET').toUpperCase();
      if (method !== 'GET' && method !== 'HEAD') return;

      const decision = decideCacheControl(
        pathname,
        cookie,
        req.headers?.get?.('save-data') ?? null,
        req.headers?.get?.('accept-language') ?? null,
        headers.get('Content-Language'),
      );
      if (!decision) {
        // Not a page the shared policy governs. An HTML answer from an API or
        // server-function URL (an OAuth error page, a confirmation) still gets the
        // private backstop when it named no policy; anything else is left alone.
        const fallback = privateFallbackCacheControl(pathname, cookie, headers);
        if (fallback) headers.set('Cache-Control', fallback);
        return;
      }

      if (!decision.shared) {
        headers.set('Cache-Control', decision.value);
        return;
      }

      // Anonymous, default-locale, allowlisted path — and only if the route
      // didn't already set its own policy, which always wins.
      // A response whose ENFORCED policy names a nonce is never handed to a shared
      // cache: see carriesEnforcedNonce.
      if (carriesEnforcedNonce(headers)) return;
      if (!headers.get('Cache-Control')) {
        headers.set('Cache-Control', decision.value);
        // Backstop for compliant shared caches that key on it; the edge rule's
        // cookie bypass is the primary language/identity separator.
        // A page whose address names its language does not vary by it.
        if (!headers.get('Vary') && !urlLocaleOf(pathname)) headers.set('Vary', 'Accept-Language');
      }
    } catch {
      // Never let cache logic break a response.
    }
  });
}
