/**
 * `server/nitro/anon-html-cache.ts` — the edge-cache gate, as a gate.
 *
 * Two separate things are pinned here, and both fail silently in production if
 * they regress:
 *
 *  1. **The safety model (OPT-43).** The plugin marks HTML `public`, i.e. hands
 *     it to a SHARED cache. Everything that keeps that safe is a narrow gate:
 *     no session cookie, no locale cookie, an audited path, a document GET.
 *     Widening the allowlist is cheap; widening it past what the gate can defend
 *     serves one visitor's page to everyone, and nothing in a normal test run
 *     would ever notice.
 *  2. **bfcache eligibility (OPT-30).** `no-store` on a MAIN DOCUMENT response
 *     makes the page ineligible for the browser back/forward cache in Chrome and
 *     Firefox, so every Back press by a signed-in user pays a full re-render.
 *     `private, no-cache` has the same privacy properties (never stored by a
 *     shared cache, never reused without revalidating) and keeps bfcache. This
 *     file asserts the authenticated header never regresses to `no-store`.
 *
 * The plugin is exercised two ways: through the exported pure decision function,
 * and end-to-end through the real Nitro `response` hook with fake request and
 * response objects, so the content-type and method gates are covered too.
 */

import { describe, it, expect } from 'vitest';
import { readdirSync, readFileSync, statSync } from 'node:fs';
import { join, resolve } from 'node:path';
import anonHtmlCachePlugin, {
  CACHEABLE_ANON_PATHS,
  CACHEABLE_ANON_PREFIXES,
  CACHEABLE_LOCALIZED_PATHS,
  anonCachePolicy,
  carriesEnforcedNonce,
  decideCacheControl,
  isUncacheableAssetError,
  privateFallbackCacheControl,
} from '@/server/nitro/anon-html-cache';
import { localizedPageOf } from '@/lib/i18n/localized-paths';
import { URL_LOCALES, withUrlLocale } from '@/lib/i18n/url-locale';

/** Cookie shapes Better Auth actually emits, plus the bare dev-mode name. */
const SESSION_COOKIES = [
  'better-auth.session_token=abc123',
  '__Secure-better-auth.session_token=abc123',
  '__Host-better-auth.session_token=abc123',
  'better-auth.session_data=eyJ0aGluZyI6MX0',
  'theme=dark; better-auth.session_token=abc123; rmh-lang=en',
];

const LOCALE_COOKIE = 'rmh-lang=fr';

/** Paths the plugin may mark `public`, plus one article path per prefix. */
const ALLOWLISTED_PATHS = [...CACHEABLE_ANON_PATHS, ...CACHEABLE_ANON_PREFIXES.map((prefix) => `${prefix}some-slug`)];

/** Paths that must never be shared, whatever the cookies say. */
const NON_ALLOWLISTED_PATHS = [
  '/wallet',
  '/settings/account',
  '/notifications',
  '/messages',
  '/u/someone',
  '/admin',
  '/create',
  // Prefix matching must not spill into a sibling that merely shares a stem.
  '/blogroll',
  '/blog-archive',
  '/newsletter',
  '/news-roundup',
  // The prefixes' own bare paths are separate decisions: `/news` is allowlisted
  // on its own merits, `/blog` is a redirect and deliberately is not.
  '/blog',
];

/** Minimal stand-ins for the Nitro `response` hook's `event.req` / `event.res`. */
function runPlugin(options: {
  path: string;
  cookie?: string | null;
  method?: string;
  contentType?: string | null;
  existingCacheControl?: string;
  /** Extra response headers the handler set before the hook runs (e.g. a CSP). */
  responseHeaders?: Record<string, string>;
  /** The request's Accept-Language (absent when omitted). */
  acceptLanguage?: string | null;
}): Headers {
  const resHeaders = new Headers();
  if (options.contentType !== null) {
    resHeaders.set('content-type', options.contentType ?? 'text/html; charset=utf-8');
  }
  if (options.existingCacheControl) {
    resHeaders.set('Cache-Control', options.existingCacheControl);
  }
  for (const [name, value] of Object.entries(options.responseHeaders ?? {})) resHeaders.set(name, value);

  const reqHeaders = new Headers();
  if (options.cookie) reqHeaders.set('cookie', options.cookie);
  if (options.acceptLanguage) reqHeaders.set('accept-language', options.acceptLanguage);

  let handler: ((res: unknown, event: unknown) => void) | null = null;
  anonHtmlCachePlugin({
    hooks: {
      hook: (name, fn) => {
        if (name === 'response') handler = fn;
      },
    },
  });
  expect(handler, 'plugin must register a `response` hook').not.toBeNull();

  const event = {
    req: {
      url: `http://rmhstudios.com${options.path}`,
      method: options.method ?? 'GET',
      headers: reqHeaders,
    },
    res: {
      headers: resHeaders,
    },
  };
  handler!(
    {
      headers: resHeaders,
    },
    event,
  );
  return resHeaders;
}

const cacheControl = (headers: Headers) => headers.get('Cache-Control') ?? '';

/**
 * The plugin must write to the response that is actually being SENT.
 *
 * `runPlugin` above passes one `Headers` instance as both `res.headers` and
 * `event.res.headers`, so it cannot tell the two apart — and that is precisely
 * how this shipped broken. In real H3, `prepareResponse()` clears the event's
 * prepared-response slot while it builds the final Response, and `event.res` is
 * a lazy getter (`this[kEventRes] ||= new H3EventResponse()`). So a `response`
 * hook that reads `event.res` does not get the response: it CONSTRUCTS a fresh,
 * empty, detached one. The old `event.res.headers ?? res.headers` therefore
 * never fell through — every header went into a throwaway bag, and both this
 * plugin and `security-headers.ts` were no-ops on every response in production.
 *
 * This models H3's real semantics: `event.res` hands back a NEW object each
 * time, and only `res.headers` is the live one.
 */
