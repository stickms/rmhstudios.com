/**
 * Cross-site request forgery guard for cookie-authenticated mutations.
 *
 * The session cookie is SameSite=Lax, which keeps other sites out, but Lax is per SITE: a page on any
 * `*.rmhstudios.com` host is the same site, so its browser requests carry the cookie. A `fetch` with a text/plain body
 * needs no preflight, and the wrappers parse any body as JSON, so such a page could act as the visitor. This refuses
 * a mutation that carries the session cookie unless the browser says it came from this origin (or one the route
 * names): `Sec-Fetch-Site` where the browser sends it, else `Origin`. A request with neither header is not a
 * browser's cross-origin request (curl, the CLI, server-to-server) and is left alone; SameSite stays the first layer.
 *
 * Pure (no `.server` imports), so the site wrapper and the exchange's session path share one rule.
 */
import { hasSessionCookie } from '@/lib/session-cookie';

const SAFE_METHODS = new Set(['GET', 'HEAD', 'OPTIONS']);

/** The site's own origins: the canonical host, `www`, and the deployment's auth URL (localhost in development). */
function siteOrigins(): Set<string> {
  const out = new Set(['https://rmhstudios.com', 'https://www.rmhstudios.com']);
  for (const url of [process.env.BETTER_AUTH_URL, process.env.SITE_URL]) {
    if (!url) continue;
    try {
      out.add(new URL(url).origin);
    } catch {
      /* not a URL: ignored */
    }
  }
  return out;
}

function trustedOrigin(origin: string | null, request: Request, extra: readonly string[]): boolean {
  if (!origin || origin === 'null') return false;
  if (siteOrigins().has(origin) || extra.includes(origin)) return true;
  try {
    return origin === new URL(request.url).origin;
  } catch {
    return false;
  }
}

/**
 * True when `request` is a state-changing request that carries the site's session cookie and that a browser sent
 * from a page on another origin. `extraOrigins` are other origins a route deliberately serves with the session (the
 * wiki's "Edit with AI").
 */
export function isCrossSiteCookieMutation(request: Request, extraOrigins: readonly string[] = []): boolean {
  if (SAFE_METHODS.has(request.method.toUpperCase())) return false;
  if (!hasSessionCookie(request.headers)) return false;
  const origin = request.headers.get('origin');
  const fetchSite = request.headers.get('sec-fetch-site')?.trim().toLowerCase();
  if (fetchSite) {
    // `none` is a request the user started (typed URL, bookmark); `same-origin` is this site's own page.
    if (fetchSite === 'same-origin' || fetchSite === 'none') return false;
    return !trustedOrigin(origin, request, extraOrigins);
  }
  // An older browser without Fetch Metadata still sends Origin on a cross-origin POST.
  if (origin) return !trustedOrigin(origin, request, extraOrigins);
  return false;
}
