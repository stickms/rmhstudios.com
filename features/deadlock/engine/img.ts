/**
 * Pictures on the tracker (hero portraits, rank badges, item icons, Steam avatars) are never hot-linked: every URL the
 * pages see goes through the tracker's own proxy, `/api/deadlock/img`, which fetches only from these hosts and caches
 * the bytes (design.md SR6). Client-safe.
 */

export const IMG_HOSTS: readonly string[] = [
  'assets-bucket.deadlock-api.com',
  'api.deadlock-api.com',
  'avatars.steamstatic.com',
  'avatars.akamai.steamstatic.com',
  'avatars.cloudflare.steamstatic.com',
  'avatars.fastly.steamstatic.com',
  'steamcdn-a.akamaihd.net',
];

export const IMG_PROXY_PATH = '/api/deadlock/img';

/**
 * True for an https URL on one of the allowed picture hosts. A path with a colon or a quote in it is not a picture: the
 * game's data leaves some items' art as an unfilled `panorama:""` reference, which would only 404.
 */
export function isAllowedImage(url: string): boolean {
  try {
    const u = new URL(url);
    if (/[:"]/.test(decodeURIComponent(u.pathname))) return false;
    return u.protocol === 'https:' && IMG_HOSTS.includes(u.hostname);
  } catch {
    return false;
  }
}

/** The proxied form of an upstream picture URL, or null when there is none or its host is not allowed. */
export function proxied(url: string | null | undefined): string | null {
  if (!url || !isAllowedImage(url)) return null;
  return `${IMG_PROXY_PATH}?src=${encodeURIComponent(url)}`;
}
