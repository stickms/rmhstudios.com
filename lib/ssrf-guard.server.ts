/**
 * SSRF guard for server-side fetches of user-supplied URLs.
 *
 * Endpoints that fetch arbitrary client-provided URLs (image proxies, oembed /
 * OpenGraph resolvers) are classic SSRF vectors: an attacker can point them at
 * internal services, cloud metadata endpoints (169.254.169.254), or localhost.
 *
 * `safeFetch` validates the URL, resolves its DNS to real IPs, rejects any that
 * land in a private/reserved range, re-validates on every redirect hop, and
 * PINS undici's connection to the exact validated IP. Without pinning, undici
 * re-resolves DNS independently at connect time, so the address we validated is
 * never actually used — a DNS-rebinding TOCTOU (issue #407). Pinning is done via
 * a per-request undici Agent whose `connect.lookup` returns only the validated
 * address; because the request URL keeps the original hostname, TLS SNI and the
 * Host header stay correct.
 *
 * Usage:
 *   const res = await safeFetch(userUrl, { headers: { ... } });
 *   // throws SsrfError if the URL is disallowed
 */

import { lookup } from 'node:dns/promises';
import { isIP } from 'node:net';
import { discardStream } from '@/lib/http-body.server';
// undici ships as a transitive dependency (Node's global fetch uses an OLDER,
// internal copy that is NOT importable, so we use undici's own fetch/Agent here
// — the two versions are not dispatcher-compatible).
//
// Loaded on first use, not at import: undici is ~110 modules and ~9 MB RSS, and this module is
// imported (through push/webhook helpers) by processes that mostly never make a guarded request —
// the idle `jobs` worker among them.
import type { Agent, fetch as UndiciFetch } from 'undici';

export class SsrfError extends Error {
  constructor(message: string) {
    super(message);
    this.name = 'SsrfError';
  }
}

export interface SafeFetchOptions extends RequestInit {
  /** Allowed protocols. Defaults to https only. */
  allowedProtocols?: string[];
  /** Optional hostname allowlist (exact host or suffix match, e.g. "tenor.com"). */
  allowedHosts?: string[];
  /** Max redirects to follow manually. Default 3. */
  maxRedirects?: number;
  /**
   * Per-request timeout in ms. Default 5000. It covers each hop up to its headers AND, for the response handed back,
   * reading the body: the timer stays armed until the body is fully read, cancelled or errors, so an upstream that
   * sends headers and then trickles the body cannot hold the caller past it.
   */
  timeoutMs?: number;
}

/** Thrown by {@link readBytesCapped} when the body does not finish inside its deadline. */
export class BodyTimeoutError extends Error {
  constructor() {
    super('Response body read timed out');
    this.name = 'BodyTimeoutError';
  }
}

/** A validated destination address, used to pin undici's connection (see `safeFetch`). */
interface PinnedTarget {
  address: string;
  /** IP family for undici's lookup callback: 4 (A record) or 6 (AAAA record). */
  family: 4 | 6;
}

/** The dotted-quad text of a 32-bit value held as two 16-bit groups (an address embedded in an IPv6 one). */
function embeddedIpv4(hi: number, lo: number): string {
  return `${hi >> 8}.${hi & 0xff}.${lo >> 8}.${lo & 0xff}`;
}

/**
 * The eight 16-bit groups of an IPv6 literal, or null if it does not parse. Handles `::` compression, an embedded
 * dotted-quad tail (`::ffff:1.2.3.4`) and a zone id (`fe80::1%eth0`). `isIP` has already vouched for the text, so null
 * means "do not trust it" and the caller treats it as private.
 */
