// @vitest-environment node
import { beforeEach, describe, expect, it } from 'vitest';
import { CAPTURE_PROXY_TIMEOUT_MS } from '../../engine/constants';
import {
  createImageFetch,
  forgetProxiedImages,
  planProxied,
  TRANSPARENT_PIXEL,
  type CaptureImageSource,
  type ImageFetchDeps,
} from '../capture-images';

const ORIGIN = 'https://rmhstudios.com';
const src = (url: string, width: number, height: number, naturalWidth = 0, naturalHeight = 0): CaptureImageSource => ({
  url,
  width,
  height,
  naturalWidth,
  naturalHeight,
});
const A = 'https://cdn.example/a.jpg';

beforeEach(() => {
  forgetProxiedImages();
});

describe('planProxied', () => {
  it('maps a cross-origin image to a same-origin proxy path', () => {
    expect([...planProxied([src(A, 320, 180, 1600, 900)], ORIGIN, 2)]).toEqual([
      [A, '/api/image-proxy?url=https%3A%2F%2Fcdn.example%2Fa.jpg&w=640&f=webp'],
    ]);
  });

  it('asks a cropped square box for the width its height needs', () => {
    expect([...planProxied([src(A, 64, 64, 1600, 900)], ORIGIN, 1)]).toEqual([
      [A, '/api/image-proxy?url=https%3A%2F%2Fcdn.example%2Fa.jpg&w=114&f=webp'],
    ]);
  });

  it('never asks for more than the picture has', () => {
    expect([...planProxied([src(A, 800, 450, 400, 225)], ORIGIN, 2)]).toEqual([
      [A, '/api/image-proxy?url=https%3A%2F%2Fcdn.example%2Fa.jpg&w=400&f=webp'],
    ]);
  });

  it("caps the width at the proxy's largest size", () => {
    expect([...planProxied([src(A, 3000, 1000, 6000, 2000)], ORIGIN, 1)]).toEqual([
      [A, '/api/image-proxy?url=https%3A%2F%2Fcdn.example%2Fa.jpg&w=2048&f=webp'],
    ]);
  });

  it('uses the larger side of the box when the natural size is unknown', () => {
    expect([...planProxied([src(A, 100, 300)], ORIGIN, 1)]).toEqual([
      [A, '/api/image-proxy?url=https%3A%2F%2Fcdn.example%2Fa.jpg&w=300&f=webp'],
    ]);
  });

  it('skips same-origin, http, data and unparseable URLs', () => {
    const sources = [
      src('https://rmhstudios.com/images/x.png', 10, 10),
      src('http://cdn.example/a.jpg', 10, 10),
      src('data:image/png;base64,AAAA', 10, 10),
      src('not a url', 10, 10),
    ];
    expect([...planProxied(sources, ORIGIN, 1)]).toEqual([]);
  });

  it('makes one request per URL, sized for its largest use', () => {
    expect([...planProxied([src(A, 100, 100, 1000, 1000), src(A, 300, 300, 1000, 1000)], ORIGIN, 1)]).toEqual([
      [A, '/api/image-proxy?url=https%3A%2F%2Fcdn.example%2Fa.jpg&w=300&f=webp'],
    ]);
  });

  it('keeps the largest twelve', () => {
    const sources = Array.from({ length: 14 }, (_, i) =>
      src(`https://cdn.example/${i}.jpg`, (i + 1) * 10, (i + 1) * 10),
    );
    const keys = [...planProxied(sources, ORIGIN, 1)].map(([k]) => k);
    expect(keys).toEqual(Array.from({ length: 12 }, (_, i) => `https://cdn.example/${13 - i}.jpg`));
  });
});

