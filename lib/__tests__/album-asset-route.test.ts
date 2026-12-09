/**
 * /api/albums/asset/* is public: a resize must go through the snapped, cached,
 * gated variant path (not one sharp encode per distinct `?w=`), and a video must
 * stream with Range support instead of being held whole in memory per request.
 */
import { beforeAll, beforeEach, describe, expect, it, vi } from 'vitest';
import sharp from 'sharp';

const store = vi.hoisted(() => ({
  objects: new Map<string, Buffer>(),
  getObject: vi.fn(),
  getObjectSize: vi.fn(),
  getObjectStream: vi.fn(),
}));

vi.mock('@/lib/storage/s3.server', () => ({
  getObject: store.getObject,
  getObjectSize: store.getObjectSize,
  getObjectStream: store.getObjectStream,
}));

import { Route } from '../../app/routes/api/albums/asset/$';

type Handler = (ctx: { request: Request }) => Promise<Response>;
const GET = (Route.options as unknown as { server: { handlers: { GET: Handler } } }).server.handlers.GET;
const ask = (path: string, headers: Record<string, string> = {}) =>
  GET({
    request: new Request(`http://x/api/albums/asset/${path}`, {
      headers: { 'cf-connecting-ip': `${Math.random()}`, ...headers },
    }),
  });

const stream = (bytes: Buffer) => new Response(new Uint8Array(bytes)).body!;

let png: Buffer;
beforeAll(async () => {
  png = await sharp({ create: { width: 300, height: 200, channels: 3, background: '#335577' } })
    .webp()
    .toBuffer();
});

beforeEach(() => {
  store.objects.clear();
  store.getObject.mockReset();
  store.getObjectSize.mockReset();
  store.getObjectStream.mockReset();
  store.getObject.mockImplementation(async (key: string) => {
    const body = store.objects.get(key);
    return body ? { body, contentType: 'image/webp' } : null;
  });
  store.getObjectSize.mockImplementation(async (key: string) => store.objects.get(key)?.length ?? null);
  store.getObjectStream.mockImplementation(
    async (key: string, range?: { start?: number; end?: number; suffix?: number }) => {
      const body = store.objects.get(key);
      if (!body) return null;
      const total = body.length;
      if (!range) return { body: stream(body), contentType: 'video/mp4', contentLength: total };
      const start = range.suffix !== undefined ? Math.max(0, total - range.suffix) : range.start!;
      const end = range.suffix !== undefined ? total - 1 : Math.min(range.end ?? total - 1, total - 1);
      if (start >= total) return null;
      const part = body.subarray(start, end + 1);
      return { body: stream(part), contentType: 'video/mp4', contentLength: part.length, range: { start, end, total } };
    },
  );
});

describe('/api/albums/asset resize', () => {
  it('snaps requested sizes so distinct widths share one load + encode', async () => {
    const album = `a${Math.random().toString(36).slice(2)}`;
    store.objects.set(`albums/${album}/s1-full.webp`, png);
    for (const w of ['100', '101', '111', '112']) {
      const res = await ask(`${album}/s1-full.webp?w=${w}&f=webp`);
      expect(res.status).toBe(200);
      expect(res.headers.get('content-type')).toBe('image/webp');
    }
    // 100..112 all snap to the 112 rung: one source read, one encode, three cache hits.
    expect(store.getObject).toHaveBeenCalledTimes(1);
  });

  it('is a 404 for a missing image', async () => {
    expect((await ask('nope/s1-full.webp?w=64')).status).toBe(404);
  });
});

describe('/api/albums/asset media', () => {
  const video = Buffer.from(Array.from({ length: 1000 }, (_, i) => i % 256));

  it('streams a plain GET without buffering the object', async () => {
    store.objects.set('albums/v/s1-src.mp4', video);
    const res = await ask('v/s1-src.mp4');
    expect(res.status).toBe(200);
    expect(res.headers.get('content-length')).toBe('1000');
    expect(res.headers.get('accept-ranges')).toBe('bytes');
    expect(Buffer.from(await res.arrayBuffer()).equals(video)).toBe(true);
    expect(store.getObject).not.toHaveBeenCalled();
  });

  it('answers a Range request with only that slice', async () => {
    store.objects.set('albums/v/s1-src.mp4', video);
    const res = await ask('v/s1-src.mp4', { range: 'bytes=100-199' });
    expect(res.status).toBe(206);
    expect(res.headers.get('content-range')).toBe('bytes 100-199/1000');
    expect(Buffer.from(await res.arrayBuffer()).equals(video.subarray(100, 200))).toBe(true);
    expect(store.getObjectStream).toHaveBeenCalledWith('albums/v/s1-src.mp4', { start: 100, end: 199 });
    expect(store.getObject).not.toHaveBeenCalled();
  });

  it('answers an open-ended and a suffix range', async () => {
    store.objects.set('albums/v/s1-src.mp4', video);
    expect((await ask('v/s1-src.mp4', { range: 'bytes=900-' })).headers.get('content-range')).toBe(
      'bytes 900-999/1000',
    );
    expect((await ask('v/s1-src.mp4', { range: 'bytes=-10' })).headers.get('content-range')).toBe('bytes 990-999/1000');
  });

  it('is a 416 for a range past the end, and a 404 for a missing object', async () => {
    store.objects.set('albums/v/s1-src.mp4', video);
    const res = await ask('v/s1-src.mp4', { range: 'bytes=5000-' });
    expect(res.status).toBe(416);
    expect(res.headers.get('content-range')).toBe('bytes */1000');
    expect((await ask('v/missing.mp4')).status).toBe(404);
  });
});