function parseIpv6(raw: string): number[] | null {
  let addr = raw.toLowerCase();
  const zone = addr.indexOf('%');
  if (zone !== -1) addr = addr.slice(0, zone);
  if (addr.includes('.')) {
    const cut = addr.lastIndexOf(':');
    const v4 = addr.slice(cut + 1).split('.').map(Number);
    if (v4.length !== 4 || v4.some((n) => !Number.isInteger(n) || n < 0 || n > 255)) return null;
    const hi = ((v4[0] ?? 0) << 8) | (v4[1] ?? 0);
    const lo = ((v4[2] ?? 0) << 8) | (v4[3] ?? 0);
    addr = `${addr.slice(0, cut + 1)}${hi.toString(16)}:${lo.toString(16)}`;
  }
  const halves = addr.split('::');
  if (halves.length > 2) return null;
  const toGroups = (part: string): number[] =>
    part === '' ? [] : part.split(':').map((g) => (/^[0-9a-f]{1,4}$/.test(g) ? parseInt(g, 16) : Number.NaN));
  const head = toGroups(halves[0] ?? '');
  let groups: number[];
  if (halves.length === 2) {
    const tail = toGroups(halves[1] ?? '');
    const fill = 8 - head.length - tail.length;
    if (fill < 1) return null;
    groups = [...head, ...new Array<number>(fill).fill(0), ...tail];
  } else {
    groups = head;
  }
  if (groups.length !== 8 || groups.some((g) => Number.isNaN(g))) return null;
  return groups;
}

function isPrivateIpv4(ip: string): boolean {
  const parts = ip.split('.').map((p) => parseInt(p, 10));
  if (parts.length !== 4 || parts.some((n) => Number.isNaN(n) || n < 0 || n > 255)) {
    return true; // malformed → treat as unsafe
  }
  const [a, b] = parts;
  // Unreachable (length is 4 above), but a missing octet is unsafe, never public.
  if (a === undefined || b === undefined) return true;
  if (a === 0) return true; // 0.0.0.0/8
  if (a === 10) return true; // 10/8
  if (a === 127) return true; // loopback
  if (a === 169 && b === 254) return true; // link-local + metadata
  if (a === 172 && b >= 16 && b <= 31) return true; // 172.16/12
  if (a === 192 && b === 168) return true; // 192.168/16
  if (a === 100 && b >= 64 && b <= 127) return true; // CGNAT 100.64/10
  if (a === 192 && b === 0) return true; // 192.0.0/24, 192.0.2/24 (test)
  if (a === 198 && (b === 18 || b === 19)) return true; // 198.18.0.0/15 (benchmark)
  if (a >= 224) return true; // multicast + reserved
  return false;
}

function isPrivateIpv6(ip: string): boolean {
  const g = parseIpv6(ip);
  if (!g) return true; // unparseable → treat as unsafe
  const [g0 = 0, g1 = 0, g2 = 0, g3 = 0, g4 = 0, g5 = 0, g6 = 0, g7 = 0] = g;
  const zeroTo = (n: number) => g.slice(0, n).every((x) => x === 0);

  if (zeroTo(7) && (g7 === 0 || g7 === 1)) return true; // :: (unspecified) and ::1 (loopback)
  // The v4-in-v6 forms: judge the address they carry, in whichever notation it was written.
  if (zeroTo(5) && g5 === 0xffff) return isPrivateIpv4(embeddedIpv4(g6, g7)); // ::ffff:0:0/96 mapped
  if (zeroTo(6)) return isPrivateIpv4(embeddedIpv4(g6, g7)); // ::/96 v4-compatible (deprecated)
  if (g0 === 0x64 && g1 === 0xff9b) {
    if (g2 === 1) return true; // 64:ff9b:1::/48 local-use NAT64
    if (g2 === 0 && g3 === 0 && g4 === 0 && g5 === 0) return isPrivateIpv4(embeddedIpv4(g6, g7)); // 64:ff9b::/96 NAT64
  }
  if (g0 === 0x2002) return isPrivateIpv4(embeddedIpv4(g1, g2)); // 2002::/16 6to4
  if (g0 === 0x2001 && g1 === 0) return true; // 2001::/32 Teredo (embeds an obfuscated v4)
  if (g0 === 0x2001 && g1 === 0xdb8) return true; // 2001:db8::/32 documentation
  if (g0 === 0x100 && g1 === 0 && g2 === 0 && g3 === 0) return true; // 100::/64 discard-only
  if ((g0 & 0xfe00) === 0xfc00) return true; // fc00::/7 unique-local
  if ((g0 & 0xffc0) === 0xfe80) return true; // fe80::/10 link-local (fe80–febf)
  if ((g0 & 0xffc0) === 0xfec0) return true; // fec0::/10 site-local (deprecated)
  if ((g0 & 0xff00) === 0xff00) return true; // ff00::/8 multicast
  return false;
}