function fakeDeps(respond: (path: string) => Promise<Response>) {
  const calls: string[] = [];
  const timers: { fn: () => void; ms: number }[] = [];
  const deps: ImageFetchDeps = {
    fetch: (path) => {
      calls.push(path);
      return respond(path);
    },
    readDataUrl: async (blob) => `data:${blob.type};base64,FAKE`,
    setTimeout: (fn, ms) => timers.push({ fn, ms }),
    origin: ORIGIN,
    baseUrl: `${ORIGIN}/news`,
  };
  return { deps, calls, timers };
}
const image = () => Promise.resolve(new Response(new Blob(['x'], { type: 'image/webp' }), { status: 200 }));
const sources = [src(A, 320, 180, 1600, 900)];

describe('createImageFetch', () => {
  it('lets the library fetch what the page may fetch', async () => {
    const { deps, calls } = fakeDeps(image);
    const f = createImageFetch([], 1, deps);
    expect(await f('/images/x.png')).toBe(false);
    expect(await f('https://rmhstudios.com/a.png')).toBe(false);
    expect(await f('data:image/png;base64,AAAA')).toBe(false);
    expect(await f('blob:https://rmhstudios.com/1234')).toBe(false);
    expect(calls).toEqual([]);
  });

  it('starts the proxy request at creation and answers with the data URL', async () => {
    const { deps, calls } = fakeDeps(image);
    const f = createImageFetch(sources, 2, deps);
    expect(calls).toEqual(['/api/image-proxy?url=https%3A%2F%2Fcdn.example%2Fa.jpg&w=640&f=webp']);
    expect(await f(A)).toBe('data:image/webp;base64,FAKE');
    expect(calls.length).toBe(1);
  });

  it('leaves an image that was not planned blank and does not fetch it', async () => {
    const { deps, calls } = fakeDeps(image);
    const f = createImageFetch(sources, 2, deps);
    expect(await f('https://other.example/b.jpg')).toBe(TRANSPARENT_PIXEL);
    expect(calls.length).toBe(1);
  });

  it('leaves an image blank when the proxy answer fails', async () => {
    const bad = [
      () => Promise.resolve(new Response('no', { status: 502 })),
      () => Promise.resolve(new Response(new Blob(['x'], { type: 'text/html' }), { status: 200 })),
      () => Promise.reject(new Error('offline')),
    ];
    for (const respond of bad) {
      forgetProxiedImages();
      const { deps } = fakeDeps(respond);
      const f = createImageFetch(sources, 2, deps);
      expect(await f(A)).toBe(TRANSPARENT_PIXEL);
    }
  });

  it('gives up at the deadline', async () => {
    const { deps, timers } = fakeDeps(() => new Promise<Response>(() => {}));
    const f = createImageFetch(sources, 2, deps);
    expect(timers).toHaveLength(1);
    expect(timers[0]!.ms).toBe(CAPTURE_PROXY_TIMEOUT_MS);
    const p = f(A);
    timers[0]!.fn();
    expect(await p).toBe(TRANSPARENT_PIXEL);
  });

  it('remembers a loaded image for the next capture', async () => {
    const { deps, calls } = fakeDeps(image);
    const first = createImageFetch(sources, 2, deps);
    const second = createImageFetch(sources, 2, deps);
    expect(await first(A)).toBe('data:image/webp;base64,FAKE');
    expect(await second(A)).toBe('data:image/webp;base64,FAKE');
    expect(calls.length).toBe(1);
  });

  it('forgets a failed load', async () => {
    const { deps, calls } = fakeDeps(() => Promise.resolve(new Response('no', { status: 502 })));
    const first = createImageFetch(sources, 2, deps);
    expect(await first(A)).toBe(TRANSPARENT_PIXEL);
    await Promise.resolve();
    await Promise.resolve();
    createImageFetch(sources, 2, deps);
    expect(calls.length).toBe(2);
  });

  it('leaves an unparseable URL blank', async () => {
    const { deps } = fakeDeps(image);
    const f = createImageFetch([], 1, deps);
    expect(await f('http://[')).toBe(TRANSPARENT_PIXEL);
  });
});
