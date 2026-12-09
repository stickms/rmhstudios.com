import { apiRoute } from '@/lib/api/route.server';
import { defineHandler } from '@/lib/api/handler.server';
import { parseFormat, negotiateFormat, variantCacheKey } from '@/lib/image-optimize';
import { snapDimension, snapQuality } from '@/lib/images/variant-params';
import { busyResponse, CpuGateFullError, getOrEncodeVariant } from '@/lib/images/variants.server';
import { createCpuGate } from '@/lib/images/cpu-gate.server';
import { readBytesCapped, safeFetch, SsrfError } from '@/lib/ssrf-guard.server';
import { discardStream } from '@/lib/http-body.server';
import {
  isDiscordAvatarUrl,
  refreshDiscordAvatarFromBrokenUrl,
} from '@/lib/discord-avatar-refresh.server';

const MAX_UPSTREAM_BYTES = 10 * 1024 * 1024; // 10 MB
/** The whole upstream fetch, headers and body, must finish inside this (safeFetch's deadline covers the body). */
const UPSTREAM_TIMEOUT_MS = 10_000;

/**
 * Admission for upstream fetches, separate from the process-wide CPU gate. The upstream is whatever URL the caller
 * named, so a fetch can be slow on purpose; on the CPU gate it would hold an encode slot that feed images and library
 * covers also need. Here a slow upstream only waits on other proxy fetches, and the encode still goes through the CPU
 * gate once the bytes are in. The limit also bounds how many source buffers (up to MAX_UPSTREAM_BYTES each) are alive
 * at once: a load holds its slot until its encode finishes.
 */
const proxyFetchGate = createCpuGate(8, 64);

// Origin-side cache of OPTIMIZED images, keyed by (url, w, h, q, format)
// (perf audit §1.2). The proxy path has no file extension, so Cloudflare doesn't
// cache it by default and every browser's first request for each avatar/width
// hit sharp on the single web event loop. This absorbs the repeats at origin:
// a cache hit skips the upstream fetch AND the decode/resize/encode entirely.
// The pool itself now lives in `lib/image-optimize` and is shared with the other
// on-demand resize routes, so the byte budget is one number for the container
// rather than one per endpoint; per-process, so it complements — doesn't
// replace — the recommended Cloudflare cache rule.
//
// Misses go through `getOrEncodeVariant` (lib/images/variants.server.ts):
// concurrent requests for one key share one upstream fetch + encode. The fetch
// is admitted through `proxyFetchGate` and the encode through the CPU gate.

export const route = apiRoute('/api/image-proxy', {
  GET: defineHandler(
    { auth: 'none', rateLimit: { limit: 60, windowMs: 60_000, prefix: 'image-proxy' } },
    async ({ request }) => {
      const url = new URL(request.url);
      const src = url.searchParams.get('url');

      if (!src) {
        return Response.json({ error: 'Invalid or missing url parameter' }, { status: 400 });
      }

      const wParam = url.searchParams.get('w');
      const hParam = url.searchParams.get('h');
      const qParam = url.searchParams.get('q');
      const fParam = url.searchParams.get('f');

      // Resolve the transform params up front (they don't depend on the bytes) so
      // we can check the origin cache before doing any upstream fetch / transcode.
      // Snapped to the shared ladder (lib/images/variant-params.ts): every
      // distinct (w, h, q) is a separate upstream fetch + encode for one URL.
      const width = snapDimension(wParam);
      const height = snapDimension(hParam);
      const quality = snapQuality(qParam);
      const format = parseFormat(fParam) ?? negotiateFormat(request.headers.get('accept'));

      const cacheKey = variantCacheKey('proxy', src, { width, height, quality, format });

      let variant;
      try {
        variant = await getOrEncodeVariant({
          cacheKey,
          width,
          height,
          quality,
          format,
          // Runs once per key however many requests are waiting on it, inside
          // `proxyFetchGate` rather than the CPU gate: it is a network fetch.
          loadGate: proxyFetchGate,
          load: async () => {
            // Fetch the upstream image (SSRF-guarded: https only, blocks private IPs)
            let upstream: Response;
            try {
              upstream = await safeFetch(src, {
                headers: {
                  'User-Agent': 'RMHStudios-ImageProxy/1.0',
                  // Images are already compressed; asking for identity keeps the
                  // byte cap below about the bytes on the wire as well.
                  'Accept-Encoding': 'identity',
                },
                timeoutMs: UPSTREAM_TIMEOUT_MS,
              });
            } catch (e) {
              if (e instanceof SsrfError) {
                return { fail: { status: 400, body: { error: 'Disallowed image URL' } } };
              }
              throw e;
            }

            if (!upstream.ok) {
              await discardStream(upstream.body);
              // A stale Discord avatar (the hash changed after the user updated it).
              // Lazily refresh it from Discord in the background — guarded + rate-limited.
              if (isDiscordAvatarUrl(src)) {
                void refreshDiscordAvatarFromBrokenUrl(src);
              }
              return {
                fail: { status: 502, body: { error: 'Failed to fetch upstream image' } },
              };
            }

            const contentType = upstream.headers.get('content-type') || '';
            if (!contentType.startsWith('image/')) {
              await discardStream(upstream.body);
              return {
                fail: { status: 400, body: { error: 'URL does not point to an image' } },
              };
            }

            // Streamed with a byte cap: an oversized Content-Length is refused up
            // front, and a chunked or lying upstream is cut off as soon as it passes
            // the cap instead of being buffered whole first.
            let bytes: Buffer | null;
            try {
              bytes = await readBytesCapped(upstream, MAX_UPSTREAM_BYTES);
            } catch {
              // Deadline passed or the upstream broke off mid-body.
              return {
                fail: { status: 502, body: { error: 'Failed to fetch upstream image' } },
              };
            }
            if (!bytes) {
              return { fail: { status: 413, body: { error: 'Image too large' } } };
            }

            return { bytes };
          },
        });
      } catch (e) {
        if (e instanceof CpuGateFullError) return busyResponse();
        throw e;
      }

      // `load` never returns null (a missing upstream is a `fail`), but the
      // type allows it.
      if (!variant) {
        return Response.json({ error: 'Failed to fetch upstream image' }, { status: 502 });
      }
      if (!variant.ok) return Response.json(variant.body, { status: variant.status });

      return new Response(variant.image.buffer as unknown as BodyInit, {
        status: 200,
        headers: {
          'Content-Type': variant.image.contentType,
          // Proxied images are keyed by the (url, w, h, q, f) tuple and the
          // upstreams we proxy (Discord/gstatic/cloudinary) carry the version in
          // the URL, so a changed image is a changed key — cache aggressively.
          // 30d fresh + 30d stale-while-revalidate (was 1d + 7d, which Lighthouse
          // flagged as an inefficient cache lifetime).
          'Cache-Control': 'public, max-age=2592000, stale-while-revalidate=2592000',
          'Access-Control-Allow-Origin': '*',
          Vary: 'Accept',
          'X-Image-Proxy-Cache': variant.hit ? 'HIT' : 'MISS',
        },
      });
    },
  ),
});