/**
 * Returns true for IPs that must never be reached from a user-controlled fetch:
 * loopback, private RFC1918, link-local (incl. cloud metadata 169.254.169.254),
 * CGNAT, unique-local IPv6, and unspecified/mapped addresses.
 *
 * An IPv6 literal that carries an IPv4 address (mapped `::ffff:`, v4-compatible, NAT64 `64:ff9b::`, 6to4 `2002::`) is
 * judged by that embedded address, written in dotted or hex form alike: `::ffff:7f00:1` is `127.0.0.1`.
 */
export function isPrivateIp(ip: string): boolean {
  const version = isIP(ip);
  if (version === 4) return isPrivateIpv4(ip);
  if (version === 6) return isPrivateIpv6(ip);
  // Not a literal IP.
  return false;
}

function hostMatchesAllowlist(hostname: string, allowedHosts: string[]): boolean {
  const host = hostname.toLowerCase();
  return allowedHosts.some((allowed) => {
    const a = allowed.toLowerCase();
    return host === a || host.endsWith(`.${a}`);
  });
}

/**
 * Validate a single URL: protocol, allowlist, and that it resolves to a public
 * IP. Returns the address to pin the connection to — the literal for IP hosts,
 * or the first resolved (already-verified-public) address for hostnames.
 */
async function assertSafeUrl(urlStr: string, opts: SafeFetchOptions): Promise<PinnedTarget> {
  const allowedProtocols = opts.allowedProtocols ?? ['https:'];
  let url: URL;
  try {
    url = new URL(urlStr);
  } catch {
    throw new SsrfError('Invalid URL');
  }

  if (!allowedProtocols.includes(url.protocol)) {
    throw new SsrfError(`Disallowed protocol: ${url.protocol}`);
  }

  if (opts.allowedHosts && !hostMatchesAllowlist(url.hostname, opts.allowedHosts)) {
    throw new SsrfError('Host not in allowlist');
  }

  // If the host is already an IP literal, check it directly.
  if (isIP(url.hostname)) {
    if (isPrivateIp(url.hostname)) throw new SsrfError('Disallowed IP address');
    return { address: url.hostname, family: isIP(url.hostname) === 6 ? 6 : 4 };
  }

  // Resolve all A/AAAA records and reject if ANY is private (defeats simple
  // rebinding where one record is public and another points inward).
  let records: { address: string; family: number }[];
  try {
    records = await lookup(url.hostname, { all: true });
  } catch {
    throw new SsrfError('DNS resolution failed');
  }
  const first = records[0];
  if (!first) throw new SsrfError('No DNS records');
  for (const { address } of records) {
    if (isPrivateIp(address)) throw new SsrfError('Resolves to a private address');
  }
  // Pin to the first resolved address; every record was just verified public.
  return { address: first.address, family: first.family === 6 ? 6 : 4 };
}

/**
 * Check a URL before it is stored (a feed an admin adds): https only, and every address it resolves to is public.
 * The same check `safeFetch` runs before connecting; it does not connect. Throws `SsrfError` for a disallowed URL.
 */
export async function assertPublicHttpsUrl(urlStr: string): Promise<void> {
  await assertSafeUrl(urlStr, { allowedProtocols: ['https:'] });
}

/** The Response type undici's fetch returns (WHATWG-compatible with the global). */
type PinnedResponse = Awaited<ReturnType<typeof UndiciFetch>>;

/**
 * Hand the pinned response back to the caller as a standard `Response`, tearing
 * down the per-request dispatcher once the body is fully read, canceled, or
 * errors — so the pinned connection is never leaked. `release` disarms the
 * request's deadline timer at the same moment: until then the timer can still
 * abort a body that is taking too long.
 */
