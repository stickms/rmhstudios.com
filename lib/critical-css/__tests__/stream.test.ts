// @vitest-environment node
/**
 * The streaming half: the head is rewritten as it passes, everything after it is untouched, and nothing can corrupt the
 * bytes (a marker split across chunks, a multi-byte character split across chunks, no marker at all).
 */
import { afterEach, describe, expect, it, vi } from 'vitest';
import { headRewriter, inlineCriticalCssEnabled, withInlinedCriticalCss } from '../stream.server';

const enc = new TextEncoder();

async function run(chunks: Uint8Array[], decide: (head: string) => string | null): Promise<string> {
  const rs = new ReadableStream<Uint8Array>({
    start(c) {
      for (const x of chunks) c.enqueue(x);
      c.close();
    },
  });
  const out = await new Response(rs.pipeThrough(headRewriter(decide))).arrayBuffer();
  return new TextDecoder().decode(out);
}

describe('headRewriter', () => {
  it('rewrites the head and leaves the rest alone', async () => {
    const out = await run([enc.encode('<html><head><b>x</b></head><body>rest</body></html>')], (h) => h.toUpperCase());
    expect(out).toBe('<HTML><HEAD><B>X</B></HEAD><body>rest</body></html>');
  });

  it('finds </head> split across chunks, and never splits a multi-byte character', async () => {
    const doc = enc.encode('<head>é€😀</head><body>ünï</body>');
    // Cut the stream at every byte boundary: the result must be identical however it is chunked.
    for (let cut = 1; cut < doc.length; cut++) {
      const out = await run([doc.slice(0, cut), doc.slice(cut)], (h) => `[${h}]`);
      expect(out).toBe('[<head>é€😀</head>]<body>ünï</body>');
    }
  });

  it('passes the stream through when the decider declines or throws', async () => {
    const doc = '<head>a</head><body>b</body>';
    expect(await run([enc.encode(doc)], () => null)).toBe(doc);
    expect(
      await run([enc.encode(doc)], () => {
        throw new Error('boom');
      }),
    ).toBe(doc);
  });

  it('emits everything when there is no </head>, and gives up holding after the limit', async () => {
    expect(await run([enc.encode('no head here')], () => 'X')).toBe('no head here');
    const big = 'a'.repeat(300 * 1024);
    expect(await run([enc.encode(big)], () => 'X')).toBe(big);
  });
});

describe('withInlinedCriticalCss', () => {
  afterEach(() => vi.unstubAllEnvs());
  const html = (head: string) =>
    new Response(`<!DOCTYPE html><html><head>${head}</head><body>b</body></html>`, {
      headers: { 'content-type': 'text/html; charset=utf-8', 'content-length': '999' },
    });
  const HEAD =
    '<link rel="modulepreload" href="/assets/e-1.js"/><link rel="stylesheet" href="/assets/site-tier-Zz9.css" data-precedence="default"/>';

  it('is on by default and off only for INLINE_CRITICAL_CSS=0, which returns the same response object', async () => {
    expect(inlineCriticalCssEnabled({})).toBe(true);
    expect(inlineCriticalCssEnabled({ INLINE_CRITICAL_CSS: '1' })).toBe(true);
    expect(inlineCriticalCssEnabled({ INLINE_CRITICAL_CSS: '0' })).toBe(false);
    vi.stubEnv('INLINE_CRITICAL_CSS', '0');
    const res = html(HEAD);
    expect(await withInlinedCriticalCss(new Request('https://x/'), res)).toBe(res);
  });

  it('retires a leftover cookie once the flag is off, and touches nothing else', async () => {
    vi.stubEnv('INLINE_CRITICAL_CSS', '0');
    const withCookie = new Request('https://x/', { headers: { cookie: 'a=1; rmh-css=Zz9' } });
    const res = await withInlinedCriticalCss(withCookie, html(HEAD));
    expect(res.headers.get('set-cookie')).toContain('rmh-css=; Max-Age=0');
    expect(await res.text()).toContain('<body>b</body>');
    const plain = html(HEAD);
    expect(await withInlinedCriticalCss(new Request('https://x/'), plain)).toBe(plain);
    const json = new Response('{}', { headers: { 'content-type': 'application/json' } });
    expect(await withInlinedCriticalCss(withCookie, json)).toBe(json);
  });

  it('only acts on GET 200 HTML, and a failed read leaves the link', async () => {
    vi.stubEnv('INLINE_CRITICAL_CSS', '1');
    // The file does not exist in the test environment, so nothing is inlined and the body comes through unchanged.
    const res = await withInlinedCriticalCss(new Request('https://x/'), html(HEAD));
    expect(await res.text()).toContain('<link rel="stylesheet" href="/assets/site-tier-Zz9.css" data-precedence="default"/>');
    const post = html(HEAD);
    expect(await withInlinedCriticalCss(new Request('https://x/', { method: 'POST' }), post)).toBe(post);
    const json = new Response('{}', { headers: { 'content-type': 'application/json' } });
    expect(await withInlinedCriticalCss(new Request('https://x/'), json)).toBe(json);
  });

  it('drops content-length once the body may change', async () => {
    vi.stubEnv('INLINE_CRITICAL_CSS', '1');
    const res = await withInlinedCriticalCss(new Request('https://x/'), html(HEAD));
    expect(res.headers.has('content-length')).toBe(false);
  });
});