describe('anon-html-cache — writes to the response actually being sent', () => {
  function runAgainstRealH3Shape(path: string, cookie?: string) {
    const sentHeaders = new Headers({
      'content-type': 'text/html; charset=utf-8',
    });
    const detached: Headers[] = [];

    let handler: ((res: unknown, event: unknown) => void) | null = null;
    anonHtmlCachePlugin({
      hooks: {
        hook: (name, fn) => {
          if (name === 'response') handler = fn;
        },
      },
    });

    const reqHeaders = new Headers();
    if (cookie) reqHeaders.set('cookie', cookie);

    const event = {
      req: {
        url: `http://rmhstudios.com${path}`,
        method: 'GET',
        headers: reqHeaders,
      },
      // The lazy getter: a brand-new detached response every read, exactly like
      // `get res() { return this[kEventRes] ||= new H3EventResponse(); }` after
      // `prepareResponse` has cleared the slot.
      get res() {
        const fresh = new Headers();
        detached.push(fresh);
        return {
          headers: fresh,
        };
      },
    };

    handler!(
      {
        headers: sentHeaders,
      },
      event,
    );
    return {
      sentHeaders,
      detached,
    };
  }

  it('sets Cache-Control on the sent response, not on a detached event.res', () => {
    const { sentHeaders, detached } = runAgainstRealH3Shape('/');
    expect(cacheControl(sentHeaders)).toContain('s-maxage=');
    for (const bag of detached) {
      expect(bag.get('Cache-Control'), 'header landed on a discarded object').toBeNull();
    }
  });

  it('still marks an authenticated document private on the sent response', () => {
    const { sentHeaders } = runAgainstRealH3Shape('/', 'better-auth.session_token=abc123');
    expect(cacheControl(sentHeaders)).toBe('private, no-cache, max-age=0, must-revalidate');
    expect(cacheControl(sentHeaders)).not.toContain('no-store');
  });
});

describe('anon-html-cache — authenticated requests are never shared (OPT-43)', () => {
  it('never marks an authenticated response `public`, on any path', () => {
    const leaks: string[] = [];
    for (const cookie of SESSION_COOKIES) {
      for (const path of [...ALLOWLISTED_PATHS, ...NON_ALLOWLISTED_PATHS]) {
        const value = cacheControl(
          runPlugin({
            path,
            cookie,
          }),
        );
        if (value.includes('public')) leaks.push(`${path} + "${cookie}" → ${value}`);
      }
    }
    expect(leaks, 'A signed-in document was marked shared-cacheable.').toEqual([]);
  });

  it('force-marks it `private`, overriding whatever the route set', () => {
    const headers = runPlugin({
      path: '/',
      cookie: SESSION_COOKIES[0],
      existingCacheControl: 'public, max-age=600',
    });
    expect(cacheControl(headers)).toBe('private, no-cache, max-age=0, must-revalidate');
  });

  it('treats a session cookie as authenticating even alongside a locale cookie', () => {
    const headers = runPlugin({
      path: '/',
      cookie: 'rmh-lang=en; better-auth.session_token=x',
    });
    expect(cacheControl(headers)).not.toContain('public');
    expect(cacheControl(headers)).toContain('private');
  });
});

describe('anon-html-cache — the authenticated header keeps bfcache (OPT-30)', () => {
  /**
   * The regression this exists for: `no-store` on a main-document response
   * disqualifies the page from the browser's back/forward cache in Chrome and
   * Firefox, so a signed-in visitor re-renders the whole page on every Back.
   * `private, no-cache, max-age=0, must-revalidate` is equally private — a
   * shared cache still may not store it, and nothing may be reused without
   * revalidating — and stays bfcache-eligible. If this assertion fails, the
   * navigation regression is invisible in every other test.
   */
  it('never emits `no-store` for an authenticated document', () => {
    for (const cookie of SESSION_COOKIES) {
      for (const path of [...ALLOWLISTED_PATHS, ...NON_ALLOWLISTED_PATHS]) {
        expect(
          cacheControl(
            runPlugin({
              path,
              cookie,
            }),
          ),
        ).not.toContain('no-store');
      }
    }
  });

  it('keeps every privacy directive the old `no-store` header carried', () => {
    const value = cacheControl(
      runPlugin({
        path: '/wallet',
        cookie: SESSION_COOKIES[0],
      }),
    );
    // `private` is the directive that actually forbids a shared cache from
    // storing the response; the rest forbid reuse without revalidation.
    expect(value).toContain('private');
    expect(value).toContain('no-cache');
    expect(value).toContain('max-age=0');
    expect(value).toContain('must-revalidate');
  });
});

describe('anon-html-cache — the locale gate', () => {
  it('never marks a locale-preference request `public`', () => {
    for (const path of ALLOWLISTED_PATHS) {
      const value = cacheControl(
        runPlugin({
          path,
          cookie: LOCALE_COOKIE,
        }),
      );
      expect(value, `${path} with a locale cookie`).not.toContain('public');
    }
  });

  it('leaves the response header untouched rather than rewriting it', () => {
    // A locale-preference anon visitor is simply origin-rendered — the plugin
    // has no opinion, so a route's own policy survives.
    const headers = runPlugin({
      path: '/',
      cookie: LOCALE_COOKIE,
      existingCacheControl: 'private, max-age=60',
    });
    expect(cacheControl(headers)).toBe('private, max-age=60');
  });
});

describe('anon-html-cache — a nonce is never shared', () => {
  const NONCE_POLICY = "default-src 'self'; script-src 'self' 'nonce-3q2+7w==' 'strict-dynamic'";

  it('does not mark a response public when its enforced policy names a nonce', () => {
    for (const path of ALLOWLISTED_PATHS) {
      const headers = runPlugin({
        path,
        responseHeaders: {
          'Content-Security-Policy': NONCE_POLICY,
        },
      });
      expect(headers.get('Cache-Control'), `${path} would replay one nonce to every visitor`).toBeNull();
      expect(headers.get('Vary')).toBeNull();
    }
  });

  it("still shares a response whose nonce policy is Report-Only (today's rollout state)", () => {
    const headers = runPlugin({
      path: '/',
      responseHeaders: {
        'Content-Security-Policy': "frame-ancestors 'self'",
        'Content-Security-Policy-Report-Only': NONCE_POLICY,
      },
    });
    expect(cacheControl(headers)).toContain('public');
  });

  it('reads only the enforced header', () => {
    expect(
      carriesEnforcedNonce(
        new Headers({
          'Content-Security-Policy': NONCE_POLICY,
        }),
      ),
    ).toBe(true);
    expect(
      carriesEnforcedNonce(
        new Headers({
          'Content-Security-Policy-Report-Only': NONCE_POLICY,
        }),
      ),
    ).toBe(false);
    expect(
      carriesEnforcedNonce(
        new Headers({
          'Content-Security-Policy': "script-src 'self' 'sha256-abc='",
        }),
      ),
    ).toBe(false);
    expect(carriesEnforcedNonce(new Headers())).toBe(false);
  });
});

