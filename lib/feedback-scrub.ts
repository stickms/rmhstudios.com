// Zod-free on purpose: `lib/client-errors.ts` runs on every page, and the hot routes must reach no zod-importing
// module (`lib/__tests__/zod-off-hot-routes.test.ts`).

/**
 * An error message made safe to keep and send: emails, URL query strings and fragments, and long token-like runs are
 * replaced, so nothing a message happened to quote (an address, a signed URL, a key) reaches the inbox.
 */
export function scrubErrorMessage(message: string): string {
  return message
    .replace(/[^\s@<>"']+@[^\s@<>"']+\.[^\s@<>"']+/g, '[email]')
    .replace(/([a-z][a-z0-9+.-]*:\/\/[^\s?#"']*)[?#][^\s"']*/gi, '$1')
    .replace(/[A-Za-z0-9_-]{24,}/g, '[token]');
}

/**
 * Page paths whose last segment is itself a credential: whoever holds the link gets in (a share link, a private
 * community or group invite, a controller pairing code, a password-reset link). Replaced by a placeholder so the route
 * stays readable in a report.
 */
const CAPABILITY_PATHS: ReadonlyArray<readonly [RegExp, string]> = [
  [/^(\/tf2\/hud-editor\/s\/)[^/]+/i, '$1:token'],
  [/^(\/rmhmusic\/r\/)[^/]+/i, '$1:token'],
  [/^(\/c\/[^/]+\/invite\/)[^/]+/i, '$1:code'],
  [/^(\/groups\/join\/)[^/]+/i, '$1:code'],
  [/^(\/im\/join\/)[^/]+/i, '$1:code'],
  [/^(\/controller\/)[^/]+/i, '$1:code'],
  [/^(\/marathon\/)[^/]+/i, '$1:shareId'],
  [/^(\/api\/auth\/reset-password\/)[^/]+/i, '$1:token'],
];

/**
 * A page URL made safe to log and keep: origin and path only, since the query string and fragment are where reset
 * tokens, OAuth codes and state travel, with any credential path segment replaced. Returns '' for anything that is not
 * an http(s) URL.
 */
export function scrubReportedUrl(raw: string): string {
  let url: URL;
  try {
    url = new URL(raw, 'https://rmhstudios.com');
  } catch {
    return '';
  }
  if (url.protocol !== 'https:' && url.protocol !== 'http:') return '';
  // Repeated slashes are folded and the patterns ignore case, so a credential path written either way is still caught.
  let path = url.pathname.replace(/\/{2,}/g, '/');
  for (const [pattern, placeholder] of CAPABILITY_PATHS) path = path.replace(pattern, placeholder);
  return `${url.origin}${path}`;
}