function finalizePinnedResponse(res: PinnedResponse, dispatcher: Agent, release: () => void): Response {
  let settled = false;
  const teardown = () => {
    if (settled) return;
    settled = true;
    release();
    void dispatcher.destroy();
  };
  const headers = new Headers();
  for (const [key, value] of res.headers as unknown as Iterable<[string, string]>) {
    headers.append(key, value);
  }

  if (!res.body) {
    teardown();
    return new Response(null, { status: res.status, statusText: res.statusText, headers });
  }

  // Stream through a passthrough so teardown fires exactly when the body settles.
  const passthrough = new TransformStream();
  const body = res.body as unknown as ReadableStream<Uint8Array>;
  void body.pipeTo(passthrough.writable).then(teardown, teardown);
  return new Response(passthrough.readable, { status: res.status, statusText: res.statusText, headers });
}

/**
 * Fetch a user-supplied URL with SSRF protection. Validates the URL and every
 * redirect hop, and pins each connection to the exact validated IP so undici
 * cannot re-resolve DNS to a rebound internal address. Throws `SsrfError` for
 * disallowed URLs.
 */
export async function safeFetch(urlStr: string, opts: SafeFetchOptions = {}): Promise<Response> {
  const maxRedirects = opts.maxRedirects ?? 3;
  const timeoutMs = opts.timeoutMs ?? 5000;

  // Strip our own non-fetch options before passing to fetch().
  const { allowedProtocols, allowedHosts, maxRedirects: _mr, timeoutMs: _t, signal, ...init } = opts;
  void allowedProtocols;
  void allowedHosts;
  void _mr;
  void _t;

  // Per-request pin table consulted by the dispatcher's DNS lookup below. Each
  // hop validates its URL with assertSafeUrl and records the resolved address
  // here, so undici connects to that exact IP instead of re-resolving DNS on its
  // own (which would reopen the rebinding TOCTOU this guard exists to close).
  const pinnedHosts = new Map<string, PinnedTarget>();
  const { Agent: UndiciAgent, fetch: undiciFetch } = await import('undici');
  const dispatcher = new UndiciAgent({
    // undici's own idle limits, tied to the same budget: the deadline timer below is what bounds the whole body, but a
    // dispatcher should never sit on a silent socket for undici's 300 s default either.
    headersTimeout: timeoutMs,
    bodyTimeout: timeoutMs,
    connect: {
      // undici's lookup shim mirrors dns.lookup(hostname, { all: true }, cb).
      lookup: (hostname, _lookupOpts, cb) => {
        const target = pinnedHosts.get(hostname.toLowerCase());
        if (target) {
          cb(null, [{ address: target.address, family: target.family }]);
          return;
        }
        // Never let undici resolve a host we did not just validate + pin.
        cb(new SsrfError(`Unpinned host: ${hostname}`), []);
      },
    },
  });
  // Bun answers `undici` with its own stand-in, whose Agent does nothing: the fetch would work and the pin would not.
  if (typeof dispatcher.destroy !== 'function') {
    throw new SsrfError('This runtime cannot pin the address of an outbound request');
  }

  try {
    let current = urlStr;
    for (let hop = 0; hop <= maxRedirects; hop++) {
      const target = await assertSafeUrl(current, opts);
      pinnedHosts.set(new URL(current).hostname.toLowerCase(), target);

      // One deadline per hop. For the hop whose response is returned it stays armed until the body settles (see
      // finalizePinnedResponse), so `timeoutMs` bounds reading the body too, not just waiting for headers.
      const controller = new AbortController();
      const timer = setTimeout(() => controller.abort(), timeoutMs);
      // Honor a caller-provided signal in addition to our timeout, and stop listening once this hop is done so a
      // long-lived caller signal does not collect one listener per request.
      const onCallerAbort = () => controller.abort();
      if (signal) {
        if (signal.aborted) controller.abort();
        else signal.addEventListener('abort', onCallerAbort, { once: true });
      }
      const release = () => {
        clearTimeout(timer);
        signal?.removeEventListener('abort', onCallerAbort);
      };

      let res: PinnedResponse;
      try {
        res = await undiciFetch(current, {
          ...init,
          redirect: 'manual',
          signal: controller.signal,
          dispatcher,
        } as Parameters<typeof UndiciFetch>[1]);
      } catch (err) {
        release();
        throw err;
      }

      // Manually follow redirects so we can re-validate (and re-pin) each Location.
      if (res.status >= 300 && res.status < 400) {
        const location = res.headers.get('location');
        if (!location) return finalizePinnedResponse(res, dispatcher, release);
        await discardStream(res.body); // release the socket before the next hop
        release();
        current = new URL(location, current).toString();
        continue;
      }
      return finalizePinnedResponse(res, dispatcher, release);
    }
    throw new SsrfError('Too many redirects');
  } catch (err) {
    void dispatcher.destroy();
    throw err;
  }
}