describe('anon-html-cache — the path allowlist', () => {
  it('never marks a non-allowlisted path `public`, even with no cookies at all', () => {
    for (const path of NON_ALLOWLISTED_PATHS) {
      const headers = runPlugin({
        path,
      });
      expect(headers.get('Cache-Control'), `${path} must not be shared`).toBeNull();
      expect(headers.get('Vary')).toBeNull();
    }
  });

  it('marks an allowlisted exact path shared for the short index TTL', () => {
    for (const path of CACHEABLE_ANON_PATHS) {
      const headers = runPlugin({
        path,
      });
      expect(cacheControl(headers), path).toBe('public, max-age=0, s-maxage=30, stale-while-revalidate=120');
      expect(headers.get('Vary'), path).toBe('Accept-Language');
    }
  });

  it('marks an article path shared for the long content TTL', () => {
    for (const prefix of CACHEABLE_ANON_PREFIXES) {
      const headers = runPlugin({
        path: `${prefix}a-post`,
      });
      expect(cacheControl(headers), prefix).toBe('public, max-age=0, s-maxage=300, stale-while-revalidate=86400');
    }
  });

  it('keeps browsers out of it — `max-age=0` on every shared policy', () => {
    for (const path of ALLOWLISTED_PATHS) {
      // Without this a signed-out visitor who then signs in is served their own
      // stale anonymous copy out of the browser's HTTP cache.
      expect(
        cacheControl(
          runPlugin({
            path,
          }),
        ),
        path,
      ).toContain('max-age=0');
    }
  });

  it('yields to a policy the route set for itself', () => {
    const headers = runPlugin({
      path: '/',
      existingCacheControl: 'private, no-store',
    });
    expect(cacheControl(headers)).toBe('private, no-store');
  });
});

describe('anon-html-cache — the request-shape gates', () => {
  it('only touches HTML', () => {
    for (const contentType of ['application/json', 'application/rss+xml', 'image/avif', null]) {
      const headers = runPlugin({
        path: '/',
        contentType,
      });
      expect(headers.get('Cache-Control'), String(contentType)).toBeNull();
    }
  });

  it('caches GET and HEAD only', () => {
    expect(
      cacheControl(
        runPlugin({
          path: '/',
          method: 'GET',
        }),
      ),
    ).toContain('public');
    expect(
      cacheControl(
        runPlugin({
          path: '/',
          method: 'HEAD',
        }),
      ),
    ).toContain('public');
    for (const method of ['POST', 'PUT', 'PATCH', 'DELETE']) {
      expect(
        runPlugin({
          path: '/',
          method,
        }).get('Cache-Control'),
        method,
      ).toBeNull();
    }
  });

  it('ignores the query string when matching, so `?view=` cannot dodge the gate', () => {
    // Cloudflare keys on the full query string, so distinct params are distinct
    // entries; what matters here is that a param can neither smuggle a path onto
    // the allowlist nor smuggle one off it.
    expect(
      cacheControl(
        runPlugin({
          path: '/library?view=playlists',
        }),
      ),
    ).toContain('public');
    expect(
      runPlugin({
        path: '/wallet?from=/',
      }).get('Cache-Control'),
    ).toBeNull();
  });
});

/**
 * A cookie-less page renders in the locale its Accept-Language resolves to, and
 * the edge cache key does not carry that header. If a non-default render could be
 * the shared copy, one scripted `Accept-Language: ar` request per TTL would serve
 * every signed-out visitor at that PoP an Arabic page (security audit 2026-12).
 */
describe('anon-html-cache — a non-default Accept-Language is never shared', () => {
  const PRIVATE = 'private, no-cache, max-age=0, must-revalidate';
  const PATHS = ['/', '/blog/a-post', '/news/a-post'];

  it('renders a non-default locale privately, on every allowlisted shape', () => {
    for (const acceptLanguage of ['ar', 'zh-CN', 'fr,en;q=0.5', 'de, ja']) {
      for (const path of PATHS) {
        const cc = cacheControl(
          runPlugin({
            path,
            acceptLanguage,
          }),
        );
        expect(cc, `${acceptLanguage} ${path}`).toBe(PRIVATE);
        expect(cc).not.toContain('public');
      }
    }
  });

  it('still shares the default-locale render (English, an unsupported language, or none)', () => {
    for (const acceptLanguage of ['en-US', 'en-GB,en;q=0.9', 'de', null]) {
      for (const path of PATHS) {
        expect(
          cacheControl(
            runPlugin({
              path,
              acceptLanguage,
            }),
          ),
          `${acceptLanguage} ${path}`,
        ).toContain('public');
      }
    }
  });

  it('decides the same way through the pure gate', () => {
    expect(decideCacheControl('/', null, null, 'ar')).toEqual({
      value: PRIVATE,
      shared: false,
    });
    expect(decideCacheControl('/news/x', null, null, 'ja-JP')).toMatchObject({
      shared: false,
    });
    expect(decideCacheControl('/', null, null, 'en-US')).toMatchObject({
      shared: true,
    });
    // A non-allowlisted path is left alone whatever the language.
    expect(decideCacheControl('/wallet', null, null, 'ar')).toBeNull();
    // An explicit locale cookie is still the origin-rendered branch, as before.
    expect(decideCacheControl('/', LOCALE_COOKIE, null, 'ar')).toBeNull();
  });
});

/**
 * A page whose address names its language (`/es/games`, docs/translations.md). The URL is the cache key, so the one thing
 * that must hold is that what is stored under it is in that language, and that nothing in another language is ever stored
 * under an unprefixed URL.
 */
