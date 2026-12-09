/**
 * `readBytesCapped` (lib/ssrf-guard.server.ts): the streamed, size-capped body read that replaced `arrayBuffer()` on
 * the image proxy, the OG card media reader and the admin image proxy. An unauthenticated caller chooses those
 * upstreams, so a body must never be buffered past the cap, nor read past the deadline.
 */
import { createServer, type Server } from 'node:http';
import { gzipSync } from 'node:zlib';
import { afterAll, beforeAll, describe, expect, it } from 'vitest';
import { BodyTimeoutError, readBytesCapped } from '@/lib/ssrf-guard.server';

/** A response over a stream that records how far it was pulled and whether it was cancelled. */
function streamed(chunks: Uint8Array[], headers: Record<string, string> = {}, opts: { stallAfter?: number } = {}) {
  const state = { pulled: 0, cancelled: false };
  const body = new ReadableStream<Uint8Array>({
    pull(controller) {
      if (opts.stallAfter !== undefined && state.pulled >= opts.stallAfter) return new Promise<void>(() => {});
      const next = chunks[state.pulled];
      state.pulled++;
      if (next) controller.enqueue(next);
      else controller.close();
      return undefined;
    },
    cancel() {
      state.cancelled = true;
    },
  });
  return { res: new Response(body, { headers }), state };
}

describe('readBytesCapped', () => {
  it('returns the whole body when it fits', async () => {
    const { res, state } = streamed([new Uint8Array([1, 2]), new Uint8Array([3])]);
    const out = await readBytesCapped(res, 10);
    expect(out && [...out]).toEqual([1, 2, 3]);
    expect(state.pulled).toBeGreaterThanOrEqual(2);
  });

  it('refuses an oversized Content-Length before reading a byte', async () => {
    const { res, state } = streamed([new Uint8Array(4)], { 'content-length': String(50 * 1024 * 1024) });
    expect(await readBytesCapped(res, 1024)).toBeNull();
    expect(state.pulled).toBe(0);
    expect(state.cancelled).toBe(true);
  });

  it('cancels a chunked body the moment it passes the cap, without reading the rest', async () => {
    const chunk = new Uint8Array(400);
    const { res, state } = streamed(Array.from({ length: 1000 }, () => chunk));
    expect(await readBytesCapped(res, 1000)).toBeNull();
    expect(state.cancelled).toBe(true);
    expect(state.pulled).toBeLessThan(10);
  });

  it('fails a stalled body at the deadline and cancels it', async () => {
    const { res, state } = streamed([new Uint8Array(1)], {}, { stallAfter: 1 });
    const started = Date.now();
    await expect(readBytesCapped(res, 1024, { deadlineMs: 50 })).rejects.toBeInstanceOf(BodyTimeoutError);
    expect(Date.now() - started).toBeLessThan(2_000);
    expect(state.cancelled).toBe(true);
  });

  it('stops when the caller signal aborts', async () => {
    const { res, state } = streamed([new Uint8Array(1)], {}, { stallAfter: 1 });
    const ac = new AbortController();
    const reading = readBytesCapped(res, 1024, { signal: ac.signal });
    ac.abort(new Error('client went away'));
    await expect(reading).rejects.toThrow('client went away');
    expect(state.cancelled).toBe(true);
  });

  describe('over a real connection', () => {
    let server: Server;
    let base = '';
    // 4 MB of zeros gzips to a few KB: the Content-Length is tiny, the decoded body is not.
    const bomb = gzipSync(Buffer.alloc(4 * 1024 * 1024));

    beforeAll(async () => {
      server = createServer((req, res) => {
        if (req.url === '/gzip') {
          res.writeHead(200, {
            'content-type': 'image/png',
            'content-encoding': 'gzip',
            'content-length': String(bomb.byteLength),
          });
          res.end(bomb);
          return;
        }
        // Chunked, no Content-Length, and it never ends on its own.
        res.writeHead(200, { 'content-type': 'image/png' });
        const timer = setInterval(() => res.write(Buffer.alloc(64 * 1024)), 1);
        res.on('close', () => clearInterval(timer));
      });
      await new Promise<void>((resolve) => server.listen(0, '127.0.0.1', resolve));
      const address = server.address();
      base = typeof address === 'object' && address ? `http://127.0.0.1:${address.port}` : '';
    });

    afterAll(async () => {
      server.closeAllConnections();
      await new Promise<void>((resolve) => server.close(() => resolve()));
    });

    it('caps the decoded bytes of a compressed body, not the bytes on the wire', async () => {
      const res = await fetch(`${base}/gzip`);
      expect(Number(res.headers.get('content-length'))).toBeLessThan(1024 * 1024);
      expect(await readBytesCapped(res, 1024 * 1024)).toBeNull();
    });

    it('cuts off an endless chunked body at the cap', async () => {
      const res = await fetch(`${base}/endless`);
      expect(await readBytesCapped(res, 512 * 1024, { deadlineMs: 5_000 })).toBeNull();
    });
  });
});
