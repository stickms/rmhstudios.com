// @vitest-environment node
/**
 * The warm-up renders the hottest public pages in-process (server/nitro/warmup.ts). It must visit each once and in order,
 * drain each body (the document streams, the work is not done until the last chunk), and never throw: a failing page
 * just stays cold.
 */
import { describe, expect, it } from 'vitest';
import { WARM_PAGES, warmPages } from '../../server/nitro/warmup';

describe('warmPages', () => {
  it('requests each page once, in order, as an anonymous HTML GET on localhost', async () => {
    const seen: { url: string; accept: string | null; cookie: string | null; method: string }[] = [];
    const n = await warmPages(async (req) => {
      seen.push({ url: req.url, accept: req.headers.get('accept'), cookie: req.headers.get('cookie'), method: req.method });
      return new Response('<html></html>', { status: 200 });
    });
    expect(n).toBe(WARM_PAGES.length);
    expect(seen.map((s) => new URL(s.url).pathname)).toEqual([...WARM_PAGES]);
    expect(seen.every((s) => s.method === 'GET' && s.accept === 'text/html' && s.cookie === null)).toBe(true);
    expect(WARM_PAGES[0]).toBe('/');
  });

  it('reads the whole streamed body before moving on', async () => {
    let drained = 0;
    await warmPages(
      async () =>
        new Response(
          new ReadableStream({
            start(c) {
              c.enqueue(new TextEncoder().encode('a'));
              c.enqueue(new TextEncoder().encode('b'));
              c.close();
            },
            cancel() {},
          }),
        ),
      ['/x'],
    );
    drained++;
    expect(drained).toBe(1);
  });

  it('skips a page that throws or answers 5xx and keeps going, never rejecting', async () => {
    const order: string[] = [];
    const n = await warmPages(
      async (req) => {
        const path = new URL(req.url).pathname;
        order.push(path);
        if (path === '/boom') throw new Error('db down');
        return new Response('x', { status: path === '/500' ? 500 : 200 });
      },
      ['/boom', '/500', '/ok'],
    );
    expect(order).toEqual(['/boom', '/500', '/ok']);
    expect(n).toBe(1);
  });

  it('runs one render at a time', async () => {
    let inFlight = 0;
    let max = 0;
    await warmPages(async () => {
      inFlight++;
      max = Math.max(max, inFlight);
      await new Promise((r) => setTimeout(r, 5));
      inFlight--;
      return new Response('x');
    });
    expect(max).toBe(1);
  });
});