describe('anon-html-cache — a URL per language', () => {
  const SHARED = 'public, max-age=0, s-maxage=30, stale-while-revalidate=120';
  const PRIVATE = 'private, no-cache, max-age=0, must-revalidate';
  const LOCALIZED = URL_LOCALES.flatMap((locale) =>
    [...CACHEABLE_LOCALIZED_PATHS].map((page) => ({ locale, page, path: withUrlLocale(locale, page) })),
  );
  const rendered = (language: string) => ({ 'Content-Language': language });

  it('shares a prefixed page rendered in its language, whatever the reader’s browser speaks', () => {
    for (const { locale, path } of LOCALIZED) {
      for (const acceptLanguage of [null, 'en-US', 'ar', locale]) {
        const headers = runPlugin({ path, acceptLanguage, responseHeaders: rendered(locale) });
        expect(cacheControl(headers), `${path} for ${acceptLanguage}`).toBe(SHARED);
        // The address decides, so a shared cache must not split (or refuse) on the header.
        expect(headers.get('Vary')).toBeNull();
      }
    }
  });

  it('never shares a prefixed page rendered in any other language, or one that does not say', () => {
    for (const { locale, path } of LOCALIZED) {
      const others = ['en', 'ar', ...URL_LOCALES.filter((l) => l !== locale)];
      for (const responseHeaders of [...others.map(rendered), {}]) {
        expect(cacheControl(runPlugin({ path, responseHeaders })), `${path} ${JSON.stringify(responseHeaders)}`).toBe(
          PRIVATE,
        );
      }
    }
  });

  it('never shares an unprefixed page rendered in another language, whatever the request said', () => {
    for (const path of ALLOWLISTED_PATHS) {
      for (const language of [...URL_LOCALES, 'ar', 'ja']) {
        for (const acceptLanguage of [null, 'en-US', language]) {
          const headers = runPlugin({ path, acceptLanguage, responseHeaders: rendered(language) });
          expect(cacheControl(headers), `${path} in ${language} for ${acceptLanguage}`).toBe(PRIVATE);
        }
      }
      expect(cacheControl(runPlugin({ path, responseHeaders: rendered('en') })), path).toContain('public');
    }
  });

  it('keeps every cookie gate on prefixed pages', () => {
    for (const { locale, path } of LOCALIZED) {
      for (const cookie of [
        ...SESSION_COOKIES,
        `rmh-lang=${locale}`,
        'rmh-data-saver=on',
        'rmh-fonts=main:lora',
        'rmh-css=1',
      ]) {
        const value = cacheControl(runPlugin({ path, cookie, responseHeaders: rendered(locale) }));
        expect(value, `${path} + ${cookie}`).not.toContain('public');
      }
    }
  });

  it('shares only the listed pages, by their one spelling', () => {
    for (const path of [
      '/es/',
      '/es/games/',
      '/es//games',
      '/es/news',
      '/es/security',
      '/es/blog/a-post',
      '/es/news/a-story',
      '/es/games/altair',
      '/es/wallet',
      '/es/es/games',
      '/de/games',
      '/ES/games',
    ]) {
      expect(runPlugin({ path, responseHeaders: rendered('es') }).get('Cache-Control'), path).toBeNull();
    }
  });

  it('lists only pages that are cached in English and have a URL per language', () => {
    for (const path of CACHEABLE_LOCALIZED_PATHS) {
      expect(CACHEABLE_ANON_PATHS.has(path), path).toBe(true);
      expect(localizedPageOf(path), path).not.toBeNull();
    }
  });
});

/**
 * Web cache deception (security audit 2026-12): a response with NO Cache-Control
 * is stored by any CDN rule that makes its URL cache-eligible, so a non-HTML
 * response that may carry a viewer's data must say `private` itself. The plugin
 * is the backstop under `defineHandler` for Better Auth, server functions and raw
 * route files.
 */
describe('anon-html-cache — a non-HTML response that may be personal is private', () => {
  const JSON_TYPE = 'application/json';

  it('marks a signed-in JSON response private, no-store, on any path', () => {
    for (const path of ['/api/messages', '/api/auth/list-sessions', '/some/raw.json']) {
      expect(
        runPlugin({
          path,
          cookie: SESSION_COOKIES[0],
          contentType: JSON_TYPE,
        }).get('Cache-Control'),
        path,
      ).toBe('private, no-store');
    }
  });

  it('marks every API and server-function response private even without a cookie', () => {
    for (const path of ['/api/auth/list-sessions?c=/assets/', '/api/messages', '/_serverFn/abc123']) {
      expect(
        runPlugin({
          path,
          contentType: JSON_TYPE,
        }).get('Cache-Control'),
        path,
      ).toBe('private, no-store');
    }
    // A redirect or empty body (no content type) is covered too.
    expect(
      runPlugin({
        path: '/api/auth/callback/discord',
        contentType: null,
      }).get('Cache-Control'),
    ).toBe('private, no-store');
  });

  it('keeps an etagged response revalidatable', () => {
    expect(
      runPlugin({
        path: '/api/games',
        contentType: JSON_TYPE,
        responseHeaders: {
          ETag: 'W/"abc"',
        },
      }).get('Cache-Control'),
    ).toBe('private, no-cache');
  });

  it('never overrides a policy the route set (the image proxy, a declared cache spec)', () => {
    for (const existing of ['public, max-age=31536000, immutable', 'public, max-age=60, s-maxage=300', 'no-store']) {
      expect(
        runPlugin({
          path: '/api/image-proxy',
          cookie: SESSION_COOKIES[0],
          contentType: 'image/avif',
          existingCacheControl: existing,
        }).get('Cache-Control'),
      ).toBe(existing);
    }
  });

  it('leaves anonymous static files and build assets alone', () => {
    expect(
      runPlugin({
        path: '/manifest.webmanifest',
        contentType: 'application/manifest+json',
      }).get('Cache-Control'),
    ).toBeNull();
    expect(
      runPlugin({
        path: '/assets/index-abc.js',
        cookie: SESSION_COOKIES[0],
        contentType: 'text/javascript',
      }).get('Cache-Control'),
    ).toBeNull();
  });

  it('also covers an HTML answer from an API URL, and leaves ordinary anonymous pages alone', () => {
    expect(
      runPlugin({
        path: '/api/auth/error',
      }).get('Cache-Control'),
    ).toBe('private, no-store');
    expect(
      runPlugin({
        path: '/wallet',
      }).get('Cache-Control'),
    ).toBeNull();
  });

  it('decides the same way through the pure helper', () => {
    expect(privateFallbackCacheControl('/api/x', null, new Headers())).toBe('private, no-store');
    expect(privateFallbackCacheControl('/feed.json', SESSION_COOKIES[1], new Headers())).toBe('private, no-store');
    expect(privateFallbackCacheControl('/feed.json', null, new Headers())).toBeNull();
    expect(
      privateFallbackCacheControl('/api/x', null, new Headers({ 'cache-control': 'public, max-age=60' })),
    ).toBeNull();
  });
});

describe('anon-html-cache — decideCacheControl (the pure gate)', () => {
  it('reports a shared decision only for an anonymous allowlisted path', () => {
    expect(decideCacheControl('/', null)).toMatchObject({
      shared: true,
    });
    expect(decideCacheControl('/blog/a-post', null)).toMatchObject({
      shared: true,
    });
    expect(decideCacheControl('/', SESSION_COOKIES[0])).toMatchObject({
      shared: false,
    });
    expect(decideCacheControl('/', LOCALE_COOKIE)).toBeNull();
    expect(decideCacheControl('/wallet', null)).toBeNull();
  });

  it('lets an exact entry override a prefix TTL', () => {
    // `/news` is an exact entry (index TTL); `/news/x` falls to the prefix.
    expect(anonCachePolicy('/news')).toContain('s-maxage=30');
    expect(anonCachePolicy('/news/x')).toContain('s-maxage=300');
  });
});

