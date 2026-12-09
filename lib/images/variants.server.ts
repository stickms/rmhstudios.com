/**
 * Serving one encoded image variant — server-only.
 *
 * The variant routes each had the same shape: look in the shared LRU, else load
 * the source, run sharp, store, respond. Two things were missing from it, and
 * both are about what happens on a **miss**:
 *
 * 1. **No single-flight.** A page with 30 avatars of one author, or a crawler
 *    hitting a shared post, sends N concurrent requests for one cold tuple; each
 *    loaded the source and ran its own encode. Now concurrent callers of one key
 *    share one load + encode.
 * 2. **No admission control.** sharp does not block the event loop (measured
 *    stall <= 5 ms for every width/format), but it runs on the libuv threadpool,
 *    which `dns.lookup`, `fs` and `crypto` share. Eight concurrent AVIF encodes
 *    held all four threads for 0.7-2.4 s and a `dns.lookup` + `fs.stat` pair that
 *    takes 0.13 ms idle took up to 2.4 s (results/ws-6.md). Encodes now go
 *    through {@link cpuGate}.
 *
 * By default source loading (an object-store GET) happens **inside** the gate,
 * with the encode. The queue is what bounds how many source buffers (up to
 * 10 MB each) are alive at once; loading before queueing would let a flood of
 * distinct keys each pin a buffer while waiting for a slot. The cost is that a
 * slow load holds a slot, so this is only for loads the site controls.
 *
 * A loader that fetches a URL someone else controls (the image proxy) passes
 * its own `loadGate`: the load runs in that gate, and only the encode enters
 * the CPU gate. The load keeps its slot until the encode finishes, so the
 * loader's gate bounds the live source buffers instead, and a deliberately
 * slow upstream can only hold the loader's own slots, never an encode slot the
 * other image routes need. Such a loader must still bound its own fetch in
 * time (the proxy's `safeFetch` deadline covers the body).
 */

import {
  getCachedVariant,
  optimizeImage,
  setCachedVariant,
  type CachedImage,
  type ImageFormat,
} from '@/lib/image-optimize';
import { cpuGate, CpuGateFullError, type CpuGate } from '@/lib/images/cpu-gate.server';

export { CpuGateFullError };

/** What a loader returns: the source bytes, or a response to relay to the caller. */
export type VariantSource =
  { bytes: Buffer } | { fail: { status: number; body: Record<string, unknown> } };

export type VariantResult =
  | { ok: true; image: CachedImage; hit: boolean }
  | { ok: false; status: number; body: Record<string, unknown> };

const inflight = new Map<string, Promise<VariantResult | null>>();

export interface VariantRequest {
  /** `variantCacheKey(...)` — must include every input the bytes depend on. */
  cacheKey: string;
  width?: number;
  height?: number;
  quality: number;
  format: ImageFormat;
  /** Read the source. Returning `null` means "not found". */
  load: () => Promise<VariantSource | null>;
  /**
   * Run `load` in this gate instead of the CPU gate (see the module comment). For a loader whose source is a URL
   * the caller chose, so a slow upstream cannot occupy encode slots.
   */
  loadGate?: CpuGate;
}

/**
 * The encoded variant for `req`: from the LRU, from an encode already running
 * for the same key, or from a fresh load + gated encode. `null` when the source
 * does not exist.
 */
export async function getOrEncodeVariant(req: VariantRequest): Promise<VariantResult | null> {
  const hit = getCachedVariant(req.cacheKey);
  if (hit) return { ok: true, image: hit, hit: true };

  const running = inflight.get(req.cacheKey);
  if (running) return running;

  const encode = async (bytes: Buffer): Promise<VariantResult> => {
    const result = await optimizeImage(bytes, {
      width: req.width,
      height: req.height,
      quality: req.quality,
      format: req.format,
    });
    const image: CachedImage = { buffer: result.buffer, contentType: result.contentType };
    setCachedVariant(req.cacheKey, image);
    return { ok: true, image, hit: false };
  };

  const p = (async (): Promise<VariantResult | null> => {
    const loadGate = req.loadGate;
    if (loadGate) {
      // Load in the caller's gate; only the encode takes a CPU slot. The load slot is held through the encode so the
      // caller's gate bounds the live source buffers.
      return loadGate.run(async (): Promise<VariantResult | null> => {
        const source = await req.load();
        if (!source) return null;
        if ('fail' in source) return { ok: false, ...source.fail };
        return cpuGate.run(() => encode(source.bytes));
      });
    }
    return cpuGate.run(async (): Promise<VariantResult | null> => {
      const source = await req.load();
      if (!source) return null;
      if ('fail' in source) return { ok: false, ...source.fail };
      return encode(source.bytes);
    });
  })();

  inflight.set(req.cacheKey, p);
  try {
    return await p;
  } finally {
    inflight.delete(req.cacheKey);
  }
}

/** The 503 a route answers when the gate's queue is full. */
export function busyResponse(): Response {
  return Response.json(
    { error: 'Image service busy, retry shortly' },
    { status: 503, headers: { 'Retry-After': '2', 'Cache-Control': 'no-store' } },
  );
}
