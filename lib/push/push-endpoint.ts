/**
 * Which push-subscription endpoints the server will ever send to. Client-safe (no imports).
 *
 * A subscription's endpoint is a URL the browser hands us, so in practice it is whatever the caller POSTs. web-push
 * then opens an HTTPS connection straight to that host and port, outside `safeFetch`, with no limit on the response it
 * buffers. So only the browsers' own push services are accepted: an endpoint anywhere else would let a signed-in user
 * point our workers at an internal address, or at a server that answers every notification with an endless body.
 *
 * The list covers every browser that ships Web Push: Chromium browsers through Firebase Cloud Messaging, Firefox
 * through Mozilla's autopush, Edge through the Windows Push Notification Service, and Safari (macOS 13+, iOS 16.4+)
 * through Apple's push service. A host here is matched exactly, a `.suffix` entry by subdomain.
 */

const EXACT_HOSTS = new Set(['fcm.googleapis.com', 'updates.push.services.mozilla.com', 'web.push.apple.com']);
const HOST_SUFFIXES = ['.push.services.mozilla.com', '.notify.windows.com', '.push.apple.com'];

/** True only for an `https:` URL on the default port, with no credentials, at a known browser push service. */
export function isAllowedPushEndpoint(endpoint: string): boolean {
  let url: URL;
  try {
    url = new URL(endpoint);
  } catch {
    return false;
  }
  if (url.protocol !== 'https:') return false;
  // `new URL` drops an explicit `:443`, so any port left here is a non-default one.
  if (url.port !== '') return false;
  if (url.username || url.password) return false;
  const host = url.hostname.toLowerCase();
  if (EXACT_HOSTS.has(host)) return true;
  return HOST_SUFFIXES.some((suffix) => host.endsWith(suffix));
}