export interface ReadBytesCappedOptions {
  /**
   * Fail with {@link BodyTimeoutError} if the body has not finished after this many ms. `safeFetch` already bounds a
   * body by its `timeoutMs`; this is for a response from elsewhere, or a tighter limit.
   */
  deadlineMs?: number;
  /** Stop reading (rejecting with the signal's reason) when this aborts. */
  signal?: AbortSignal;
}

/**
 * Read a response body into a Buffer, refusing anything over `maxBytes`.
 *
 * Returns `null` when the body is larger than the cap: an oversized `Content-Length` is refused before a byte is read,
 * and a body without one (chunked, or compressed so the header counts the wrong bytes) is cancelled the moment the
 * DECODED total passes the cap. It never truncates: a cut-off image or document is useless, so the read fails instead.
 * `res.arrayBuffer()` does the opposite, buffering everything an upstream cares to send before any size check can run.
 *
 * Throws on a stream error, on `deadlineMs` ({@link BodyTimeoutError}) and on `signal`. The reader is always cancelled
 * on the way out, which for a `safeFetch` response also tears down its pinned connection.
 */
export async function readBytesCapped(
  res: Response,
  maxBytes: number,
  opts: ReadBytesCappedOptions = {},
): Promise<Buffer | null> {
  const declared = Number(res.headers.get('content-length') ?? '');
  if (Number.isFinite(declared) && declared > maxBytes) {
    await discardStream(res.body);
    return null;
  }
  const body = res.body;
  if (!body) return Buffer.alloc(0);

  const reader = body.getReader();
  let timer: ReturnType<typeof setTimeout> | undefined;
  let stopWith: ((reason: unknown) => void) | undefined;
  // One promise that settles on the deadline or the caller's signal, raced against every read. It resolves with the
  // reason rather than rejecting, so nothing has to observe it when the body finishes first.
  const stop = new Promise<{ stopped: unknown }>((resolve) => {
    stopWith = (reason) => resolve({ stopped: reason });
  });
  const onAbort = () => stopWith?.(opts.signal?.reason ?? new Error('Aborted'));
  if (opts.deadlineMs !== undefined) {
    timer = setTimeout(() => stopWith?.(new BodyTimeoutError()), opts.deadlineMs);
  }
  if (opts.signal) {
    if (opts.signal.aborted) onAbort();
    else opts.signal.addEventListener('abort', onAbort, { once: true });
  }

  const chunks: Uint8Array[] = [];
  let total = 0;
  try {
    for (;;) {
      const next = await Promise.race([reader.read(), stop]);
      if ('stopped' in next) throw next.stopped;
      const { done, value } = next;
      if (done) break;
      if (!value || value.byteLength === 0) continue;
      total += value.byteLength;
      if (total > maxBytes) return null;
      chunks.push(value);
    }
    return Buffer.concat(chunks, total);
  } finally {
    if (timer) clearTimeout(timer);
    opts.signal?.removeEventListener('abort', onAbort);
    // Releases the socket whether we finished, hit the cap, timed out or errored.
    await discardStream(reader);
  }
}
