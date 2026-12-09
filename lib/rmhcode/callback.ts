/**
 * The rmhcode CLI's browser sign-in callback (`/rmhcode/auth?callback=…`).
 *
 * The CLI (`rmhcode/src/commands/login.ts`) listens on `http://127.0.0.1:<ephemeral port>` and the auth page sends the
 * browser back there with the minted token. The page assigns the callback to `window.location.href`, so the check has to
 * cover the scheme and not only the host: `javascript://localhost/%0a…` parses with hostname `localhost` and would run
 * as script on rmhstudios.com. Client-safe: no server imports.
 */

const LOOPBACK_HOSTS = new Set(['127.0.0.1', 'localhost', '[::1]']);

/**
 * The parsed callback when it is a plain-http loopback URL with an explicit port and no credentials or fragment;
 * otherwise null. Build the redirect from the returned URL, never from a second parse of the raw string.
 */
export function parseCliCallback(cb: unknown): URL | null {
  if (typeof cb !== 'string' || cb === '') return null;
  let url: URL;
  try {
    url = new URL(cb);
  } catch {
    return null;
  }
  if (url.protocol !== 'http:') return null;
  if (!LOOPBACK_HOSTS.has(url.hostname)) return null;
  if (!/^\d+$/.test(url.port)) return null;
  if (url.username !== '' || url.password !== '') return null;
  if (url.hash !== '') return null;
  return url;
}

/** Why a callback is refused, for the page's message: it is not a URL at all, or not a loopback listener. */
export function cliCallbackProblem(callback: string): 'unparseable' | 'not-loopback' | null {
  if (parseCliCallback(callback)) return null;
  try {
    new URL(callback);
    return 'not-loopback';
  } catch {
    return 'unparseable';
  }
}