/**
 * The allowlist is a claim about routes, so hold it to the routes. This is what
 * catches the `/blog` trap: that route is a `beforeLoad` redirect to `/library`
 * with no component, so it emits a 3xx and not HTML — listing it would be dead
 * weight that reads like a shipped optimization.
 */
describe('anon-html-cache — the allowlist matches the route tree', () => {
  const ROUTES_DIR = resolve(process.cwd(), 'app/routes');
  const ESCAPED_DOT = '__ESCAPED_DOT__';

  function pageRouteFiles(dir = ROUTES_DIR, acc: string[] = []): string[] {
    for (const entry of readdirSync(dir)) {
      const full = join(dir, entry);
      if (statSync(full).isDirectory()) {
        if (entry === 'api') continue;
        pageRouteFiles(full, acc);
      } else if (entry.endsWith('.tsx')) {
        acc.push(full);
      }
    }
    return acc;
  }

  /** A route file's URL path, by TanStack's file-naming rules. */
  function urlPathFor(file: string): string | null {
    let rel = file
      .slice(ROUTES_DIR.length + 1)
      .replaceAll('\\', '/')
      .replace(/\.tsx$/, '');
    if (rel === '__root' || rel === '_site') return null;
    rel = rel.split('[.]').join(ESCAPED_DOT);
    const segments = rel
      .split('/')
      .flatMap((s) => s.split('.'))
      .map((s) => s.split(ESCAPED_DOT).join('.'))
      .filter((s) => s !== '')
      .filter((s) => !s.startsWith('_'))
      .map((s) => (s.endsWith('_') ? s.slice(0, -1) : s));
    const last = segments[segments.length - 1];
    if (last === 'index' || last === 'route') segments.pop();
    return `/${segments.join('/')}`;
  }

  const byPath = new Map<string, string>();
  for (const file of pageRouteFiles()) {
    const path = urlPathFor(file);
    if (path !== null && !byPath.has(path)) byPath.set(path, file);
  }

  it('lists no path without a page route', () => {
    const ghosts = [...CACHEABLE_ANON_PATHS].filter((path) => !byPath.has(path));
    expect(ghosts, 'These are edge-cached in server/nitro/anon-html-cache.ts but have no route.').toEqual([]);
  });

  it('lists no path that only redirects (a 3xx is not cacheable HTML)', () => {
    const redirects = [...CACHEABLE_ANON_PATHS].filter((path) => {
      const file = byPath.get(path);
      if (!file) return false;
      const src = readFileSync(file, 'utf8');
      return /beforeLoad:[\s\S]{0,240}?throw redirect\(/.test(src) && !/\bcomponent:\s*\w/.test(src);
    });
    expect(redirects, 'These redirect rather than render — remove them.').toEqual([]);
  });

  it('has at least one real route under every prefix', () => {
    const empty = CACHEABLE_ANON_PREFIXES.filter(
      (prefix) => ![...byPath.keys()].some((path) => path.startsWith(prefix)),
    );
    expect(empty, 'These prefixes are edge-cached but match no route.').toEqual([]);
  });
});

/**
 * The origin decides what MAY be shared; the Cloudflare cache rule decides what
 * the edge actually stores. They are written in two different languages in two
 * different files, so nothing but a test keeps them aligned.
 *
 * Drift in one direction is harmless and in the other is merely wasteful:
 *   - edge NARROWER than origin → the extra origin paths are never cached, so
 *     the plugin change is silently inert (this is exactly what happened when
 *     the path set was widened and the rule was left scoped to "/").
 *   - edge WIDER than origin  → the origin still refuses to mark those
 *     responses `public`, and the rule respects origin Cache-Control, so
 *     nothing unsafe is stored — it just never hits.
 *
 * Neither is a data leak, which is why this is a plain equality check rather
 * than a safety assertion. It exists so the inert case is caught at CI time
 * instead of by wondering why the cache-hit ratio never moved.
 */
describe('cloudflare cache rule stays in sync with the origin allowlist', () => {
  const script = readFileSync(join(process.cwd(), 'deploy/apply-cloudflare-cache-rules.sh'), 'utf8');
  const htmlRule = script.split('\n').find((line) => line.includes('"expression"') && line.includes('session_token'));

  it('has an HTML cache rule to check', () => {
    expect(htmlRule, 'No cookie-gated HTML rule found in the Cloudflare script.').toBeDefined();
  });

  it('matches every exact path the origin will mark public', () => {
    const missing = [...CACHEABLE_ANON_PATHS].filter((path) => !htmlRule?.includes(`\\"${path}\\"`));
    expect(
      missing,
      'The origin marks these edge-cacheable but the Cloudflare rule does not match them, so they are never cached.',
    ).toEqual([]);
  });

  it('matches every address of a page with a URL per language, one by one', () => {
    const paths = URL_LOCALES.flatMap((l) => [...CACHEABLE_LOCALIZED_PATHS].map((page) => withUrlLocale(l, page)));
    const missing = paths.filter((path) => !htmlRule?.includes(`\\"${path}\\"`));
    expect(missing, `Add to the rule: ${missing.map((p) => `"${p}"`).join(' ')}`).toEqual([]);
    // Never a prefix: every other `/es/…` address is a redirect.
    for (const locale of URL_LOCALES)
      expect(htmlRule).not.toContain(`starts_with(http.request.uri.path, \\"/${locale}`);
  });

  it('is written out in full where the owner copies it from', () => {
    const expression = (JSON.parse(`{${htmlRule!.trim().replace(/,$/, '')}}`) as { expression: string }).expression;
    expect(readFileSync(join(process.cwd(), 'docs/critical-css.md'), 'utf8')).toContain(expression);
  });

  it('matches every prefix the origin will mark public', () => {
    const missing = CACHEABLE_ANON_PREFIXES.filter(
      (prefix) => !htmlRule?.includes(`starts_with(http.request.uri.path, \\"${prefix}\\")`),
    );
    expect(missing, 'These prefixes are edge-cacheable at the origin but unmatched at the edge.').toEqual([]);
  });

  it('still bypasses cache on the session and locale cookies', () => {
    expect(htmlRule).toContain('session_token');
    expect(htmlRule).toContain('rmh-lang=');
  });

  it('bypasses cache for a data-saver request (cookie or Save-Data header)', () => {
    expect(htmlRule).toContain('rmh-data-saver=on');
    expect(htmlRule).toMatch(/http\.request\.headers\[\\?"save-data\\?"\]\[\*\] eq \\?"on\\?"/);
  });
});

/**
 * No NON-HTML cache rule may capture a path the origin serves as HTML.
 *
 * ## The bug this exists to stop
 *
 * On 2026-08-11 the zone carried a hand-made rule called "CDN static assets"
 * whose expression was `URI Path starts with /library` (plus `/music`, `/models`,
 * `/sprites`). `/library` is **not** a static directory — there is no
 * `public/library` — it is an app route tree (`_site/library/index.tsx`,
 * `library.$slug.tsx`, `library.albums.$albumId.tsx`) whose loader resolves a
 * session and branches on `isAdmin`. So a rule meant for game audio was
 * governing per-viewer HTML, with no cookie bypass, ahead of the rule that has
 * one. `starts with /music` likewise swallowed `/music-trivia`.
 *
 * It was not a live leak, and the reason matters: every rule in the phase uses
 * `edge_ttl: respect_origin`, so the origin's `private, no-cache` on
 * authenticated HTML refused the store. But that is one dropdown away from being
 * one — "Ignore cache-control header and use this TTL" is the natural thing to
 * reach for on a rule named "CDN static assets", and choosing it would have
 * published one viewer's library (possibly an admin's) to everyone.
 *
 * A prefix that overlaps an HTML route is therefore treated as a bug in its own
 * right, independent of the TTL mode that currently makes it harmless. Trailing
 * slashes are the fix and the thing asserted: `/music/` cannot match
 * `/music-trivia`, while `/music` can.
 *
 * Scope note: this parses the committed script, so it constrains what the repo
 * will apply — it cannot see a rule someone adds only in the dashboard. That gap
 * is why the script's header says the PUT replaces the whole phase.
 */
describe('no static-asset cache rule may capture an HTML route', () => {
  const rules: {
    description: string;
    expression: string;
  }[] = (() => {
    const script = readFileSync(join(process.cwd(), 'deploy/apply-cloudflare-cache-rules.sh'), 'utf8');
    // The heredoc body is real JSON once the shell quoting is stripped.
    const body = script.replaceAll('\r\n', '\n').split("read -r -d '' BODY <<'JSON' || true\n")[1]?.split('\nJSON')[0];
    return JSON.parse(body ?? '{"rules":[]}').rules;
  })();

  /** The cookie-gated HTML rule is the one allowed to match HTML paths. */
  const isHtmlRule = (r: { expression: string }) => r.expression.includes('session_token');

  /** Every `starts_with(http.request.uri.path, "X")` prefix in an expression. */
  const prefixesOf = (expression: string): string[] =>
    [...expression.matchAll(/starts_with\(http\.request\.uri\.path,\s*"([^"]+)"\)/g)].map((m) => m[1]);

  it('found the rules to check (a silent parse failure would pass vacuously)', () => {
    expect(rules.length).toBeGreaterThan(1);
    expect(rules.filter(isHtmlRule)).toHaveLength(1);
  });

  it('no non-HTML rule matches an exact allowlisted HTML path', () => {
    const collisions: string[] = [];
    for (const rule of rules.filter((r) => !isHtmlRule(r))) {
      for (const prefix of prefixesOf(rule.expression)) {
        for (const path of CACHEABLE_ANON_PATHS) {
          if (path.startsWith(prefix)) collisions.push(`${rule.description}: "${prefix}" ⊃ ${path}`);
        }
      }
    }
    expect(
      collisions,
      'A static-asset rule matches an HTML path the origin marks shareable. Whichever ' +
        'rule wins, the HTML is now governed by a rule with no cookie bypass — add a ' +
        'trailing slash so the prefix means "files under this directory".',
    ).toEqual([]);
  });

  it('no non-HTML rule matches an allowlisted HTML prefix', () => {
    const collisions: string[] = [];
    for (const rule of rules.filter((r) => !isHtmlRule(r))) {
      for (const prefix of prefixesOf(rule.expression)) {
        for (const htmlPrefix of CACHEABLE_ANON_PREFIXES) {
          // Either direction is an overlap: the static prefix may sit above the
          // article subtree or inside it.
          if (htmlPrefix.startsWith(prefix) || prefix.startsWith(htmlPrefix)) {
            collisions.push(`${rule.description}: "${prefix}" overlaps ${htmlPrefix}`);
          }
        }
      }
    }
    expect(collisions, 'A static-asset rule overlaps the article subtrees.').toEqual([]);
  });

  it('static-media prefixes end in a slash, so they cannot swallow a sibling route', () => {
    // `/music` matches a sibling route such as `/music-trivia` (one existed when
    // this was written); `/music/` cannot. This is the whole fix,
    // so it is asserted directly rather than left implicit in the collision
    // checks above — a future prefix pointing at a directory with no sibling
    // route today would otherwise be free to omit it.
    const bare: string[] = [];
    for (const rule of rules.filter((r) => !isHtmlRule(r))) {
      // The image-transform rule targets API path stems, not directories, and is
      // matched against `/api/...` routes that are never HTML.
      if (rule.expression.includes('/api/')) continue;
      for (const prefix of prefixesOf(rule.expression)) {
        if (!prefix.endsWith('/')) bare.push(`${rule.description}: "${prefix}"`);
      }
    }
    expect(
      bare,
      'These path prefixes have no trailing slash, so they also match sibling routes ' +
        'that merely start with the same characters.',
    ).toEqual([]);
  });

  it('matches on the path alone, never the query string, and never with `contains`', () => {
    // `http.request.full_uri contains "/assets/"` once sat in rule 1. Any URL
    // satisfies it once a caller adds `?x=/assets/`, so a signed-in user lured to
    // `/api/notifications?x=/assets/1` had their JSON stored at the edge for the
    // attacker to read back (web cache deception). `http.request.full_uri` and
    // `http.request.uri` both carry the query string; only `.path` does not.
    const bad: string[] = [];
    for (const rule of rules) {
      const e = rule.expression;
      if (/http\.request\.full_uri/.test(e)) bad.push(`${rule.description}: uses http.request.full_uri`);
      if (/http\.request\.uri(?![.\w])/.test(e)) bad.push(`${rule.description}: uses http.request.uri (query-bearing)`);
      if (/http\.request\.uri(?:\.\w+)?\s+(?:contains|matches|~)/.test(e)) {
        bad.push(`${rule.description}: unanchored contains/matches on a URI field`);
      }
      if (/contains\s+"[^"]*\/(?:assets|api|music|sprites|images)\//.test(e)) {
        bad.push(`${rule.description}: contains on a path-like string`);
      }
    }
    expect(bad, 'A cache rule can be satisfied by a crafted query string.').toEqual([]);
  });

  it('anchors every non-HTML rule to a path prefix', () => {
    const unanchored = rules
      .filter((r) => !isHtmlRule(r))
      .filter((r) => {
        // Strip the anchored clauses; whatever is left must be only glue.
        const rest = r.expression
          .replace(/starts_with\(http\.request\.uri\.path,\s*"[^"]+"\)/g, '')
          .replace(/http\.request\.uri\.path\s+in\s+\{[^}]*\}/g, '')
          .replace(/\b(?:or|and)\b|[()\s]/g, '');
        return rest !== '' || prefixesOf(r.expression).length === 0;
      })
      .map((r) => `${r.description}: ${r.expression}`);
    expect(unanchored, 'Every non-HTML rule must match only `starts_with(http.request.uri.path, ...)`.').toEqual([]);
  });

  it('every rule respects the origin Cache-Control in both directions', () => {
    // The origin is the final gate on what may be stored: it is what refuses to
    // share authenticated HTML. An explicit TTL override on any rule removes that
    // gate, which is what would promote a prefix overlap into a cross-user leak.
    // `bypass_by_default` is the strictly safer sibling of `respect_origin`: it
    // also obeys the origin's header, and stores nothing when there is none.
    const script = readFileSync(join(process.cwd(), 'deploy/apply-cloudflare-cache-rules.sh'), 'utf8');
    const body = script.replaceAll('\r\n', '\n').split("read -r -d '' BODY <<'JSON' || true\n")[1]?.split('\nJSON')[0];
    const parsed = JSON.parse(body ?? '{"rules":[]}').rules as {
      description: string;
      action_parameters?: {
        edge_ttl?: {
          mode?: string;
        };
        browser_ttl?: {
          mode?: string;
        };
      };
    }[];

    const overrides = parsed.flatMap((rule) =>
      (['edge_ttl', 'browser_ttl'] as const)
        .filter((key) => {
          const mode = rule.action_parameters?.[key]?.mode;
          return mode !== undefined && mode !== 'respect_origin' && mode !== 'bypass_by_default';
        })
        .map((key) => `${rule.description}.${key}=${rule.action_parameters?.[key]?.mode}`),
    );
    expect(
      overrides,
      'A TTL override ignores the origin Cache-Control, including the `private, no-cache` ' +
        'that keeps authenticated HTML out of the shared cache.',
    ).toEqual([]);
  });

  // Web cache deception (security audit 2026-12). The first rule used to read
  // `http.request.full_uri contains "/assets/"`: `full_uri` includes the query
  // string and `contains` matches anywhere, so `/api/messages?x=/assets/` was
  // cache-eligible and a signed-in member's JSON could be stored under a URL an
  // attacker chose. The prefix checks above only parse `starts_with` terms, so
  // that rule passed them unchecked.
  it('every non-HTML rule is nothing but anchored path prefixes', () => {
    const loose: string[] = [];
    for (const rule of rules.filter((r) => !isHtmlRule(r))) {
      const rest = rule.expression
        .replaceAll(/starts_with\(http\.request\.uri\.path,\s*"[^"]+"\)/g, '')
        .replaceAll(/\bor\b|[()\s]/g, '');
      if (prefixesOf(rule.expression).length === 0 || rest !== '') {
        loose.push(`${rule.description}: ${rule.expression}`);
      }
      if (/full_uri|http\.request\.uri(?!\.path)|\bcontains\b|\bmatches\b|ends_with|wildcard/.test(rule.expression)) {
        loose.push(`${rule.description}: matches beyond an anchored path prefix`);
      }
    }
    expect(
      loose,
      'A non-HTML rule must be OR-ed `starts_with(http.request.uri.path, "...")` terms only: ' +
        'anything matched against the full URI or with `contains` lets a query string make a ' +
        'per-user URL cache-eligible.',
    ).toEqual([]);
  });

  it('no non-HTML rule can match an /api/ path other than the image transforms', () => {
    const IMAGE_STEMS = new Set(['/api/image-proxy', '/api/feed/image/']);
    const wide: string[] = [];
    for (const rule of rules.filter((r) => !isHtmlRule(r))) {
      for (const prefix of prefixesOf(rule.expression)) {
        if ('/api/'.startsWith(prefix)) wide.push(`${rule.description}: "${prefix}" covers all of /api/`);
        else if (prefix.startsWith('/api/') && !IMAGE_STEMS.has(prefix)) {
          wide.push(`${rule.description}: "${prefix}"`);
        }
      }
    }
    expect(wide, 'Only the image endpoints, which are identical for every caller, may be edge-cached.').toEqual([]);
  });
});

describe('failed /assets lookups are never cacheable', () => {
  /** Run the real response hook over a fake `Response`-shaped object with a status. */
  function run(path: string, status: number, cacheControl: string, contentType = 'text/html') {
    const headers = new Headers({
      'content-type': contentType,
      'cache-control': cacheControl,
    });
    let handler: ((res: unknown, event: unknown) => void) | null = null;
    anonHtmlCachePlugin({
      hooks: {
        hook: (name, fn) => {
          if (name === 'response') handler = fn;
        },
      },
    });
    handler!(
      {
        headers,
        status,
      },
      {
        req: {
          url: `http://rmhstudios.com${path}`,
          method: 'GET',
          headers: new Headers(),
        },
      },
    );
    return headers;
  }

  const IMMUTABLE = 'public, max-age=31536000, immutable';

  it("replaces the route rule's immutable year with no-store on a 404 chunk", () => {
    // Observed in production: a deleted chunk answered 404 text/html with this
    // header and Cloudflare cached it (MISS then HIT, rising Age).
    const h = run('/assets/GameErrorBoundary-x86ofMTg.js', 404, IMMUTABLE);
    expect(h.get('cache-control')).toBe('no-store');
  });

  it('also covers 5xx under /assets/', () => {
    expect(run('/assets/index-abc.js', 500, IMMUTABLE, 'application/json').get('cache-control')).toBe('no-store');
  });

  it('leaves a successful chunk immutable', () => {
    expect(run('/assets/index-abc.js', 200, IMMUTABLE, 'text/javascript').get('cache-control')).toBe(IMMUTABLE);
  });

  it('leaves non-asset 404s alone', () => {
    expect(isUncacheableAssetError('/nope', 404)).toBe(false);
    expect(isUncacheableAssetError('/assets/x.js', undefined)).toBe(false);
    expect(isUncacheableAssetError('/assets/x.js', 404)).toBe(true);
  });
});

/*
 * Web cache deception backstop. An API response with no Cache-Control is stored
 * by a Cloudflare rule using `respect_origin` for the default TTL, so every
 * `/api/` response without a policy of its own is marked private here, whether
 * or not it went through defineHandler.
 */
describe('API responses without a policy are never shareable', () => {
  function run(path: string, init: { status?: number; headers?: Record<string, string>; method?: string } = {}) {
    const headers = new Headers({ 'content-type': 'application/json', ...(init.headers ?? {}) });
    let handler: ((res: unknown, event: unknown) => void) | null = null;
    anonHtmlCachePlugin({
      hooks: {
        hook: (name, fn) => {
          if (name === 'response') handler = fn;
        },
      },
    });
    handler!(
      { headers, status: init.status ?? 200 },
      {
        req: {
          url: `http://rmhstudios.com${path}`,
          method: init.method ?? 'GET',
          headers: new Headers({ cookie: 'better-auth.session_token=abc' }),
        },
      },
    );
    return headers;
  }

  it('marks a bare API response private, query string or not', () => {
    expect(run('/api/notifications?limit=50&x=/assets/1').get('cache-control')).toBe('private, no-store');
    expect(run('/api/auth/get-session').get('cache-control')).toBe('private, no-store');
  });

  it('covers error statuses and mutations too', () => {
    expect(run('/api/messages/inbox', { status: 404 }).get('cache-control')).toBe('private, no-store');
    expect(run('/api/x', { status: 500, method: 'POST' }).get('cache-control')).toBe('private, no-store');
  });

  it('keeps ETag revalidation possible', () => {
    expect(run('/api/x', { headers: { etag: 'W/"abc"' } }).get('cache-control')).toBe('private, no-cache');
  });

  it("never overrides a route's own policy, so the image endpoints stay edge-cacheable", () => {
    const pub = 'public, max-age=31536000, immutable';
    expect(run('/api/image-proxy?url=x', { headers: { 'cache-control': pub } }).get('cache-control')).toBe(pub);
    expect(run('/api/feed/image/abc', { headers: { 'cache-control': pub } }).get('cache-control')).toBe(pub);
  });

  it('leaves non-API paths alone', () => {
    expect(privateFallbackCacheControl('/apis', null, new Headers())).toBeNull();
    expect(privateFallbackCacheControl('/assets/api/x.js', null, new Headers())).toBeNull();
    // Public folders carry their route rule's policy (vite.config.ts routeRules), which is never overridden.
    const media = 'public, max-age=2592000';
    expect(
      run('/music/track.mp3', { headers: { 'content-type': 'audio/mpeg', 'cache-control': media } }).get(
        'cache-control',
      ),
    ).toBe(media);
    expect(privateFallbackCacheControl('/api/x', null, new Headers())).toBe('private, no-store');
  });
});

/*
 * A data-saver render has smaller images than the default page, so a shared
 * cache must never store it and hand it to everyone else (lib/data-saver-request.ts).
 */
describe('data-saver requests are never shared-cacheable', () => {
  it('marks the page private when the visitor turned data saver on', () => {
    const d = decideCacheControl('/', 'theme=dark; rmh-data-saver=on');
    expect(d?.shared).toBe(false);
    expect(d?.value).toMatch(/^private/);
  });

  it('marks the page private when the browser sends Save-Data: on', () => {
    const d = decideCacheControl('/', null, 'on');
    expect(d?.shared).toBe(false);
    expect(d?.value).toMatch(/^private/);
  });

  it("lets an explicit 'off' win over the header, so that page stays shareable", () => {
    expect(decideCacheControl('/', 'rmh-data-saver=off', 'on')?.shared).toBe(true);
    expect(decideCacheControl('/', null, null)?.shared).toBe(true);
  });
});

/*
 * A reader's chosen fonts (lib/appearance/fonts.ts) are rendered into the page by the server, like a locale, so a
 * request carrying them must not be served the default page from the edge, nor become it (owner, 2026-11-23, option A).
 */
describe('a chosen font is never shared-cacheable', () => {
  it('a font cookie leaves the page origin-rendered', () => {
    expect(decideCacheControl('/', 'theme=dark; rmh-fonts=inter.same.dm-mono')).toBeNull();
  });

  it('the sync switch alone does not: a signed-out page never reads it (signed-in pages skip the cache anyway)', () => {
    expect(decideCacheControl('/', 'rmh-appearance-sync=0')?.shared).toBe(true);
  });

  it('neither cookie: the anonymous page stays shareable', () => {
    expect(decideCacheControl('/', 'theme=dark')?.shared).toBe(true);
  });

  it('the Cloudflare rule bypasses the font cookie, and only it', () => {
    const script = readFileSync(join(process.cwd(), 'deploy/apply-cloudflare-cache-rules.sh'), 'utf8');
    expect(script).toContain('not (http.cookie contains \\"rmh-fonts=\\")');
    expect(script).not.toContain('rmh-appearance-sync=0\\"');
  });
});

/*
 * The first-visit CSS cookie (lib/critical-css): a returning visitor's page has plain stylesheet links and a first-time
 * visitor's has the CSS inline, two renders of one URL. A cookie-keyed edge entry is Enterprise-only, so the cookie
 * bypasses the shared cache at both the origin and the edge, like a locale or fonts cookie.
 */
describe('the first-visit CSS cookie is never shared-cacheable', () => {
  it('a CSS cookie leaves the page origin-rendered', () => {
    expect(decideCacheControl('/', 'theme=dark; rmh-css=AbC123')).toBeNull();
    expect(decideCacheControl('/blog/post', 'rmh-css=AbC123')).toBeNull();
  });

  it('no cookie: the first-time visitor stays shareable, and a signed-in one is still private', () => {
    expect(decideCacheControl('/', 'theme=dark')?.shared).toBe(true);
    expect(decideCacheControl('/', 'rmh-css=AbC123; better-auth.session_token=x')?.shared).toBe(false);
  });

  it('the Cloudflare rule bypasses the cookie', () => {
    const script = readFileSync(join(process.cwd(), 'deploy/apply-cloudflare-cache-rules.sh'), 'utf8');
    expect(script).toContain('not (http.cookie contains \\"rmh-css=\\")');
  });
});
