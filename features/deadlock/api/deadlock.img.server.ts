import { z } from 'zod';
import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { lruL1 } from '@/lib/cached.server';
import { readBytesCapped, safeFetch } from '@/lib/ssrf-guard.server';
import { deadlockImageApi } from '@features/deadlock/engine/deadlock.contract';
import { IMG_HOSTS, isAllowedImage } from '@features/deadlock/engine/img';
import { orFallback } from '@/lib/errors/settle';

const query = z.object({ src: z.string().min(1).max(600) });
const MAX_BYTES = 1_500_000;
const TYPES = /^image\/(png|jpeg|webp|gif|avif)$/;

/**
 * The tracker's picture proxy (design.md SR6: nothing hot-linked). Fetches only from the hosts in `img.ts` through the
 * SSRF guard and holds the bytes in a per-process LRU: the same few dozen hero portraits, rank badges and avatars are
 * asked for on every page view, the bytes cannot go through Redis's JSON layer, and the browser and CDN keep them for a
 * day besides, so a process-local copy is the right layer.
 */
const bytesCache = lruL1('deadlock-img', { maxEntries: 600, maxBytes: 48 * 1024 * 1024 });
const DAY_MS = 24 * 60 * 60 * 1000;

interface Img {
  type: string;
  body: Buffer;
}

export const route = apiRoute('/api/deadlock/img', {
  GET: implement(
    deadlockImageApi,
    { auth: 'none', rateLimit: { limit: 600, windowMs: 60_000, prefix: 'deadlock-img' }, query },
    async ({ query: q }) => {
      if (!isAllowedImage(q.src)) return new Response('Not found', { status: 404 });
      let img = bytesCache.get<Img>(q.src);
      if (!img) {
        try {
          const res = await safeFetch(q.src, { allowedHosts: [...IMG_HOSTS], timeoutMs: 8000 });
          const type = (res.headers.get('content-type') ?? '').split(';')[0]!.trim();
          if (!res.ok || !TYPES.test(type)) {
            if (res.body) await orFallback(res.body.cancel(), undefined, { source: 'deadlock:img-cancel' });
            return new Response('Not found', { status: 404 });
          }
          const body = await readBytesCapped(res, MAX_BYTES);
          if (!body) return new Response('Too large', { status: 404 });
          img = { type, body };
          bytesCache.set(q.src, img, DAY_MS, body.byteLength);
        } catch {
          return new Response('Unavailable', { status: 502 });
        }
      }
      return new Response(new Uint8Array(img.body), {
        headers: {
          'Content-Type': img.type,
          'Cache-Control': 'public, max-age=86400, stale-while-revalidate=604800',
          'X-Content-Type-Options': 'nosniff',
        },
      });
    },
  ),
});
